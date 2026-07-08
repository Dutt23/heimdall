/**
 * Viewport bounds for spatial queries
 */
export interface Viewport {
  x: number
  y: number
  width: number
  height: number
}

/**
 * Level of Detail for rendering
 * - heatmap: Density-based visualization (for massive graphs)
 * - clusters: Aggregated node clusters (for large graphs)
 * - nodes: Individual nodes (for small graphs)
 * - detail: All nodes and edges with full details (for debugging)
 */
export type LOD = 'heatmap' | 'clusters' | 'nodes' | 'detail'

/**
 * Spatial bounds of a chunk in the graph coordinate space
 */
export interface ChunkBounds {
  /** Minimum X coordinate of chunk */
  minX: number
  /** Maximum X coordinate of chunk */
  maxX: number
  /** Minimum Y coordinate of chunk */
  minY: number
  /** Maximum Y coordinate of chunk */
  maxY: number
}

/**
 * Metadata for a single chunk within the graph
 * Chunks divide the graph into spatial tiles for efficient querying and rendering
 * @deprecated Use TileBlob instead - chunk-based architecture replaced with tile-based for billion-scale support
 */
export interface ChunkMetadata {
  /** Unique identifier for the chunk (e.g., "node:c0", "edge:c1:c2") */
  id: string
  /** Type of entities stored in this chunk */
  type: 'node' | 'edge'
  /** Spatial bounds of this chunk */
  bounds: ChunkBounds
  /** Number of nodes in this chunk */
  nodeCount: number
  /** Number of edges in this chunk */
  edgeCount: number
  /** Schema version used to encode this chunk's data */
  schemaVersion: number
  /** Version identifier of the graph data (e.g., git commit SHA) */
  graphVersion: string
  /** Whether this chunk has been loaded with actual data */
  isPopulated: boolean
}

/**
 * Complete metadata for the entire graph
 * Describes the graph structure and all chunks
 */
export interface GraphMetadata {
  /** Total number of chunks in the graph */
  chunkCount: number
  /** Metadata for all chunks in the graph */
  chunks: ChunkMetadata[]
  /** Schema version for the entire graph */
  schemaVersion: number
  /** Version identifier of the graph data */
  graphVersion: string
  /** Total number of nodes across all chunks */
  totalNodes: number
  /** Total number of edges across all chunks */
  totalEdges: number
}

/**
 * Result of a viewport query executed by the WASM module
 * Contains the chunks that intersect with the viewport and the appropriate LOD
 * @deprecated Use query_visible() method instead - returns JSON with visible item IDs
 */
export interface ViewportQueryResult {
  /** IDs of chunks that intersect with the viewport */
  chunkIds: string[]
  /** Level of detail determined for current viewport */
  lod: LOD
  /** Total nodes visible in query result */
  totalNodes: number
  /** Total edges visible in query result */
  totalEdges: number
  /** Whether query hit the 1000 chunk limit (incomplete result) */
  incomplete: boolean
  /** Query execution time in milliseconds */
  queryTimeMs: number
}

/**
 * Tile coordinate in the hierarchical tile grid
 * Identifies a single tile at a given zoom level
 */
export interface TileCoord {
  /** Tile X coordinate (0-based) */
  tx: number
  /** Tile Y coordinate (0-based) */
  ty: number
}

/**
 * Type discriminant for items in a tile
 */
export type ItemKind = 'PARTITION' | 'NODE'

/**
 * Statistics for a partition node
 * High-level summary of partition contents
 */
export interface PartitionStats {
  /** Number of nodes in partition */
  nodeCount: number
  /** Number of edges in partition */
  edgeCount: number
  /** Rate of changes per minute (for freshness tracking) */
  changeRatePerMin?: number
  /** Hotness score (0-1) indicating activity level */
  hotness?: number
}

/**
 * Statistics for a representative node
 * Subset of node properties for lightweight rendering
 */
export interface NodeStats {
  /** Node degree (number of edges) */
  degree?: number
  /** Centrality score for importance ranking */
  centrality?: number
  /** Last updated timestamp */
  lastUpdated?: number
}

/**
 * Metadata tag for a node or partition
 * Supports namespaced, key-value metadata for filtering and views
 */
export interface Tag {
  /** Namespace for the tag (e.g., "org", "user:123", empty string for global) */
  namespace: string
  /** Tag key for grouping (e.g., "company", "priority", "type") */
  key: string
  /** Tag value (e.g., "acme", "high", "service") */
  value: string
}

/**
 * Single item (partition bubble or representative node) in a tile
 */
export interface TileItem {
  /** Item type: PARTITION (bubble) or NODE (representative) */
  kind: ItemKind
  /** Unique identifier for the item */
  id: string
  /** X coordinate in world space */
  x: number
  /** Y coordinate in world space */
  y: number
  /** Visual radius of the item */
  radius: number
  /** Optional statistics depending on item kind */
  stats?: PartitionStats | NodeStats
  /** Optional metadata tags for filtering and views */
  tags?: Tag[]
}

/**
 * Aggregated edge between partitions/clusters
 * Represents bundled edges for efficient rendering
 */
export interface AggEdge {
  /** Source item ID */
  fromId: string
  /** Target item ID */
  toId: string
  /** Weight: number of edges represented */
  weight: number
  /** Edge classification (e.g., "direct", "indirect") */
  edgeClass?: string
}

/**
 * Budget constraints for tile generation
 * Controls how much data is included per tile
 */
export interface TileBudget {
  /** Maximum items (partitions + nodes) per tile */
  maxItemsPerTile: number
  /** Maximum aggregated edges per tile */
  maxAggEdgesPerTile?: number
  /** Maximum tile size in bytes */
  maxBytesPerTile?: number
}

/**
 * A single tile containing items and aggregated edges
 * Represents a fixed region of the world at a given zoom level
 */
export interface TileBlob {
  /** Tile X coordinate */
  tx: number
  /** Tile Y coordinate */
  ty: number
  /** Zoom level this tile belongs to */
  level: number
  /** Items in this tile (partitions and representative nodes) */
  items: TileItem[]
  /** Aggregated edges between items */
  aggEdges: AggEdge[]
  /** Whether this tile exceeded budget and items were truncated */
  truncated: boolean
  /** Timestamp when tile was generated/cached (milliseconds since epoch) */
  asOfTs?: number
}

/**
 * Request to fetch multiple tiles in a single batch
 */
export interface TileBatchRequest {
  /** Graph identifier */
  graphId: string
  /** View identifier (e.g., "byType", "byDomain") */
  viewId: string
  /** Zoom level to fetch tiles for */
  level: number
  /** Tiles to fetch */
  tiles: TileCoord[]
  /** Budget constraints for tile generation */
  budget: TileBudget
}

/**
 * Response containing fetched tiles
 */
export interface TileBatchResponse {
  /** Timestamp of response (milliseconds since epoch) */
  asOfTs: number
  /** Fetched tiles */
  tiles: TileBlob[]
}
