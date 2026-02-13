/**
 * SelectionRectangle Component - Visual feedback for drag-to-select
 *
 * Renders a dashed rectangle overlay showing the current selection bounds.
 * Coordinates are in world space, so the rectangle updates as camera moves/zooms.
 */

import React from 'react'
import type { CameraState } from '../hooks/useCamera'

export interface SelectionRectangleProps {
  rect: {
    startX: number
    startY: number
    endX: number
    endY: number
  } | null
  camera: CameraState
  canvasWidth: number
  canvasHeight: number
}

export function SelectionRectangle({
  rect,
  camera,
  canvasWidth,
  canvasHeight
}: SelectionRectangleProps): React.ReactNode {
  if (!rect) return null

  // Convert world coordinates to screen coordinates
  const toScreenX = (worldX: number) => {
    const dx = worldX - camera.x
    return dx * camera.zoom + canvasWidth / 2
  }

  const toScreenY = (worldY: number) => {
    const dy = worldY - camera.y
    return dy * camera.zoom + canvasHeight / 2
  }

  const screenX1 = toScreenX(rect.startX)
  const screenY1 = toScreenY(rect.startY)
  const screenX2 = toScreenX(rect.endX)
  const screenY2 = toScreenY(rect.endY)

  const minX = Math.min(screenX1, screenX2)
  const maxX = Math.max(screenX1, screenX2)
  const minY = Math.min(screenY1, screenY2)
  const maxY = Math.max(screenY1, screenY2)

  const width = maxX - minX
  const height = maxY - minY

  return (
    <div
      style={{
        position: 'absolute',
        left: `${minX}px`,
        top: `${minY}px`,
        width: `${width}px`,
        height: `${height}px`,
        border: '2px dashed rgba(255, 255, 0, 0.8)',
        backgroundColor: 'rgba(255, 255, 0, 0.1)',
        pointerEvents: 'none',
        zIndex: 1000,
        boxSizing: 'border-box'
      }}
    />
  )
}
