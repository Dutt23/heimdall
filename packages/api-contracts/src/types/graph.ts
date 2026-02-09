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
