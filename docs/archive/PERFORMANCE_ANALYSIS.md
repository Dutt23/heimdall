# Performance Analysis: Current vs Bitmap Cache

## Worst-Case Scenario

```
User: u_742 in 100K groups
Grid: r_9001 in 10K collections
Each collection in 100 workspaces
Each workspace in 50 portfolios
```

---

## Current Implementation (No Cache)

### Query: `user:u_742` on `grid:r_9001`

```
Line-by-line execution:

1. Get user's groups
   → API call to Group Service
   → 10ms
   → Returns: 100,000 groups

2. Get grid's parent workspace (PermissionSetFinder.kt:195)
   → API call to FileSystem Service
   → 10ms
   → Returns: workspace:w_7

3. Get workspace's portfolios (line 256)
   → API call to FileSystem Service
   → 10ms
   → Returns: [portfolio:p_3, p_4, p_5]

4. Query PSA for direct grants (Sources 1-2)
   → (grid:r_9001, user:u_742): 1 query
   → (grid:r_9001, [100K groups]): 1 query with prefix filter
     - DynamoDB returns ALL groups with grants on grid (maybe 50K groups)
     - Filter in Kotlin to user's groups
     - 5 seconds
   → Total: 5 seconds

5. Query PSA for workspace grants (Sources 3-4)
   → (workspace:w_7, user:u_742): 1 query
   → (workspace:w_7, [100K groups]): 1 query
     - DynamoDB returns ALL groups (maybe 30K)
     - Filter in Kotlin
     - 3 seconds
   → Total: 3 seconds

6. Query PSA for portfolio grants (Sources 5-6)
   → For each portfolio (3 portfolios):
     - (portfolio:p_X, user): 1 query
     - (portfolio:p_X, [100K groups]): 1 query
     - Returns 20K groups each, filter
     - 2 seconds × 3 = 6 seconds
   → Total: 6 seconds

7. Get collections containing grid (line 731)
   → Query PSA: getPermissionSetAssignmentsByResource(grid, filter="collection")
   → Returns: 10,000 PSAs (collections)
   → 50ms

8. For EACH collection (10K iterations, line 335-404):

   a. Query collection's workspace (line 337)
      → API call to FileSystem Service × 10K
      → 10ms × 10,000 = 100 seconds!

   b. Check grants on collection (Sources 7-8)
      → (collection:c_X, user): 1 query × 10K = 10K queries
      → (collection:c_X, [100K groups]): 1 query × 10K
        - Each returns 1000 groups, filter
        - 100ms × 10K = 1000 seconds!

   c. Check grants on collection's workspace (Sources 9-10)
      → Similar to above
      → Another 1000 seconds

   d. Get collection workspace's portfolios
      → API call × 10K
      → 100 seconds

   e. Check grants on portfolios (Sources 11-12)
      → Another 1000 seconds

Total for transitive (Sources 7-12):
  100 + 1000 + 1000 + 100 + 1000 = 3200 seconds

TOTAL QUERY TIME: ~3200 seconds (53 minutes!) 💀
```

**Key bottlenecks**:
- 10K × 10ms FileSystem API calls = 100 seconds
- 10K × 100ms PSA queries with filtering = 1000 seconds
- Repeated for each level

---

## With Bitmap Cache

### Query: `user:u_742` on `grid:r_9001`

```
Line-by-line execution:

1. Kotlin calls authz-cache
   → POST /compute-pairs
   → 1 HTTP request
   → 5ms

2. Inside authz-cache (all in Redis):

   a. Get user's groups (from bitmap)
      → SMEMBERS idx:user2group:123:742
      → Returns chunks: [0, 1]
      → For each chunk, extract group IDs
      → 2 chunks × 1ms = 2ms
      → Returns: 100,000 groups

   b. Get grid's collections chunks
      → SMEMBERS idx:grid2collection:123:9001
      → Returns: [1, 2, 5, 10, ...] (100 chunks for 10K collections)
      → 1ms

   c. For each chunk, use aggregate filter (line 50 in intersection.rs):
      → SMEMBERS idx:agg:group2collection:123:c1
      → Returns: [10, 20, 30, ..., 500] (500 groups have grants in chunk 1)
      → Filter to user's groups: maybe 50 groups relevant
      → 1ms per chunk × 100 chunks = 100ms

   d. Intersect each relevant group (line 70):
      → For chunk 1, 50 relevant groups:
        - BITOP AND × 50 = 50 operations
        - BITCOUNT × 50 = 50 operations
        - Extract matched collections
      → 5ms per chunk × 100 chunks = 500ms

   e. Build scope list:
      → Matched collections: ~100 (not 10K!)
      → Get workspaces/portfolios from cache or query
      → 10ms

   f. Validate pairs (pipelined):
      → 100K groups × 100 scopes = 10M combinations
      → BUT: Pipeline GETBIT for all
      → 10M / 10K per pipeline = 1000 batches
      → 1000 × 0.5ms = 500ms

   Total inside authz-cache: ~1.2 seconds

3. Kotlin receives ~5000 valid pairs (not 10M!)

4. Kotlin queries PSA for these pairs
   → Batch queries: 5000 pairs / 100 per batch = 50 batches
   → 50 × 10ms = 500ms

TOTAL QUERY TIME: ~2 seconds (1600x faster!) ✅
```

---

## Key Differences

| Metric | Current | With Cache | Improvement |
|--------|---------|------------|-------------|
| **API calls** | 30K FileSystem | 0 | Eliminated ✅ |
| **PSA queries** | 60K (with filtering) | 50 (exact pairs) | 1200x fewer ✅ |
| **Data transfer** | 100M PSAs | 5K pairs | 20,000x less ✅ |
| **Latency** | 3200 sec | 2 sec | **1600x faster** ✅ |

---

## Why It Works

1. **Aggregate filter**: 100K groups → 50 relevant groups per chunk
2. **Intersection**: 10K collections → 100 matched collections
3. **Pipelining**: 10M checks → 500ms (doesn't block)
4. **Pre-populated**: No API calls during query

**The cache turns fanout explosion into bounded set operations!**
