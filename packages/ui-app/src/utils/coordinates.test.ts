import { describe, it, expect } from 'vitest'
import { screenToWorld, worldToScreen } from './coordinates'
import type { CameraState } from '../hooks/useCamera'

// Helper to create mock DOMRect
function mockCanvasRect(width: number, height: number, left: number = 0, top: number = 0): DOMRect {
  return {
    x: left,
    y: top,
    width,
    height,
    left,
    top,
    right: left + width,
    bottom: top + height,
    toJSON: () => ({})
  }
}

describe('coordinate utilities', () => {
  describe('screenToWorld', () => {
    it('converts center screen coordinates to center world coordinates at zoom 1x', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(400, 300, camera, canvasRect)

      expect(worldX).toBeCloseTo(0, 1)
      expect(worldY).toBeCloseTo(0, 1)
    })

    it('converts top-left screen coordinates correctly at zoom 1x', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(0, 0, camera, canvasRect)

      expect(worldX).toBeCloseTo(-400, 0)
      expect(worldY).toBeCloseTo(-300, 0)
    })

    it('converts bottom-right screen coordinates correctly at zoom 1x', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(800, 600, camera, canvasRect)

      expect(worldX).toBeCloseTo(400, 0)
      expect(worldY).toBeCloseTo(300, 0)
    })

    it('respects camera pan offset', () => {
      const camera: CameraState = { x: 100, y: 50, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(400, 300, camera, canvasRect)

      expect(worldX).toBeCloseTo(100, 1)
      expect(worldY).toBeCloseTo(50, 1)
    })

    it('respects camera zoom (zoom in)', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 2 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(400, 300, camera, canvasRect)

      // At 2x zoom, center of screen should map to smaller world area
      expect(worldX).toBeCloseTo(0, 1)
      expect(worldY).toBeCloseTo(0, 1)
    })

    it('respects camera zoom (zoom out)', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 0.5 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(400, 300, camera, canvasRect)

      // At 0.5x zoom, center of screen should map to larger world area
      expect(worldX).toBeCloseTo(0, 1)
      expect(worldY).toBeCloseTo(0, 1)
    })

    it('respects canvas offset (getBoundingClientRect position)', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600, 100, 50)

      // Screen coordinates 500, 350 = canvas coordinates 400, 300
      const [worldX, worldY] = screenToWorld(500, 350, camera, canvasRect)

      expect(worldX).toBeCloseTo(0, 1)
      expect(worldY).toBeCloseTo(0, 1)
    })

    it('combines zoom and pan correctly', () => {
      const camera: CameraState = { x: 1000, y: 500, zoom: 2 }
      const canvasRect = mockCanvasRect(800, 600)

      const [worldX, worldY] = screenToWorld(400, 300, camera, canvasRect)

      expect(worldX).toBeCloseTo(1000, 1)
      expect(worldY).toBeCloseTo(500, 1)
    })
  })

  describe('worldToScreen', () => {
    it('converts center world coordinates to center screen at zoom 1x', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [screenX, screenY] = worldToScreen(0, 0, camera, canvasRect)

      expect(screenX).toBeCloseTo(400, 1)
      expect(screenY).toBeCloseTo(300, 1)
    })

    it('converts corner world coordinates correctly at zoom 1x', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [screenX1, screenY1] = worldToScreen(-400, -300, camera, canvasRect)
      expect(screenX1).toBeCloseTo(0, 1)
      expect(screenY1).toBeCloseTo(0, 1)

      const [screenX2, screenY2] = worldToScreen(400, 300, camera, canvasRect)
      expect(screenX2).toBeCloseTo(800, 1)
      expect(screenY2).toBeCloseTo(600, 1)
    })

    it('respects camera pan', () => {
      const camera: CameraState = { x: 100, y: 50, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const [screenX, screenY] = worldToScreen(100, 50, camera, canvasRect)

      expect(screenX).toBeCloseTo(400, 1)
      expect(screenY).toBeCloseTo(300, 1)
    })

    it('respects zoom', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 2 }
      const canvasRect = mockCanvasRect(800, 600)

      const [screenX, screenY] = worldToScreen(200, 150, camera, canvasRect)

      expect(screenX).toBeCloseTo(800, 1)
      expect(screenY).toBeCloseTo(600, 1)
    })

    it('respects canvas offset', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600, 100, 50)

      const [screenX, screenY] = worldToScreen(0, 0, camera, canvasRect)

      expect(screenX).toBeCloseTo(500, 1)
      expect(screenY).toBeCloseTo(350, 1)
    })
  })

  describe('roundtrip conversions', () => {
    it('converts screen -> world -> screen identity', () => {
      const camera: CameraState = { x: 0, y: 0, zoom: 1 }
      const canvasRect = mockCanvasRect(800, 600)

      const originalScreen = [400, 300]
      const [worldX, worldY] = screenToWorld(originalScreen[0], originalScreen[1], camera, canvasRect)
      const [screenX, screenY] = worldToScreen(worldX, worldY, camera, canvasRect)

      expect(screenX).toBeCloseTo(originalScreen[0], 1)
      expect(screenY).toBeCloseTo(originalScreen[1], 1)
    })

    it('roundtrip preserves coordinates at various zoom levels', () => {
      const canvas = mockCanvasRect(800, 600)
      const testCases: CameraState[] = [
        { x: 0, y: 0, zoom: 0.5 },
        { x: 0, y: 0, zoom: 1 },
        { x: 0, y: 0, zoom: 2 },
        { x: 100, y: 50, zoom: 1 },
        { x: 1000, y: 500, zoom: 0.75 }
      ]

      for (const camera of testCases) {
        const [worldX, worldY] = screenToWorld(400, 300, camera, canvas)
        const [screenX, screenY] = worldToScreen(worldX, worldY, camera, canvas)

        expect(screenX).toBeCloseTo(400, 1)
        expect(screenY).toBeCloseTo(300, 1)
      }
    })

    it('roundtrip works at various screen positions', () => {
      const camera: CameraState = { x: 500, y: 250, zoom: 1.5 }
      const canvas = mockCanvasRect(800, 600, 50, 75)

      const testPositions = [
        [0, 0],
        [400, 300],
        [800, 600],
        [200, 150],
        [750, 450]
      ]

      for (const [clientX, clientY] of testPositions) {
        const [worldX, worldY] = screenToWorld(clientX, clientY, camera, canvas)
        const [screenX, screenY] = worldToScreen(worldX, worldY, camera, canvas)

        expect(screenX).toBeCloseTo(clientX, 0)
        expect(screenY).toBeCloseTo(clientY, 0)
      }
    })
  })
})
