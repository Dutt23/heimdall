/**
 * Represents a node in the graph
 */
export interface Node {
  id: string
  x: number
  y: number
  type: string
  chunkId: string
}

/**
 * Represents an edge connection between nodes
 */
export interface Edge {
  id: string
  src: string
  dst: string
  chunkId: string
}

/**
 * Represents the bounding box of a chunk
 */
export interface Bounds {
  x: number
  y: number
  width: number
  height: number
}

/**
 * Represents a chunk of graph data
 */
export interface Chunk {
  id: string
  nodes: Node[]
  edges: Edge[]
  bounds?: Bounds
}

/**
 * Metadata about a chunk for summary response
 */
export interface ChunkMetadata {
  id: string
  bounds: Bounds
  nodeCount: number
}

/**
 * Detailed metadata about a chunk for metadata endpoint
 */
export interface ChunkDetailedMetadata {
  id: string
  bounds: Bounds
  nodeCount: number
  edgeCount: number
  schemaVersion: number
  graphVersion: string
  isPopulated: boolean
}

/**
 * Graph summary metadata
 */
export interface GraphSummary {
  totalNodes: number
  totalEdges: number
  bounds: {
    minX: number
    maxX: number
    minY: number
    maxY: number
  }
  chunkCount: number
  chunks?: ChunkMetadata[]
}

/**
 * Complete graph metadata response
 */
export interface GraphMetadata {
  chunkCount: number
  chunks: ChunkDetailedMetadata[]
  schemaVersion: number
  graphVersion: string
  totalNodes: number
  totalEdges: number
}
