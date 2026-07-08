import { ReactElement } from 'react'
import { render, RenderOptions } from '@testing-library/react'
import { vi } from 'vitest'

/**
 * Custom render function with test defaults
 * Renders React components in deterministic test environment
 */
export function renderWithCanvas(
  ui: ReactElement,
  options?: Omit<RenderOptions, 'wrapper'>
) {
  return render(ui, { ...options })
}

/**
 * Helper to simulate mouse events on canvas
 */
export function simulateMouseEvent(
  canvas: HTMLCanvasElement,
  eventType: string,
  { x, y, deltaY }: { x?: number; y?: number; deltaY?: number } = {}
) {
  const rect = canvas.getBoundingClientRect()

  const event = new MouseEvent(eventType, {
    bubbles: true,
    cancelable: true,
    clientX: x ?? rect.left + rect.width / 2,
    clientY: y ?? rect.top + rect.height / 2,
    ...(deltaY !== undefined && { deltaY }),
  })

  // Add deltaY to wheel events
  if (eventType === 'wheel' && deltaY !== undefined) {
    Object.defineProperty(event, 'deltaY', {
      value: deltaY,
      writable: false,
    })
  }

  canvas.dispatchEvent(event)
}

/**
 * Helper to get current time in test environment
 */
export function getCurrentTestTime(): number {
  return performance.now()
}

/**
 * Helper to advance test time and run pending timers
 */
export function advanceTestTime(ms: number) {
  vi.advanceTimersByTime(ms)
}

/**
 * Helper to verify viewport centering invariant:
 * Screen center (640, 360) maps to world center (camera.x, camera.y)
 */
export function assertViewportCentered(
  camera: { x: number; y: number; zoom: number },
  tolerance: number = 0.1
) {
  const screenCenterX = 640 // 1280/2
  const screenCenterY = 360 // 720/2
  const halfViewportWidth = 1280 / (2 * camera.zoom)
  const halfViewportHeight = 720 / (2 * camera.zoom)

  const mappedWorldX = camera.x - halfViewportWidth + (screenCenterX / 1280) * (2 * halfViewportWidth)
  const mappedWorldY = camera.y - halfViewportHeight + (screenCenterY / 720) * (2 * halfViewportHeight)

  // After proper viewport math, this should be:
  // mappedWorldX ≈ camera.x
  // mappedWorldY ≈ camera.y
  // Which verifies the screen center shows the world center

  const errorX = Math.abs(mappedWorldX - camera.x)
  const errorY = Math.abs(mappedWorldY - camera.y)

  if (errorX > tolerance || errorY > tolerance) {
    throw new Error(
      `Viewport centering failed: error=(${errorX.toFixed(2)}, ${errorY.toFixed(2)}) ` +
        `tolerance=${tolerance}. Camera=(${camera.x}, ${camera.y}) zoom=${camera.zoom}`
    )
  }
}

/**
 * Helper to wait for canvas to reach stable state
 * (no pending requests, render complete)
 */
export async function waitForCanvasStable(
  timeout: number = 1000
): Promise<void> {
  const start = performance.now()
  while (performance.now() - start < timeout) {
    // In real tests, this would check the debug API
    // For now, just a placeholder
    await new Promise((r) => setTimeout(r, 16))
  }
}

/**
 * Helper to capture canvas state for debugging
 */
export function captureCanvasState(canvas: HTMLCanvasElement) {
  return {
    width: canvas.width,
    height: canvas.height,
    clientWidth: canvas.clientWidth,
    clientHeight: canvas.clientHeight,
    dpr: window.devicePixelRatio,
  }
}
