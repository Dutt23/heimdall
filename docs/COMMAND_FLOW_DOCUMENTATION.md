# Command-by-Command Flow: User Accessing Container

Simple step-by-step guide showing exact Redis commands and results.

**Query**: `user:u_742` accessing `root_container:r_9001`
**Expected Result**: 52,600 pairs (50,000 resources + 2,500 containers + 100 parent_containers)

---

## Flow Summary: When Do We Learn What?

| Step | Question | Redis Command | Answer |
|------|----------|---------------|--------|
| 1 | Which groups is user in? | `SMEMBERS set:user2group` | `[1..50]` |
| 2 | Which chunks have root_container's resources? | `SMEMBERS idx:root_container2resource` | `[chunk_1]` |
| 3 | Which groups have grants in chunk_1? | `SMEMBERS idx:agg:group2resource:c1` | `[1..500]` |
| 3 (filter) | Which user groups are relevant? | Local intersection | `[1..50]` |
| 4-5 | What are the bitmaps? | `GET bm:...` (pipelined) | 51 bitmaps |
| 6 | **What are the EXACT resource IDs?** | **Bitmap AND + extract** | **50,000 exact pairs!** |
| 7 | Which containers contain those resources? | `SMEMBERS set:resource2container` | `[ws_1..ws_500]` |
| 8 | Which parent_containers contain those containers? | `SMEMBERS set:container2parent_container` | `[pf_1..pf_10]` |

**Key Point**: We don't get exact resource IDs until Step 6 (bitmap AND)!

---

## Step 1: Get User's Groups

**Command**:
```
SMEMBERS set:user2group:123:742
```

**Returns**:
```
[1, 2, 3, 4, 5, ..., 50]  (50 groups)
```

**What we do**: Store group IDs for later filtering

**Timing**: 0.5ms

---

## Step 2: Get Container's Collection Chunks

**Command**:
```
SMEMBERS idx:root_container2resource:123:9001
```

**Returns**:
```
[1]  (chunk 1 = IDs 100000-199999)
```

**What we learn**: Container's resources are in chunk 1
- **We don't know exact resource IDs yet** - just the chunk ranges
- This tells us which aggregate filters to query next
- Avoids querying empty chunks

**Note**: Can return multiple chunks! For example:
- If root_container has resources [50000-250000] → returns `[0, 1, 2]`
- We'd then process all 3 chunks in parallel (Steps 3-6 for each chunk)

**Timing**: 0.5ms

---

## Step 3: Load Aggregate Filters (Which Groups Have Data in Each Chunk?)

**Commands** (pipelined if multiple chunks):
```
SMEMBERS idx:agg:group2resource:123:c1
```
If Step 2 returned `[0, 1, 2]`, we'd query:
```
SMEMBERS idx:agg:group2resource:123:c0
SMEMBERS idx:agg:group2resource:123:c1
SMEMBERS idx:agg:group2resource:123:c2
```

**Returns** (for chunk 1):
```
[1, 2, 3, 4, 5, ..., 50, 51, 52, ..., 500]  (~500 groups with ANY grants in chunk 1)
```

**What we learn**: In chunk 1, groups 1-500 have at least one grant on some resource
- **Still don't know exact resource IDs** - just which groups have grants in this chunk
- This tells us which group bitmaps to fetch next

**Local Filter** (no Redis, just set intersection):
```
user_groups: [1, 2, 3, ..., 50]
agg_groups:  [1, 2, 3, ..., 500]
             ↓ (intersection)
relevant:    [1, 2, 3, ..., 50]  (all 50 user groups are relevant in chunk 1)
```

**Optimization**: Reduces 100,000 possible groups → 50 relevant groups (99.95% reduction!)
- **This is the key optimization** - we only fetch bitmaps for 50 groups, not 100,000
- If multiple chunks, we'd do this filter per chunk

**Timing**: 1ms (or 1 RTT pipelined for all chunks)

---

## Steps 4-6: Fetch Bitmaps & Get Exact Collection IDs

**Now we finally get the exact resource IDs through bitmap intersection!**

### Step 4-5: Fetch Bitmaps (Pipelined!)

**Commands** (all in one pipeline):
```
GET bm:root_container2resource:123:9001:c1        # Container's resources
GET bm:group2resource:123:1:c1          # Group 1's grants
GET bm:group2resource:123:2:c1          # Group 2's grants
...
GET bm:group2resource:123:50:c1         # Group 50's grants
```

**Returns**:
```
51 bitmaps, each 12,500 bytes (total: 638 KB)
  - Container bitmap: bits 0-4999 set (resources 100000-104999)
  - 50 group bitmaps: each with ~1000 bits set
```

**What we do**: Store all bitmaps for parallel processing

**Timing**: 30ms (1 RTT for all 51 bitmaps)

---

### Step 6: Parallel Bitmap AND → Extract Exact Collection IDs!

**Operation** (spawn_blocking + Rayon, CPU-bound, no Redis!):
```rust
for each group_id in [1..50] (in parallel):
    result = root_container_bitmap AND group_bitmap
    exact_resource_ids = extract_set_bits(result)  // THIS gives us exact IDs!
    create pairs: [(group_id, coll_id) for each coll_id]
```

**Example for Group 1**:
```
root_container_bitmap:   [1,1,1,1,1,1,1,1,1,1,...]  (root_container contains resources 100000-104999)
group1_bitmap: [1,0,1,0,1,0,1,0,1,0,...]  (group 1 has grants on 100000, 100002, ...)
AND result:    [1,0,1,0,1,0,1,0,1,0,...]  (WHERE BOTH BITS ARE 1 = grant exists!)
extract_bits:  [100000, 100002, 100004, ...]  (exact resource IDs - 1,000 resources)
```

**Returns**:
```
50,000 validated pairs with exact IDs:
  - (1, 100000), (1, 100002), (1, 100004), ...  (1,000 pairs)
  - (2, 100001), (2, 100003), (2, 100005), ...  (1,000 pairs)
  - ...
  - (50, 100049), (50, 100149), ...             (1,000 pairs)
```

**Key Insight**:
- **Bitmap AND extracts the exact resource IDs!**
- The intersection IS the validation - if bit is 1 in both bitmaps, grant exists
- No need to re-check these pairs in DynamoDB

**Timing**: 10ms (parallel across 14 CPU cores)

---

## Step 7: Cascade to Workspaces

### 7.1: Get Workspace Mappings for Collections with Grants

**Input**: Unique resources from Step 6: `[100000, 100001, ..., 104999]` (5,000 resources)

**Commands** (pipelined):
```
SMEMBERS set:resource2container:123:100000
SMEMBERS set:resource2container:123:100001
...
SMEMBERS set:resource2container:123:104999
```

**Returns**:
```
[[ws_1], [ws_1], [ws_2], [ws_2], ..., [ws_500]]
```

**What we do**: Build list of unique containers: `[ws_1, ws_2, ..., ws_500]` (500 containers)

**Timing**: 20ms (1 RTT pipelined)

---

### 7.2: Fetch Workspace Grant Bitmaps (Pipelined!)

**Commands**:
```
GET bm:group2container:123:1:c0
GET bm:group2container:123:2:c0
...
GET bm:group2container:123:50:c0
```

**Returns**:
```
50 bitmaps (one per group), each 12,500 bytes
```

**Timing**: 10ms (1 RTT pipelined)

---

### 7.3: Check Workspace Grants In-Memory

**Operation** (local, no Redis):
```
for each container_id in [1..500]:
    chunk, offset = chunk_and_offset(container_id)  # (0, container_id)
    for each group_id in [1..50]:
        if check_bit(group_bitmap[group_id][chunk], offset):
            add pair: (group_id, container_id, "container")
```

**Returns**:
```
2,500 container pairs
  - 500 containers × 5 grants each = 2,500
```

**Timing**: <1ms (in-memory bit checks)

---

## Step 8: Cascade to Portfolios

### 8.1: Get Portfolio Mappings

**Input**: Unique containers from Step 7: `[ws_1, ws_2, ..., ws_500]`

**Commands** (pipelined):
```
SMEMBERS set:container2parent_container:123:ws_1
SMEMBERS set:container2parent_container:123:ws_2
...
SMEMBERS set:container2parent_container:123:ws_500
```

**Returns**:
```
[[pf_1], [pf_1], ..., [pf_10]]
```

**What we do**: Build list of unique parent_containers: `[pf_1, pf_2, ..., pf_10]` (10 parent_containers)

**Timing**: 10ms (1 RTT)

---

### 8.2: Fetch Portfolio Grant Bitmaps

**Commands** (pipelined):
```
GET bm:group2parent_container:123:1:c0
GET bm:group2parent_container:123:2:c0
...
GET bm:group2parent_container:123:50:c0
```

**Returns**:
```
50 bitmaps
```

**Timing**: 5ms (1 RTT)

---

### 8.3: Check Portfolio Grants In-Memory

**Operation**:
```
for each parent_container_id in [1..10]:
    for each group_id in [1..50]:
        if check_bit(group_bitmap[group_id], parent_container_id):
            add pair: (group_id, parent_container_id, "parent_container")
```

**Returns**:
```
100 parent_container pairs
  - 10 parent_containers × 10 grants each = 100
```

**Timing**: <1ms

---

## Step 9: Combine & Deduplicate

**Operation**:
```
all_pairs = resources + containers + parent_containers
           = 50,000 + 2,500 + 100
           = 52,600 pairs

sort_by(principal_id, scope_type, scope_id)
deduplicate()
```

**Returns**: 52,600 unique validated pairs

**Timing**: 2ms

---

## Summary: Complete Redis Command Sequence

### Total Redis Commands

| Step | Command | Count | RTTs | Timing |
|------|---------|-------|------|--------|
| 1 | SMEMBERS (user groups) | 1 | 1 | 0.5ms |
| 2 | SMEMBERS (root_container chunks) | 1 | 1 | 0.5ms |
| 3 | SMEMBERS (aggregate filter) | 1 | 1 | 1ms |
| 4-5 | GET (root_container + group bitmaps) | 51 | 1 | 30ms |
| 7.1 | SMEMBERS (coll→ws mappings) | 5,000 | 1 | 20ms |
| 7.2 | GET (container bitmaps) | 50 | 1 | 10ms |
| 8.1 | SMEMBERS (ws→pf mappings) | 500 | 1 | 10ms |
| 8.2 | GET (parent_container bitmaps) | 50 | 1 | 5ms |
| **Total** | | **5,654 ops** | **8 RTTs** | **~77ms** |

**With Moka Cache** (99.75% hit rate):
- Bitmaps served from memory
- Total time: **~1ms median** under 100 concurrent users

---

## Key Optimizations Validated

1. **Pipelining**: 5,654 Redis operations → 8 RTTs
2. **Aggregate Filter**: 100,000 possible groups → 50 relevant groups
3. **Fetch-to-Rust**: Fetch bitmaps once, process locally (parallel)
4. **Moka Cache**: 99.75% hit rate, automatic request coalescing
5. **Smart Cascade**: Only check containers/parent_containers for resources WITH grants

---

## Correctness Validation

**Expected**: 52,600 pairs (CONSTANT)
- 50,000 resources (5,000 × 10 grants)
- 2,500 containers (500 × 5 grants)
- 100 parent_containers (10 × 10 grants)

**Actual**: 52,600 pairs ✅

**Verification**: Run `make verify-count` to validate correctness

---

## Why This is Fast

1. **Bounded RTTs**: Always 8 RTTs, regardless of data size
2. **Parallel Processing**: Bitmap ANDs use all CPU cores
3. **Validation During Intersection**: No re-checking needed
4. **Smart Filtering**: Only check relevant groups (aggregate filter)
5. **Smart Cascading**: Only check related containers/parent_containers

**Result**: Sub-millisecond latency for 52K+ pairs under concurrent load
