/**
 * useViewportIndex Hook - WASM Spatial Index Integration
 *
 * Integrates the WASM ViewportCalculator spatial index into the React rendering pipeline:
 * 1. Initializes WASM module (async)
 * 2. Inserts loaded TileItems into spatial index with transparent ID mapping
 * 3. Queries visible items based on viewport bounds (CPU-side culling)
 * 4. Provides hit testing for interactions
 *
 * Benefits:
 * - Reduces GPU workload by only uploading visible items
 * - Enables efficient viewport-based rendering
 * - Provides foundation for interactive features (selection, tooltips)
 *
 * Architecture:
 * - Input: tileItems (TileItem[]), viewport (Viewport)
 * - Processing: WASM spatial index queries
 * - Output: visibleItems (TileItem[]), hitTest function
 */

import { useEffect, useRef, useMemo, useCallback } from 'react'
import type { TileItem, Viewport } from '@heimdall/api-contracts'
import { IdMapper } from '../utils/idMapper'

// Type definition for WASM module (loaded dynamically)
interface ViewportCalculator {
  insert_items(json: string): string  // Returns error string or empty string
  query_visible(minX: number, maxX: number, minY: number, maxY: number): string
  hit_test(x: number, y: number): string
  get_stats(): string
  update_item(id: number, x: number, y: number): string  // Returns error string or empty string
  remove_item(id: number): string  // Returns error string or empty string
  layout_reps(partitionId: number, x: number, y: number, radius: number, repIdsJson: string): string
}

// Lazy load WASM module dynamically to avoid blocking if not available
async function loadWasmModule(): Promise<{ ViewportCalculator: any } | null> {
  try {
    const module = await import('viewport-wasm')

    // Initialize WASM module before using it
    if (module.default) {
      try {
        await module.default()
      } catch (initError) {
        console.error('[useViewportIndex] WASM init function failed:', initError)
        return null
      }
    } else {
    }

    if (!module.ViewportCalculator) {
      console.error('[useViewportIndex] ViewportCalculator not exported from module')
      return null
    }

    return module
  } catch (error) {
    console.error('[useViewportIndex] Failed to load WASM module:', error)
    return null
  }
}

interface UseViewportIndexResult {
  visibleItems: TileItem[]
  hitTest: (x: number, y: number) => TileItem | null
  stats: {
    itemCount: number
    queryTimeMs: number
  } | null
  isInitialized: boolean
}

interface QueryResult {
  ids: number[]
  queryTimeMs: number
}

export function useViewportIndex(
  tileItems: TileItem[] | null,
  viewport: Viewport
): UseViewportIndexResult {
  const wasmRef = useRef<ViewportCalculator | null>(null)
  const idMapperRef = useRef<IdMapper>(new IdMapper())
  const isInitializedRef = useRef(false)
  const lastItemsHashRef = useRef<string>('')

  // Initialize WASM module (async, happens once)
  useEffect(() => {
    let mounted = true

    const initWasm = async () => {
      try {
        const wasmModule = await loadWasmModule()

        if (!mounted) {
          return
        }

        if (!wasmModule) {
          console.error('[useViewportIndex] Failed to load WASM module')
          isInitializedRef.current = false
          return
        }

        if (wasmRef.current) {
          return
        }

        wasmRef.current = new wasmModule.ViewportCalculator()
        isInitializedRef.current = true
      } catch (error) {
        console.error('[useViewportIndex] Failed to initialize WASM:', error)
        isInitializedRef.current = false
      }
    }

    initWasm()

    return () => {
      mounted = false
    }
  }, []) // Only run once on mount

  // Insert/update tile items in spatial index
  useEffect(() => {
    if (!wasmRef.current || !tileItems || tileItems.length === 0) {
      return
    }

    // Create a hash of the current items to detect changes
    const itemsHash = tileItems
      .map(item => `${item.id}:${item.x}:${item.y}`)
      .join('|')

    // Skip if items haven't changed
    if (itemsHash === lastItemsHashRef.current) {
      return
    }
    lastItemsHashRef.current = itemsHash

    try {
      // Convert TileItem[] to WASM format with ID mapping
      const wasmItems = tileItems.map(item => {
        const u64Id = idMapperRef.current.register(item.id)
        return {
          id: Number(u64Id & 0xFFFFFFFFn), // Use lower 32 bits for JSON number representation
          id_high: Number((u64Id >> 32n) & 0xFFFFFFFFn), // Store high bits separately
          x: item.x,
          y: item.y,
          radius: item.radius || 5.0,
          kind: item.kind
        }
      })

      // Insert into WASM spatial index
      const insertError = wasmRef.current.insert_items(JSON.stringify(wasmItems))
      if (insertError) {
        console.error('[useViewportIndex] WASM insert error:', insertError)
      } else {
      }
    } catch (error) {
      console.error('[useViewportIndex] Failed to insert items:', error)
    }
  }, [tileItems])

  // Query visible items based on viewport
  const visibleItems = useMemo(() => {
    if (!wasmRef.current || !tileItems || tileItems.length === 0) {
      return tileItems || []
    }

    try {
      // Calculate viewport bounds
      let minX = viewport.x
      let maxX = viewport.x + viewport.width
      let minY = viewport.y
      let maxY = viewport.y + viewport.height

      // Defensive check: ensure bounds are valid (finite, not NaN, not inverted)
      if (!Number.isFinite(minX) || !Number.isFinite(maxX) || !Number.isFinite(minY) || !Number.isFinite(maxY)) {
        console.warn('[useViewportIndex] Invalid viewport bounds (non-finite), skipping query', { minX, maxX, minY, maxY })
        return tileItems || []
      }

      // Ensure min < max (swap if needed)
      if (minX > maxX) [minX, maxX] = [maxX, minX]
      if (minY > maxY) [minY, maxY] = [maxY, minY]

      // Ensure non-zero dimensions (prevent division by zero in WASM)
      // Also clamp to reasonable bounds to avoid WASM memory issues
      const MIN_DIMENSION = 0.001
      const MAX_DIMENSION = 1000000

      if (Math.abs(maxX - minX) < MIN_DIMENSION) maxX = minX + MIN_DIMENSION
      if (Math.abs(maxY - minY) < MIN_DIMENSION) maxY = minY + MIN_DIMENSION

      // Clamp bounds to prevent extreme values
      const boundedMinX = Math.max(-MAX_DIMENSION, Math.min(MAX_DIMENSION, minX))
      const boundedMaxX = Math.max(-MAX_DIMENSION, Math.min(MAX_DIMENSION, maxX))
      const boundedMinY = Math.max(-MAX_DIMENSION, Math.min(MAX_DIMENSION, minY))
      const boundedMaxY = Math.max(-MAX_DIMENSION, Math.min(MAX_DIMENSION, maxY))

      try {
        // Query WASM index for visible items
        const queryResultJson = wasmRef.current.query_visible(boundedMinX, boundedMaxX, boundedMinY, boundedMaxY)
        const queryResult: QueryResult = JSON.parse(queryResultJson)

        if (!queryResult.ids || queryResult.ids.length === 0) {
          return []
        }

        // Reconstruct u64 IDs from split components
        const visibleU64Ids = new Set(
          queryResult.ids.map((lowBits: number) => BigInt(lowBits))
        )

        // Map u64 IDs back to TileItems
        const visible: TileItem[] = []
        for (const item of tileItems) {
          const u64Id = idMapperRef.current.getU64(item.id)
          if (u64Id && visibleU64Ids.has(u64Id & 0xFFFFFFFFn)) {
            visible.push(item)
          }
        }

        return visible
      } catch (wasmError) {
        // WASM query failed - likely memory issue during scroll
        // Fall back to returning all items to keep UI responsive
        console.warn('[useViewportIndex] WASM query failed, returning all items:', wasmError)
        return tileItems || []
      }
    } catch (error) {
      console.error('[useViewportIndex] Failed to query visible items:', error)
      return tileItems || []
    }
  }, [tileItems, viewport])

  // Hit testing for interactions
  const hitTest = useCallback(
    (x: number, y: number): TileItem | null => {
      if (!wasmRef.current || !tileItems) {
        return null
      }

      try {
        const hitResultJson = wasmRef.current.hit_test(x, y)
        const hitResult = JSON.parse(hitResultJson)

        if (!hitResult || !hitResult.id) {
          return null
        }

        // Reconstruct u64 ID
        const u64Id = BigInt(hitResult.id)

        // Find matching TileItem
        for (const item of tileItems) {
          const itemU64Id = idMapperRef.current.getU64(item.id)
          if (itemU64Id && itemU64Id === u64Id) {
            return item
          }
        }

        return null
      } catch (error) {
        console.error('[useViewportIndex] Hit test failed:', error)
        return null
      }
    },
    [tileItems]
  )

  // Get WASM statistics
  const stats = useMemo(() => {
    if (!wasmRef.current) {
      return null
    }

    try {
      const statsJson = wasmRef.current.get_stats()
      const parsed = JSON.parse(statsJson)
      return {
        itemCount: parsed.itemCount || 0,
        queryTimeMs: parsed.queryTimeMs || 0
      }
    } catch {
      return null
    }
  }, [tileItems?.length]) // Update when items change

  return {
    visibleItems,
    hitTest,
    stats,
    isInitialized: isInitializedRef.current
  }
}
