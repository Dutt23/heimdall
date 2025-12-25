use authz_cache::cache::BitmapStore;

#[test]
fn test_extract_type_and_id() {
    // Test various SRN formats
    let (typ, id) = BitmapStore::extract_type_and_id("grid:r_9001").unwrap();
    assert_eq!(typ, "grid");
    assert_eq!(id, 9001);

    let (typ, id) = BitmapStore::extract_type_and_id("collection:c_100420").unwrap();
    assert_eq!(typ, "collection");
    assert_eq!(id, 100420);

    let (typ, id) = BitmapStore::extract_type_and_id("test-tenant:group.10").unwrap();
    assert_eq!(typ, "test-tenant");
    assert_eq!(id, 10);

    let (typ, id) = BitmapStore::extract_type_and_id("workspace:w_7").unwrap();
    assert_eq!(typ, "workspace");
    assert_eq!(id, 7);
}

#[test]
fn test_chunk_calculation() {
    use authz_cache::cache::keys::BitmapKeys;

    // Collection 100420 → chunk 1, offset 420
    let (chunk, offset) = BitmapKeys::chunk_and_offset(100420);
    assert_eq!(chunk, 1);
    assert_eq!(offset, 420);

    // Collection 200100 → chunk 2, offset 100
    let (chunk, offset) = BitmapKeys::chunk_and_offset(200100);
    assert_eq!(chunk, 2);
    assert_eq!(offset, 100);

    // Reconstruct
    let id = chunk * 100000 + offset;
    assert_eq!(id, 200100);
}

#[test]
fn test_key_patterns() {
    use authz_cache::cache::keys::BitmapKeys;

    // Test bitmap key
    let key = BitmapKeys::bitmap("group", "collection", "123", 10, 1);
    assert_eq!(key, "bm:group2collection:123:10:c1");

    // Test aggregate key
    let agg = BitmapKeys::aggregate("group", "collection", "123", 1);
    assert_eq!(agg, "bm:agg:group2collection:123:c1");

    // Test aggregate index key
    let agg_idx = BitmapKeys::aggregate_index("group", "collection", "123", 1);
    assert_eq!(agg_idx, "idx:agg:group2collection:123:c1");

    // Test index key
    let idx = BitmapKeys::index("group", "collection", "123", 10);
    assert_eq!(idx, "idx:group2collection:123:10");
}

#[tokio::test]
async fn test_add_membership() {
    // Integration test - requires running Redis
    // TODO: Add when Redis mock is available
}

#[tokio::test]
async fn test_add_grant_creates_aggregate() {
    // Integration test - verify aggregate + aggregate index created
    // TODO: Add when Redis mock is available
}

#[tokio::test]
async fn test_bidirectional_grant_storage() {
    // Verify both group→collection AND collection→group are created
    // TODO: Add when Redis mock is available
}
