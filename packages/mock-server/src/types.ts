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
 * Represents a chunk of graph data
 */
export interface Chunk {
  id: string
  nodes: Node[]
  edges: Edge[]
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
}
