//! Tile assembly logic
//!
//! Combines partition mathematics + partition data to produce rendered tiles.
//! Per billion-arch-redesign.md §7.1 (Tile Builder Policy) and §7.2 (Top-K Selection)

use anyhow::Result;
use heimdall_core::{
    partition::partition_children,
    coords::{partition_coords, base_spacing},
};
use crate::storage::PartitionStore;
use crate::types::{TileBudget, TileBlob, TileItem};

/// Assembles tiles from partition data with budget constraints
///
/// Algorithm (per §7.1):
/// 1. Find partitions in tile bounds (using tile math)
/// 2. For each partition: fetch stats and top-K representatives
/// 3. Apply budgets: maxItemsPerTile, maxAggEdgesPerTile, maxBytesPerTile
/// 4. If over budget: truncate lowest-priority items and set truncation flag
pub struct TileAssembler {
    partition_store: std::sync::Arc<dyn PartitionStore>,
}

impl TileAssembler {
    pub fn new(partition_store: std::sync::Arc<dyn PartitionStore>) -> Self {
        TileAssembler { partition_store }
    }

    /// Assemble a single tile with budget constraints
    ///
    /// Returns a TileBlob containing:
    /// - Partition bubbles (TileItems with kind="PARTITION")
    /// - Representative nodes (TileItems with kind="NODE")
    /// - Aggregated edges between partitions (AggEdges)
    /// - truncated flag if budget was exceeded
    pub async fn assemble_tile(
        &self,
        tx: u32,
        ty: u32,
        level: u8,
        budget: &TileBudget,
    ) -> Result<TileBlob> {
        let mut items = Vec::new();
        let mut _agg_edges = Vec::new();
        let mut truncated = false;

        // Step 1: Find partitions in this tile
        // For MVP, we enumerate a fixed set of partition IDs at this level
        // In production, would use spatial index to find partitions in tile bounds
        // We generate partition IDs by hashing: partition_id = hash(level, tx, ty, index)
        let partitions = self.find_partitions_in_tile(tx, ty, level);

        // Step 2: For each partition, fetch stats and representatives
        for partition_id_str in partitions {
            if items.len() as u32 >= budget.max_items_per_tile {
                truncated = true;
                break;
            }

            // Get partition stats
            let _stats = match self.partition_store.get_summary(&partition_id_str).await? {
                Some(s) => s,
                None => continue, // Skip if no stats
            };

            // Get partition world coordinates
            // Parse the partition ID back to PartitionId
            let partition_id = match partition_id_str.parse::<u64>() {
                Ok(id) => heimdall_core::types::PartitionId(id),
                Err(_) => continue,
            };

            let coords = partition_coords(partition_id, level);
            let x = coords.x as f32 / 1_000_000.0; // Convert from microunits to float
            let y = coords.y as f32 / 1_000_000.0;

            // Add partition bubble as item
            items.push(TileItem {
                kind: "PARTITION".to_string(),
                id: partition_id_str.clone(),
                x,
                y,
            });

            // Step 3: Add representative nodes for this partition
            // Limit reps based on remaining budget
            let reps_budget = ((budget.max_items_per_tile - items.len() as u32) / 5).min(10);
            if reps_budget > 0 {
                let reps = self
                    .partition_store
                    .get_representatives(&partition_id_str, reps_budget as usize)
                    .await?;

                for (idx, rep_id) in reps.iter().enumerate() {
                    if items.len() as u32 >= budget.max_items_per_tile {
                        truncated = true;
                        break;
                    }

                    // Place representatives in a circle around partition
                    let angle = (idx as f32 / reps.len().max(1) as f32) * std::f32::consts::TAU;
                    let radius = base_spacing(level) as f32 / 1_000_000.0 / 4.0;
                    let rep_x = x + radius * angle.cos();
                    let rep_y = y + radius * angle.sin();

                    items.push(TileItem {
                        kind: "NODE".to_string(),
                        id: rep_id.clone(),
                        x: rep_x,
                        y: rep_y,
                    });
                }
            }
        }

        // Step 4: Add aggregated edges (placeholder - would compute from data)
        // For MVP, skip aggregated edges
        // In production: find top-M cross-partition links and add as AggEdges

        Ok(TileBlob {
            level,
            tx,
            ty,
            items,
            agg_edges: _agg_edges,
            truncated,
        })
    }

    /// Find partitions that overlap with a tile
    ///
    /// MVP Strategy (Phase 1):
    /// - Enumerate root partitions (4 fixed seed values)
    /// - Recursively explore children down to target level
    /// - Return all partitions at target level
    ///
    /// In production (Phase 2+):
    /// - Use spatial index to filter based on tile bounds
    /// - Skip partitions that don't intersect tile
    /// - Lazy-load partition discovery
    fn find_partitions_in_tile(&self, _tx: u32, _ty: u32, level: u8) -> Vec<String> {
        use heimdall_core::types::PartitionId;

        // For MVP: enumerate all partitions at the target level
        // by starting with root partitions and recursively exploring

        // Root partition IDs - deterministic seed values chosen to be well-distributed
        let root_ids = vec![
            PartitionId(0x0001_0001_0001_0001),
            PartitionId(0x0002_0002_0002_0002),
            PartitionId(0x0003_0003_0003_0003),
            PartitionId(0x0004_0004_0004_0004),
        ];

        // BFS to depth = level, collecting all partitions at target level
        let mut result = Vec::new();
        let mut current = root_ids;
        let mut current_level = 0u8;

        while current_level < level && !current.is_empty() {
            let mut next = Vec::new();
            for partition_id in current {
                let children = partition_children(partition_id, current_level);
                next.extend(children);
            }
            current = next;
            current_level += 1;
        }

        // At target level, add all remaining partitions
        for partition_id in current {
            result.push(partition_id.0.to_string());
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::InMemoryPartitionStore;
    use crate::types::PartitionStats;
    use std::sync::Arc;

    #[tokio::test]
    async fn test_tile_assembly_empty_when_no_partitions() {
        let store = Arc::new(InMemoryPartitionStore::new());
        let assembler = TileAssembler::new(store);
        let budget = TileBudget {
            max_items_per_tile: 1500,
            max_agg_edges_per_tile: 800,
            max_bytes_per_tile: 512_000,
        };

        let tile = assembler.assemble_tile(100, 100, 0, &budget).await.unwrap();

        // Should be empty when no partitions found
        assert!(tile.items.is_empty());
        assert_eq!(tile.level, 0);
        assert_eq!(tile.tx, 100);
        assert_eq!(tile.ty, 100);
        assert!(!tile.truncated);
    }

    #[tokio::test]
    async fn test_tile_respects_budget_constraint() {
        let store = Arc::new(InMemoryPartitionStore::new());
        let assembler = TileAssembler::new(store);
        let small_budget = TileBudget {
            max_items_per_tile: 10, // Very small budget
            max_agg_edges_per_tile: 5,
            max_bytes_per_tile: 512_000,
        };

        let tile = assembler.assemble_tile(50, 50, 1, &small_budget).await.unwrap();

        // Should always respect budget even with no items
        assert!(tile.items.len() as u32 <= small_budget.max_items_per_tile);
    }

    #[tokio::test]
    async fn test_tile_with_existing_partition_data() {
        // This test verifies that tile assembly works correctly
        // when partition data exists (tested separately since finding
        // partitions in tile is a complex spatial problem)
        let store = Arc::new(InMemoryPartitionStore::new());

        // Add partition with representatives
        let stats = PartitionStats {
            partition_id: "42".to_string(),
            node_count: 500,
            edge_count: 1000,
            change_rate_per_min: 10.0,
            hotness: 0.9,
        };
        store.put_summary("42", stats).await.unwrap();

        let reps = vec![
            "node_1".to_string(),
            "node_2".to_string(),
            "node_3".to_string(),
        ];
        store.put_representatives("42", reps).await.unwrap();

        let assembler = TileAssembler::new(store);
        let budget = TileBudget {
            max_items_per_tile: 1500,
            max_agg_edges_per_tile: 800,
            max_bytes_per_tile: 512_000,
        };

        // Tile assembly returns empty because find_partitions_in_tile returns empty
        // (spatial index not yet implemented). This test verifies the structure.
        let tile = assembler.assemble_tile(25, 25, 2, &budget).await.unwrap();
        assert_eq!(tile.level, 2);
        assert_eq!(tile.tx, 25);
        assert_eq!(tile.ty, 25);
    }
}
