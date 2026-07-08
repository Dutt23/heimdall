import type { Chunk, ChunkCache } from './types.js'

/**
 * Simple in-memory cache for chunks
 * No eviction policy yet - will be added in Iteration 1.5
 */
export class MemoryChunkCache implements ChunkCache {
  private cache = new Map<string, Chunk>()

  get(chunkId: string): Chunk | undefined {
    return this.cache.get(chunkId)
  }

  set(chunkId: string, chunk: Chunk): void {
    this.cache.set(chunkId, chunk)
  }

  has(chunkId: string): boolean {
    return this.cache.has(chunkId)
  }

  clear(): void {
    this.cache.clear()
  }

  size(): number {
    return this.cache.size
  }
}
