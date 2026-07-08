//! Storage traits and implementations for tile and partition data
//!
//! Per billion-scale-architecture-datastore.md:
//! - L1: In-memory cache (HashMap for MVP, RocksDB for production)
//! - L2: Durable store (Scylla for production)
//! - Partition summaries and deltas track baseline stats + recent changes

use async_trait::async_trait;
use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::types::{TileBlob, PartitionStats};

/// Key for tile storage
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TileKey {
    graph_id: String,
    view_id: String,
    level: u8,
    tx: u32,
    ty: u32,
}

impl TileKey {
    fn new(graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Self {
        TileKey {
            graph_id: graph_id.to_string(),
            view_id: view_id.to_string(),
            level,
            tx,
            ty,
        }
    }
}

/// Trait for tile blob storage (L1 + L2)
///
/// Implementations could be:
/// - InMemoryTileStore (for testing)
/// - RocksDBTileStore (for local L1 cache)
/// - ScyllaTileStore (for durable L2)
#[async_trait]
pub trait TileStore: Send + Sync {
    /// Get a tile blob by coordinates
    async fn get_tile(
        &self,
        graph_id: &str,
        view_id: &str,
        level: u8,
        tx: u32,
        ty: u32,
    ) -> Result<Option<TileBlob>>;

    /// Store a tile blob
    async fn put_tile(&self, graph_id: &str, view_id: &str, tile: TileBlob) -> Result<()>;

    /// Mark a tile as dirty (needs rebuild)
    async fn mark_dirty(&self, graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Result<()>;

    /// Check if a tile is marked dirty
    async fn is_dirty(&self, graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Result<bool>;
}

/// Trait for partition summary storage
///
/// Stores baseline statistics for partitions, updated incrementally
#[async_trait]
pub trait PartitionStore: Send + Sync {
    /// Get partition summary stats
    async fn get_summary(&self, partition_id: &str) -> Result<Option<PartitionStats>>;

    /// Update partition summary stats
    async fn put_summary(&self, partition_id: &str, stats: PartitionStats) -> Result<()>;

    /// Get representative nodes for a partition (Top-K)
    async fn get_representatives(&self, partition_id: &str, limit: usize) -> Result<Vec<String>>;

    /// Store representative nodes
    async fn put_representatives(&self, partition_id: &str, node_ids: Vec<String>) -> Result<()>;
}

/// In-memory tile store for testing and development
///
/// Uses HashMap + RwLock for thread-safe access without persistence
pub struct InMemoryTileStore {
    tiles: Arc<RwLock<HashMap<TileKey, TileBlob>>>,
    dirty: Arc<RwLock<HashMap<TileKey, bool>>>,
}

impl InMemoryTileStore {
    pub fn new() -> Self {
        InMemoryTileStore {
            tiles: Arc::new(RwLock::new(HashMap::new())),
            dirty: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl Default for InMemoryTileStore {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TileStore for InMemoryTileStore {
    async fn get_tile(
        &self,
        graph_id: &str,
        view_id: &str,
        level: u8,
        tx: u32,
        ty: u32,
    ) -> Result<Option<TileBlob>> {
        let key = TileKey::new(graph_id, view_id, level, tx, ty);
        let tiles = self.tiles.read().await;
        Ok(tiles.get(&key).cloned())
    }

    async fn put_tile(&self, graph_id: &str, view_id: &str, tile: TileBlob) -> Result<()> {
        let key = TileKey::new(graph_id, view_id, tile.level, tile.tx, tile.ty);
        let mut tiles = self.tiles.write().await;
        tiles.insert(key, tile);
        Ok(())
    }

    async fn mark_dirty(&self, graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Result<()> {
        let key = TileKey::new(graph_id, view_id, level, tx, ty);
        let mut dirty = self.dirty.write().await;
        dirty.insert(key, true);
        Ok(())
    }

    async fn is_dirty(&self, graph_id: &str, view_id: &str, level: u8, tx: u32, ty: u32) -> Result<bool> {
        let key = TileKey::new(graph_id, view_id, level, tx, ty);
        let dirty = self.dirty.read().await;
        Ok(dirty.get(&key).copied().unwrap_or(false))
    }
}

/// In-memory partition store for testing and development
pub struct InMemoryPartitionStore {
    summaries: Arc<RwLock<HashMap<String, PartitionStats>>>,
    representatives: Arc<RwLock<HashMap<String, Vec<String>>>>,
}

impl InMemoryPartitionStore {
    pub fn new() -> Self {
        InMemoryPartitionStore {
            summaries: Arc::new(RwLock::new(HashMap::new())),
            representatives: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

impl Default for InMemoryPartitionStore {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl PartitionStore for InMemoryPartitionStore {
    async fn get_summary(&self, partition_id: &str) -> Result<Option<PartitionStats>> {
        let summaries = self.summaries.read().await;
        Ok(summaries.get(partition_id).cloned())
    }

    async fn put_summary(&self, partition_id: &str, stats: PartitionStats) -> Result<()> {
        let mut summaries = self.summaries.write().await;
        summaries.insert(partition_id.to_string(), stats);
        Ok(())
    }

    async fn get_representatives(&self, partition_id: &str, _limit: usize) -> Result<Vec<String>> {
        let reps = self.representatives.read().await;
        Ok(reps.get(partition_id).cloned().unwrap_or_default())
    }

    async fn put_representatives(&self, partition_id: &str, node_ids: Vec<String>) -> Result<()> {
        let mut reps = self.representatives.write().await;
        reps.insert(partition_id.to_string(), node_ids);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_tile_store_get_put() {
        let store = InMemoryTileStore::new();
        let tile = TileBlob {
            level: 0,
            tx: 10,
            ty: 20,
            items: vec![],
            agg_edges: vec![],
            truncated: false,
        };

        store.put_tile("test_graph", "byType", tile.clone()).await.unwrap();

        let retrieved = store
            .get_tile("test_graph", "byType", 0, 10, 20)
            .await
            .unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().tx, 10);
    }

    #[tokio::test]
    async fn test_tile_store_missing() {
        let store = InMemoryTileStore::new();
        let retrieved = store
            .get_tile("missing_graph", "byType", 0, 99, 99)
            .await
            .unwrap();
        assert!(retrieved.is_none());
    }

    #[tokio::test]
    async fn test_tile_dirty_marking() {
        let store = InMemoryTileStore::new();

        store.mark_dirty("test", "view", 0, 5, 5).await.unwrap();
        let is_dirty = store.is_dirty("test", "view", 0, 5, 5).await.unwrap();
        assert!(is_dirty);

        let not_dirty = store.is_dirty("test", "view", 0, 99, 99).await.unwrap();
        assert!(!not_dirty);
    }

    #[tokio::test]
    async fn test_partition_store_summary() {
        let store = InMemoryPartitionStore::new();
        let stats = PartitionStats {
            partition_id: "p_123".to_string(),
            node_count: 100,
            edge_count: 250,
            change_rate_per_min: 5.2,
            hotness: 0.75,
        };

        store.put_summary("p_123", stats.clone()).await.unwrap();
        let retrieved = store.get_summary("p_123").await.unwrap();
        assert!(retrieved.is_some());
        let r = retrieved.unwrap();
        assert_eq!(r.node_count, 100);
        assert_eq!(r.hotness, 0.75);
    }

    #[tokio::test]
    async fn test_partition_store_representatives() {
        let store = InMemoryPartitionStore::new();
        let reps = vec!["node_1".to_string(), "node_2".to_string(), "node_3".to_string()];

        store.put_representatives("p_456", reps.clone()).await.unwrap();
        let retrieved = store.get_representatives("p_456", 10).await.unwrap();
        assert_eq!(retrieved.len(), 3);
        assert_eq!(retrieved, reps);
    }
}
