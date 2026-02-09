//! Type definitions for the exploration plane API

use serde::{Deserialize, Serialize};

/// Tile blob containing items and edges
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileBlob {
    pub level: u8,
    pub tx: u32,
    pub ty: u32,
    pub items: Vec<TileItem>,
    pub agg_edges: Vec<AggEdge>,
    pub truncated: bool,
}

/// Item in a tile (partition or node)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileItem {
    pub kind: String, // "PARTITION" or "NODE"
    pub id: String,
    pub x: f32,
    pub y: f32,
}

/// Aggregated edge between partitions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggEdge {
    pub from_id: String,
    pub to_id: String,
    pub weight: u32,
}

/// Request for batch tile fetching
#[derive(Debug, Serialize, Deserialize)]
pub struct TileBatchRequest {
    pub graph_id: String,
    pub view_id: String,
    pub level: u8,
    pub tiles: Vec<TileCoord>,
    pub budget: TileBudget,
}

/// Tile coordinate
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TileCoord {
    pub tx: u32,
    pub ty: u32,
}

/// Budget constraints for tile assembly
#[derive(Debug, Serialize, Deserialize)]
pub struct TileBudget {
    #[serde(default = "default_max_items")]
    pub max_items_per_tile: u32,
    #[serde(default = "default_max_edges")]
    pub max_agg_edges_per_tile: u32,
    #[serde(default = "default_max_bytes")]
    pub max_bytes_per_tile: u32,
}

fn default_max_items() -> u32 { 1500 }
fn default_max_edges() -> u32 { 800 }
fn default_max_bytes() -> u32 { 512_000 }

/// Response for batch tile request
#[derive(Debug, Serialize, Deserialize)]
pub struct TileBatchResponse {
    pub as_of_ts: i64,
    pub tiles: Vec<TileBlob>,
}

/// Partition statistics (from billion-scale-architrcture-datastore.md)
///
/// Baseline stats stored in partition_summary, updated incrementally.
/// These represent stable counters for a partition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionStats {
    pub partition_id: String,
    pub node_count: u32,
    pub edge_count: u32,
    pub change_rate_per_min: f32,
    pub hotness: f32,
}
