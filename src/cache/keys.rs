/// Redis key generation for bitmap storage
///
/// === KEY PATTERNS ===
///
/// 1. Per-entity bitmaps (stores which resources an entity relates to)
///    Pattern: `bm:{subject_type}2{resource_type}:{tenant}:{subject_id}:c{chunk}`
///    Example: `bm:group2collection:123:10:c1` → bitmap where bit 420 = collection 100420
///
/// 2. Reverse bitmaps (bidirectional for grants and containment)
///    Pattern: `bm:{resource_type}2{subject_type}:{tenant}:{resource_id}:c{chunk}`
///    Example: `bm:collection2group:123:100420:c0` → bitmap where bit 10 = group 10
///
/// 3. Chunk indexes (tracks which chunks an entity has data in)
///    Pattern: `idx:{subject_type}2{resource_type}:{tenant}:{subject_id}`
///    Example: `idx:group2collection:123:10` → SET{1, 2, 5} (has grants in chunks 1, 2, 5)
///
/// 4. Aggregate filter bitmaps (for grants only - tracks which subjects have ANY grant in chunk)
///    Pattern: `bm:agg:{subject_type}2{resource_type}:{tenant}:c{chunk}`
///    Example: `bm:agg:group2collection:123:c1` → bitmap where bit 10 = group 10 has some grant
///
/// 5. Aggregate index SETs (tracks which subjects are in aggregate - NO SCANNING!)
///    Pattern: `idx:agg:{subject_type}2{resource_type}:{tenant}:c{chunk}`
///    Example: `idx:agg:group2collection:123:c1` → SET{10, 20, 30} (groups with grants)
///
/// === RELATIONSHIP TYPES ===
///
/// Membership (user→group): bitmap only, no reverse, no aggregate
/// Containment (grid→collection): bitmap + reverse, no aggregate
/// Grants (group→collection/workspace/portfolio): bitmap + reverse + aggregates (both directions!)
/// Hierarchy (collection→workspace, workspace→portfolio): simple values/SETs, not bitmaps

const CHUNK_SIZE: u32 = 100_000;

pub struct BitmapKeys;

impl BitmapKeys {
    /// Get bitmap key for subject→resource relationship
    /// Example: bm:group2collection:123:10:c1
    pub fn bitmap(
        subject_type: &str,
        resource_type: &str,
        tenant: &str,
        subject_id: u32,
        chunk: u32,
    ) -> String {
        format!(
            "bm:{}2{}:{}:{}:c{}",
            subject_type, resource_type, tenant, subject_id, chunk
        )
    }

    /// Get aggregate filter key for a chunk
    /// Example: bm:agg:group2collection:123:c1
    /// Stores which subjects have ANY relationship to resources in this chunk
    pub fn aggregate(
        subject_type: &str,
        resource_type: &str,
        tenant: &str,
        chunk: u32,
    ) -> String {
        format!(
            "bm:agg:{}2{}:{}:c{}",
            subject_type, resource_type, tenant, chunk
        )
    }

    /// Get chunk index key
    /// Example: idx:group2collection:123:10
    /// Stores which chunks this subject has relationships in
    pub fn index(
        subject_type: &str,
        resource_type: &str,
        tenant: &str,
        subject_id: u32,
    ) -> String {
        format!(
            "idx:{}2{}:{}:{}",
            subject_type, resource_type, tenant, subject_id
        )
    }

    /// Get aggregate index key
    /// Example: idx:agg:group2collection:123:c1
    /// Stores which subject IDs have relationships in this chunk (for fast lookup, no scanning)
    pub fn aggregate_index(
        subject_type: &str,
        resource_type: &str,
        tenant: &str,
        chunk: u32,
    ) -> String {
        format!(
            "idx:agg:{}2{}:{}:c{}",
            subject_type, resource_type, tenant, chunk
        )
    }

    /// Calculate chunk and offset for an ID
    pub fn chunk_and_offset(id: u32) -> (u32, u32) {
        let chunk = id / CHUNK_SIZE;
        let offset = id % CHUNK_SIZE;
        (chunk, offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keys() {
        let bm_key = BitmapKeys::bitmap("group", "collection", "123", 10, 1);
        assert_eq!(bm_key, "bm:group2collection:123:10:c1");

        let agg_key = BitmapKeys::aggregate("group", "collection", "123", 1);
        assert_eq!(agg_key, "bm:agg:group2collection:123:c1");

        let idx_key = BitmapKeys::index("group", "collection", "123", 10);
        assert_eq!(idx_key, "idx:group2collection:123:10");
    }

    #[test]
    fn test_chunk_and_offset() {
        let (chunk, offset) = BitmapKeys::chunk_and_offset(100420);
        assert_eq!(chunk, 1);
        assert_eq!(offset, 420);
    }
}
