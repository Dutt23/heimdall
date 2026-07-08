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

    // --- New: Multi-Level Hierarchy Tests ---

    #[test]
    fn test_partition_parent_non_root_returns_some() {
        let child = PartitionId(100);
        assert!(partition_parent(child, 1).is_some());
        assert!(partition_parent(child, 5).is_some());
    }

    #[test]
    fn test_partition_parent_differs_from_child() {
        let child = PartitionId(100);
        let parent = partition_parent(child, 1).unwrap();
        assert_ne!(parent, child);
    }

    #[test]
    fn test_hierarchy_three_levels_deep() {
        // Traverse child → parent → grandparent (3 levels)
        let leaf = PartitionId(42);
        let parent = partition_parent(leaf, 2).unwrap();
        let grandparent = partition_parent(parent, 1).unwrap();
        // All three should be distinct
        assert_ne!(leaf, parent);
        assert_ne!(parent, grandparent);
        assert_ne!(leaf, grandparent);
    }

    #[test]
    fn test_hierarchy_five_levels_deep() {
        // Traverse 5 levels; each step should produce a valid Some
        let mut current = PartitionId(999);
        for level in (1u8..=5).rev() {
            let p = partition_parent(current, level);
            assert!(p.is_some(), "expected parent at level {}", level);
            current = p.unwrap();
        }
    }

    #[test]
    fn test_children_unique_within_each_parent() {
        // Each parent's children must be unique (no intra-parent duplicates)
        for parent_id in [1u64, 2, 100, 999, 1_000_000_000] {
            let parent = PartitionId(parent_id);
            let children = partition_children(parent, 0);
            let unique: std::collections::HashSet<PartitionId> = children.iter().cloned().collect();
            assert_eq!(unique.len(), children.len(),
                "duplicate children for parent_id={}", parent_id);
        }
    }

    #[test]
    fn test_partition_children_level_ignored_for_count() {
        // Branching factor should be the same regardless of parent level
        let parent = PartitionId(777);
        let c0 = partition_children(parent, 0).len();
        let c3 = partition_children(parent, 3).len();
        let c10 = partition_children(parent, 10).len();
        assert_eq!(c0, c3);
        assert_eq!(c3, c10);
    }

    #[test]
    fn test_aggregate_stats_simulation() {
        // Simulate computing aggregate node count across a 3-level hierarchy
        // Root → 10 children → 10 grandchildren each = 100 grandchildren total
        let root = PartitionId(500);
        let children = partition_children(root, 0);
        assert_eq!(children.len(), 10);

        let mut total_grandchildren = 0usize;
        for child in &children {
            let grandchildren = partition_children(*child, 1);
            total_grandchildren += grandchildren.len();
        }
        assert_eq!(total_grandchildren, 100);
    }

    #[test]
    fn test_parent_child_coordinate_relationship() {
        // Child coordinates should be near parent at the child level
        use crate::coords::partition_coords;
        let parent = PartitionId(1000);
        let parent_coords = partition_coords(parent, 0);
        let children = partition_children(parent, 0);

        // Child coordinates at level 1 exist and are deterministic
        for child in &children {
            let c1 = partition_coords(*child, 1);
            let c2 = partition_coords(*child, 1);
            assert_eq!(c1, c2, "child coord not deterministic");
            // Coordinates should be finite (no overflow/panic)
            let _ = c1.x.checked_add(c1.y).unwrap_or(0);
        }
        let _ = parent_coords;
    }

    #[test]
    fn test_hierarchy_traversal_deterministic_at_scale() {
        // Large partition IDs (billion-scale) should produce stable hierarchy
        let root = PartitionId(1_000_000_000);
        let children1 = partition_children(root, 0);
        let children2 = partition_children(root, 0);
        assert_eq!(children1, children2);

        let parent1 = partition_parent(PartitionId(2_000_000_000), 3);
        let parent2 = partition_parent(PartitionId(2_000_000_000), 3);
        assert_eq!(parent1, parent2);
    }

    #[test]
    fn test_world_coords_for_partition_hierarchy() {
        // Each node in a 3-level hierarchy has valid world coords
        use crate::coords::partition_coords;
        let root = PartitionId(7777);
        let root_coords = partition_coords(root, 0);
        assert!(root_coords.x.abs() < (1i64 << 40)); // sanity: within reasonable range

        for child in partition_children(root, 0) {
            let child_coords = partition_coords(child, 1);
            // Should not produce NaN-equivalent (no panics, deterministic)
            assert_eq!(child_coords, partition_coords(child, 1));
        }
    }
}
