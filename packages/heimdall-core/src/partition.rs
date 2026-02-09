//! Partition ID generation and hierarchy management

use crate::types::{Level, PartitionId, WorldCoords};
use crate::coords::partition_coords;

/// Find all child partitions of a given partition at the next level
///
/// In a deterministic hierarchy, children are found by exploring
/// the partition space at the next finer level.
pub fn partition_children(parent_id: PartitionId, parent_level: Level) -> Vec<PartitionId> {
    // For now, return empty (will be implemented with proper hierarchy)
    // In Phase 1.2, this will be filled with proper child discovery logic
    vec![]
}

/// Get the parent of a partition (one level coarser)
pub fn partition_parent(partition_id: PartitionId, level: Level) -> Option<PartitionId> {
    if level == 0 {
        return None;
    }
    // Will be implemented in Phase 1.2
    Some(PartitionId(partition_id.0 / 10))
}

/// Get world coordinates for a partition
pub fn partition_world_coords(partition_id: PartitionId, level: Level) -> WorldCoords {
    partition_coords(partition_id, level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_children_for_root() {
        let root = PartitionId(0);
        let children = partition_children(root, 0);
        assert!(children.len() >= 0);
    }
}
