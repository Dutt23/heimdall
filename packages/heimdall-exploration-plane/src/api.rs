//! Tile serving API endpoints
//!
//! Implements the exploration plane tile serving API per billion-arch-redesign.md §5
//!
//! Endpoints:
//! - POST /v1/tiles:batchGet - Get tile blobs for viewport
//! - GET /v1/partitions/:id/children - Get child partitions
//! - GET /v1/partitions/:id/representatives - Get top-K representative nodes
//! - GET /health - Health check

use axum::{
    extract::{Path, State, Json},
    http::StatusCode,
    routing::{get, post},
    response::IntoResponse,
    Router,
};
use std::sync::Arc;

use crate::storage::{TileStore, PartitionStore, InMemoryTileStore, InMemoryPartitionStore};
use crate::types::{TileBatchRequest, TileBatchResponse, TileBlob};
use crate::assembler::TileAssembler;

/// Application state - shared across all handlers
#[derive(Clone)]
pub struct AppState {
    pub tile_store: Arc<dyn TileStore>,
    pub partition_store: Arc<dyn PartitionStore>,
    pub tile_assembler: Arc<TileAssembler>,
}

/// API error response
#[derive(Debug)]
pub struct ApiError(pub anyhow::Error);

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let body = format!("Error: {}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, body).into_response()
    }
}

impl<E> From<E> for ApiError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        ApiError(err.into())
    }
}

/// Health check endpoint
async fn health() -> (StatusCode, &'static str) {
    (StatusCode::OK, "healthy")
}

/// POST /v1/tiles:batchGet - Get tile blobs for batch of coordinates
async fn tiles_batch_get(
    State(state): State<AppState>,
    Json(req): Json<TileBatchRequest>,
) -> Result<Json<TileBatchResponse>, ApiError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| ApiError(anyhow::anyhow!("Time error: {}", e)))?
        .as_millis() as i64;

    let mut tiles = Vec::with_capacity(req.tiles.len());

    for tile_coord in req.tiles {
        // Try to get tile from cache first
        if let Ok(Some(tile)) = state.tile_store
            .get_tile(&req.graph_id, &req.view_id, req.level, tile_coord.tx, tile_coord.ty)
            .await
        {
            tiles.push(tile);
        } else {
            // Assemble tile if not in cache
            match state.tile_assembler
                .assemble_tile(tile_coord.tx, tile_coord.ty, req.level, &req.budget)
                .await
            {
                Ok(tile) => {
                    // Cache the assembled tile
                    let _ = state.tile_store
                        .put_tile(&req.graph_id, &req.view_id, tile.clone())
                        .await;
                    tiles.push(tile);
                }
                Err(_e) => {
                    // On error, return empty tile
                    tiles.push(TileBlob {
                        level: req.level,
                        tx: tile_coord.tx,
                        ty: tile_coord.ty,
                        items: vec![],
                        agg_edges: vec![],
                        truncated: false,
                    });
                }
            }
        }
    }

    Ok(Json(TileBatchResponse {
        as_of_ts: now,
        tiles,
    }))
}

/// GET /v1/partitions/:id/children - Get child partitions
async fn partition_children(
    Path(_id): Path<String>,
) -> Result<Json<Vec<String>>, ApiError> {
    // Placeholder - will be implemented in Phase 1
    // For now, return empty list
    Ok(Json(vec![]))
}

/// GET /v1/partitions/:id/representatives - Get top-K representatives
async fn partition_representatives(
    Path(_id): Path<String>,
) -> Result<Json<Vec<String>>, ApiError> {
    // Placeholder - will be implemented in Phase 1
    // For now, return empty list
    Ok(Json(vec![]))
}

/// Build the router with all API endpoints
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/v1/tiles:batchGet", post(tiles_batch_get))
        .route("/v1/partitions/:id/children", get(partition_children))
        .route("/v1/partitions/:id/representatives", get(partition_representatives))
        .with_state(state)
}

/// Create default app state for testing
pub fn create_default_state() -> AppState {
    let partition_store = Arc::new(InMemoryPartitionStore::new());
    let tile_assembler = Arc::new(TileAssembler::new(partition_store.clone()));

    AppState {
        tile_store: Arc::new(InMemoryTileStore::new()),
        partition_store,
        tile_assembler,
    }
}
