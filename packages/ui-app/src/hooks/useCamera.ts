import { useState, useCallback } from 'react'

export interface CameraState {
  x: number
  y: number
  zoom: number
}

export interface Viewport {
  x: number
  y: number
  width: number
  height: number
  zoom: number
}

export function useCamera(initialState?: Partial<CameraState>) {
  const [camera, setCamera] = useState<CameraState>({
    x: initialState?.x ?? 0,
    y: initialState?.y ?? 0,
    zoom: initialState?.zoom ?? 1
  })

  const pan = useCallback((dx: number, dy: number) => {
    setCamera(prev => ({
      ...prev,
      x: prev.x + dx / prev.zoom,
      y: prev.y + dy / prev.zoom
    }))
  }, [])

  const zoom = useCallback((delta: number, centerX: number, centerY: number) => {
    setCamera(prev => {
      const factor = delta > 0 ? 1.1 : 0.9
      const newZoom = Math.max(0.1, Math.min(10, prev.zoom * factor))

      // Zoom towards mouse position
      const scale = newZoom / prev.zoom
      const x = centerX - (centerX - prev.x) * scale
      const y = centerY - (centerY - prev.y) * scale

      return { x, y, zoom: newZoom }
    })
  }, [])

  const setZoom = useCallback((newZoom: number) => {
    setCamera(prev => ({
      ...prev,
      zoom: Math.max(0.1, Math.min(10, newZoom))
    }))
  }, [])

  const reset = useCallback(() => {
    setCamera({
      x: initialState?.x ?? 0,
      y: initialState?.y ?? 0,
      zoom: initialState?.zoom ?? 1
    })
  }, [initialState])

  const focusOn = useCallback((targetX: number, targetY: number) => {
    setCamera(prev => ({
      ...prev,
      x: targetX,
      y: targetY
    }))
  }, [])

  const getViewport = useCallback((width: number, height: number): Viewport => {
    const halfWidth = width / (2 * camera.zoom)
    const halfHeight = height / (2 * camera.zoom)

    return {
      x: camera.x - halfWidth,
      y: camera.y - halfHeight,
      width: width / camera.zoom,
      height: height / camera.zoom,
      zoom: camera.zoom
    }
  }, [camera])

  return {
    camera,
    pan,
    zoom,
    setZoom,
    reset,
    focusOn,
    getViewport
  }
}
