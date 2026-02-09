//! Partition ID generation and hierarchy management
//!
//! Implements deterministic partition hierarchy with stable identity.
//! Key principle: partitionId is stable, only stats change over time.

use crate::types::{Level, PartitionId, WorldCoords};
use crate::coords::partition_coords;
use crate::hashing::splitmix64;

/// Get world coordinates for a partition at a given level
pub fn partition_world_coords(partition_id: PartitionId, level: Level) -> WorldCoords {
    partition_coords(partition_id, level)
}

/// Get the parent of a partition (one level coarser)
///
/// Returns None if already at level 0 (root partitions).
/// Parent is derived deterministically from partitionId.
pub fn partition_parent(partition_id: PartitionId, level: Level) -> Option<PartitionId> {
    if level == 0 {
        None
    } else {
        // Parent ID is derived from child ID in a deterministic way
        // We use hash-based derivation to maintain stability
        let parent_hash = splitmix64(partition_id.0 ^ 0x0000_0001_0000_0001);
        Some(PartitionId(parent_hash))
    }
}

/// Find all child partitions of a given partition at the next level
///
/// Children are discovered by exploring the ID space deterministically.
/// Each partition can have 0-N children at the next level.
///
/// In a practical system, this could be:
/// - Stored in a lookup table (fast)
/// - Computed via semantic rules (e.g., "type X" → children for each subtype)
/// - For now: derive children from deterministic hash-based ID generation
pub fn partition_children(parent_id: PartitionId, _parent_level: Level) -> Vec<PartitionId> {
    // For a stable hierarchy, we need a way to enumerate children.
    // Option 1: Pre-computed partition tree (stored)
    // Option 2: Semantic grouping (e.g., byType → children are subtypes)
    // Option 3: Hash-based derivation with branching factor
    //
    // For now, use branching factor approach: derive first N children from parent ID
    // Branching factor = 10 (typically, 4-16 is reasonable)
    const BRANCHING_FACTOR: u32 = 10;

    let mut children = Vec::with_capacity(BRANCHING_FACTOR as usize);
    for i in 0..BRANCHING_FACTOR {
        let child_id = splitmix64(parent_id.0 ^ (i as u64) ^ 0x0000_0002_0000_0002);
        children.push(PartitionId(child_id));
    }
    children
}

/// Compute the partition ID that should contain a given node
///
/// In real system, this would depend on view (byType, byTag, etc.)
/// and node metadata. For partition math, we assume partitionId
/// is assigned externally and we just work with coordinates.
pub fn node_to_partition(_node_id: u64, _view_id: &str) -> PartitionId {
    // Placeholder: real implementation would use view-specific rules
    PartitionId(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_children_count() {
        let parent = PartitionId(12345);
        let children = partition_children(parent, 0);
        assert_eq!(children.len(), 10);
    }

    #[test]
    fn test_partition_children_deterministic() {
        let parent = PartitionId(999);
        let children1 = partition_children(parent, 0);
        let children2 = partition_children(parent, 0);
        assert_eq!(children1, children2);
    }

    #[test]
    fn test_partition_children_unique() {
        let parent = PartitionId(888);
        let children = partition_children(parent, 0);
        // Children should be unique (no duplicates)
        for i in 0..children.len() {
            for j in (i + 1)..children.len() {
                assert_ne!(children[i], children[j]);
            }
        }
    }

    #[test]
    fn test_partition_parent_root_returns_none() {
        let root = PartitionId(0);
        let parent = partition_parent(root, 0);
        assert!(parent.is_none());
    }

    #[test]
    fn test_partition_parent_child_deterministic() {
        let parent = PartitionId(54321);
        let parent_child = partition_parent(parent, 1);
        let parent_child_2 = partition_parent(parent, 1);
        assert_eq!(parent_child, parent_child_2);
    }
}
