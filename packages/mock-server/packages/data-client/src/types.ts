export interface Node {
  id: string
  x: number
  y: number
  type: string
  chunkId: string
}

export interface Edge {
  id: string
  src: string
  dst: string
  chunkId: string
}

export interface Chunk {
  id: string
  nodes: Node[]
  edges: Edge[]
}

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

export interface ChunkCache {
  get(chunkId: string): Chunk | undefined
  set(chunkId: string, chunk: Chunk): void
  has(chunkId: string): boolean
  clear(): void
}
