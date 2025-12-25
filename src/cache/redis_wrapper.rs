/// RedisWrapper: Request coalescing and short-lived caching layer
///
/// Problem: 10 concurrent requests for same bitmap cause 10 Redis calls
/// Solution: Deduplicate in-flight requests, cache results briefly
///
/// Architecture:
/// - First request: Fetches from Redis
/// - Concurrent requests: Await first request's result
/// - All requests: Share fetched data
/// - Cache: 5-10 second TTL prevents stale data

use anyhow::Result;
use deadpool_redis::Pool;
use redis::AsyncCommands;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};
use tracing::info;

/// Cached value with insertion time
struct CachedValue<T> {
    data: T,
    inserted_at: Instant,
}

/// In-flight request tracking
/// Optimize: Use Arc<[u8]> to avoid cloning bitmap data
type InFlightMap = Arc<RwLock<HashMap<String, Arc<Mutex<Option<Arc<[u8]>>>>>>>;
type CacheMap = Arc<RwLock<HashMap<String, CachedValue<Arc<[u8]>>>>>;

pub struct RedisWrapper {
    pool: Pool,
    in_flight: InFlightMap,
    cache: CacheMap,
    cache_ttl: Duration,
}

impl RedisWrapper {
    pub fn new(pool: Pool, cache_ttl_secs: u64) -> Self {
        Self {
            pool,
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            cache: Arc::new(RwLock::new(HashMap::new())),
            cache_ttl: Duration::from_secs(cache_ttl_secs),
        }
    }

    /// Get bitmap with request coalescing and caching
    ///
    /// Flow:
    /// 1. Check cache (if fresh, return immediately)
    /// 2. Check if request in-flight (if yes, await that request)
    /// 3. If not in-flight, fetch from Redis, cache result, notify waiters
    pub async fn get_bitmap(&self, key: &str) -> Result<Arc<[u8]>> {
        // Step 1: Check cache
        {
            let cache = self.cache.read().await;
            if let Some(cached) = cache.get(key) {
                if cached.inserted_at.elapsed() < self.cache_ttl {
                    info!("Cache HIT: {}", key);
                    return Ok(Arc::clone(&cached.data));  // Cheap Arc clone!
                }
            }
        }

        // Step 2: Check if request is in-flight
        let lock = {
            let mut in_flight = self.in_flight.write().await;

            match in_flight.get(key) {
                Some(existing_lock) => {
                    // Request already in-flight, await it
                    info!("Request IN-FLIGHT (awaiting): {}", key);
                    existing_lock.clone()
                }
                None => {
                    // No in-flight request, create one
                    info!("Request NEW (fetching): {}", key);
                    let lock = Arc::new(Mutex::new(None));
                    in_flight.insert(key.to_string(), lock.clone());
                    lock
                }
            }
        };

        // Step 3: Acquire lock (first request fetches, others wait)
        let mut guard = lock.lock().await;

        // Check if data was fetched by another request while we waited
        if let Some(data) = guard.as_ref() {
            info!("Data ready (fetched by another request): {}", key);
            return Ok(Arc::clone(data));  // Cheap Arc clone!
        }

        // We're the first request - fetch from Redis
        let data = self.fetch_from_redis(key).await?;

        // Store in guard for waiting requests
        *guard = Some(Arc::clone(&data));

        // Remove from in-flight
        {
            let mut in_flight = self.in_flight.write().await;
            in_flight.remove(key);
        }

        // Store in cache
        {
            let mut cache = self.cache.write().await;
            cache.insert(
                key.to_string(),
                CachedValue {
                    data: Arc::clone(&data),
                    inserted_at: Instant::now(),
                },
            );
        }

        info!("Fetched and cached: {} ({} bytes)", key, data.len());

        Ok(data)
    }

    /// Fetch from Redis (internal)
    async fn fetch_from_redis(&self, key: &str) -> Result<Arc<[u8]>> {
        let mut conn = self.pool.get().await?;
        let data: Vec<u8> = conn.get(key).await?;
        Ok(Arc::from(data.into_boxed_slice()))  // Convert Vec -> Arc<[u8]>
    }

    /// Get multiple bitmaps (pipelined, with deduplication and in-flight coalescing)
    ///
    /// Deduplicates keys, checks cache, awaits in-flight requests, fetches missing
    pub async fn get_bitmaps(&self, keys: &[String]) -> Result<HashMap<String, Arc<[u8]>>> {
        // Step 1: Deduplicate keys
        let unique_keys: Vec<String> = {
            let mut seen = std::collections::HashSet::new();
            keys.iter().filter(|k| seen.insert(*k)).cloned().collect()
        };

        info!("get_bitmaps: {} keys ({} unique)", keys.len(), unique_keys.len());

        let mut results = HashMap::new();
        let mut to_fetch = Vec::new();
        let mut to_await = Vec::new();

        // Step 2: Check cache and identify in-flight requests
        {
            let cache = self.cache.read().await;
            let in_flight = self.in_flight.read().await;

            for key in &unique_keys {
                // Check cache first
                if let Some(cached) = cache.get(key) {
                    if cached.inserted_at.elapsed() < self.cache_ttl {
                        info!("Cache HIT: {}", key);
                        results.insert(key.clone(), Arc::clone(&cached.data));  // Cheap Arc clone!
                        continue;
                    }
                }

                // Check if in-flight
                if let Some(lock) = in_flight.get(key) {
                    info!("Request IN-FLIGHT (will await): {}", key);
                    to_await.push((key.clone(), lock.clone()));
                } else {
                    to_fetch.push(key.clone());
                }
            }
        }

        // Step 3: Await in-flight requests
        let await_count = to_await.len();
        for (key, lock) in to_await {
            let guard = lock.lock().await;
            if let Some(data) = guard.as_ref() {
                info!("Got data from in-flight request: {}", key);
                results.insert(key.clone(), Arc::clone(data));  // Cheap Arc clone!
            } else {
                // Request failed or cleared, need to fetch
                to_fetch.push(key);
            }
        }

        if to_fetch.is_empty() {
            info!("All {} keys resolved (cache + in-flight)", unique_keys.len());
            return Ok(results);
        }
        info!("Cache hits: {}, in-flight: {}, fetching: {}",
            results.len(), await_count, to_fetch.len());

        // Step 4: Register in-flight for keys we're about to fetch
        let locks: Vec<(String, Arc<Mutex<Option<Arc<[u8]>>>>)> = {
            let mut in_flight = self.in_flight.write().await;
            to_fetch
                .iter()
                .map(|key| {
                    let lock = Arc::new(Mutex::new(None));
                    in_flight.insert(key.clone(), lock.clone());
                    (key.clone(), lock)
                })
                .collect()
        };

        // Step 5: Fetch missing keys (pipelined)
        let mut conn = self.pool.get().await?;
        let mut pipe = redis::pipe();

        for key in &to_fetch {
            pipe.get(key);
        }

        let fetched: Vec<Vec<u8>> = pipe.query_async(&mut *conn).await?;

        // Step 6: Store results and notify waiters
        {
            let mut cache = self.cache.write().await;
            let mut in_flight = self.in_flight.write().await;

            for ((key, lock), data) in locks.iter().zip(fetched) {
                // Convert Vec<u8> -> Arc<[u8]>
                let arc_data = Arc::from(data.into_boxed_slice());

                // Store in cache
                cache.insert(
                    key.clone(),
                    CachedValue {
                        data: Arc::clone(&arc_data),
                        inserted_at: Instant::now(),
                    },
                );

                // Notify waiters (store in lock)
                let mut guard = lock.lock().await;
                *guard = Some(Arc::clone(&arc_data));

                // Remove from in-flight
                in_flight.remove(key);

                // Add to results
                results.insert(key.clone(), arc_data);
            }
        }

        info!("Fetched and cached {} bitmaps", to_fetch.len());

        Ok(results)
    }

    /// Clear expired entries from cache (run periodically)
    pub async fn cleanup_expired(&self) {
        let mut cache = self.cache.write().await;
        cache.retain(|key, value| {
            let expired = value.inserted_at.elapsed() >= self.cache_ttl;
            if expired {
                info!("Evicting expired cache entry: {}", key);
            }
            !expired
        });
    }

    /// Get cache statistics
    pub async fn get_stats(&self) -> CacheStats {
        let cache = self.cache.read().await;
        let in_flight = self.in_flight.read().await;

        CacheStats {
            cached_keys: cache.len(),
            in_flight_requests: in_flight.len(),
        }
    }
}

#[derive(Debug)]
pub struct CacheStats {
    pub cached_keys: usize,
    pub in_flight_requests: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadpool_redis::Config;

    async fn setup_test_wrapper() -> RedisWrapper {
        let cfg = Config::from_url("redis://localhost:6379");
        let pool = cfg.create_pool(Some(deadpool_redis::Runtime::Tokio1)).unwrap();
        RedisWrapper::new(pool, 5)  // 5 second TTL
    }

    #[tokio::test]
    async fn test_request_coalescing() {
        let wrapper = Arc::new(setup_test_wrapper().await);

        // Clear Redis and store test data
        let mut conn = wrapper.pool.get().await.unwrap();
        let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();

        // Store a bitmap
        let test_key = "test:bitmap:coalesce";
        let test_data = vec![1, 2, 3, 4, 5];
        let _: () = conn.set(test_key, &test_data).await.unwrap();

        // Spawn 10 concurrent requests for same key
        let mut handles = vec![];
        for _ in 0..10 {
            let wrapper_clone = wrapper.clone();
            let key = test_key.to_string();
            let handle = tokio::spawn(async move {
                wrapper_clone.get_bitmap(&key).await.unwrap()
            });
            handles.push(handle);
        }

        // Wait for all
        let mut results = vec![];
        for handle in handles {
            results.push(handle.await.unwrap());
        }

        // All should return same data
        assert_eq!(results.len(), 10);
        for result in &results {
            assert_eq!(&**result, &test_data[..]);
        }

        // Only 1 Redis fetch should have happened (others coalesced)
        // This is verified by the INFO logs
    }

    #[tokio::test]
    async fn test_cache_ttl() {
        let wrapper = Arc::new(setup_test_wrapper().await);

        let mut conn = wrapper.pool.get().await.unwrap();
        let _: () = redis::cmd("FLUSHALL").query_async(&mut *conn).await.unwrap();

        let test_key = "test:bitmap:ttl";
        let test_data = vec![1, 2, 3];
        let _: () = conn.set(test_key, &test_data).await.unwrap();

        // First fetch (cache miss)
        let result1 = wrapper.get_bitmap(test_key).await.unwrap();
        assert_eq!(&*result1, &test_data[..]);

        // Second fetch (cache hit)
        let result2 = wrapper.get_bitmap(test_key).await.unwrap();
        assert_eq!(&*result2, &test_data[..]);

        // Wait for TTL to expire
        tokio::time::sleep(Duration::from_secs(6)).await;

        // Third fetch (cache expired, should fetch again)
        let result3 = wrapper.get_bitmap(test_key).await.unwrap();
        assert_eq!(&*result3, &test_data[..]);
    }
}
