/**
 * TileFetcher - Fetches and caches tiles from the tile API
 * Falls back to mock data if API is unavailable
 */

import {
  TileBlob,
  TileBatchRequest,
  TileBatchResponse,
  TileCoord,
  TileBudget,
} from '@heimdall/api-contracts'
import { generateMockTiles } from './mockTileData'

interface CacheEntry {
  tile: TileBlob
  timestamp: number
}

/**
 * LRU Cache for tiles to avoid redundant API calls
 */
class TileCache {
  private cache: Map<string, CacheEntry> = new Map()
  private maxSize: number
  private ttlMs: number // Time-to-live in milliseconds

  constructor(maxSize: number = 1000, ttlMs: number = 5 * 60 * 1000) {
    this.maxSize = maxSize
    this.ttlMs = ttlMs
  }

  private key(graphId: string, viewId: string, level: number, tx: number, ty: number): string {
    return `${graphId}:${viewId}:${level}:${tx}:${ty}`
  }

  get(graphId: string, viewId: string, level: number, tx: number, ty: number): TileBlob | null {
    const k = this.key(graphId, viewId, level, tx, ty)
    const entry = this.cache.get(k)

    if (!entry) return null

    // Check if expired
    if (Date.now() - entry.timestamp > this.ttlMs) {
      this.cache.delete(k)
      return null
    }

    return entry.tile
  }

  set(graphId: string, viewId: string, level: number, tx: number, ty: number, tile: TileBlob): void {
    const k = this.key(graphId, viewId, level, tx, ty)

    // Evict oldest if at capacity
    if (this.cache.size >= this.maxSize) {
      const firstKey = this.cache.keys().next().value
      if (firstKey) this.cache.delete(firstKey)
    }

    this.cache.set(k, {
      tile,
      timestamp: Date.now(),
    })
  }

  clear(): void {
    this.cache.clear()
  }

  size(): number {
    return this.cache.size
  }
}

/**
 * TileFetcher - Manages tile fetching with caching and request deduplication
 */
export class TileFetcher {
  private apiUrl: string
  private cache: TileCache
  private inflight: Map<string, Promise<TileBlob>> = new Map()
  private useMockData: boolean = false

  constructor(apiUrl: string = 'http://localhost:4000', cacheSize: number = 1000, cacheTtlMs: number = 5 * 60 * 1000) {
    this.apiUrl = apiUrl
    this.cache = new TileCache(cacheSize, cacheTtlMs)
    // Check if we should use mock data (dev/test environment)
    // Use import.meta.env for Vite instead of process.env
    this.useMockData = (import.meta.env as any).VITE_USE_MOCK_TILES === 'true' || (typeof window !== 'undefined' && navigator.webdriver === true)
  }

  /**
   * Fetch a single tile, using cache and deduplicating inflight requests
   */
  async fetchTile(
    graphId: string,
    viewId: string,
    level: number,
    tx: number,
    ty: number,
    budget: TileBudget = { maxItemsPerTile: 1500 }
  ): Promise<TileBlob> {
    // Check cache first
    const cached = this.cache.get(graphId, viewId, level, tx, ty)
    if (cached) return cached

    // Check if already inflight
    const inflightKey = `${graphId}:${viewId}:${level}:${tx}:${ty}`
    if (this.inflight.has(inflightKey)) {
      return this.inflight.get(inflightKey)!
    }

    // Fetch and deduplicate
    const promise = this.fetchTileImpl(graphId, viewId, level, tx, ty, budget)
    this.inflight.set(inflightKey, promise)

    try {
      const tile = await promise
      this.cache.set(graphId, viewId, level, tx, ty, tile)
      return tile
    } finally {
      this.inflight.delete(inflightKey)
    }
  }

  /**
   * Fetch multiple tiles in a batch (more efficient)
   */
  async fetchTiles(
    graphId: string,
    viewId: string,
    level: number,
    coords: TileCoord[],
    budget: TileBudget = { maxItemsPerTile: 1500 }
  ): Promise<TileBlob[]> {
    // Separate cached vs uncached
    const uncached: TileCoord[] = []
    const results = new Map<string, TileBlob>()

    for (const coord of coords) {
      const key = `${coord.tx}:${coord.ty}`
      const cached = this.cache.get(graphId, viewId, level, coord.tx, coord.ty)
      if (cached) {
        results.set(key, cached)
      } else {
        uncached.push(coord)
      }
    }

    // Batch fetch uncached tiles (limit to 50 per request)
    if (uncached.length > 0) {
      const chunks = []
      for (let i = 0; i < uncached.length; i += 50) {
        chunks.push(uncached.slice(i, i + 50))
      }

      for (const chunk of chunks) {
        try {
          const tiles = await this.fetchTilesImpl(graphId, viewId, level, chunk, budget)
          for (const tile of tiles) {
            const key = `${tile.tx}:${tile.ty}`
            results.set(key, tile)
            this.cache.set(graphId, viewId, level, tile.tx, tile.ty, tile)
          }
        } catch (err) {
          console.warn('Failed to fetch tiles, falling back to mock data:', err)
          // Fall back to mock data
          const mockTiles = generateMockTiles(level, chunk)
          for (const tile of mockTiles) {
            const key = `${tile.tx}:${tile.ty}`
            results.set(key, tile)
            this.cache.set(graphId, viewId, level, tile.tx, tile.ty, tile)
          }
        }
      }
    }

    // Return in original order
    return coords.map((coord) => results.get(`${coord.tx}:${coord.ty}`)!).filter((t) => !!t)
  }

  private async fetchTileImpl(
    graphId: string,
    viewId: string,
    level: number,
    tx: number,
    ty: number,
    budget: TileBudget
  ): Promise<TileBlob> {
    if (this.useMockData) {
      return generateMockTiles(level, [{ tx, ty }])[0]
    }

    const request: TileBatchRequest = {
      graphId,
      viewId,
      level,
      tiles: [{ tx, ty }],
      budget,
    }

    const response = await fetch(`${this.apiUrl}/v1/tiles:batchGet`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(request),
    })

    if (!response.ok) {
      throw new Error(`Tile fetch failed: ${response.status} ${response.statusText}`)
    }

    const data: TileBatchResponse = await response.json()
    if (!data.tiles || data.tiles.length === 0) {
      throw new Error('No tiles in response')
    }

    return data.tiles[0]
  }

  private async fetchTilesImpl(
    graphId: string,
    viewId: string,
    level: number,
    coords: TileCoord[],
    budget: TileBudget
  ): Promise<TileBlob[]> {
    if (this.useMockData) {
      return generateMockTiles(level, coords)
    }

    const request: TileBatchRequest = {
      graphId,
      viewId,
      level,
      tiles: coords,
      budget,
    }

    const response = await fetch(`${this.apiUrl}/v1/tiles:batchGet`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(request),
    })

    if (!response.ok) {
      throw new Error(`Tiles fetch failed: ${response.status} ${response.statusText}`)
    }

    const data: TileBatchResponse = await response.json()
    return data.tiles || []
  }

  clearCache(): void {
    this.cache.clear()
  }

  getCacheSize(): number {
    return this.cache.size()
  }
}

// Export singleton instance
export const tileFetcher = new TileFetcher()
