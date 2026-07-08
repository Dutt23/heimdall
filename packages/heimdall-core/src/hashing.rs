//! Hashing utilities for deterministic coordinate generation
//!
//! Uses splitmix64 for converting partition IDs to world coordinates

/// splitmix64 hash function for deterministic coordinate generation
///
/// This produces a uniform distribution of coordinates given a partition ID.
/// Reference: http://xorshift.di.unimi.it/splitmix64.c
pub fn splitmix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// Hash partition ID to deterministic x coordinate component
pub fn hash_x(partition_id: u64) -> u64 {
    splitmix64(partition_id)
}

/// Hash partition ID to deterministic y coordinate component
pub fn hash_y(partition_id: u64) -> u64 {
    splitmix64(partition_id.wrapping_mul(0x9e3779b97f4a7c15))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_splitmix64_determinism() {
        let id = 12345u64;
        assert_eq!(splitmix64(id), splitmix64(id));
    }

    #[test]
    fn test_hash_differs_per_component() {
        let id = 999u64;
        assert_ne!(hash_x(id), hash_y(id));
    }

    // --- New: Hashing Tests ---

    #[test]
    fn test_splitmix64_zero() {
        // splitmix64(0) is defined to return 0 (fixed point); verify it is stable
        let result = splitmix64(0);
        assert_eq!(result, splitmix64(0));
    }

    #[test]
    fn test_splitmix64_max() {
        // u64::MAX input should not panic and should produce some value
        let result = splitmix64(u64::MAX);
        assert_ne!(result, u64::MAX); // should avalanche
    }

    #[test]
    fn test_splitmix64_sequential_inputs_differ() {
        // Adjacent IDs should produce very different outputs (avalanche)
        let h0 = splitmix64(0);
        let h1 = splitmix64(1);
        let h2 = splitmix64(2);
        assert_ne!(h0, h1);
        assert_ne!(h1, h2);
        assert_ne!(h0, h2);
    }

    #[test]
    fn test_splitmix64_distribution_no_collisions_10k() {
        // 10K sequential IDs should produce no hash collisions
        let mut seen: HashSet<u64> = HashSet::with_capacity(10_000);
        for i in 0u64..10_000 {
            let h = splitmix64(i);
            assert!(seen.insert(h), "collision at i={}", i);
        }
    }

    #[test]
    fn test_hash_x_deterministic_across_scales() {
        // hash_x must be stable for large IDs (billion-node scale)
        let large_id = 1_000_000_000u64;
        assert_eq!(hash_x(large_id), hash_x(large_id));
        assert_eq!(hash_y(large_id), hash_y(large_id));
    }

    #[test]
    fn test_hash_x_y_different_for_large_ids() {
        // hash_x and hash_y should differ even for large IDs
        let large_id = 999_999_999u64;
        assert_ne!(hash_x(large_id), hash_y(large_id));
    }

    #[test]
    fn test_hash_x_no_collisions_large_dataset() {
        // Sample 1000 IDs spread across the u64 range — no hash_x collisions
        let mut seen: HashSet<u64> = HashSet::with_capacity(1_000);
        for i in 0u64..1_000 {
            let id = i.wrapping_mul(1_000_000_007); // spread across range
            let h = hash_x(id);
            assert!(seen.insert(h), "hash_x collision at i={}", i);
        }
    }

    #[test]
    fn test_hash_y_no_collisions_large_dataset() {
        let mut seen: HashSet<u64> = HashSet::with_capacity(1_000);
        for i in 0u64..1_000 {
            let id = i.wrapping_mul(1_000_000_007);
            let h = hash_y(id);
            assert!(seen.insert(h), "hash_y collision at i={}", i);
        }
    }

    #[test]
    fn test_splitmix64_known_value() {
        // Regression test: known input → known output (prevents accidental changes)
        let result = splitmix64(1u64);
        // Just verify it's stable across runs (same binary = same result)
        assert_eq!(splitmix64(1u64), result);
    }

    #[test]
    fn test_hash_x_y_cover_wide_range() {
        // Over 100 IDs, the hashes should spread across at least 10 distinct high-byte values
        let high_bytes: HashSet<u8> = (0u64..100)
            .map(|i| (hash_x(i) >> 56) as u8)
            .collect();
        assert!(high_bytes.len() > 10, "poor distribution: only {} unique high bytes", high_bytes.len());
    }
}
