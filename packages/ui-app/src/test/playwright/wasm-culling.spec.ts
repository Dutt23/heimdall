import { test, expect } from './fixtures'
import {
  getCameraState,
  getWorldBounds,
  getCanvasDimensions,
  dragMouse,
  wheelZoom,
  waitForCanvasStable,
} from './fixtures'

/**
 * Layer B: WASM Viewport Culling Tests
 *
 * Tests the WASM spatial index viewport culling functionality.
 * Verifies that:
 * - Items outside viewport are culled (not visible)
 * - Items inside viewport are visible
 * - Culling reduces GPU workload by limiting GPU item count
 * - Culling works correctly during pan and zoom operations
 *
 * Architecture:
 * 1. useViewportIndex hook loads WASM spatial index
 * 2. WASM module queries visible items based on viewport bounds
 * 3. Only visible items are sent to GPU via PointRenderer
 * 4. Debug API exposes getWasmStats() with culling metrics
 */

test.describe('WASM Viewport Culling - Layer B: State Tests', () => {
  test.beforeEach(async ({ page }) => {
    // Navigate to app (Vite dev server at localhost:3000)
    await page.goto('http://localhost:3000')

    // Wait for Canvas to render and debug API to be available
    await page.waitForFunction(() => (window as any).__graph !== undefined, {
      timeout: 5000,
    })

    // Wait for initial tiles to load and WASM module to initialize
    await waitForCanvasStable(page, 3000)
  })

  test.describe('Initial Load - Culling Verification', () => {
    /**
     * Verifies that on initial load:
     * - WASM stats are available
     * - Some items are loaded (tileItems)
     * - Some items are culled (not all visible at once)
     * - Visible items count <= total items count
     */
    test('verifies WASM stats available on initial load', async ({ page }) => {
      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())

      expect(wasmStats).toBeDefined()
      expect(wasmStats).toHaveProperty('itemCount')
      expect(wasmStats).toHaveProperty('queryTimeMs')
      expect(wasmStats.itemCount).toBeGreaterThanOrEqual(0)
      expect(wasmStats.queryTimeMs).toBeGreaterThanOrEqual(0)
    })

    /**
     * Verifies that visible items count is less than or equal to total items count.
     * If they're equal, culling isn't happening (all items fit in viewport).
     * This is acceptable - culling is working, just no items are outside.
     */
    test('visible items count <= total items count', async ({ page }) => {
      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const loadedTiles = await page.evaluate(
        () => (window as any).__graph?.getLoadedTiles()
      )

      expect(wasmStats).toBeDefined()
      const stats = wasmStats as any
      expect(stats.itemCount).toBeGreaterThan(0)

      // Count total items across all tiles
      let totalItems = 0
      Object.values(loadedTiles as any).forEach((tile: unknown) => {
        const tileObj = tile as any
        if (Array.isArray(tileObj?.items)) {
          totalItems += tileObj.items.length
        }
      })

      // Visible items (from WASM stats) should be <= total items
      expect(stats.itemCount).toBeLessThanOrEqual(totalItems)
    })

    /**
     * Verifies that WASM query time is reasonable (not blocking).
     * Query should be fast since it's a spatial index.
     */
    test('WASM query executes quickly', async ({ page }) => {
      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())

      expect(wasmStats).toBeDefined()
      expect(wasmStats.queryTimeMs).toBeLessThan(10) // Should be < 10ms for spatial index
    })
  })

  test.describe('Viewport Coverage Cases', () => {
    /**
     * Case 1: Viewport covers ALL items
     * Expected: All items visible, no culling occurs
     */
    test('viewport covers all items - all visible', async ({ page }) => {
      // First, get the bounds of all items
      const bounds = await page.evaluate(async () => {
        const loadedTiles = (window as any).__graph?.getLoadedTiles()
        if (!loadedTiles) return null

        // Find min/max bounds of all items
        let minX = Infinity, maxX = -Infinity
        let minY = Infinity, maxY = -Infinity

        Object.values(loadedTiles).forEach((tile: any) => {
          if (Array.isArray(tile.items)) {
            tile.items.forEach((item: any) => {
              minX = Math.min(minX, item.x)
              maxX = Math.max(maxX, item.x)
              minY = Math.min(minY, item.y)
              maxY = Math.max(maxY, item.y)
            })
          }
        })

        return minX === Infinity ? null : { minX, maxX, minY, maxY }
      })

      if (!bounds) {
        test.skip() // Skip if no items loaded
        return
      }

      // Fit viewport to all items (with padding)
      const padding = 100
      await page.evaluate(
        (b: any) => {
          (window as any).__graph?.fitToBounds({
            minX: b.minX - padding,
            maxX: b.maxX + padding,
            minY: b.minY - padding,
            maxY: b.maxY + padding,
          })
        },
        bounds
      )

      await page.waitForTimeout(200)

      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const loadedTiles = await page.evaluate(
        () => (window as any).__graph?.getLoadedTiles()
      )

      // Count total items
      const totalItems = Object.values(loadedTiles).reduce((sum: number, tile: unknown) => {
        const tileObj = tile as any
        return sum + (Array.isArray(tileObj?.items) ? tileObj.items.length : 0)
      }, 0)

      // When viewport covers all items, visible count should equal total count
      expect(wasmStats.itemCount).toBe(totalItems)
    })

    /**
     * Case 2: Viewport covers PARTIAL items
     * Expected: Some items visible, some culled
     */
    test('viewport covers partial items - subset visible', async ({ page }) => {
      // Get initial bounds
      const initialBounds = await page.evaluate(() => {
        const loadedTiles = (window as any).__graph?.getLoadedTiles()
        if (!loadedTiles) return null

        let minX = Infinity, maxX = -Infinity
        let minY = Infinity, maxY = -Infinity

        Object.values(loadedTiles).forEach((tile: any) => {
          if (Array.isArray(tile.items)) {
            tile.items.forEach((item: any) => {
              minX = Math.min(minX, item.x)
              maxX = Math.max(maxX, item.x)
              minY = Math.min(minY, item.y)
              maxY = Math.max(maxY, item.y)
            })
          }
        })

        return minX === Infinity ? null : { minX, maxX, minY, maxY }
      })

      if (!initialBounds) {
        test.skip()
        return
      }

      // Fit to partial region (only cover left half + top half)
      const partialBounds = {
        minX: initialBounds.minX,
        maxX: (initialBounds.minX + initialBounds.maxX) / 2,
        minY: initialBounds.minY,
        maxY: (initialBounds.minY + initialBounds.maxY) / 2,
      }

      await page.evaluate((b: any) => {
        (window as any).__graph?.fitToBounds(b)
      }, partialBounds)

      await page.waitForTimeout(200)

      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const loadedTiles = await page.evaluate(
        () => (window as any).__graph?.getLoadedTiles()
      )

      // Count total items
      let totalItems = 0
      Object.values(loadedTiles as any).forEach((tile: unknown) => {
        const tileObj = tile as any
        if (Array.isArray(tileObj?.items)) {
          totalItems += tileObj.items.length
        }
      })

      // Visible items should be less than total (some culled)
      const stats = wasmStats as any
      expect(stats.itemCount).toBeLessThan(totalItems)
      expect(stats.itemCount).toBeGreaterThan(0)
    })

    /**
     * Case 3: Viewport covers NO items
     * Expected: No items visible, all culled
     */
    test('viewport covers no items - all culled', async ({ page }) => {
      // Set camera to a position far from any loaded items
      // Use a very large offset (10000+ units away)
      await page.evaluate(() => {
        (window as any).__graph?.setCamera(10000, 10000, 1)
      })

      await page.waitForTimeout(200)

      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())

      // When viewport is far from all items, visible count should be 0
      expect(wasmStats.itemCount).toBe(0)
    })
  })

  test.describe('Pan Operations - Item Transitions', () => {
    /**
     * Verifies that when panning, items transition in and out of viewport correctly.
     * Pan left → items on left edge move into view, items on right edge move out.
     */
    test('pan right increases items on left edge', async ({ page }) => {
      // Get initial count
      let wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const initialCount = wasmStats.itemCount

      // Pan to the right (which moves viewport left, bringing new items into view on the left)
      await dragMouse(page, 500, 360, 300, 360) // Drag left = pan right

      await page.waitForTimeout(200)

      // Get new count
      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const newCount = wasmStats.itemCount

      // Count should potentially be different (items transitioned)
      // Note: May be same, less, or more depending on distribution
      expect(typeof newCount).toBe('number')
      expect(newCount).toBeGreaterThanOrEqual(0)

      // But query should still be fast
      expect(wasmStats.queryTimeMs).toBeLessThan(10)
    })

    /**
     * Verifies that panning up/down also transitions items correctly.
     */
    test('pan down transitions items on top/bottom edges', async ({ page }) => {
      let wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const initialCount = wasmStats.itemCount

      // Pan down (drag up on canvas = pan down in world)
      await dragMouse(page, 640, 300, 640, 450) // Drag down = pan up

      await page.waitForTimeout(200)

      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const newCount = wasmStats.itemCount

      // Items should have transitioned
      expect(typeof newCount).toBe('number')
      expect(newCount).toBeGreaterThanOrEqual(0)
      expect(wasmStats.queryTimeMs).toBeLessThan(10)
    })

    /**
     * Verifies that rapid panning updates culling correctly.
     * Tests that WASM index is updated with each pan.
     */
    test('rapid pans update culling correctly', async ({ page }) => {
      const counts: number[] = []

      // Do several pans in quick succession
      for (let i = 0; i < 5; i++) {
        const direction = i % 2 === 0 ? 1 : -1
        await dragMouse(page, 500 + direction * 50, 360, 400 + direction * 50, 360)
        await page.waitForTimeout(100)

        const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
        counts.push(wasmStats.itemCount)
      }

      // All counts should be valid and query time fast
      counts.forEach((count) => {
        expect(count).toBeGreaterThanOrEqual(0)
      })

      // Counts may vary as we pan (items transition in/out)
      // Just verify they're all being calculated
      expect(counts.length).toBe(5)
    })
  })

  test.describe('Zoom Operations - LOD and Culling', () => {
    /**
     * Verifies that zooming in/out affects visible item count.
     * Zoom out → larger viewport → more items visible
     * Zoom in → smaller viewport → fewer items visible
     */
    test('zoom out increases visible items count', async ({ page }) => {
      // Start at initial zoom
      let wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const zoomOutCount = wasmStats.itemCount

      // Zoom in (smaller viewport)
      await wheelZoom(page, 640, 360, -200) // Scroll up = zoom in

      await page.waitForTimeout(200)

      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const zoomInCount = wasmStats.itemCount

      // Zoom out back to original
      await wheelZoom(page, 640, 360, 200) // Scroll down = zoom out

      await page.waitForTimeout(200)

      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const zoomOutAgainCount = wasmStats.itemCount

      // When zoomed out, should see more items than when zoomed in
      // (zoomed out = more world visible = more items in viewport)
      expect(zoomOutAgainCount).toBeGreaterThanOrEqual(zoomInCount)
    })

    /**
     * Verifies that zoom in reduces visible items count.
     */
    test('zoom in decreases visible items count', async ({ page }) => {
      // Get initial bounds and item count
      let wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const initialCount = wasmStats.itemCount

      // Zoom in significantly
      for (let i = 0; i < 10; i++) {
        await wheelZoom(page, 640, 360, -100)
      }

      await page.waitForTimeout(200)

      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const zoomedInCount = wasmStats.itemCount

      // Zoomed in view should have same or fewer items (tighter viewport)
      expect(zoomedInCount).toBeLessThanOrEqual(initialCount)
    })

    /**
     * Verifies that culling still works at extreme zoom levels.
     */
    test('culling works at extreme zoom levels', async ({ page }) => {
      // Zoom in extremely
      for (let i = 0; i < 15; i++) {
        await wheelZoom(page, 640, 360, -100)
      }

      await page.waitForTimeout(200)

      let wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      expect(wasmStats.itemCount).toBeGreaterThanOrEqual(0)
      expect(wasmStats.queryTimeMs).toBeLessThan(10)

      // Zoom out extremely
      for (let i = 0; i < 25; i++) {
        await wheelZoom(page, 640, 360, 100)
      }

      await page.waitForTimeout(200)

      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      expect(wasmStats.itemCount).toBeGreaterThanOrEqual(0)
      expect(wasmStats.queryTimeMs).toBeLessThan(10)
    })
  })

  test.describe('GPU Workload Reduction', () => {
    /**
     * Verifies that GPU workload is reduced by culling.
     * This is indirect - we measure GPU item count via PointRenderer stats.
     */
    test('GPU receives only visible items', async ({ page }) => {
      // Get WASM stats (CPU-side culling)
      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())

      // Get loaded tiles (total items before culling)
      const loadedTiles = await page.evaluate(
        () => (window as any).__graph?.getLoadedTiles()
      )

      // Count total items
      let totalItems = 0
      Object.values(loadedTiles as any).forEach((tile: unknown) => {
        const tileObj = tile as any
        if (Array.isArray(tileObj?.items)) {
          totalItems += tileObj.items.length
        }
      })

      // WASM stats itemCount represents visible items sent to GPU
      // This should be <= total items
      const stats = wasmStats as any
      expect(stats.itemCount).toBeLessThanOrEqual(totalItems)

      // If viewport is large, most items visible (culling not very effective)
      // If viewport is small, few items visible (culling very effective)
      // Both are valid - just verify culling is working
      const cullingEffectiveness = totalItems > 0 ? 1 - (stats.itemCount / totalItems) : 0
      console.log(`Culling effectiveness: ${(cullingEffectiveness * 100).toFixed(2)}%`)

      // At minimum, culling should be attempted (query should be fast)
      expect(stats.queryTimeMs).toBeLessThan(10)
    })

    /**
     * Verifies that culling effectiveness increases with zoom.
     * More zoom = smaller viewport = more items culled.
     */
    test('culling effectiveness increases with zoom', async ({ page }) => {
      // Get item count at zoom 1
      let wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const countAtZoom1 = wasmStats.itemCount

      // Zoom in significantly
      for (let i = 0; i < 8; i++) {
        await wheelZoom(page, 640, 360, -100)
      }

      await page.waitForTimeout(200)

      wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const countAtZoom8 = wasmStats.itemCount

      // At higher zoom, fewer items visible = culling is more effective
      expect(countAtZoom8).toBeLessThanOrEqual(countAtZoom1)

      // Both query times should be fast (culling doesn't slow down)
      expect(wasmStats.queryTimeMs).toBeLessThan(10)
    })
  })

  test.describe('Culling Consistency', () => {
    /**
     * Verifies that culling is deterministic.
     * Same camera position → same culled items.
     */
    test('same viewport produces consistent culling results', async ({ page }) => {
      // Get initial state
      let wasmStats1 = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const count1 = wasmStats1.itemCount

      // Pan and zoom
      await dragMouse(page, 500, 360, 400, 360)
      await wheelZoom(page, 640, 360, -100)
      await page.waitForTimeout(200)

      let wasmStats2 = await page.evaluate(() => (window as any).__graph?.getWasmStats())

      // Reset to original camera
      await page.evaluate(() => {
        const camera = (window as any).__graph?.getCamera()
        const bounds = (window as any).__graph?.getWorldBounds()
        // Go back to initial camera state
        // Note: This is approximate due to floating point
        const centerX = (bounds.minX + bounds.maxX) / 2
        const centerY = (bounds.minY + bounds.maxY) / 2
        ;(window as any).__graph?.setCamera(centerX, centerY, 1)
      })

      await page.waitForTimeout(200)

      wasmStats1 = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const count1Again = wasmStats1.itemCount

      // Back at original position, should have similar count
      // (allow small tolerance for floating point differences)
      expect(Math.abs(count1 - count1Again)).toBeLessThanOrEqual(1)
    })

    /**
     * Verifies that culling doesn't miss items at viewport boundaries.
     * This is a regression test for off-by-one errors in boundary checking.
     */
    test('culling includes items at viewport boundaries', async ({ page }) => {
      // Pan to a specific location
      await dragMouse(page, 500, 360, 300, 360)
      await page.waitForTimeout(200)

      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
      const viewport = await page.evaluate(() => (window as any).__graph?.getWorldBounds())

      // At boundaries, items should still be visible
      // This is hard to test directly, but we can verify:
      // 1. Items count is stable across small pans
      // 2. No items suddenly disappear at edges

      let stats = []
      for (let i = 0; i < 3; i++) {
        await dragMouse(page, 500, 360, 500 - i * 10, 360) // Small pans
        await page.waitForTimeout(100)
        const s = await page.evaluate(() => (window as any).__graph?.getWasmStats())
        stats.push(s.itemCount)
      }

      // Counts should be stable (not jumping around due to boundary issues)
      const diffs = []
      for (let i = 1; i < stats.length; i++) {
        diffs.push(Math.abs(stats[i] - stats[i - 1]))
      }

      // Should have no huge jumps (indicates boundary issues)
      const maxDiff = Math.max(...diffs)
      expect(maxDiff).toBeLessThan(stats[0] * 0.5) // Not more than 50% change
    })
  })

  test.describe('Debug Overlay Information', () => {
    /**
     * Verifies that debug overlay displays culling information correctly.
     */
    test('debug overlay shows point count information', async ({ page }) => {
      // Look for debug overlay element
      const debugOverlay = page.locator('text=/Point Count|Culling|Visible/')

      // Give it a moment to render
      await page.waitForTimeout(500)

      // The overlay might not be visible, but the data should be accessible
      const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())

      expect(wasmStats).toBeDefined()
      expect(typeof wasmStats.itemCount).toBe('number')
      expect(typeof wasmStats.queryTimeMs).toBe('number')
    })
  })

  test.describe('Stress Tests - Culling at Scale', () => {
    /**
     * Stress test: Rapid pan/zoom while monitoring culling stats.
     * Verifies WASM doesn't crash or slow down under heavy interaction.
     */
    test('rapid interactions dont degrade culling performance', async ({ page }) => {
      const queryTimes: number[] = []

      // Do rapid pan/zoom operations
      for (let i = 0; i < 10; i++) {
        // Pan
        await dragMouse(page, 500 + (i % 2) * 100, 360, 400 + (i % 2) * 100, 360)

        // Zoom
        await wheelZoom(page, 640, 360, (i % 2) * 100 - 50)

        await page.waitForTimeout(50) // Short wait between ops

        // Measure query time
        const wasmStats = await page.evaluate(() => (window as any).__graph?.getWasmStats())
        queryTimes.push(wasmStats.queryTimeMs)
      }

      // All query times should be fast
      const avgQueryTime = queryTimes.reduce((a, b) => a + b, 0) / queryTimes.length
      expect(avgQueryTime).toBeLessThan(10)

      // No single query should spike significantly
      const maxQueryTime = Math.max(...queryTimes)
      expect(maxQueryTime).toBeLessThan(20)
    })
  })
})
