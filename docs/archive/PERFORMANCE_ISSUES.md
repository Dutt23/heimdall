# Performance Issues in Current Code

## Critical Issues (High Impact)

### 1. ❌ `get_user_groups()` - 100K Individual GETBIT Calls
**File**: `compute_engine.rs:343-369`

**Current code**:
```rust
for offset in 0..100000 {
    let bit: bool = conn.getbit(&key, offset as usize).await?;  // 100K network RTTs!
    if bit {
        let group_id = chunk * 100000 + offset;
        groups.push(group_id);
    }
}
```

**Problem**: Makes 100,000 individual network calls per chunk to check each bit.

**Impact**:
- If user has groups in 2 chunks = 200,000 network RTTs
- At 0.5ms per RTT = 100 seconds just for this!

**Fix**: Use Lua script (like we do for collections):
```rust
let script = redis::Script::new(super::lua_scripts::GET_SET_BITS_SCRIPT);
let chunk_groups: Vec<u32> = script
    .key(&key)
    .arg(chunk)
    .arg(100000)
    .invoke_async(&mut *conn)
    .await?;
```

**After fix**: 1 call per chunk = 2 calls total (~1ms)

---

### 2. ❌ `check_grant_exists()` - Not Batched/Pipelined
**File**: `compute_engine.rs:227-241`

**Current code**:
```rust
// Called in nested loops (lines 84-96 and 100-112)
for principal in &principal_entities {
    for scope in &direct_scopes {
        if self.check_grant_exists(tenant, principal, scope).await? {  // Individual call!
            pairs.push(...);
        }
    }
}
```

**Problem**: Makes individual GETBIT call for each (principal, scope) pair.

**Impact**:
- 100 principals × 260 scopes = 26,000 individual calls
- At 0.5ms per call = 13 seconds

**Fix**: Pipeline all GETBIT operations:
```rust
// Build all keys first
let mut pipe = redis::pipe();
for principal in &principal_entities {
    for scope in &scopes {
        let (chunk, offset) = BitmapKeys::chunk_and_offset(scope.id);
        let key = BitmapKeys::bitmap(&principal.entity_type, &scope.entity_type, tenant, principal.id, chunk);
        pipe.getbit(&key, offset);
    }
}

// Execute all in 1 RTT
let results: Vec<bool> = pipe.query_async(&mut *conn).await?;

// Build pairs from results
let mut idx = 0;
for principal in &principal_entities {
    for scope in &scopes {
        if results[idx] {
            pairs.push(...);
        }
        idx += 1;
    }
}
```

**After fix**:
- All 26,000 GETBIT in 1 pipeline
- Split into ~3 batches (10K each) = 3 RTTs (~1.5ms)

---

### 3. ❌ Cascading Queries - Sequential Instead of Parallel
**File**: `compute_engine.rs:153-156, 166-169`

**Current code**:
```rust
// Line 153-156
for coll_id in &collection_ids {  // 200 collections
    let ws = self.find_matched_resources(tenant, "collection", *coll_id, "workspace", group_ids).await?;
    coll_workspace_ids.extend(ws);
}

// Line 166-169
for ws_id in &coll_workspace_ids {  // 50 workspaces
    let pf = self.find_matched_resources(tenant, "workspace", *ws_id, "portfolio", group_ids).await?;
    portfolio_ids.extend(pf);
}
```

**Problem**: Sequential await calls in loops - each waits for previous to complete.

**Impact**:
- 200 collections × 10ms = 2 seconds
- 50 workspaces × 10ms = 0.5 seconds
- Total: 2.5 seconds wasted waiting

**Fix Option A** - Spawn concurrent tasks:
```rust
let mut tasks = Vec::new();
for coll_id in &collection_ids {
    let tenant = tenant.to_string();
    let group_ids = group_ids.to_vec();
    let engine = self.clone();  // Need Arc<ComputeEngine>

    tasks.push(tokio::spawn(async move {
        engine.find_matched_resources(&tenant, "collection", coll_id, "workspace", &group_ids).await
    }));
}

for task in tasks {
    let ws = task.await??;
    coll_workspace_ids.extend(ws);
}
```

**Fix Option B** - Buffer/stream approach (more complex but controlled concurrency)

**After fix**: All 200 queries run in parallel (~10ms total)

---

### 4. ❌ `bulk_insert()` - Sequential Inserts
**File**: `publisher.rs:129-141`

**Current code**:
```rust
for (subject, resource) in relationships {
    self.bitmap_store.add(tenant, &subject, &resource).await?;
    count += 1;
}
```

**Problem**: Inserts relationships one at a time instead of batching.

**Impact**:
- 12K relationships × 2ms per insert = 24 seconds
- Could be ~100ms with batching

**Fix**: Batch the pipeline operations:
```rust
const BATCH_SIZE: usize = 1000;

for batch in relationships.chunks(BATCH_SIZE) {
    let mut pipe = redis::pipe();
    pipe.atomic();

    for (subject, resource) in batch {
        // Queue all operations for this batch
        let handler = get_relationship_handler(...);
        handler.queue_add(&mut pipe, &ctx);
    }

    pipe.query_async(&mut *conn).await?;
    count += batch.len();
}
```

**After fix**: 12K relationships in ~100ms (240x faster)

---

## Medium Issues

### 5. ⚠️ Multiple Calls for Same Data
**File**: `compute_engine.rs:130-141`

**Current code**:
```rust
// Line 130: Get grid's workspace
let workspace_ids = self.find_matched_resources(tenant, "grid", grid_id, "workspace", group_ids).await?;

// Line 136-141: Get workspace's portfolios
for ws_id in &workspace_ids {
    let pf_ids = self.find_matched_resources(tenant, "workspace", *ws_id, "portfolio", group_ids).await?;
    ...
}
```

**Problem**: We get the grid's workspace (line 130), then later we ALSO get workspaces via collections (line 151-162). Some overlap/redundancy.

**Impact**: Minor - maybe 10-20ms wasted

**Fix**: Could cache/dedupe workspace lookups, but low priority

---

## Summary

| Issue | Location | Current Time | Fixed Time | Improvement |
|-------|----------|--------------|------------|-------------|
| get_user_groups() loop | compute_engine.rs:359 | 100s | 1ms | **100,000x** |
| check_grant_exists() | compute_engine.rs:87,102 | 13s | 1.5ms | **8,600x** |
| Cascading queries | compute_engine.rs:153,166 | 2.5s | 10ms | **250x** |
| bulk_insert() | publisher.rs:136 | 24s | 100ms | **240x** |

**Total improvement for full query**: ~115 seconds → ~0.1 seconds = **1,150x faster**!

---

## Recommended Fix Priority

1. **Fix #1** (get_user_groups) - Critical, easy fix, huge impact
2. **Fix #2** (check_grant_exists) - Critical, medium complexity, huge impact
3. **Fix #3** (cascading) - High, medium complexity, good impact
4. **Fix #4** (bulk_insert) - Medium, easy fix, helps seeding

Would make the cache truly sub-second!
