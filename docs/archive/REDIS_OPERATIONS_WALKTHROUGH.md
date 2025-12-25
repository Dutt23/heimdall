# Redis Operations Walkthrough: user:u_742 → grid:r_9001

## Scenario
- **User**: `user:u_742`
- **Grid**: `grid:r_9001`
- **Tenant**: `123`
- User belongs to 100 groups: `[10, 20, 30, ..., 1000]`
- Grid in 200 collections

---

## Step-by-Step Flow

### 1. API Call (compute_pairs.rs:15)
```bash
POST /compute-pairs
{
  "tenant_id": "123",
  "subject_srn": "user:u_742",
  "resource_srn": "grid:r_9001"
}
```

**Enters**: `ComputeEngine.compute_pairs()` (compute_engine.rs:33)

---

### 2. Extract IDs (compute_engine.rs:39-40)
```rust
subject_type = "user", subject_id = 742
resource_type = "grid", resource_id = 9001
```

---

### 3. Expand User → Groups (compute_engine.rs:50-58)

**Calls**: `get_user_groups(tenant="123", user_id=742)` (line 343)

#### Redis Operation #1: Get User's Group Chunks
```redis
SMEMBERS idx:user2group:123:742
```
**Returns**: `[0, 1]` (user's groups are in chunks 0 and 1)

#### Redis Operation #2-3: Extract Group IDs from Each Chunk
```redis
# Chunk 0 (groups 0-99999)
GETBIT bm:user2group:123:742:c0 0      → 0
GETBIT bm:user2group:123:742:c0 10     → 1  ✓ (group_10)
GETBIT bm:user2group:123:742:c0 20     → 1  ✓ (group_20)
... (scan all 100K offsets in chunk 0)

# Chunk 1 (groups 100000-199999)
GETBIT bm:user2group:123:742:c1 0      → 0
GETBIT bm:user2group:123:742:c1 500    → 1  ✓ (group_100500)
... (scan all 100K offsets in chunk 1)
```

**Result**: `group_ids = [10, 20, 30, ..., 1000]` (100 groups)

**Principal entities**:
```rust
[
  Entity { id: 742, type: "user" },
  Entity { id: 10, type: "group" },
  Entity { id: 20, type: "group" },
  ...
  Entity { id: 1000, type: "group" }
]
```

---

### 4. Expand Grid → Scopes (compute_engine.rs:70)

**Calls**: `expand_grid_resource(tenant="123", grid_id=9001, group_ids=[10,20,...,1000])`
(line 119)

---

#### 4a. Get Grid's Direct Workspace (line 130)

**Calls**: `find_matched_resources("grid", 9001, "workspace", groups)` (line 244)

##### Redis Operation #4: Get Grid's Workspace Chunks
```redis
SMEMBERS idx:grid2workspace:123:9001
```
**Returns**: `[0]` (grid's workspace ID is in chunk 0)

##### Redis Operation #5: Get Aggregate Index for Chunk 0
```redis
SMEMBERS idx:agg:group2workspace:123:c0
```
**Returns**: `[5, 10, 15, 20, ..., 500]` (groups that have grants on ANY workspace in chunk 0)

**Filter** to user's groups: `[10, 20, 30] ∩ [5, 10, 15, ...] = [10, 20, 30]`

##### Redis Operation #6-7: Pipeline - BITOP AND + BITCOUNT
```redis
# For group_10
BITOP AND tmp:9001:10:c0 bm:grid2workspace:123:9001:c0 bm:group2workspace:123:10:c0
BITCOUNT tmp:9001:10:c0
→ Returns: 1 (1 bit set = 1 workspace matches)

# For group_20
BITOP AND tmp:9001:20:c0 bm:grid2workspace:123:9001:c0 bm:group2workspace:123:20:c0
BITCOUNT tmp:9001:20:c0
→ Returns: 0 (no match)

# For group_30
BITOP AND tmp:9001:30:c0 bm:grid2workspace:123:9001:c0 bm:group2workspace:123:30:c0
BITCOUNT tmp:9001:30:c0
→ Returns: 1 (1 workspace matches)
```

**Note**: These 6 operations (3 BITOP + 3 BITCOUNT) are pipelined = **1 network RTT!**

##### Redis Operation #8: Extract IDs Using Lua (line 311-317)
```redis
EVAL GET_SET_BITS_SCRIPT 1 tmp:9001:10:c0 0 100000
```
**Returns**: `[7]` (workspace_7)

**Result**: `workspace_ids = [7]`

**Direct scopes**: `[Entity { id: 7, type: "workspace" }]`

---

#### 4b. Get Workspace's Portfolios (line 136-141)

**Calls**: `find_matched_resources("workspace", 7, "portfolio", groups)` (line 244)

Similar process... let's say returns: `portfolio_ids = [3, 4]`

**Direct scopes**:
```rust
[
  Entity { id: 7, type: "workspace" },
  Entity { id: 3, type: "portfolio" },
  Entity { id: 4, type: "portfolio" }
]
```

---

#### 4c. Get Grid's Collections (TRANSITIVE) (line 144)

**Calls**: `find_matched_resources("grid", 9001, "collection", groups)` (line 244)

##### Redis Operation #9: Get Grid's Collection Chunks
```redis
SMEMBERS idx:grid2collection:123:9001
```
**Returns**: `[0, 1, 2, 4]` (grid in collections spread across 4 chunks)

##### Redis Operation #10-13: Get Aggregate Indexes (PIPELINED!)
```redis
SMEMBERS idx:agg:group2collection:123:c0
SMEMBERS idx:agg:group2collection:123:c1
SMEMBERS idx:agg:group2collection:123:c2
SMEMBERS idx:agg:group2collection:123:c4
```
**Returns** (line 267):
```
c0: [10, 15, 20, 25, ..., 995]
c1: [10, 30, 40, ..., 980]
c2: [20, 30, ..., 1000]
c4: [10, 20, 50, ..., 990]
```

**Filter to user's groups**:
- c0: User has [10, 20, 30, ...] → Relevant: [10, 20, 25, 30, ...]
- c1: User has [10, 20, 30, ...] → Relevant: [10, 30, 40, ...]
- c2: User has [10, 20, 30, ...] → Relevant: [20, 30, ...]
- c4: User has [10, 20, 30, ...] → Relevant: [10, 20, 50, ...]

**Operations to check**: `[(c0, g10), (c0, g20), (c0, g25), ..., (c4, g990)]`
Let's say: **120 operations** total

##### Redis Operation #14: Pipeline - All BITOP AND + BITCOUNT (line 290-300)
```redis
# Chunk 0, group 10
BITOP AND tmp:9001:10:c0 bm:grid2collection:123:9001:c0 bm:group2collection:123:10:c0
BITCOUNT tmp:9001:10:c0
→ Returns: 5

# Chunk 0, group 20
BITOP AND tmp:9001:20:c0 bm:grid2collection:123:9001:c0 bm:group2collection:123:20:c0
BITCOUNT tmp:9001:20:c0
→ Returns: 3

... (118 more operations, all in ONE pipeline = 1 RTT!)
```

**Counts returned**: `[5, 3, 0, 2, 8, ...]` (only operations with count > 0 matter)

##### Redis Operation #15-N: Extract IDs for Matches (line 311-320)
For each operation with count > 0:
```redis
EVAL GET_SET_BITS_SCRIPT 1 tmp:9001:10:c0 0 100000
→ Returns: [420, 421, 422, 423, 424]  (5 collections)

EVAL GET_SET_BITS_SCRIPT 1 tmp:9001:20:c0 0 100000
→ Returns: [430, 431, 432]  (3 collections)

... (for all matches)
```

**Result**: `collection_ids = [420, 421, 422, 423, 424, 430, 431, 432, ...]` (let's say 200 collections)

##### Redis Operation #16: Cleanup Temp Keys (line 325-330)
```redis
DEL tmp:9001:10:c0 tmp:9001:20:c0 tmp:9001:30:c0 ... (pipeline, 1 RTT)
```

**Transitive scopes** so far:
```rust
[
  Entity { id: 420, type: "collection" },
  Entity { id: 421, type: "collection" },
  ...
  Entity { id: 632, type: "collection" }  // 200 collections
]
```

---

#### 4d. Cascade: Collections → Workspaces (line 151-162)

For each of the 200 collections, find their workspaces.

**Calls**: `find_matched_resources("collection", 420, "workspace", groups)` × 200

Each collection query does similar operations (get chunks, aggregate filter, intersect).

**Result**: `workspace_ids = [8, 9, 10, ...]` (let's say 50 unique workspaces)

**Add to transitive scopes**:
```rust
[
  Entity { id: 8, type: "workspace" },
  Entity { id: 9, type: "workspace" },
  ...
]
```

---

#### 4e. Cascade: Workspaces → Portfolios (line 164-175)

For each of the 50 workspaces, find their portfolios.

**Calls**: `find_matched_resources("workspace", 8, "portfolio", groups)` × 50

**Result**: `portfolio_ids = [5, 6, 7, ...]` (let's say 10 unique portfolios)

**Final transitive scopes**:
```rust
[
  Entity { id: 420, type: "collection" },
  Entity { id: 421, type: "collection" },
  ... (200 collections)
  Entity { id: 8, type: "workspace" },
  Entity { id: 9, type: "workspace" },
  ... (50 workspaces)
  Entity { id: 5, type: "portfolio" },
  Entity { id: 6, type: "portfolio" },
  ... (10 portfolios)
]
```

---

### 5. Build Pairs (compute_engine.rs:80-112)

Now we have:
- **Principals**: 101 entities (1 user + 100 groups)
- **Direct scopes**: 3 (1 workspace + 2 portfolios)
- **Transitive scopes**: 260 (200 collections + 50 workspaces + 10 portfolios)

#### 5a. Check Direct Pairs (line 84-97)

For each (principal, scope) combination:
```
101 principals × 3 direct scopes = 303 checks
```

##### Redis Operation #17: Check if grants exist (line 227-240)
```redis
# Check: (user_742, workspace_7)
GETBIT bm:user2workspace:123:742:c0 7
→ Returns: 0 (no direct grant)

# Check: (group_10, workspace_7)
GETBIT bm:group2workspace:123:10:c0 7
→ Returns: 1 ✓ (grant exists!)

# Check: (group_10, portfolio_3)
GETBIT bm:group2portfolio:123:10:c0 3
→ Returns: 0

... (303 total checks)
```

**Result**: Maybe 50 valid direct pairs

---

#### 5b. Check Transitive Pairs (line 100-112)

For each (principal, scope) combination:
```
101 principals × 260 transitive scopes = 26,260 checks
```

##### Redis Operation #18: Check transitive grants
```redis
# Check: (group_10, collection_420)
GETBIT bm:group2collection:123:10:c0 420
→ Returns: 1 ✓

# Check: (group_10, collection_421)
GETBIT bm:group2collection:123:10:c0 421
→ Returns: 0

# Check: (group_20, collection_420)
GETBIT bm:group2collection:123:20:c0 420
→ Returns: 1 ✓

... (26,260 total checks)
```

**Result**: Maybe 500 valid transitive pairs

---

### 6. Return Pairs (compute_engine.rs:116)

```json
{
  "pairs": [
    {"principal_id": 10, "principal_type": "group", "scope_id": 7, "scope_type": "workspace", "is_transitive": false},
    {"principal_id": 10, "principal_type": "group", "scope_id": 420, "scope_type": "collection", "is_transitive": true},
    {"principal_id": 20, "principal_type": "group", "scope_id": 420, "scope_type": "collection", "is_transitive": true},
    ... (550 total pairs)
  ]
}
```

---

## Summary of Redis Operations

### Network Round Trips (RTTs)
1. Get user's group chunks (SMEMBERS)
2. Get grid's workspace chunks (SMEMBERS)
3. Get workspace aggregate indexes (SMEMBERS pipeline)
4. BITOP AND + BITCOUNT for workspaces (pipeline)
5. Extract workspace IDs (Lua)
6. Get workspace's portfolio chunks (SMEMBERS)
7. Get portfolio aggregate indexes (pipeline)
8. BITOP AND + BITCOUNT for portfolios (pipeline)
9. Extract portfolio IDs (Lua)
10. Get grid's collection chunks (SMEMBERS)
11. Get collection aggregate indexes (SMEMBERS pipeline - 4 chunks)
12. BITOP AND + BITCOUNT for collections (pipeline - 120 ops)
13. Extract collection IDs (Lua - multiple calls)
14. Cleanup temp keys (DEL pipeline)
15-N. Similar for cascading (collections → workspaces → portfolios)

**Total RTTs**: ~20-30 (depends on number of cascading levels)

### Total Redis Commands
- **SMEMBERS**: ~260 (get chunks + aggregate indexes)
- **BITOP AND**: ~500 (intersection operations)
- **BITCOUNT**: ~500 (check matches)
- **GETBIT**: ~26,500 (validate pairs)
- **Lua EVAL**: ~20 (extract IDs)
- **DEL**: ~1 (cleanup)

**Total operations**: ~28,000 Redis commands
**Total time**: ~1-2 seconds (all pipelined!)

---

## Key Optimizations

1. **Aggregate index SETs** (line 264): Reduces 100K groups → ~50 relevant groups per chunk
2. **Pipelining** (line 290): 120 operations in 1 RTT instead of 120 RTTs
3. **Chunking**: Only checks chunks where data exists
4. **Bidirectional storage**: Can query from either direction
5. **Native BITOP**: Uses Redis's fast bitmap intersection

**Result**: 28K Redis operations complete in 1-2 seconds vs 3200 seconds without cache!
