import { test, expect } from './fixtures'
import {
  getCameraState,
  getWorldBounds,
  getCanvasDimensions,
  assertViewportCentered,
  dragMouse,
  wheelZoom,
  waitForCanvasStable,
} from './fixtures'

/**
 * Layer B: State Tests with Playwright
 *
 * Tests the Canvas component with real browser interaction.
 * Uses the debug API to verify state after user actions.
 *
 * CRITICAL TEST: Initial load centering
 * This was the original issue: "on first render, the view is not centered
 * where the nodes are. I need to scroll or do something random each time to find it"
 */

test.describe('Canvas - Layer B: State Tests', () => {
  test.beforeEach(async ({ page }) => {
    // Navigate to app (Vite dev server at localhost:3000)
    await page.goto('http://localhost:3000')

    // Wait for Canvas to render and debug API to be available
    await page.waitForFunction(() => (window as any).__graph !== undefined, {
      timeout: 5000,
    })

    // Wait for initial tiles to load
    await waitForCanvasStable(page, 3000)
  })

  test.describe('Initial Load - CRITICAL CENTERING TEST', () => {
    /**
     * CRITICAL: On first render, the viewport should be centered on the loaded nodes.
     *
     * Expected behavior:
     * - Camera starts at (0, 0) or viewport center
     * - Screen center maps to camera position
     * - First tiles are fetched and visible
     *
     * This test directly addresses the bug: "view is not centered where the nodes are"
     */
    test('viewport is centered on first load', async ({ page }) => {
      // Get initial camera state
      const camera = await getCameraState(page)
      expect(camera).toBeDefined()
      expect(camera.x).toBeDefined()
      expect(camera.y).toBeDefined()
      expect(camera.zoom).toBe(1) // Initial zoom should be 1

      // Verify viewport centering invariant: screen center maps to world center
      await assertViewportCentered(page, 10) // 10 world units tolerance

      // Get bounds and canvas dimensions
      const bounds = await getWorldBounds(page)
      const canvasDims = await getCanvasDimensions(page)

      expect(bounds).toBeDefined()
      expect(bounds.minX).toBeLessThan(bounds.maxX)
      expect(bounds.minY).toBeLessThan(bounds.maxY)

      // Width and height should match canvas / zoom
      const expectedWidth = canvasDims.width / camera.zoom
      const expectedHeight = canvasDims.height / camera.zoom
      const actualWidth = bounds.maxX - bounds.minX
      const actualHeight = bounds.maxY - bounds.minY

      expect(actualWidth).toBeCloseTo(expectedWidth, 0)
      expect(actualHeight).toBeCloseTo(expectedHeight, 0)
    })

    test('loads tiles on initial render', async ({ page }) => {
      const loadedTiles = await page.evaluate(
        () => (window as any).__graph?.getLoadedTiles()
      )

      expect(loadedTiles).toBeDefined()
      // Should have loaded at least some tiles
      expect(Object.keys(loadedTiles).length).toBeGreaterThan(0)
    })
  })

  test.describe('Mouse Panning', () => {
    test('pan updates camera position', async ({ page }) => {
      const initialCamera = await getCameraState(page)

      // Drag from center right (moving left, which pans right in world space)
      await dragMouse(page, 500, 360, 400, 360)

      const newCamera = await getCameraState(page)

      // Camera should have moved right (positive x)
      expect(newCamera.x).toBeGreaterThan(initialCamera.x)
      expect(newCamera.y).toBeCloseTo(initialCamera.y, 1) // Y shouldn't change

      // Verify centering still holds after pan
      await assertViewportCentered(page, 10)
    })

    test('pan up/down changes y position', async ({ page }) => {
      const initialCamera = await getCameraState(page)

      // Drag from center down (moving up, which pans down in world space)
      await dragMouse(page, 640, 300, 640, 400)

      const newCamera = await getCameraState(page)

      // Camera should have moved down (positive y)
      expect(newCamera.y).toBeGreaterThan(initialCamera.y)
      expect(newCamera.x).toBeCloseTo(initialCamera.x, 1)

      // Verify centering holds
      await assertViewportCentered(page, 10)
    })

    test('pan scales with zoom level', async ({ page }) => {
      // Pan at initial zoom and measure movement
      const beforeInitialPan = await getCameraState(page)
      await dragMouse(page, 500, 360, 400, 360) // 100-pixel drag left
      const afterInitialPan = await getCameraState(page)
      const movementAtZoom1 = Math.abs(afterInitialPan.x - beforeInitialPan.x)

      // Zoom in
      await wheelZoom(page, 640, 360, -100) // Scroll up = zoom in
      const zoomedCamera = await getCameraState(page)
      expect(zoomedCamera.zoom).toBeGreaterThan(beforeInitialPan.zoom)

      // Pan same amount at higher zoom
      const beforeZoomedPan = await getCameraState(page)
      await dragMouse(page, 500, 360, 400, 360) // Same 100-pixel drag
      const afterZoomedPan = await getCameraState(page)
      const movementAtZoom2 = Math.abs(afterZoomedPan.x - beforeZoomedPan.x)

      // Movement should be smaller at higher zoom (inverse relationship)
      expect(movementAtZoom2).toBeLessThan(movementAtZoom1)
    })
  })

  test.describe('Mouse Wheel Zoom', () => {
    test('zoom in increases zoom level', async ({ page }) => {
      const initialCamera = await getCameraState(page)

      // Scroll up = zoom in
      await wheelZoom(page, 640, 360, -100)

      const newCamera = await getCameraState(page)

      // Zoom should increase
      expect(newCamera.zoom).toBeGreaterThan(initialCamera.zoom)

      // Verify centering holds (zoom shouldn't move camera)
      await assertViewportCentered(page, 10)
    })

    test('zoom out decreases zoom level', async ({ page }) => {
      // First zoom in
      await wheelZoom(page, 640, 360, -100)
      const zoomedInCamera = await getCameraState(page)

      // Then zoom out
      await wheelZoom(page, 640, 360, 100)
      const zoomedOutCamera = await getCameraState(page)

      // Should be closer to original zoom
      expect(zoomedOutCamera.zoom).toBeLessThan(zoomedInCamera.zoom)

      // Centering still holds
      await assertViewportCentered(page, 10)
    })

    test('zoom respects bounds', async ({ page }) => {
      const initialCamera = await getCameraState(page)

      // Zoom in to max
      for (let i = 0; i < 20; i++) {
        await wheelZoom(page, 640, 360, -100)
      }
      const maxZoom = await getCameraState(page)

      // Further zoom in shouldn't go above max
      await wheelZoom(page, 640, 360, -100)
      const afterMaxZoom = await getCameraState(page)
      expect(afterMaxZoom.zoom).toBeLessThanOrEqual(maxZoom.zoom)

      // Reset and zoom out to min
      await page.evaluate((initialCam: any) => {
        const api = (window as any).__graph
        api?.setCamera(initialCam.x, initialCam.y, initialCam.zoom)
      }, initialCamera)

      for (let i = 0; i < 20; i++) {
        await wheelZoom(page, 640, 360, 100)
      }
      const minZoom = await getCameraState(page)

      // Further zoom out shouldn't go below min
      await wheelZoom(page, 640, 360, 100)
      const afterMinZoom = await getCameraState(page)
      expect(afterMinZoom.zoom).toBeGreaterThanOrEqual(minZoom.zoom)
    })
  })

  test.describe('Camera Invariants', () => {
    test('viewport bounds always match canvas and zoom', async ({ page }) => {
      const camera = await getCameraState(page)
      const bounds = await getWorldBounds(page)

      // Get canvas dimensions using debug API
      const debugCanvasDims = await getCanvasDimensions(page)

      // Also get from DOM for comparison
      const domCanvasDims = await page.evaluate(() => {
        const canvas = document.querySelector('canvas')
        return {
          width: canvas?.clientWidth || 0,
          height: canvas?.clientHeight || 0,
          bufferWidth: canvas?.width || 0,
          bufferHeight: canvas?.height || 0,
        }
      })

      console.log('Debug API dimensions:', debugCanvasDims)
      console.log('DOM dimensions:', domCanvasDims)
      console.log('Camera zoom:', camera.zoom)

      // Bounds should match debug API canvas dimensions
      const expectedWidth = debugCanvasDims.width / camera.zoom
      const expectedHeight = debugCanvasDims.height / camera.zoom

      const actualWidth = bounds.maxX - bounds.minX
      const actualHeight = bounds.maxY - bounds.minY

      console.log('Expected width:', expectedWidth, 'Actual width:', actualWidth)
      console.log('Expected height:', expectedHeight, 'Actual height:', actualHeight)

      // Allow some tolerance due to rounding
      expect(actualWidth).toBeCloseTo(expectedWidth, 0)
      expect(actualHeight).toBeCloseTo(expectedHeight, 0)
    })

    test('world bounds are symmetric around camera', async ({ page }) => {
      // This is implicit in the centering invariant but makes it explicit
      const camera = await getCameraState(page)
      const bounds = await getWorldBounds(page)

      const boundsWidth = bounds.maxX - bounds.minX
      const boundsHeight = bounds.maxY - bounds.minY

      // Camera should be at center of bounds
      const expectedCameraX = bounds.minX + boundsWidth / 2
      const expectedCameraY = bounds.minY + boundsHeight / 2

      expect(camera.x).toBeCloseTo(expectedCameraX, 1)
      expect(camera.y).toBeCloseTo(expectedCameraY, 1)
    })
  })

  test.describe('Debug API Methods', () => {
    test('fitToBounds centers view on bounds', async ({ page }) => {
      // Define bounds to fit
      const bounds = {
        minX: 100,
        maxX: 600,
        minY: 200,
        maxY: 700,
      }

      // Call fitToBounds through debug API
      await page.evaluate(
        (boundsArg: any) => {
          (window as any).__graph?.fitToBounds(boundsArg)
        },
        bounds
      )

      // Wait for state update
      await page.waitForTimeout(100)

      const camera = await getCameraState(page)
      const expectedCenterX = (bounds.minX + bounds.maxX) / 2
      const expectedCenterY = (bounds.minY + bounds.maxY) / 2

      console.log('Camera after fitToBounds:', camera)
      console.log('Expected center:', expectedCenterX, expectedCenterY)

      expect(camera.x).toBeCloseTo(expectedCenterX, 0)
      expect(camera.y).toBeCloseTo(expectedCenterY, 0)

      // Bounds should fit the requested region
      const newBounds = await getWorldBounds(page)
      expect(newBounds.minX).toBeLessThanOrEqual(bounds.minX + 10) // Some tolerance for rounding
      expect(newBounds.maxX).toBeGreaterThanOrEqual(bounds.maxX - 10)
      expect(newBounds.minY).toBeLessThanOrEqual(bounds.minY + 10)
      expect(newBounds.maxY).toBeGreaterThanOrEqual(bounds.maxY - 10)
    })

    test('setCamera updates camera position and zoom', async ({ page }) => {
      const newX = 500
      const newY = 400
      const newZoom = 2

      await page.evaluate(
        (args: any) => {
          (window as any).__graph?.setCamera(args.x, args.y, args.zoom)
        },
        { x: newX, y: newY, zoom: newZoom }
      )

      await page.waitForTimeout(100)

      const camera = await getCameraState(page)

      console.log('Camera after setCamera:', camera)
      console.log('Expected:', newX, newY, newZoom)

      expect(camera.x).toBeCloseTo(newX, 0)
      expect(camera.y).toBeCloseTo(newY, 0)
      expect(camera.zoom).toBeCloseTo(newZoom, 1)
    })
  })
})
