import type { Chunk, GraphSummary, ChunkCache } from './types.js'
import { MemoryChunkCache } from './cache.js'

export type { Chunk, Node, Edge, GraphSummary, ChunkCache } from './types.js'
export { MemoryChunkCache } from './cache.js'

interface ChunkFetcherOptions {
  baseUrl: string
  cache?: ChunkCache
  batchSize?: number
}

/**
 * ChunkFetcher - Client for fetching graph data chunks
 */
export class ChunkFetcher {
  private baseUrl: string
  private cache: ChunkCache
  private batchSize: number

  constructor(options: ChunkFetcherOptions) {
    this.baseUrl = options.baseUrl
    this.cache = options.cache || new MemoryChunkCache()
    this.batchSize = options.batchSize || 50
  }

  /**
   * Fetch graph summary metadata
   */
  async fetchSummary(): Promise<GraphSummary> {
    console.log('[DataClient] Fetching graph summary')
    const response = await fetch(`${this.baseUrl}/graph/summary`)

    if (!response.ok) {
      throw new Error(`Failed to fetch summary: ${response.statusText}`)
    }

    const summary = await response.json()
    console.log('[DataClient] Summary:', summary)
    return summary
  }

  /**
   * Fetch chunks by IDs (with caching)
   */
  async fetchChunks(chunkIds: string[]): Promise<Chunk[]> {
    // Separate cached and uncached chunks
    const uncachedIds: string[] = []
    const cached: Chunk[] = []

    for (const id of chunkIds) {
      const cachedChunk = this.cache.get(id)
      if (cachedChunk) {
        cached.push(cachedChunk)
      } else {
        uncachedIds.push(id)
      }
    }

    console.log(`[DataClient] Cache hits: ${cached.length}, misses: ${uncachedIds.length}`)

    if (uncachedIds.length === 0) {
      return cached
    }

    // Batch fetch uncached chunks
    const fetched = await this.fetchChunksBatch(uncachedIds)

    // Store in cache
    for (const chunk of fetched) {
      this.cache.set(chunk.id, chunk)
    }

    return [...cached, ...fetched]
  }

  /**
   * Fetch chunks in batches (respects batchSize limit)
   */
  private async fetchChunksBatch(chunkIds: string[]): Promise<Chunk[]> {
    const batches: string[][] = []

    for (let i = 0; i < chunkIds.length; i += this.batchSize) {
      batches.push(chunkIds.slice(i, i + this.batchSize))
    }

    console.log(`[DataClient] Fetching ${batches.length} batches`)

    const results = await Promise.all(
      batches.map(batch => this.fetchChunksRequest(batch))
    )

    return results.flat()
  }

  /**
   * Single fetch request for a batch of chunk IDs
   */
  private async fetchChunksRequest(chunkIds: string[]): Promise<Chunk[]> {
    console.log(`[DataClient] Requesting ${chunkIds.length} chunks`)

    const response = await fetch(`${this.baseUrl}/graph/chunks`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json'
      },
      body: JSON.stringify({ chunkIds })
    })

    if (!response.ok) {
      throw new Error(`Failed to fetch chunks: ${response.statusText}`)
    }

    const data = await response.json()
    return data.chunks || []
  }

  /**
   * Get cache instance
   */
  getCache(): ChunkCache {
    return this.cache
  }
}

export default ChunkFetcher
