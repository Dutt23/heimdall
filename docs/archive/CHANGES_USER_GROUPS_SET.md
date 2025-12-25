# Changed User→Groups from Bitmap to SET

## What Changed

### 1. Storage Format

**Before** (Bitmap):
```redis
# Index of chunks
idx:user2group:123:742 → SET {0, 1}

# Bitmaps for each chunk
bm:user2group:123:742:c0 → [12.5 KB bitmap]
bm:user2group:123:742:c1 → [12.5 KB bitmap]
```

**After** (SET):
```redis
# Just one SET with all group IDs
set:user2group:123:742 → SET {10, 20, 30, 45, 67, 89, ...}
```

---

### 2. Code Changes

#### File: `relationship.rs` (lines 27-48)

**Before**:
```rust
impl Relationship for MembershipRelationship {
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        let key = format!("bm:{}2{}:{}:{}:c{}", ...);
        pipe.setbit(&key, ctx.resource.offset as usize, true);
        pipe.sadd(format!("idx:{}2{}:{}:{}", ...), ctx.resource.chunk);
    }
}
```

**After**:
```rust
impl Relationship for MembershipRelationship {
    fn queue_add(&self, pipe: &mut Pipeline, ctx: &RelationshipContext) {
        let key = format!("set:{}2{}:{}:{}", ...);
        pipe.sadd(key, ctx.resource.id);  // Just add the group ID!
    }
}
```

#### File: `compute_engine.rs` (lines 342-351)

**Before**:
```rust
async fn get_user_groups(&self, tenant: &str, user_id: u32) -> Result<Vec<u32>> {
    let idx_key = BitmapKeys::index("user", "group", tenant, user_id);
    let chunks: Vec<u32> = conn.smembers(&idx_key).await?;

    let mut groups = Vec::new();
    for chunk in chunks {
        let key = BitmapKeys::bitmap("user", "group", tenant, user_id, chunk);
        for offset in 0..100000 {  // 100K GETBIT calls per chunk!
            let bit: bool = conn.getbit(&key, offset as usize).await?;
            if bit {
                groups.push(chunk * 100000 + offset);
            }
        }
    }
    Ok(groups)
}
```

**After**:
```rust
async fn get_user_groups(&self, tenant: &str, user_id: u32) -> Result<Vec<u32>> {
    let key = format!("set:user2group:{}:{}", tenant, user_id);
    let groups: Vec<u32> = conn.smembers(&key).await?;  // ONE call!
    Ok(groups)
}
```

---

## Performance Impact

### Redis Operations

| Operation | Before | After | Improvement |
|-----------|--------|-------|-------------|
| **Add user to group** | SETBIT + SADD (2 ops) | SADD (1 op) | 2x faster |
| **Get user's groups** | SMEMBERS + (100K × GETBIT) × N chunks | SMEMBERS (1 op) | **100,000x faster** |
| **Memory per user** | 12.5 KB × N chunks | ~20 bytes × N groups | 12x less for typical user |

### Example: User in 50 groups

**Before**:
```
Redis calls: 1 (SMEMBERS) + 100,000 (GETBIT) = 100,001 calls
Time: ~50 seconds (0.5ms per RTT)
Memory: 12.5 KB
```

**After**:
```
Redis calls: 1 (SMEMBERS)
Time: ~0.5ms
Memory: ~1 KB
```

**Improvement: 100,000x faster, 12x less memory!**

---

## When to Use SET vs Bitmap

### Use SET for:
- ✅ **Low cardinality** (<100 members typically)
- ✅ **Sparse data** (most bits would be 0)
- ✅ **Simple lookup** (get all members)
- ✅ **Examples**: user→groups, workspace→portfolios

### Use Bitmap for:
- ✅ **High cardinality** (>1,000 members typically)
- ✅ **Dense data** (many bits set)
- ✅ **Intersection needed** (BITOP AND)
- ✅ **Aggregate filters needed**
- ✅ **Examples**: group→collections, grid→collections

---

## Why This Works

### User→Groups is Low Cardinality
- Most users belong to 10-100 groups
- Some power users might be in 500 groups
- Very rare to be in 10,000+ groups

### Bitmap Overhead is Wasteful
- Bitmap allocates space for 100,000 possible groups per chunk
- If user only in 50 groups, 99.95% of bits are 0
- SET only stores the actual group IDs

### SINTER Available If Needed
If we ever need to intersect user's groups with something:
```redis
# Find which of user's groups are also in "active groups"
SINTER set:user2groups:123:742 set:active-groups:123
→ Returns: groups that are both user's AND active
```

This is rare (usually we just expand user→groups), but it's available.

---

## Migration Notes

### Existing Data
If you already have bitmap data in Redis:
```bash
# Old keys to clean up
del idx:user2group:*
del bm:user2group:*
```

### Seeding New Data
Scripts should now generate:
```python
# Old
redis.setbit(f"bm:user2group:123:742:c0", 10, 1)

# New
redis.sadd(f"set:user2group:123:742", 10)
```

---

## What Stays as Bitmap

These relationships KEEP using bitmaps:

1. **grid → collections** (ContainmentRelationship)
   - Grid typically in 1,000+ collections
   - Need bidirectional
   - Need intersection

2. **group → collections** (GrantRelationship)
   - Group has grants on 5,000+ collections
   - Need bidirectional
   - **Need aggregate filters** (critical!)
   - Need intersection

3. **group → workspaces** (GrantRelationship)
   - Group has grants on 500+ workspaces
   - Need aggregate filters

4. **group → portfolios** (GrantRelationship)
   - Group has grants on 100+ portfolios
   - Need aggregate filters

---

## Summary

**Changed**: user→groups from bitmap to SET
**Why**: Low cardinality, no intersection needed, huge performance win
**Impact**: 100,000x faster queries, 12x less memory
**Trade-off**: None! This is strictly better for this use case.

Can migrate to bitmap later if cardinality grows (but unlikely).
