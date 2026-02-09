use serde::{Deserialize, Serialize};
use std::time::Instant;
use wasm_bindgen::prelude::*;

/// Spatial bounds of a chunk in the graph coordinate space
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChunkBounds {
    #[serde(rename = "minX")]
    pub min_x: f32,
    #[serde(rename = "maxX")]
    pub max_x: f32,
    #[serde(rename = "minY")]
    pub min_y: f32,
    #[serde(rename = "maxY")]
    pub max_y: f32,
}

impl ChunkBounds {
    /// Check if this chunk's bounds overlap with the given viewport bounds
    fn overlaps(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> bool {
        // AABB (Axis-Aligned Bounding Box) overlap test
        // No overlap if: separated on X axis OR separated on Y axis
        self.max_x >= min_x && self.min_x <= max_x && self.max_y >= min_y && self.min_y <= max_y
    }
}

/// Metadata for a single chunk within the graph
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChunkMetadata {
    pub id: String,
    #[serde(rename = "type")]
    pub chunk_type: String,
    pub bounds: ChunkBounds,
    #[serde(rename = "nodeCount")]
    pub node_count: u32,
    #[serde(rename = "edgeCount")]
    pub edge_count: u32,
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    #[serde(rename = "graphVersion")]
    pub graph_version: String,
    #[serde(rename = "isPopulated")]
    pub is_populated: bool,
}

/// Complete metadata for the entire graph
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphMetadata {
    #[serde(rename = "chunkCount")]
    pub chunk_count: u32,
    pub chunks: Vec<ChunkMetadata>,
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    #[serde(rename = "graphVersion")]
    pub graph_version: String,
    #[serde(rename = "totalNodes")]
    pub total_nodes: u32,
    #[serde(rename = "totalEdges")]
    pub total_edges: u32,
}

/// Viewport query result
#[derive(Clone, Debug, Serialize)]
pub struct ViewportQueryResult {
    #[serde(rename = "chunkIds")]
    pub chunk_ids: Vec<String>,
    pub lod: String,
    #[serde(rename = "totalNodes")]
    pub total_nodes: u32,
    #[serde(rename = "totalEdges")]
    pub total_edges: u32,
    pub incomplete: bool,
    #[serde(rename = "queryTimeMs")]
    pub query_time_ms: f64,
}

/// Stats about the spatial grid
#[derive(Clone, Debug, Serialize)]
pub struct GridStats {
    pub grid_size: usize,
    pub chunk_count: usize,
    #[serde(rename = "memoryEstimate")]
    pub memory_estimate: usize,
}

/// Spatial grid for efficient chunk querying
pub struct SpatialGrid {
    chunks: Vec<ChunkMetadata>,
    grid: Vec<Vec<usize>>,
    grid_size: usize,
    cell_width: f32,
    cell_height: f32,
    world_bounds: ChunkBounds,
    #[allow(dead_code)]
    schema_version: u32,
}

impl SpatialGrid {
    /// Build a spatial grid from chunks
    fn build(chunks: Vec<ChunkMetadata>, schema_version: u32) -> Self {
        if chunks.is_empty() {
            return SpatialGrid {
                chunks,
                grid: vec![],
                grid_size: 0,
                cell_width: 1.0,
                cell_height: 1.0,
                world_bounds: ChunkBounds {
                    min_x: 0.0,
                    max_x: 1.0,
                    min_y: 0.0,
                    max_y: 1.0,
                },
                schema_version,
            };
        }

        // Calculate world bounds from all chunks
        let mut world_bounds = ChunkBounds {
            min_x: chunks[0].bounds.min_x,
            max_x: chunks[0].bounds.max_x,
            min_y: chunks[0].bounds.min_y,
            max_y: chunks[0].bounds.max_y,
        };

        for chunk in &chunks {
            world_bounds.min_x = world_bounds.min_x.min(chunk.bounds.min_x);
            world_bounds.max_x = world_bounds.max_x.max(chunk.bounds.max_x);
            world_bounds.min_y = world_bounds.min_y.min(chunk.bounds.min_y);
            world_bounds.max_y = world_bounds.max_y.max(chunk.bounds.max_y);
        }

        // Determine grid size: sqrt(chunk_count) rounded up
        let grid_size = ((chunks.len() as f32).sqrt().ceil()) as usize;
        let grid_size = grid_size.max(1);

        // Calculate cell dimensions
        let world_width = world_bounds.max_x - world_bounds.min_x;
        let world_height = world_bounds.max_y - world_bounds.min_y;

        let cell_width = if world_width > 0.0 {
            world_width / grid_size as f32
        } else {
            1.0
        };
        let cell_height = if world_height > 0.0 {
            world_height / grid_size as f32
        } else {
            1.0
        };

        // Create and populate grid cells
        let mut grid = vec![vec![]; grid_size * grid_size];

        for (chunk_idx, chunk) in chunks.iter().enumerate() {
            // Find which grid cells this chunk overlaps
            let min_cell_x = self::grid_coordinate(
                chunk.bounds.min_x,
                world_bounds.min_x,
                cell_width,
                grid_size,
            );
            let max_cell_x = self::grid_coordinate(
                chunk.bounds.max_x,
                world_bounds.min_x,
                cell_width,
                grid_size,
            );
            let min_cell_y = self::grid_coordinate(
                chunk.bounds.min_y,
                world_bounds.min_y,
                cell_height,
                grid_size,
            );
            let max_cell_y = self::grid_coordinate(
                chunk.bounds.max_y,
                world_bounds.min_y,
                cell_height,
                grid_size,
            );

            for y in min_cell_y..=max_cell_y {
                for x in min_cell_x..=max_cell_x {
                    let cell_idx = y * grid_size + x;
                    if cell_idx < grid.len() {
                        grid[cell_idx].push(chunk_idx);
                    }
                }
            }
        }

        SpatialGrid {
            chunks,
            grid,
            grid_size,
            cell_width,
            cell_height,
            world_bounds,
            schema_version,
        }
    }

    /// Query the spatial grid for chunks overlapping the viewport
    fn query(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Vec<usize> {
        if self.grid_size == 0 {
            return vec![];
        }

        let mut chunk_indices = std::collections::HashSet::new();

        // Find grid cells that the viewport overlaps
        let min_cell_x = grid_coordinate(min_x, self.world_bounds.min_x, self.cell_width, self.grid_size);
        let max_cell_x = grid_coordinate(max_x, self.world_bounds.min_x, self.cell_width, self.grid_size);
        let min_cell_y = grid_coordinate(min_y, self.world_bounds.min_y, self.cell_height, self.grid_size);
        let max_cell_y = grid_coordinate(max_y, self.world_bounds.min_y, self.cell_height, self.grid_size);

        for y in min_cell_y..=max_cell_y {
            for x in min_cell_x..=max_cell_x {
                let cell_idx = y * self.grid_size + x;
                if cell_idx < self.grid.len() {
                    for &chunk_idx in &self.grid[cell_idx] {
                        // Verify actual overlap with AABB test
                        if self.chunks[chunk_idx]
                            .bounds
                            .overlaps(min_x, max_x, min_y, max_y)
                        {
                            chunk_indices.insert(chunk_idx);
                        }
                    }
                }
            }
        }

        let mut result: Vec<usize> = chunk_indices.into_iter().collect();
        result.sort_unstable();
        result
    }

    /// Get statistics about the grid
    fn get_stats(&self) -> GridStats {
        let grid_memory = self.grid.len() * std::mem::size_of::<Vec<usize>>()
            + self.grid.iter().map(|v| v.capacity() * std::mem::size_of::<usize>()).sum::<usize>();
        let chunks_memory = self.chunks.len() * std::mem::size_of::<ChunkMetadata>();
        let memory_estimate = grid_memory + chunks_memory;

        GridStats {
            grid_size: self.grid_size,
            chunk_count: self.chunks.len(),
            memory_estimate,
        }
    }
}

/// Convert a world coordinate to a grid cell coordinate
fn grid_coordinate(world_coord: f32, world_min: f32, cell_size: f32, grid_size: usize) -> usize {
    let relative = (world_coord - world_min) / cell_size;
    let cell = relative.floor() as usize;
    cell.min(grid_size.saturating_sub(1))
}

/// Error type for metadata loading
#[derive(Clone, Debug)]
pub enum MetadataError {
    JsonParseError(String),
    SchemaMismatch { expected: u32, got: u32 },
}

impl std::fmt::Display for MetadataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MetadataError::JsonParseError(msg) => write!(f, "JSON parse error: {}", msg),
            MetadataError::SchemaMismatch { expected, got } => {
                write!(f, "Schema version mismatch: expected {}, got {}", expected, got)
            }
        }
    }
}

/// WASM entry point for viewport calculations
#[wasm_bindgen]
pub struct ViewportCalculator {
    grid: Option<SpatialGrid>,
}

#[wasm_bindgen]
impl ViewportCalculator {
    /// Create a new ViewportCalculator
    #[wasm_bindgen(constructor)]
    pub fn new() -> ViewportCalculator {
        ViewportCalculator { grid: None }
    }

    /// Load graph metadata and build spatial index
    ///
    /// # Arguments
    /// * `json` - JSON string containing GraphMetadata
    ///
    /// # Errors
    /// Returns error if JSON parsing fails or schema version mismatches
    #[wasm_bindgen]
    pub fn load_metadata(&mut self, json: &str) -> Result<(), JsValue> {
        match self.load_metadata_internal(json) {
            Ok(_) => Ok(()),
            Err(e) => Err(JsValue::from_str(&e.to_string())),
        }
    }

    /// Query viewport and return intersecting chunks
    ///
    /// # Arguments
    /// * `min_x`, `max_x`, `min_y`, `max_y` - Viewport bounds
    ///
    /// # Returns
    /// JSON string with ViewportQueryResult
    #[wasm_bindgen]
    pub fn viewport_query(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> String {
        let start = Instant::now();

        let (chunk_ids, total_nodes, total_edges, incomplete) = if let Some(grid) = &self.grid {
            let chunk_indices = grid.query(min_x, max_x, min_y, max_y);

            // Limit to 1000 chunks to prevent huge responses
            let incomplete = chunk_indices.len() > 1000;
            let limited_indices: Vec<usize> = chunk_indices
                .into_iter()
                .take(1000)
                .collect();

            let mut chunk_ids = Vec::new();
            let mut total_nodes = 0u32;
            let mut total_edges = 0u32;

            for idx in limited_indices {
                if idx < grid.chunks.len() {
                    let chunk = &grid.chunks[idx];
                    chunk_ids.push(chunk.id.clone());
                    total_nodes = total_nodes.saturating_add(chunk.node_count);
                    total_edges = total_edges.saturating_add(chunk.edge_count);
                }
            }

            (chunk_ids, total_nodes, total_edges, incomplete)
        } else {
            (vec![], 0, 0, false)
        };

        let query_time = start.elapsed().as_secs_f64() * 1000.0;

        let result = ViewportQueryResult {
            chunk_ids,
            lod: "nodes".to_string(),
            total_nodes,
            total_edges,
            incomplete,
            query_time_ms: query_time,
        };

        serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
    }

    /// Get statistics about the spatial grid
    ///
    /// # Returns
    /// JSON string with GridStats
    #[wasm_bindgen]
    pub fn get_stats(&self) -> String {
        if let Some(grid) = &self.grid {
            let stats = grid.get_stats();
            serde_json::to_string(&stats).unwrap_or_else(|_| "{}".to_string())
        } else {
            "{\"grid_size\":0,\"chunk_count\":0,\"memory_estimate\":0}".to_string()
        }
    }
}

impl ViewportCalculator {
    /// Internal metadata loading without wasm-bindgen
    pub fn load_metadata_internal(&mut self, json: &str) -> Result<(), MetadataError> {
        let metadata: GraphMetadata =
            serde_json::from_str(json).map_err(|e| MetadataError::JsonParseError(e.to_string()))?;

        // Validate schema version
        const EXPECTED_SCHEMA_VERSION: u32 = 1;
        if metadata.schema_version != EXPECTED_SCHEMA_VERSION {
            return Err(MetadataError::SchemaMismatch {
                expected: EXPECTED_SCHEMA_VERSION,
                got: metadata.schema_version,
            });
        }

        // Build spatial grid
        self.grid = Some(SpatialGrid::build(
            metadata.chunks,
            metadata.schema_version,
        ));

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_chunk(
        id: &str,
        min_x: f32,
        max_x: f32,
        min_y: f32,
        max_y: f32,
    ) -> ChunkMetadata {
        ChunkMetadata {
            id: id.to_string(),
            chunk_type: "node".to_string(),
            bounds: ChunkBounds {
                min_x,
                max_x,
                min_y,
                max_y,
            },
            node_count: 100,
            edge_count: 50,
            schema_version: 1,
            graph_version: "test".to_string(),
            is_populated: true,
        }
    }

    #[test]
    fn test_chunk_bounds_overlap() {
        let bounds = ChunkBounds {
            min_x: 0.0,
            max_x: 10.0,
            min_y: 0.0,
            max_y: 10.0,
        };

        // Overlapping
        assert!(bounds.overlaps(5.0, 15.0, 5.0, 15.0));

        // No overlap - X axis
        assert!(!bounds.overlaps(15.0, 20.0, 5.0, 15.0));

        // No overlap - Y axis
        assert!(!bounds.overlaps(5.0, 15.0, 15.0, 20.0));

        // Touching edges
        assert!(bounds.overlaps(10.0, 20.0, 5.0, 15.0));

        // Completely inside
        assert!(bounds.overlaps(2.0, 8.0, 2.0, 8.0));
    }

    #[test]
    fn test_spatial_grid_build() {
        let chunks = vec![
            create_test_chunk("c0", 0.0, 10.0, 0.0, 10.0),
            create_test_chunk("c1", 10.0, 20.0, 0.0, 10.0),
            create_test_chunk("c2", 0.0, 10.0, 10.0, 20.0),
            create_test_chunk("c3", 10.0, 20.0, 10.0, 20.0),
        ];

        let grid = SpatialGrid::build(chunks, 1);

        assert_eq!(grid.chunks.len(), 4);
        assert_eq!(grid.grid_size, 2); // sqrt(4) = 2
        assert_eq!(grid.world_bounds.min_x, 0.0);
        assert_eq!(grid.world_bounds.max_x, 20.0);
        assert_eq!(grid.world_bounds.min_y, 0.0);
        assert_eq!(grid.world_bounds.max_y, 20.0);
    }

    #[test]
    fn test_viewport_query_basic() {
        let chunks = vec![
            create_test_chunk("c0", 0.0, 10.0, 0.0, 10.0),
            create_test_chunk("c1", 10.0, 20.0, 0.0, 10.0),
            create_test_chunk("c2", 0.0, 10.0, 10.0, 20.0),
            create_test_chunk("c3", 10.0, 20.0, 10.0, 20.0),
        ];

        let grid = SpatialGrid::build(chunks, 1);

        // Query overlapping c0
        let result = grid.query(2.0, 8.0, 2.0, 8.0);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], 0); // chunk c0

        // Query overlapping c0 and c1
        let result = grid.query(5.0, 15.0, 2.0, 8.0);
        assert!(result.contains(&0));
        assert!(result.contains(&1));
    }

    #[test]
    fn test_viewport_query_all_chunks() {
        let chunks = vec![
            create_test_chunk("c0", 0.0, 10.0, 0.0, 10.0),
            create_test_chunk("c1", 10.0, 20.0, 0.0, 10.0),
            create_test_chunk("c2", 0.0, 10.0, 10.0, 20.0),
            create_test_chunk("c3", 10.0, 20.0, 10.0, 20.0),
        ];

        let grid = SpatialGrid::build(chunks, 1);

        // Query covering all chunks
        let result = grid.query(-5.0, 25.0, -5.0, 25.0);
        assert_eq!(result.len(), 4);
    }

    #[test]
    fn test_viewport_query_no_overlap() {
        let chunks = vec![
            create_test_chunk("c0", 0.0, 10.0, 0.0, 10.0),
            create_test_chunk("c1", 10.0, 20.0, 0.0, 10.0),
        ];

        let grid = SpatialGrid::build(chunks, 1);

        // Query with no overlap
        let result = grid.query(30.0, 40.0, 30.0, 40.0);
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn test_viewport_query_at_edges() {
        let chunks = vec![
            create_test_chunk("c0", 0.0, 10.0, 0.0, 10.0),
            create_test_chunk("c1", 10.0, 20.0, 0.0, 10.0),
        ];

        let grid = SpatialGrid::build(chunks, 1);

        // Query touching boundary between c0 and c1
        let result = grid.query(9.9, 10.1, 2.0, 8.0);
        assert!(result.contains(&0));
        assert!(result.contains(&1));
    }

    #[test]
    fn test_empty_chunks() {
        let grid = SpatialGrid::build(vec![], 1);

        assert_eq!(grid.grid_size, 0);
        assert_eq!(grid.chunks.len(), 0);

        let result = grid.query(0.0, 10.0, 0.0, 10.0);
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn test_single_chunk() {
        let chunks = vec![create_test_chunk("c0", 5.0, 15.0, 5.0, 15.0)];

        let grid = SpatialGrid::build(chunks, 1);

        assert_eq!(grid.grid_size, 1);
        assert_eq!(grid.chunks.len(), 1);

        let result = grid.query(10.0, 12.0, 10.0, 12.0);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_grid_stats() {
        let chunks = vec![
            create_test_chunk("c0", 0.0, 10.0, 0.0, 10.0),
            create_test_chunk("c1", 10.0, 20.0, 0.0, 10.0),
            create_test_chunk("c2", 0.0, 10.0, 10.0, 20.0),
            create_test_chunk("c3", 10.0, 20.0, 10.0, 20.0),
        ];

        let grid = SpatialGrid::build(chunks, 1);
        let stats = grid.get_stats();

        assert_eq!(stats.grid_size, 2);
        assert_eq!(stats.chunk_count, 4);
        assert!(stats.memory_estimate > 0);
    }

    #[test]
    fn test_viewport_calculator_load_metadata() {
        let json = r#"{
            "chunkCount": 2,
            "chunks": [
                {
                    "id": "c0",
                    "type": "node",
                    "bounds": {"minX": 0.0, "maxX": 10.0, "minY": 0.0, "maxY": 10.0},
                    "nodeCount": 100,
                    "edgeCount": 50,
                    "schemaVersion": 1,
                    "graphVersion": "v1",
                    "isPopulated": true
                },
                {
                    "id": "c1",
                    "type": "node",
                    "bounds": {"minX": 10.0, "maxX": 20.0, "minY": 0.0, "maxY": 10.0},
                    "nodeCount": 150,
                    "edgeCount": 75,
                    "schemaVersion": 1,
                    "graphVersion": "v1",
                    "isPopulated": true
                }
            ],
            "schemaVersion": 1,
            "graphVersion": "v1",
            "totalNodes": 250,
            "totalEdges": 125
        }"#;

        let mut calc = ViewportCalculator::new();
        let result = calc.load_metadata_internal(json);

        assert!(result.is_ok());
        assert!(calc.grid.is_some());
    }

    #[test]
    fn test_viewport_calculator_schema_mismatch() {
        let json = r#"{
            "chunkCount": 1,
            "chunks": [],
            "schemaVersion": 2,
            "graphVersion": "v1",
            "totalNodes": 0,
            "totalEdges": 0
        }"#;

        let mut calc = ViewportCalculator::new();
        let result = calc.load_metadata_internal(json);

        assert!(result.is_err());
        match result {
            Err(MetadataError::SchemaMismatch { expected, got }) => {
                assert_eq!(expected, 1);
                assert_eq!(got, 2);
            }
            _ => panic!("Wrong error type"),
        }
    }

    #[test]
    fn test_viewport_calculator_invalid_json() {
        let mut calc = ViewportCalculator::new();
        let result = calc.load_metadata_internal("invalid json");

        assert!(result.is_err());
    }

    #[test]
    fn test_viewport_query_returns_json() {
        let json = r#"{
            "chunkCount": 2,
            "chunks": [
                {
                    "id": "c0",
                    "type": "node",
                    "bounds": {"minX": 0.0, "maxX": 10.0, "minY": 0.0, "maxY": 10.0},
                    "nodeCount": 100,
                    "edgeCount": 50,
                    "schemaVersion": 1,
                    "graphVersion": "v1",
                    "isPopulated": true
                }
            ],
            "schemaVersion": 1,
            "graphVersion": "v1",
            "totalNodes": 100,
            "totalEdges": 50
        }"#;

        let mut calc = ViewportCalculator::new();
        calc.load_metadata_internal(json).unwrap();

        let result = calc.viewport_query(2.0, 8.0, 2.0, 8.0);

        // Verify it's valid JSON
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert!(parsed["chunkIds"].is_array());
        assert!(parsed["queryTimeMs"].is_number());
        assert_eq!(parsed["chunkIds"][0], "c0");
    }
}
