import type { Node, Edge, Chunk, GraphSummary, Bounds, ChunkMetadata, ChunkDetailedMetadata, GraphMetadata } from './types.js'

// Generate synthetic graph with deterministic chunking
export class SyntheticGraph {
  private nodes: Node[] = []
  private edges: Edge[] = []
  private chunks: Map<string, Chunk> = new Map()

  constructor(nodeCount: number = 10000) {
    this.generate(nodeCount)
  }

  private generate(nodeCount: number) {
    const nodesPerChunk = 100
    const chunkCount = Math.ceil(nodeCount / nodesPerChunk)

    // Generate nodes
    for (let i = 0; i < nodeCount; i++) {
      const chunkIndex = Math.floor(i / nodesPerChunk)
      const chunkId = `node:c${chunkIndex}`

      this.nodes.push({
        id: `n${i}`,
        x: (Math.random() - 0.5) * 4000,
        y: (Math.random() - 0.5) * 4000,
        type: ['user', 'document', 'folder'][Math.floor(Math.random() * 3)],
        chunkId
      })
    }

    // Generate edges (each node connects to 2-5 other nodes)
    let edgeId = 0
    for (let i = 0; i < nodeCount; i++) {
      const edgeCount = 2 + Math.floor(Math.random() * 4)
      for (let j = 0; j < edgeCount; j++) {
        const targetIdx = Math.floor(Math.random() * nodeCount)
        if (targetIdx !== i) {
          const chunkIndex = Math.floor(edgeId / (nodesPerChunk * 3))
          const chunkId = `edge:c${chunkIndex}`

          this.edges.push({
            id: `e${edgeId++}`,
            src: `n${i}`,
            dst: `n${targetIdx}`,
            chunkId
          })
        }
      }
    }

    // Build chunk map
    this.buildChunks()
  }

  private calculateChunkBounds(nodes: Node[]): Bounds {
    if (nodes.length === 0) {
      return { x: 0, y: 0, width: 0, height: 0 }
    }

    let minX = nodes[0].x
    let maxX = nodes[0].x
    let minY = nodes[0].y
    let maxY = nodes[0].y

    for (const node of nodes) {
      minX = Math.min(minX, node.x)
      maxX = Math.max(maxX, node.x)
      minY = Math.min(minY, node.y)
      maxY = Math.max(maxY, node.y)
    }

    return {
      x: minX,
      y: minY,
      width: maxX - minX,
      height: maxY - minY
    }
  }

  private buildChunks() {
    // Group nodes by chunk
    const nodesByChunk = new Map<string, Node[]>()
    for (const node of this.nodes) {
      if (!nodesByChunk.has(node.chunkId)) {
        nodesByChunk.set(node.chunkId, [])
      }
      nodesByChunk.get(node.chunkId)!.push(node)
    }

    // Group edges by chunk
    const edgesByChunk = new Map<string, Edge[]>()
    for (const edge of this.edges) {
      if (!edgesByChunk.has(edge.chunkId)) {
        edgesByChunk.set(edge.chunkId, [])
      }
      edgesByChunk.get(edge.chunkId)!.push(edge)
    }

    // Create chunks with calculated bounds
    for (const [chunkId, nodes] of nodesByChunk) {
      const bounds = this.calculateChunkBounds(nodes)
      this.chunks.set(chunkId, {
        id: chunkId,
        nodes,
        edges: [],
        bounds
      })
    }

    for (const [chunkId, edges] of edgesByChunk) {
      if (this.chunks.has(chunkId)) {
        this.chunks.get(chunkId)!.edges = edges
      } else {
        this.chunks.set(chunkId, {
          id: chunkId,
          nodes: [],
          edges,
          bounds: { x: 0, y: 0, width: 0, height: 0 }
        })
      }
    }
  }

  getSummary(): GraphSummary {
    let minX = Infinity, maxX = -Infinity
    let minY = Infinity, maxY = -Infinity

    for (const node of this.nodes) {
      minX = Math.min(minX, node.x)
      maxX = Math.max(maxX, node.x)
      minY = Math.min(minY, node.y)
      maxY = Math.max(maxY, node.y)
    }

    // Generate chunk metadata
    const chunks: ChunkMetadata[] = []
    for (const [, chunk] of this.chunks) {
      if (chunk.bounds) {
        chunks.push({
          id: chunk.id,
          bounds: chunk.bounds,
          nodeCount: chunk.nodes.length
        })
      }
    }

    // Sort chunks by ID for consistent ordering
    chunks.sort((a, b) => a.id.localeCompare(b.id))

    return {
      totalNodes: this.nodes.length,
      totalEdges: this.edges.length,
      bounds: { minX, maxX, minY, maxY },
      chunkCount: this.chunks.size,
      chunks
    }
  }

  getMetadata(): GraphMetadata {
    const chunks: ChunkDetailedMetadata[] = []

    for (const [, chunk] of this.chunks) {
      chunks.push({
        id: chunk.id,
        bounds: chunk.bounds || { x: 0, y: 0, width: 0, height: 0 },
        nodeCount: chunk.nodes.length,
        edgeCount: chunk.edges.length,
        schemaVersion: 1,
        graphVersion: 'v1',
        isPopulated: chunk.nodes.length > 0 || chunk.edges.length > 0
      })
    }

    // Sort chunks by ID for consistent ordering
    chunks.sort((a, b) => a.id.localeCompare(b.id))

    return {
      chunkCount: this.chunks.size,
      chunks,
      schemaVersion: 1,
      graphVersion: 'v1',
      totalNodes: this.nodes.length,
      totalEdges: this.edges.length
    }
  }

  getChunks(chunkIds: string[]): Chunk[] {
    return chunkIds
      .map(id => this.chunks.get(id))
      .filter((chunk): chunk is Chunk => chunk !== undefined)
  }

  getAllChunkIds(): string[] {
    return Array.from(this.chunks.keys())
  }
}
