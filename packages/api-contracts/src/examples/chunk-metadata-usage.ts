/**
 * Example usage of ChunkMetadata types
 * This file demonstrates how to use the graph metadata interfaces
 */

import {
  ChunkBounds,
  ChunkMetadata,
  GraphMetadata,
  ViewportQueryResult,
  LOD,
  Viewport
} from '../types/graph'

// Example 1: Creating a ChunkBounds
const chunkBounds: ChunkBounds = {
  minX: 0,
  maxX: 100,
  minY: 0,
  maxY: 100
}

// Example 2: Creating a ChunkMetadata for nodes
const nodeChunk: ChunkMetadata = {
  id: 'node:c0',
  type: 'node',
  bounds: {
    minX: 0,
    maxX: 100,
    minY: 0,
    maxY: 100
  },
  nodeCount: 256,
  edgeCount: 0,
  schemaVersion: 1,
  graphVersion: 'abc123def456',
  isPopulated: true
}

// Example 3: Creating a ChunkMetadata for edges
const edgeChunk: ChunkMetadata = {
  id: 'edge:c0:c1',
  type: 'edge',
  bounds: {
    minX: 50,
    maxX: 150,
    minY: 50,
    maxY: 150
  },
  nodeCount: 0,
  edgeCount: 512,
  schemaVersion: 1,
  graphVersion: 'abc123def456',
  isPopulated: false
}

// Example 4: Creating GraphMetadata
const graphMetadata: GraphMetadata = {
  chunkCount: 2,
  chunks: [nodeChunk, edgeChunk],
  schemaVersion: 1,
  graphVersion: 'abc123def456',
  totalNodes: 256,
  totalEdges: 512
}

// Example 5: Creating a ViewportQueryResult
const viewport: Viewport = {
  x: 25,
  y: 25,
  width: 200,
  height: 200
}

const queryResult: ViewportQueryResult = {
  chunkIds: ['node:c0', 'edge:c0:c1'],
  lod: 'nodes',
  totalNodes: 256,
  totalEdges: 512,
  incomplete: false,
  queryTimeMs: 2.5
}

// Example 6: Working with LOD levels
const lodLevels: LOD[] = ['heatmap', 'clusters', 'nodes', 'detail']

// Example 7: Function that processes viewport queries
function processViewportQuery(
  graphMetadata: GraphMetadata,
  viewport: Viewport
): ViewportQueryResult {
  // Find chunks that intersect with viewport
  const intersectingChunks = graphMetadata.chunks.filter(chunk => {
    const { bounds } = chunk
    return (
      viewport.x < bounds.maxX &&
      viewport.x + viewport.width > bounds.minX &&
      viewport.y < bounds.maxY &&
      viewport.y + viewport.height > bounds.minY
    )
  })

  // Determine LOD based on number of chunks
  let lod: LOD = 'nodes'
  if (intersectingChunks.length > 100) {
    lod = 'heatmap'
  } else if (intersectingChunks.length > 20) {
    lod = 'clusters'
  }

  return {
    chunkIds: intersectingChunks.map(c => c.id),
    lod,
    totalNodes: intersectingChunks.reduce((sum, c) => sum + c.nodeCount, 0),
    totalEdges: intersectingChunks.reduce((sum, c) => sum + c.edgeCount, 0),
    incomplete: intersectingChunks.length > 1000,
    queryTimeMs: Math.random() * 5
  }
}

export {
  chunkBounds,
  nodeChunk,
  edgeChunk,
  graphMetadata,
  queryResult,
  lodLevels,
  processViewportQuery
}
