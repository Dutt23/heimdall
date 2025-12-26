# Refactoring Plan: Support User + Group Grants

## Goal
Enable checking both user and group grants on collections/workspaces/portfolios without duplicating Redis calls.

---

## Current State

**Principals checked**:
- Direct scopes (grid/workspace/portfolio): User + Groups ✅
- Collections: Groups only ❌
- Workspace cascade: Groups only ❌
- Portfolio cascade: Groups only ❌

**Problem**: Can't check user grants on collections without:
- Fetching grid bitmap twice (once for user, once for groups)
- OR mixing user+group which breaks aggregate filter keys

---

## Proposed Solution

### Phase 1: Trait System ✅ DONE
Created `src/cache/principal.rs`:
- `Principal` struct with `(id, type)`
- Methods to generate keys: `bitmap_key()`, `aggregate_key()`
- Separates user vs group key generation

### Phase 2: Refactor `find_matched_resources_fetch_to_rust`

**Current signature**:
```rust
find_matched_resources_fetch_to_rust(
    tenant: &str,
    from_type: &str,
    from_id: u32,
    to_type: &str,
    group_ids: &[u32],  ← Only groups
)
```

**New signature**:
```rust
find_matched_resources_by_principal_type(
    tenant: &str,
    resource_bitmap_key: &str,  // Pre-computed: bm:grid2collection:123:9001:c1
    resource_chunks: &[u32],     // Pre-computed: [1]
    to_type: &str,
    principals: &[Principal],    // User + groups with types
)
```

**Key changes**:
1. Accepts mixed principals (user + groups)
2. Resource bitmap already fetched (reuse!)
3. Groups principals by type for aggregate filter lookups
4. Fetches all needed bitmaps in one call

### Phase 3: Update Callers

**Before**:
```rust
let collection_pairs = self.find_matched_resources(
    tenant, "grid", 9001, "collection", &group_ids
).await?;
// Returns: [(group_id, collection_id)]
```

**After**:
```rust
// Build all principals
let all_principals: Vec<Principal> = vec![Principal::user(742)]
    .into_iter()
    .chain(group_ids.iter().map(|&id| Principal::group(id)))
    .collect();

let collection_pairs = self.find_matched_resources_multi(
    tenant, "grid", 9001, "collection", &all_principals
).await?;
// Returns: [(principal_id, principal_type, collection_id)]
```

---

## Implementation Steps

### Step 1: Create Helper to Group Principals by Type
```rust
fn group_principals_by_type(principals: &[Principal]) -> HashMap<PrincipalType, Vec<u32>> {
    let mut map = HashMap::new();
    for p in principals {
        map.entry(p.principal_type).or_insert_with(Vec::new).push(p.id);
    }
    map
}
```

### Step 2: Modify Aggregate Filter Logic
```rust
// Fetch aggregate for each principal type
let mut agg_pipe = redis::pipe();
for chunk in chunks {
    if user_ids.len() > 0 {
        agg_pipe.smembers(Principal::aggregate_key(PrincipalType::User, tenant, to_type, chunk));
    }
    if group_ids.len() > 0 {
        agg_pipe.smembers(Principal::aggregate_key(PrincipalType::Group, tenant, to_type, chunk));
    }
}
```

### Step 3: Fetch Bitmaps for All Principals
```rust
let mut keys = vec![];

// Resource bitmap (fetch once)
keys.push(resource_bitmap_key);

// Principal bitmaps (user + groups)
for principal in principals {
    keys.push(principal.bitmap_key(tenant, to_type, chunk));
}

// Fetch all in one pipeline
let bitmaps = self.wrapper.get_bitmaps(&keys).await?;
```

### Step 4: Update Return Type
```rust
// Current: (u32, u32) = (group_id, resource_id)
// New: (u32, &str, u32) = (principal_id, principal_type, resource_id)

Vec<(u32, &'static str, u32)>
```

---

## Benefits

✅ **No duplicate fetches**: Resource bitmap fetched once
✅ **Extensible**: Easy to add service accounts, roles, etc.
✅ **Type-safe**: Principal type encoded in struct
✅ **Clear separation**: Each principal type generates its own keys
✅ **Reusable**: Same logic for collections, workspaces, portfolios

---

## Estimated Changes

**Files to modify**:
- `src/cache/compute_engine.rs` - Update callers and find_matched_resources
- `src/cache/principal.rs` - Already created ✅
- `src/cache/mod.rs` - Already updated ✅

**Lines of code**: ~200-300 changes
**Complexity**: Medium (mostly mechanical changes)
**Risk**: Low (existing tests will catch issues)

---

## Testing Plan

1. Add user grants to test data
2. Update `verify_pair_count.py` with new expected counts
3. Run full test suite
4. Verify no performance regression

---

## Next Steps

Ready to implement? Or refine the design first?
