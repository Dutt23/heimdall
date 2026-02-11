import { test as base, expect } from '@playwright/test'

/**
 * Custom Playwright fixtures for Canvas testing
 *
 * Provides helpers to interact with the debug API and verify state
 */

interface DebugAPI {
  getCamera: () => { x: number; y: number; zoom: number }
  getWorldBounds: () => { minX: number; maxX: number; minY: number; maxY: number }
  fitToBounds: (bounds: { minX: number; maxX: number; minY: number; maxY: number }) => void
  setCamera: (x: number, y: number, zoom: number) => void
  renderOnce: () => Promise<void>
  isStable: () => boolean
  getLoadedTiles: () => Record<string, any>
}

type TestFixtures = {
  debugAPI: DebugAPI
  page: typeof base.prototype.page
}

export const test = base.extend<TestFixtures>({
  debugAPI: async ({ page }, use) => {
    // Wait for page to load
    await page.waitForLoadState('networkidle')

    // Get debug API from window
    const debugAPI = await page.evaluate(() => (window as any).__graph)

    if (!debugAPI) {
      throw new Error(
        'Debug API not found on window.__graph. ' +
          'Make sure Canvas component is rendered and debug API is exposed.'
      )
    }

    await use(debugAPI)
  },
})

/**
 * Helper to get current camera state
 */
export async function getCameraState(page: typeof base.prototype.page) {
  return await page.evaluate(() => (window as any).__graph?.getCamera())
}

/**
 * Helper to get canvas dimensions
 */
export async function getCanvasDimensions(page: typeof base.prototype.page) {
  return await page.evaluate(() => (window as any).__graph?.getCanvasDimensions())
}

/**
 * Helper to get viewport bounds in world space
 */
export async function getWorldBounds(page: typeof base.prototype.page) {
  return await page.evaluate(() => (window as any).__graph?.getWorldBounds())
}

/**
 * Helper to verify viewport centering invariant
 *
 * Screen center should map to camera position (camera.x, camera.y)
 * Works with any canvas size by calculating from bounds
 */
export async function assertViewportCentered(
  page: typeof base.prototype.page,
  tolerance: number = 10.0 // Increased for different canvas sizes
) {
  const camera = await getCameraState(page)
  const bounds = await getWorldBounds(page)

  if (!camera || !bounds) {
    throw new Error('Failed to get camera or bounds from debug API')
  }

  // Bounds represent the visible world region
  // Their center should be camera position (viewport centering invariant)
  const screenCenterX = (bounds.minX + bounds.maxX) / 2
  const screenCenterY = (bounds.minY + bounds.maxY) / 2

  // Should be very close to camera position
  const errorX = Math.abs(screenCenterX - camera.x)
  const errorY = Math.abs(screenCenterY - camera.y)

  // Log for debugging
  console.log(`Viewport centering check:
    Camera: (${camera.x.toFixed(2)}, ${camera.y.toFixed(2)})
    Bounds center: (${screenCenterX.toFixed(2)}, ${screenCenterY.toFixed(2)})
    Error: (${errorX.toFixed(2)}, ${errorY.toFixed(2)})
    Tolerance: ${tolerance}`)

  expect(errorX).toBeLessThan(tolerance)
  expect(errorY).toBeLessThan(tolerance)
}

/**
 * Helper to simulate mouse drag (pan)
 */
export async function dragMouse(
  page: typeof base.prototype.page,
  startX: number,
  startY: number,
  endX: number,
  endY: number
) {
  const canvas = await page.locator('canvas').first()
  const box = await canvas.boundingBox()

  if (!box) {
    throw new Error('Canvas not found or not visible')
  }

  const dragStartX = box.x + startX
  const dragStartY = box.y + startY
  const dragEndX = box.x + endX
  const dragEndY = box.y + endY

  await page.mouse.move(dragStartX, dragStartY)
  await page.mouse.down()
  await page.mouse.move(dragEndX, dragEndY, { steps: 10 })
  await page.mouse.up()

  // Wait for any pending render
  await page.waitForTimeout(50)
}

/**
 * Helper to simulate mouse wheel zoom
 */
export async function wheelZoom(
  page: typeof base.prototype.page,
  x: number,
  y: number,
  deltaY: number
) {
  const canvas = await page.locator('canvas').first()
  const box = await canvas.boundingBox()

  if (!box) {
    throw new Error('Canvas not found or not visible')
  }

  const wheelX = box.x + x
  const wheelY = box.y + y

  await page.mouse.move(wheelX, wheelY)
  await page.mouse.wheel(0, deltaY)

  // Wait for render
  await page.waitForTimeout(50)
}

/**
 * Helper to wait for canvas to stabilize
 */
export async function waitForCanvasStable(
  page: typeof base.prototype.page,
  timeout: number = 2000
) {
  const startTime = Date.now()

  while (Date.now() - startTime < timeout) {
    const isStable = await page.evaluate(() => (window as any).__graph?.isStable())
    if (isStable) {
      return
    }
    await page.waitForTimeout(100)
  }

  throw new Error('Canvas did not stabilize within timeout')
}

export { expect }
