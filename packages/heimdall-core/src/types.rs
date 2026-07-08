//! Type definitions for the exploration plane system

use serde::{Deserialize, Serialize};

/// Unique identifier for a partition in the hierarchy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(Serialize, Deserialize)]
pub struct PartitionId(pub u64);

impl PartitionId {
    pub fn new(id: u64) -> Self {
        PartitionId(id)
    }
}

impl std::fmt::Display for PartitionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unique identifier for a view (different partition hierarchies)
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[derive(Serialize, Deserialize)]
pub struct ViewId(pub String);

impl ViewId {
    pub fn new(id: impl Into<String>) -> Self {
        ViewId(id.into())
    }
}

/// World coordinates in i64 fixed-point format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldCoords {
    pub x: i64,
    pub y: i64,
}

impl WorldCoords {
    pub fn new(x: i64, y: i64) -> Self {
        WorldCoords { x, y }
    }
}

/// Floating-point world coordinates (for rendering)
#[derive(Debug, Clone, Copy)]
pub struct FloatCoords {
    pub x: f32,
    pub y: f32,
}

impl FloatCoords {
    pub fn new(x: f32, y: f32) -> Self {
        FloatCoords { x, y }
    }
}

/// Hierarchical level in the partition tree (0 = finest, 4+ = coarsest)
pub type Level = u8;

/// Statistics for a partition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionStats {
    pub id: PartitionId,
    pub node_count: u32,
    pub edge_count: u32,
    pub change_rate_per_min: f32,
}

/// Item kind in a tile
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ItemKind {
    Partition,
    Node,
}
