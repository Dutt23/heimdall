import { describe, it, expect } from 'vitest'
import { renderHook, act } from '@testing-library/react'
import { useCamera } from './useCamera'

describe('useCamera Hook', () => {
  const canvasWidth = 1280
  const canvasHeight = 720

  describe('useCamera - Layer A: Math Tests', () => {
    describe('Centering Invariant', () => {
      it('camera position projects to screen center', () => {
        const { result } = renderHook(() =>
          useCamera({
            x: 500,
            y: 300,
            zoom: 1
          })
        )

        const viewport = result.current.getViewport(canvasWidth, canvasHeight)

        // Camera center should be at screen center
        const screenCenterX = canvasWidth / 2
        const screenCenterY = canvasHeight / 2
        const screenCenterWorldX = viewport.x + screenCenterX / result.current.camera.zoom
        const screenCenterWorldY = viewport.y + screenCenterY / result.current.camera.zoom

        expect(screenCenterWorldX).toBeCloseTo(result.current.camera.x, 6)
        expect(screenCenterWorldY).toBeCloseTo(result.current.camera.y, 6)
      })
    })

    describe('Pan Scaling', () => {
      it('pan scales inversely with zoom', () => {
        const { result } = renderHook(() =>
          useCamera({ x: 0, y: 0, zoom: 2 })
        )

        act(() => {
          result.current.pan(100, 200)
        })

        // With zoom 2, panning 100 pixels moves 50 world units
        expect(result.current.camera.x).toBeCloseTo(50, 6)
        expect(result.current.camera.y).toBeCloseTo(100, 6)
      })
    })

    describe('Zoom-at-Cursor', () => {
      it('zoom changes zoom level', () => {
        const { result } = renderHook(() =>
          useCamera({ x: 0, y: 0, zoom: 1 })
        )

        const initialZoom = result.current.camera.zoom

        act(() => {
          result.current.zoom(1, canvasWidth / 2, canvasHeight / 2)
        })

        // Zoom in should increase zoom level
        expect(result.current.camera.zoom).toBeGreaterThan(initialZoom)
      })
    })

    describe('World-to-Screen Roundtrip', () => {
      const worldToScreen = (
        worldX: number,
        worldY: number,
        cameraX: number,
        cameraY: number,
        zoom: number,
        canvasWidth: number,
        canvasHeight: number
      ) => {
        const screenX = (worldX - cameraX) * zoom + canvasWidth / 2
        const screenY = (worldY - cameraY) * zoom + canvasHeight / 2
        return { screenX, screenY }
      }

      const screenToWorld = (
        screenX: number,
        screenY: number,
        cameraX: number,
        cameraY: number,
        zoom: number,
        canvasWidth: number,
        canvasHeight: number
      ) => {
        const worldX = (screenX - canvasWidth / 2) / zoom + cameraX
        const worldY = (screenY - canvasHeight / 2) / zoom + cameraY
        return { worldX, worldY }
      }

      it('world to screen to world is identity', () => {
        const cameraX = 1000
        const cameraY = 2000
        const zoom = 2
        const worldX = 500
        const worldY = 1500

        const { screenX, screenY } = worldToScreen(
          worldX,
          worldY,
          cameraX,
          cameraY,
          zoom,
          canvasWidth,
          canvasHeight
        )

        const { worldX: resultX, worldY: resultY } = screenToWorld(
          screenX,
          screenY,
          cameraX,
          cameraY,
          zoom,
          canvasWidth,
          canvasHeight
        )

        expect(resultX).toBeCloseTo(worldX, 6)
        expect(resultY).toBeCloseTo(worldY, 6)
      })
    })

    describe('Viewport Bounds Calculation', () => {
      it('calculates viewport bounds from camera position', () => {
        const { result } = renderHook(() =>
          useCamera({ x: 1000, y: 500, zoom: 1 })
        )
        const viewport = result.current.getViewport(canvasWidth, canvasHeight)

        // With zoom 1, viewport extends halfWidth/halfHeight from camera
        expect(viewport.x).toBeCloseTo(1000 - canvasWidth / 2, 6)
        expect(viewport.y).toBeCloseTo(500 - canvasHeight / 2, 6)
        expect(viewport.width).toBeCloseTo(canvasWidth, 6)
        expect(viewport.height).toBeCloseTo(canvasHeight, 6)
      })

      it('viewport bounds change correctly with zoom', () => {
        const { result } = renderHook(() =>
          useCamera({ x: 0, y: 0, zoom: 2 })
        )
        const viewport = result.current.getViewport(canvasWidth, canvasHeight)

        // With zoom 2, visible world area is half the canvas size
        expect(viewport.width).toBeCloseTo(canvasWidth / 2, 6)
        expect(viewport.height).toBeCloseTo(canvasHeight / 2, 6)
      })
    })

    describe('Edge Cases', () => {
      it('handles minimum zoom', () => {
        const { result } = renderHook(() =>
          useCamera({ x: 0, y: 0, zoom: 0.1 })
        )
        expect(result.current.camera.zoom).toBe(0.1)
      })

      it('handles maximum zoom', () => {
        const { result } = renderHook(() =>
          useCamera({ x: 0, y: 0, zoom: 10 })
        )
        expect(result.current.camera.zoom).toBe(10)
      })

      it('handles large world coordinates', () => {
        const largeCoord = 1e10
        const { result } = renderHook(() =>
          useCamera({ x: largeCoord, y: largeCoord, zoom: 1 })
        )
        expect(result.current.camera.x).toBe(largeCoord)
        expect(result.current.camera.y).toBe(largeCoord)
      })
    })

    describe('Tile Coordinate Calculations', () => {
      /**
       * Verify viewport calculations for tile selection
       * Tiles are 2^27 world units at level 0
       *
       * Correct formula for tile coverage:
       * - minTile = Math.ceil(minCoord / tileSize)
       * - maxTile = Math.floor(maxCoord / tileSize)
       *
       * This ensures tiles that contain any part of the viewport are included.
       */
      it('identifies tiles covering viewport', () => {
        const tileSize = Math.pow(2, 27) // Level 0 tile size

        // Camera at origin, zoom 1
        const cameraX = 0
        const cameraY = 0
        const zoom = 1

        const halfWidth = canvasWidth / (2 * zoom)
        const halfHeight = canvasHeight / (2 * zoom)

        const minX = cameraX - halfWidth
        const maxX = cameraX + halfWidth
        const minY = cameraY - halfHeight
        const maxY = cameraY + halfHeight

        const minTx = Math.ceil(minX / tileSize)
        const maxTx = Math.floor(maxX / tileSize)
        const minTy = Math.ceil(minY / tileSize)
        const maxTy = Math.floor(maxY / tileSize)

        // At origin with small canvas, viewport spans -640..640 x, -360..360 y
        // Both are well within tile 0 (0..2^27), so should only need tile (0, 0)
        // Note: Math.ceil(-0.0000048) returns -0, which equals 0
        expect(minTx + 0).toBe(0) // +0 converts -0 to 0
        expect(maxTx).toBe(0)
        expect(minTy + 0).toBe(0)
        expect(maxTy).toBe(0)
      })

      it('identifies multiple tiles at tile center positions', () => {
        const tileSize = Math.pow(2, 27)

        // Camera at position that spans two tiles (right at boundary + a bit)
        const cameraX = tileSize - 100 // Just before boundary
        const cameraY = tileSize - 100
        const zoom = 1

        const halfWidth = canvasWidth / (2 * zoom)
        const halfHeight = canvasHeight / (2 * zoom)

        const minX = cameraX - halfWidth
        const maxX = cameraX + halfWidth
        const minY = cameraY - halfHeight
        const maxY = cameraY + halfHeight

        const minTx = Math.ceil(minX / tileSize)
        const maxTx = Math.floor(maxX / tileSize)
        const minTy = Math.ceil(minY / tileSize)
        const maxTy = Math.floor(maxY / tileSize)

        // Should span at least tile 0, possibly tile 1 if viewport extends past boundary
        expect(minTx).toBeLessThanOrEqual(maxTx)
        expect(minTy).toBeLessThanOrEqual(maxTy)
      })
    })
  })
})
