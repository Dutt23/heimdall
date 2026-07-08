/**
 * Minimap Component - Visual navigation aid
 *
 * Shows:
 * - Loaded data extent (gray background)
 * - Current viewport (blue rectangle)
 * - Sampled item locations (white dots)
 * - Click to navigate
 */

import React, { useRef, useEffect, useMemo, useCallback } from 'react'
import type { TileItem } from '@heimdall/api-contracts'
import type { Viewport } from '../hooks/useCamera'
import { calculateLoadedBounds } from '../utils/bounds'
import '../styling/Minimap.css'

interface MinimapProps {
  viewport: Viewport
  loadedItems: TileItem[]
  onNavigate: (x: number, y: number) => void
  isVisible: boolean
  position?: 'top-right' | 'top-left' | 'bottom-right' | 'bottom-left'
  size?: number
}

/**
 * Sample items to render on minimap (max 500)
 * Ensures minimap renders efficiently even with 10K+ items
 */
function sampleItems(items: TileItem[], maxSamples: number): TileItem[] {
  if (items.length <= maxSamples) return items

  const step = items.length / maxSamples
  const sampled: TileItem[] = []

  for (let i = 0; i < items.length; i += step) {
    sampled.push(items[Math.floor(i)])
  }

  return sampled
}

export const Minimap: React.FC<MinimapProps> = ({
  viewport,
  loadedItems,
  onNavigate,
  isVisible,
  position = 'top-right',
  size = 200
}) => {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const [minimapPosition, setMinimapPosition] = React.useState(position)

  // Calculate bounds of loaded items
  const loadedBounds = useMemo(() => {
    return calculateLoadedBounds(loadedItems)
  }, [loadedItems])

  // Sample items for rendering
  const sampledItems = useMemo(() => {
    return sampleItems(loadedItems, 500)
  }, [loadedItems])

  // Coordinate transformations
  const transformations = useMemo(() => {
    if (!loadedBounds) return null

    const boundsWidth = loadedBounds.maxX - loadedBounds.minX
    const boundsHeight = loadedBounds.maxY - loadedBounds.minY

    // Ensure non-zero dimensions
    const actualWidth = boundsWidth === 0 ? 1 : boundsWidth
    const actualHeight = boundsHeight === 0 ? 1 : boundsHeight

    const scale = size / Math.max(actualWidth, actualHeight)

    return {
      scale,
      boundsWidth: actualWidth,
      boundsHeight: actualHeight,
      minX: loadedBounds.minX,
      minY: loadedBounds.minY
    }
  }, [loadedBounds, size])

  // Transform world coordinates to minimap pixels
  const worldToMinimap = useCallback(
    (worldX: number, worldY: number): { x: number; y: number } | null => {
      if (!transformations) return null

      const { scale, minX, minY } = transformations

      return {
        x: (worldX - minX) * scale,
        y: (worldY - minY) * scale
      }
    },
    [transformations]
  )

  // Transform minimap pixels to world coordinates
  const minimapToWorld = useCallback(
    (minimapX: number, minimapY: number): { x: number; y: number } | null => {
      if (!transformations) return null

      const { scale, minX, minY } = transformations

      return {
        x: minX + minimapX / scale,
        y: minY + minimapY / scale
      }
    },
    [transformations]
  )

  // Render minimap canvas
  useEffect(() => {
    const canvas = canvasRef.current
    if (!canvas || !loadedBounds || !transformations) return

    const ctx = canvas.getContext('2d')
    if (!ctx) return

    // Clear canvas
    ctx.fillStyle = 'rgba(30, 30, 30, 0.9)'
    ctx.fillRect(0, 0, size, size)

    // Draw loaded data extent border
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.2)'
    ctx.lineWidth = 1
    ctx.strokeRect(0, 0, size, size)

    // Draw sampled items
    ctx.fillStyle = 'rgba(200, 200, 200, 0.6)'
    for (const item of sampledItems) {
      const pos = worldToMinimap(item.x, item.y)
      if (!pos) continue

      // Draw as small circles (radius 2px)
      ctx.beginPath()
      ctx.arc(pos.x, pos.y, 2, 0, Math.PI * 2)
      ctx.fill()
    }

    // Draw viewport rectangle
    const vpTopLeft = worldToMinimap(viewport.x, viewport.y)
    const vpBottomRight = worldToMinimap(viewport.x + viewport.width, viewport.y + viewport.height)

    if (vpTopLeft && vpBottomRight) {
      const vpWidth = vpBottomRight.x - vpTopLeft.x
      const vpHeight = vpBottomRight.y - vpTopLeft.y

      // Viewport fill
      ctx.fillStyle = 'rgba(100, 181, 246, 0.1)'
      ctx.fillRect(vpTopLeft.x, vpTopLeft.y, vpWidth, vpHeight)

      // Viewport border
      ctx.strokeStyle = 'rgba(100, 181, 246, 0.8)'
      ctx.lineWidth = 2
      ctx.strokeRect(vpTopLeft.x, vpTopLeft.y, vpWidth, vpHeight)
    }
  }, [loadedBounds, transformations, viewport, sampledItems, size, worldToMinimap])

  // Handle minimap clicks
  const handleMinimapClick = useCallback(
    (e: React.MouseEvent<HTMLCanvasElement>) => {
      if (!canvasRef.current) return

      const rect = canvasRef.current.getBoundingClientRect()
      const minimapX = e.clientX - rect.left
      const minimapY = e.clientY - rect.top

      const worldPos = minimapToWorld(minimapX, minimapY)
      if (worldPos) {
        onNavigate(worldPos.x, worldPos.y)
      }
    },
    [minimapToWorld, onNavigate]
  )

  if (!isVisible || !loadedBounds) {
    return null
  }

  const containerClass = `minimap-container minimap-${minimapPosition}`

  return (
    <div className={containerClass}>
      <div className="minimap-header">
        <span className="minimap-title">Minimap</span>
        <select
          className="minimap-position-select"
          value={minimapPosition}
          onChange={(e) => {
            const newPos = e.target.value as 'top-right' | 'top-left' | 'bottom-right' | 'bottom-left'
            setMinimapPosition(newPos)
          }}
        >
          <option value="top-right">↗</option>
          <option value="top-left">↖</option>
          <option value="bottom-right">↘</option>
          <option value="bottom-left">↙</option>
        </select>
      </div>
      <canvas
        ref={canvasRef}
        className="minimap-canvas"
        width={size}
        height={size}
        onClick={handleMinimapClick}
      />
    </div>
  )
}
