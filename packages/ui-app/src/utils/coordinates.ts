/**
 * Coordinate Utilities - Screen to World Space Conversions
 *
 * Converts between:
 * - Screen space (browser viewport pixels, origin top-left)
 * - World space (canvas coordinate system, origin center)
 *
 * Used for converting mouse events to world coordinates for hit testing.
 */

import type { CameraState } from '../hooks/useCamera'

/**
 * Convert screen coordinates to world coordinates
 *
 * @param clientX - Mouse X in viewport pixels (from MouseEvent.clientX)
 * @param clientY - Mouse Y in viewport pixels (from MouseEvent.clientY)
 * @param camera - Camera state with pan/zoom
 * @param canvasRect - Canvas bounding rect (from canvas.getBoundingClientRect())
 * @returns [worldX, worldY] in world space
 */
export function screenToWorld(
  clientX: number,
  clientY: number,
  camera: CameraState,
  canvasRect: DOMRect
): [number, number] {
  // Convert client coordinates to canvas-relative coordinates
  const canvasX = clientX - canvasRect.left
  const canvasY = clientY - canvasRect.top

  // Convert to normalized coordinates (-1 to 1)
  const normalizedX = (canvasX / canvasRect.width) * 2 - 1
  const normalizedY = (canvasY / canvasRect.height) * 2 - 1

  // Apply zoom inverse (unzoom to world scale)
  const worldX = camera.x + (normalizedX * canvasRect.width) / (2 * camera.zoom)
  const worldY = camera.y + (normalizedY * canvasRect.height) / (2 * camera.zoom)

  return [worldX, worldY]
}

/**
 * Convert world coordinates to screen coordinates
 *
 * @param worldX - World coordinate X
 * @param worldY - World coordinate Y
 * @param camera - Camera state with pan/zoom
 * @param canvasRect - Canvas bounding rect
 * @returns [screenX, screenY] in viewport pixels
 */
export function worldToScreen(
  worldX: number,
  worldY: number,
  camera: CameraState,
  canvasRect: DOMRect
): [number, number] {
  // Convert world to canvas-relative normalized coordinates
  const dx = worldX - camera.x
  const dy = worldY - camera.y

  // Apply zoom (world to screen)
  const canvasX = dx * camera.zoom + canvasRect.width / 2
  const canvasY = dy * camera.zoom + canvasRect.height / 2

  // Convert to client coordinates
  const clientX = canvasX + canvasRect.left
  const clientY = canvasY + canvasRect.top

  return [clientX, clientY]
}
