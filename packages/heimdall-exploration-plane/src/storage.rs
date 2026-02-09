//! Storage traits and implementations for tile and partition data

use async_trait::async_trait;
use anyhow::Result;
use crate::types::{TileBlob, TileCoord};

/// Trait for tile storage
#[async_trait]
pub trait TileStore: Send + Sync {
    async fn get_tile(&self, graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Result<Option<TileBlob>>;
    async fn put_tile(&self, graph_id: &str, view_id: &str, tile: TileBlob) -> Result<()>;
    async fn mark_dirty(&self, graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Result<()>;
}

/// In-memory tile store for testing and development
pub struct InMemoryTileStore {
    // Will be implemented in Phase 1.2
}

impl InMemoryTileStore {
    pub fn new() -> Self {
        InMemoryTileStore {}
    }
}
