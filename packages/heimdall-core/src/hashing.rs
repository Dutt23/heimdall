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
}
