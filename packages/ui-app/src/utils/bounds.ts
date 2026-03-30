/**
 * Bounds utility functions for calculating visible extent of loaded items
 */

import type { TileItem } from '@heimdall/api-contracts'

export interface Bounds {
  minX: number
  maxX: number
  minY: number
  maxY: number
}

/**
 * Calculate the bounding box of all loaded items
 * O(n) complexity over items array
 */
export function calculateLoadedBounds(items: TileItem[]): Bounds | null {
  if (items.length === 0) return null

  let minX = Infinity
  let maxX = -Infinity
  let minY = Infinity
  let maxY = -Infinity

  for (const item of items) {
    const radius = item.radius || 5
    minX = Math.min(minX, item.x - radius)
    maxX = Math.max(maxX, item.x + radius)
    minY = Math.min(minY, item.y - radius)
    maxY = Math.max(maxY, item.y + radius)
  }

  return { minX, maxX, minY, maxY }
}

/**
 * Add padding to bounds (expand by percentage)
 * Useful for auto-fit to keep items away from edges
 */
export function addBoundsPadding(bounds: Bounds, paddingRatio: number): Bounds {
  const width = bounds.maxX - bounds.minX
  const height = bounds.maxY - bounds.minY

  // Handle case where all items are at same location
  const padX = width === 0 ? 1 : width * paddingRatio
  const padY = height === 0 ? 1 : height * paddingRatio

  return {
    minX: bounds.minX - padX,
    maxX: bounds.maxX + padX,
    minY: bounds.minY - padY,
    maxY: bounds.maxY + padY
  }
}

/**
 * Calculate the center of bounds
 */
export function getBoundsCenter(bounds: Bounds): { x: number; y: number } {
  return {
    x: (bounds.minX + bounds.maxX) / 2,
    y: (bounds.minY + bounds.maxY) / 2
  }
}

/**
 * Calculate zoom level needed to fit bounds in viewport
 * Returns the zoom level that would fit the bounds with some margin
 */
export function calculateZoomToFit(
  bounds: Bounds,
  viewportWidth: number,
  viewportHeight: number
): number {
  const width = bounds.maxX - bounds.minX
  const height = bounds.maxY - bounds.minY

  // Handle case where all items are at same location
  if (width === 0 && height === 0) {
    return 1.0
  }

  const zoomX = viewportWidth / (width === 0 ? 1 : width)
  const zoomY = viewportHeight / (height === 0 ? 1 : height)
  const newZoom = Math.min(zoomX, zoomY)

  // Clamp to valid zoom range (0.1 to 10)
  return Math.max(0.1, Math.min(10, newZoom))
}
