use serde::Deserialize;
use std::env;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub redis: RedisConfig,
    pub cache: CacheConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub default_response_format: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RedisConfig {
    pub url: String,
    pub pool_size: usize,
    pub max_memory_mb: Option<u32>,
    pub eviction_policy: EvictionPolicy,
    pub lfu_log_factor: Option<u32>,
    pub lfu_decay_time: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EvictionPolicy {
    #[serde(rename = "allkeys-lfu")]
    AllKeysLFU,
    #[serde(rename = "allkeys-lru")]
    AllKeysLRU,
    #[serde(rename = "volatile-lfu")]
    VolatileLFU,
    #[serde(rename = "volatile-lru")]
    VolatileLRU,
    #[serde(rename = "noeviction")]
    NoEviction,
}

impl EvictionPolicy {
    pub fn as_str(&self) -> &str {
        match self {
            EvictionPolicy::AllKeysLFU => "allkeys-lfu",
            EvictionPolicy::AllKeysLRU => "allkeys-lru",
            EvictionPolicy::VolatileLFU => "volatile-lfu",
            EvictionPolicy::VolatileLRU => "volatile-lru",
            EvictionPolicy::NoEviction => "noeviction",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CacheConfig {
    pub ttl_seconds: u64,
    pub enable_bitmaps: bool,
    pub chunk_size: u32,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();

        Ok(Config {
            server: ServerConfig {
                host: env::var("SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
                port: env::var("SERVER_PORT")
                    .unwrap_or_else(|_| "8080".to_string())
                    .parse()?,
                default_response_format: env::var("DEFAULT_RESPONSE_FORMAT")
                    .unwrap_or_else(|_| "json".to_string()),
            },
            redis: RedisConfig {
                url: env::var("REDIS_URL")
                    .unwrap_or_else(|_| "redis://localhost:6379".to_string()),
                pool_size: env::var("REDIS_POOL_SIZE")
                    .unwrap_or_else(|_| "10".to_string())
                    .parse()?,
                max_memory_mb: env::var("REDIS_MAX_MEMORY_MB")
                    .ok()
                    .and_then(|s| s.parse().ok()),
                eviction_policy: env::var("REDIS_EVICTION_POLICY")
                    .unwrap_or_else(|_| "allkeys-lfu".to_string())
                    .parse()
                    .unwrap_or(EvictionPolicy::AllKeysLFU),
                lfu_log_factor: env::var("REDIS_LFU_LOG_FACTOR")
                    .ok()
                    .and_then(|s| s.parse().ok()),
                lfu_decay_time: env::var("REDIS_LFU_DECAY_TIME")
                    .ok()
                    .and_then(|s| s.parse().ok()),
            },
            cache: CacheConfig {
                ttl_seconds: env::var("CACHE_TTL_SECONDS")
                    .unwrap_or_else(|_| "300".to_string())
                    .parse()?,
                enable_bitmaps: env::var("ENABLE_BITMAPS")
                    .unwrap_or_else(|_| "true".to_string())
                    .parse()?,
                chunk_size: env::var("CHUNK_SIZE")
                    .unwrap_or_else(|_| "100000".to_string())
                    .parse()?,
            },
        })
    }
}

impl std::str::FromStr for EvictionPolicy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "allkeys-lfu" => Ok(EvictionPolicy::AllKeysLFU),
            "allkeys-lru" => Ok(EvictionPolicy::AllKeysLRU),
            "volatile-lfu" => Ok(EvictionPolicy::VolatileLFU),
            "volatile-lru" => Ok(EvictionPolicy::VolatileLRU),
            "noeviction" => Ok(EvictionPolicy::NoEviction),
            _ => Err(format!("Invalid eviction policy: {}", s)),
        }
    }
}
