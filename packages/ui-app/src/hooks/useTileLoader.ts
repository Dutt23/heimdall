/**
 * useTileLoader - React hook for viewport-driven tile loading
 * Replaces useDataLoader for tile-based architecture
 */

import { useEffect, useState, useCallback } from 'react'
import { TileBlob, TileItem } from '@heimdall/api-contracts'
import { tileFetcher } from '../services/tileFetcher'
import type { Viewport } from '../hooks/useCamera'

interface TileLoaderState {
  tiles: Map<string, TileBlob>
  items: TileItem[]
  loading: boolean
  error: string | null
  cacheSize: number
}

/**
 * Determine zoom level from camera zoom value
 * Maps camera zoom (0-?) to tile levels (0-?)
 */
function chooseLevelFromZoom(zoom: number): number {
  // Zoom 0-1 → Level 0 (coarse)
  // Zoom 1-2 → Level 1 (medium)
  // Zoom 2+ → Level 2+ (fine)
  return Math.floor(Math.log2(Math.max(1, zoom)))
}

/**
 * Calculate which tiles cover a viewport region
 */
function tilesCoveringViewport(viewport: Viewport, level: number): { tx: number; ty: number }[] {
  const tileSize = Math.pow(2, 27 + level) // Tile size in world units

  const minTx = Math.floor((viewport.x - viewport.width / 2) / tileSize)
  const maxTx = Math.floor((viewport.x + viewport.width / 2) / tileSize)
  const minTy = Math.floor((viewport.y - viewport.height / 2) / tileSize)
  const maxTy = Math.floor((viewport.y + viewport.height / 2) / tileSize)

  const tiles = []
  for (let tx = minTx; tx <= maxTx; tx++) {
    for (let ty = minTy; ty <= maxTy; ty++) {
      tiles.push({ tx, ty })
    }
  }

  return tiles
}

/**
 * Hook for loading tiles based on viewport and zoom level
 */
export function useTileLoader(viewport: Viewport, zoom: number) {
  const [state, setState] = useState<TileLoaderState>({
    tiles: new Map(),
    items: [],
    loading: false,
    error: null,
    cacheSize: 0,
  })

  const loadTiles = useCallback(async () => {
    try {
      setState((prev) => ({ ...prev, loading: true, error: null }))

      const level = chooseLevelFromZoom(zoom)
      const tiles = tilesCoveringViewport(viewport, level)

      // Fetch tiles
      const tileCoords = tiles.map((t) => ({ tx: t.tx, ty: t.ty }))
      const fetchedTiles = await tileFetcher.fetchTiles(
        'test', // Graph ID
        'byType', // View ID
        level,
        tileCoords,
        { maxItemsPerTile: 1500 }
      )

      // Update state
      const tileMap = new Map<string, TileBlob>()
      let allItems: TileItem[] = []

      for (const tile of fetchedTiles) {
        const key = `${tile.level}:${tile.tx}:${tile.ty}`
        tileMap.set(key, tile)
        allItems = allItems.concat(tile.items)
      }

      setState({
        tiles: tileMap,
        items: allItems,
        loading: false,
        error: null,
        cacheSize: tileFetcher.getCacheSize(),
      })
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : 'Unknown error'
      setState((prev) => ({
        ...prev,
        loading: false,
        error: errorMsg,
      }))
    }
  }, [viewport, zoom])

  // Reload tiles when viewport or zoom changes
  useEffect(() => {
    loadTiles()
  }, [loadTiles])

  return {
    tiles: state.tiles,
    items: state.items,
    loading: state.loading,
    error: state.error,
    cacheSize: state.cacheSize,
    reloadTiles: loadTiles,
  }
}
