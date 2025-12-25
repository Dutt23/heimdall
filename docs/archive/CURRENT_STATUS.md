# authz-cache: Current Implementation Status

## ✅ COMPLETED (Ready to Use)

### Core Infrastructure
1. **Chunked bitmap storage** (12.5 KB per chunk, native Redis SETBIT)
2. **Bidirectional storage** for grants and containment
3. **Aggregate filters** updated incrementally at write time
4. **Aggregate index SETs** - no scanning needed (KEY OPTIMIZATION!)
5. **Trait-based relationship handlers** (MembershipRelationship, ContainmentRelationship, GrantRelationship)
6. **Keys module** - all Redis key patterns documented

### Storage Patterns
```redis
# Bitmaps (per-entity)
bm:group2collection:123:10:c1[bit 420] = 1

# Reverse (bidirectional)
bm:collection2group:123:100420:c0[bit 10] = 1

# Aggregate filter
bm:agg:group2collection:123:c1[bit 10] = 1

# Aggregate index SET (NO SCANNING!)
idx:agg:group2collection:123:c1 → SET{10, 20, 30}
```

### API Working
- ✅ POST /bitmap/add - Adds any relationship, auto-detects type, updates aggregates
- ✅ POST /compute-pairs - Computes pairs (partial implementation)

### Test Data Generated
- ✅ 12K relationships for testing
- ✅ Seed data scripts ready

---

## 🔧 REMAINING WORK

### 1. Complete ComputeEngine.compute_pairs()

**File**: `src/cache/compute_engine.rs`

**Missing**:
- [ ] Line 70: Make `find_matched_resources` fully generic (currently partially fixed)
- [ ] Line 84-87: Implement cascading intersection for workspaces and portfolios
- [ ] Line 89-92: Add handlers for resource types: collection, workspace, portfolio
- [ ] Split user checks (Lua) and group checks (pipeline) for performance

### 2. Implement Cascading Intersection

**Needs**: After finding matched collections, intersect at next levels:
```rust
matched_collections = intersect(grid→collections, group→collections)
  ↓
matched_workspaces = intersect(collection→workspaces, group→workspaces)
  ↓
matched_portfolios = intersect(workspace→portfolios, group→portfolios)
```

Each level reduces fanout further!

### 3. Test End-to-End
- [ ] Load test data into cache (12K relationships)
- [ ] Call /compute-pairs
- [ ] Verify pairs returned are correct
- [ ] Measure performance

---

## Key Design Decisions

| Decision | Rationale | Trade-off |
|----------|-----------|-----------|
| Bidirectional grants | Can query from either direction | 2x storage, 10 ops per write |
| Aggregate index SETs | No scanning (instant lookup) | Extra SET per chunk |
| Over-inclusive on remove | Simpler code | May check few extra groups |
| Pipeline for groups | Doesn't block Redis | 3-5 network RTTs |

---

## Performance Target

**Without cache**: 3200 seconds (53 minutes)
**With cache**: 2-5 seconds
**Target improvement**: 600-1600x faster

---

## Files Structure

```
src/cache/
  bitmap_store.rs      - Main add/remove using trait pattern
  relationship.rs      - Trait implementations (Membership, Containment, Grant)
  keys.rs              - All Redis key patterns (documented!)
  compute_engine.rs    - Compute pairs logic (partial)
  intersection.rs      - Intersection helpers (not used yet)
  publisher.rs         - Event handlers for updates
  lua_scripts.rs       - Lua scripts for server-side ops

src/api/
  handlers.rs          - Health, stats
  bitmap_handlers.rs   - /bitmap/add endpoint
  compute_pairs.rs     - /compute-pairs endpoint
```

---

## Next Session TODO

1. Complete `find_matched_resources` to be fully generic
2. Implement cascading intersection logic
3. Add collection/workspace/portfolio query handlers
4. Test with 12K dataset
5. Measure improvement vs current code
