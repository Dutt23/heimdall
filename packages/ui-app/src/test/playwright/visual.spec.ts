import { test, expect } from './fixtures'
import { dragMouse, wheelZoom, waitForCanvasStable } from './fixtures'

/**
 * Layer C: Visual Regression Tests
 *
 * Only 3 critical snapshots to catch major visual regressions.
 * Tests are minimal because:
 * - State tests (Layer B) verify correctness
 * - Math tests (Layer A) verify calculations
 * - Visual tests just catch major regressions
 *
 * Only test critical UI states, not every interaction.
 */

test.describe('Canvas - Layer C: Visual Regression', () => {
  test.beforeEach(async ({ page }) => {
    // Navigate to app
    await page.goto('http://localhost:3000')

    // Wait for Canvas and debug API
    await page.waitForFunction(() => (window as any).__graph !== undefined, {
      timeout: 5000,
    })

    // Wait for initial render
    await waitForCanvasStable(page, 3000)
  })

  /**
   * Snapshot 1: Initial view
   * Captures the centered viewport with loaded tiles at default zoom
   */
  test('snapshot: initial view centered', async ({ page }) => {
    const canvas = page.locator('canvas').first()

    // Wait for all tiles to render
    await page.waitForTimeout(500)

    // Capture canvas content
    await expect(canvas).toHaveScreenshot('01-initial-view.png', {
      maxDiffPixels: 100,
      threshold: 0.2,
    })
  })

  /**
   * Snapshot 2: After fitToBounds
   * Verifies that fitting to a region produces correct view
   */
  test('snapshot: after fitToBounds', async ({ page }) => {
    // Fit to a specific region
    const bounds = {
      minX: 0,
      maxX: 1000,
      minY: 0,
      maxY: 1000,
    }

    await page.evaluate((b: any) => (window as any).__graph?.fitToBounds(b), bounds)

    // Wait for render
    await page.waitForTimeout(500)

    const canvas = page.locator('canvas').first()
    await expect(canvas).toHaveScreenshot('02-after-fitToBounds.png', {
      maxDiffPixels: 100,
      threshold: 0.2,
    })
  })

  /**
   * Snapshot 3: After pan and zoom
   * Verifies that panning and zooming work together
   */
  test('snapshot: after pan and zoom', async ({ page }) => {
    // Zoom in
    await wheelZoom(page, 640, 360, -100)

    // Pan
    await dragMouse(page, 600, 360, 500, 300)

    // Wait for render
    await page.waitForTimeout(500)

    const canvas = page.locator('canvas').first()
    await expect(canvas).toHaveScreenshot('03-after-pan-and-zoom.png', {
      maxDiffPixels: 100,
      threshold: 0.2,
    })
  })

  test.describe('Visual Consistency Checks', () => {
    /**
     * Check that canvas is visible and has correct dimensions
     */
    test('canvas is visible and properly sized', async ({ page }) => {
      const canvas = page.locator('canvas').first()

      // Canvas should be visible
      await expect(canvas).toBeVisible()

      // Get dimensions
      const box = await canvas.boundingBox()
      expect(box).not.toBeNull()
      expect(box!.width).toBeGreaterThan(0)
      expect(box!.height).toBeGreaterThan(0)

      // Canvas should not be tiny (minimum reasonable size)
      expect(box!.width).toBeGreaterThan(100)
      expect(box!.height).toBeGreaterThan(100)
    })

    /**
     * Verify no console errors during rendering
     */
    test('no console errors on initial load', async ({ page }) => {
      const errors: string[] = []

      page.on('console', (msg: any) => {
        if (msg.type() === 'error') {
          errors.push(msg.text())
        }
      })

      // Wait a bit for any async operations
      await page.waitForTimeout(1000)

      // Should have no console errors
      expect(errors.length).toBe(0)
    })
  })
})
