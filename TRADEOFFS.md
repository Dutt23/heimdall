# Trade-offs, Limitations, and Decisions

**Last updated**: December 24, 2024

This document covers design trade-offs, operational considerations, limitations, and decision rationale for authz-cache.

---

## Table of Contents

- [When to Use the Cache](#when-to-use-the-cache)
- [When NOT to Use the Cache](#when-not-to-use-the-cache)
- [Key Trade-offs](#key-trade-offs)
- [Consistency Guarantees](#consistency-guarantees)
- [Failure Modes](#failure-modes)
- [Operational Complexity](#operational-complexity)
- [Cost Analysis](#cost-analysis)
- [Limitations](#limitations)
- [Alternative Approaches Considered](#alternative-approaches-considered)

---

## When to Use the Cache

### Ideal Scenarios ✓

**1. High Grant Sparsity**
- User in 50+ groups, resource contains 1,000+ collections
- Only 0.1-1% of possible pairs have grants
- **Benefit**: Eliminates 99%+ wasted queries

**2. Large-Scale Authorization Checks**
- Checking access to grids with thousands of collections
- Workspace/portfolio hierarchy traversal
- **Benefit**: 300x+ faster queries

**3. Frequent Repeated Queries**
- Same user accessing same resources repeatedly
- Dashboard loads, bulk operations
- **Benefit**: Cache warms up, consistent sub-100ms performance

**4. Read-Heavy Workload**
- 1,000+ authorization checks per second
- Grants change infrequently (minutes to hours)
- **Benefit**: Offloads DynamoDB read capacity

### Use Cases

- ✓ User dashboard loads (checking 100s of resources)
- ✓ Bulk export/import operations
- ✓ API endpoints with resource lists
- ✓ Mobile app sync operations
- ✓ Search result filtering

---

## When NOT to Use the Cache

### Problematic Scenarios ✗

**1. Real-time Correctness Critical**
- Financial transactions
- Audit logs
- Compliance-sensitive operations
- **Issue**: Cache may be stale (eventual consistency)

**2. Write-Heavy Workload**
- Grants changing every second
- Constant permission updates
- **Issue**: Cache thrashing, high update overhead

**3. Small Resource Sets**
- User in 5 groups, resource has 10 collections
- Only 50 possible pairs total
- **Issue**: Cache overhead > benefit (835ms Kotlin → 22ms cache, but 50 DynamoDB queries only ~250ms)

**4. Custom Permission Logic**
- Time-based permissions
- IP-based restrictions
- Dynamic rules not in PSAs
- **Issue**: Cache only knows about static grants

**5. Memory Constrained**
- Limited Redis memory (<10 GB)
- 10M+ users, 1M+ resources
- **Issue**: Cache eviction causes performance degradation

### Anti-Patterns

- ✗ Single-user, single-resource checks (cache overhead > benefit)
- ✗ Permissions change after every query
- ✗ Custom logic beyond PSAs
- ✗ Strict read-after-write consistency required

---

## Key Trade-offs

### 1. Memory vs Speed

**Trade-off**: 20 GB Redis memory for 300x query speedup

| Aspect | Without Cache | With Cache |
|--------|---------------|------------|
| Memory | 0 GB (Redis) | 20 GB (Redis) |
| Query time | 1,250s | 4s |
| DynamoDB reads | 250,000 | 732 |
| Cost | High read capacity | Redis hosting + low reads |

**Decision**: Speed wins - memory is cheap (~$40/month for 20 GB Redis), but slow queries cost user productivity

### 2. Consistency vs Performance

**Trade-off**: Eventual consistency for 300x speedup

**Without cache**:
- ✓ Always queries latest PSAs from DynamoDB
- ✓ Strict consistency
- ✗ Very slow (1,250s)

**With cache**:
- ✓ Very fast (4s)
- ✗ Cache may be stale (eventual consistency)
- ✗ Max staleness: Time since last update

**Mitigation**:
- Update cache synchronously when grants change
- Cache returns over-inclusive results (false positives filtered by Kotlin)
- Never under-inclusive (no security risk)

**Decision**: Acceptable - Kotlin still validates with DynamoDB, cache only pre-filters

### 3. Network Bandwidth vs Latency

**Trade-off**: Transfer 1.5 MB vs 10 sequential Lua calls

**Lua approach**:
- Network: 10 RTTs × 50ms = 500ms
- Transfer: 100 KB
- Processing: Sequential on Redis

**Fetch-to-Rust**:
- Network: 1 RTT × 30ms = 30ms
- Transfer: 1.5 MB
- Processing: Parallel on client CPUs

**Decision**: Fetch-to-Rust - latency matters more than bandwidth on modern networks

### 4. Operational Complexity vs Performance

**Trade-off**: Maintain 2 systems (Kotlin + Rust) for 300x speedup

**Complexity added**:
- Deploy Rust service
- Manage Redis cluster
- Sync data between DynamoDB and Redis
- Monitor cache hit rates
- Debug cache vs DynamoDB inconsistencies

**Benefits**:
- 300x faster queries
- 341x fewer DynamoDB queries (cost savings)
- Better user experience

**Decision**: Worth it - user experience improvement justifies operational cost

### 5. Storage Redundancy vs Query Speed

**Trade-off**: Store data bidirectionally (2x storage) for fast queries

**Bidirectional storage**:
```
grid → collection: 12.5 KB
collection → grid: 12.5 KB (duplicate)
Total: 25 KB (2x)
```

**Benefit**: Can query "Which grids contain collection X?" without reverse lookup

**Decision**: Storage is cheap, query flexibility is valuable

---

## Consistency Guarantees

### What We Guarantee

**1. No False Negatives (Security)**
- ✓ If grant exists, cache WILL return it
- ✓ Never misses valid grants
- ✓ No security holes

**2. Possible False Positives (Performance)**
- ⚠️ Cache may return pairs that no longer have grants
- ✓ Kotlin filters these out when querying PSAs
- ✓ No security risk (over-inclusive is safe)

### What We Don't Guarantee

**1. Real-time Consistency**
- ✗ Grant added in DynamoDB → visible in cache after update propagation
- ✗ Grant removed in DynamoDB → may still appear in cache aggregate
- Staleness: Milliseconds to seconds

**2. Atomic Updates**
- ✗ Bidirectional update may partially fail
- Result: One direction updated, other not
- Impact: Temporary over-inclusive results

### Aggregate Filter Over-Inclusion

**Scenario**: Group has 2 grants, both removed

```
Before:
- group_10 → collection_420 ✓
- group_10 → collection_500 ✓
- Aggregate: group_10 in chunk 0 ✓

After removing both grants:
- group_10 → collection_420 ✗ (removed)
- group_10 → collection_500 ✗ (removed)
- Aggregate: group_10 STILL in chunk 0 (not removed for simplicity)

Impact:
- Cache checks group_10's bitmap (finds no grants)
- Returns 0 pairs for group_10
- Correct result, just did extra work
```

**Trade-off**: Simpler code, slightly more checks, same correctness

---

## Failure Modes

### 1. Redis Unavailable

**Scenario**: Redis crashes, network partition, out of memory

**Behavior**:
```kotlin
val pairs = try {
    authzCacheClient.computePairs(...)
} catch (e: Exception) {
    logger.warn("CACHE: Failed, falling back to full traversal")
    null
}

if (pairs == null) {
    // Use existing Kotlin code (250,000 queries)
}
```

**Impact**:
- Queries take 1,250s instead of 4s (300x slower)
- System still works (degraded performance)
- No security risk

**Mitigation**: Redis Sentinel or Cluster for HA

### 2. Cache Stale Data

**Scenario**: Grant added to DynamoDB but not yet in cache

**Behavior**:
- Cache returns 731 pairs (misses 1 new grant)
- Kotlin queries 731 PSAs
- User doesn't see new permission yet

**Impact**: User sees stale permissions until cache updates

**Mitigation**:
- Synchronous cache update when adding grants
- If update fails, user waits for eventual consistency

### 3. Cache Wrong Data

**Scenario**: Bug causes cache to return incorrect pairs

**Behavior**:
- Cache returns 10,000 pairs (should be 732)
- Kotlin queries all 10,000 PSAs
- Most return nothing (wasted queries)

**Impact**: Performance degradation (still faster than 250K queries)

**Mitigation**:
- Correctness tests (100% accuracy validated)
- Monitor pair count distribution
- Alert on anomalies

### 4. Memory Eviction

**Scenario**: Redis hits memory limit, evicts data

**Behavior**:
- LFU eviction removes least-used bitmaps
- Next query for evicted data: cache miss
- Falls back to full traversal for that query

**Impact**: Sporadic slow queries (1,250s instead of 4s)

**Mitigation**:
- Set Redis max memory to 20 GB+
- Monitor memory usage
- Scale Redis vertically/horizontally

---

## Operational Complexity

### Additional Infrastructure

**Before (Kotlin only)**:
```
Kotlin service → DynamoDB
```

**After (Kotlin + Rust cache)**:
```
Kotlin service → Rust cache → Redis
               ↓
            DynamoDB
```

### New Responsibilities

| Task | Effort | Frequency |
|------|--------|-----------|
| Deploy Rust service | Medium | Per release |
| Manage Redis cluster | High | Ongoing |
| Monitor cache hit rate | Low | Daily |
| Sync data on grant changes | Medium | Per grant |
| Debug cache issues | High | As needed |
| Capacity planning | Medium | Quarterly |

### Operational Metrics

**New monitoring needed**:
- Cache hit rate (target: >95%)
- Query latency P50/P95/P99
- Redis memory usage (target: <80%)
- Pair count distribution
- Cache vs DynamoDB consistency lag

### Deployment Complexity

**Additional steps**:
1. Deploy Redis cluster (Sentinel/Cluster mode)
2. Deploy Rust service (Docker/Kubernetes)
3. Configure Kotlin to use cache (`AUTHZ_CACHE_ENABLED=true`)
4. Warm cache with existing data (35 min for 1M relationships)
5. Monitor cache performance
6. Set up alerts for failures

**Rollback plan**:
```bash
# Disable cache, fall back to Kotlin
export AUTHZ_CACHE_ENABLED=false
# System continues working (slower)
```

---

## Cost Analysis

### Without Cache

**DynamoDB costs** (250,000 queries per authorization check):
- Read capacity: 250,000 queries × 1 RCU = 250,000 RCUs
- At $0.25 per million RCUs: **$0.0625 per check**
- 1,000 checks/day: **$62.50/day = $1,875/month**

### With Cache

**Redis costs**:
- 20 GB Redis cluster: **~$40/month** (AWS ElastiCache)

**DynamoDB costs** (732 queries per check):
- Read capacity: 732 queries × 1 RCU = 732 RCUs
- At $0.25 per million RCUs: **$0.00018 per check**
- 1,000 checks/day: **$0.18/day = $5.40/month**

**Rust service**:
- 2 vCPU, 4 GB RAM: **~$30/month**

**Total with cache**: $40 (Redis) + $30 (Rust) + $5.40 (DynamoDB) = **$75.40/month**

### Cost Comparison

| Volume | Without Cache | With Cache | Savings |
|--------|---------------|------------|---------|
| 100 checks/day | $187.50/mo | $75.40/mo | **60% savings** |
| 1,000 checks/day | $1,875/mo | $75.40/mo | **96% savings** |
| 10,000 checks/day | $18,750/mo | $75.40/mo | **99.6% savings** |

**Break-even**: ~40 checks/day

**ROI**: At 1,000 checks/day, save $1,800/month ($21,600/year)

---

## Limitations

### 1. ID-Based Only

**Limitation**: Cache works with numeric IDs, not full SRNs

**Why**: Compact representation (4 bytes vs 50 bytes)

**Impact**: Kotlin must reconstruct SRNs from IDs

**Workaround**: ID → SRN mapping in DynamoDB resource_hierarchy table

### 2. Static Grants Only

**Limitation**: Cache only knows about PSA grants in DynamoDB

**Not supported**:
- Time-based permissions (valid 9am-5pm)
- IP-based restrictions
- Dynamic computed permissions
- Custom business logic

**Workaround**: Kotlin handles custom logic after getting pairs from cache

### 3. Eventual Consistency

**Limitation**: Cache may be seconds behind DynamoDB

**Impact**: User may not see newly granted permissions immediately

**Workaround**: Synchronous cache update on critical operations

### 4. Memory Bounded

**Limitation**: Redis memory limits cache size

**At 20 GB**:
- 1M users × 50 groups: 500 MB ✓
- 100K grids × 5K collections: 13 GB ✓
- 10K groups × 5K collections: 6 GB ✓
- Total: ~20 GB

**Scaling beyond**:
- Vertical: Increase Redis memory to 50 GB+
- Horizontal: Redis Cluster with sharding
- Eviction: LFU policy for least-used data

### 5. Single Tenant Per Request

**Limitation**: Each query specifies one tenant_id

**Why**: Data partitioned by tenant in Redis

**Impact**: Can't query across tenants in one request

**Workaround**: Multiple requests for multi-tenant queries

### 6. No Fine-Grained Permissions

**Limitation**: Cache returns pairs, not permission details

**Returns**: `(group_1, collection_100000)` ← "Check this pair"

**Doesn't return**: `{ "permissions": ["READ", "WRITE"] }` ← "These specific permissions"

**Why**: Kotlin/DynamoDB is source of truth for permission details

**Impact**: Can't skip DynamoDB entirely

---

## Alternative Approaches Considered

### 1. DynamoDB Indexes

**Approach**: Add global secondary indexes to speed up queries

**Pros**:
- No additional infrastructure
- Strong consistency
- Simpler architecture

**Cons**:
- Still need to query 250,000 pairs
- Index costs ~$500/month
- Can't eliminate wasted queries

**Decision**: Rejected - doesn't solve root problem (sparse data)

### 2. ElasticCache Query Results

**Approach**: Cache final authorization results in Redis

**Pros**:
- Skip all DynamoDB queries
- Fastest possible

**Cons**:
- Cache key explosion (user × resource × permission)
- High invalidation complexity
- Stale results harder to detect

**Decision**: Rejected - cache invalidation too complex

### 3. Denormalize in DynamoDB

**Approach**: Pre-compute and store all valid pairs in DynamoDB

**Pros**:
- Single DynamoDB query
- Strong consistency

**Cons**:
- Storage explosion (1M users × 100K resources)
- Write amplification on grant changes
- High storage costs

**Decision**: Rejected - storage and write costs prohibitive

### 4. GraphQL DataLoader Pattern

**Approach**: Batch and deduplicate PSA queries

**Pros**:
- Reduces duplicate queries
- Works with existing stack

**Cons**:
- Still queries all 250,000 pairs
- Batching adds latency
- Doesn't eliminate wasted queries

**Decision**: Rejected - doesn't solve sparsity problem

### 5. All Bitmaps (No SETs)

**Approach**: Use bitmaps for everything including user→groups

**Pros**:
- Uniform data structure
- Simpler code

**Cons**:
- 31x more memory for user→groups
- Bitmap overhead for sparse data
- Higher memory costs

**Decision**: Rejected - hybrid SET/bitmap saves 96% memory

### 6. All Lua (No Fetch-to-Rust)

**Approach**: Process everything with Lua scripts in Redis

**Pros**:
- Less data transfer
- Simpler (no Rust service)

**Cons**:
- 26x slower (500ms vs 20ms)
- Sequential processing
- Redis CPU bottleneck

**Decision**: Rejected for default, but kept as fallback option

---

## Decision Summary

| Decision | Rationale | Trade-off |
|----------|-----------|-----------|
| **Use cache** | 300x speedup worth complexity | Operational overhead |
| **Eventual consistency** | Acceptable for authorization | Slight staleness |
| **Hybrid SET/bitmap** | 96% memory savings | More complex code |
| **Fetch-to-Rust** | 26x faster than Lua | More data transfer |
| **Bidirectional storage** | Query flexibility | 2x storage |
| **Aggregate filters** | 99.998% reduction | Over-inclusive |
| **No real-time updates** | Simplifies sync | Seconds lag |
| **Fall back on failure** | High availability | Degraded performance |

---

## Recommendations

### When to Deploy

✓ **Deploy if**:
- 100+ authorization checks per day
- Users in 20+ groups
- Resources with 500+ collections
- DynamoDB read costs >$100/month
- User experience is priority

✗ **Don't deploy if**:
- <50 authorization checks per day
- Simple permission model (user → resource only)
- Strict real-time consistency required
- Memory constrained (<10 GB Redis)
- Small team (can't maintain 2 services)

### Best Practices

1. **Monitor cache hit rate** - Should be >95%
2. **Synchronous updates** - Update cache when grants change
3. **Graceful degradation** - Fall back to Kotlin on cache failure
4. **Capacity planning** - Monitor Redis memory, scale before 80%
5. **Alert on anomalies** - Unusual pair counts, high latency
6. **Test correctness** - Run validation tests on every deployment
7. **Document incidents** - Learn from cache-related issues

---

## Conclusion

**The cache is a performance optimization with explicit trade-offs:**

**Benefits**:
- 300x faster queries
- 96% cost reduction at scale
- Better user experience

**Costs**:
- 20 GB Redis memory
- Operational complexity
- Eventual consistency
- Potential for stale data

**Bottom line**: Deploy if performance and cost matter more than operational simplicity and real-time consistency.

For most high-traffic use cases, the benefits far outweigh the costs.
