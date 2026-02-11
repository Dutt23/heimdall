/**
 * Canvas Component - Interaction Layer
 *
 * Responsibilities:
 * - Handle user input (mouse drag, wheel, touch)
 * - Emit semantic events (onViewportChange)
 * - Manage camera state
 * - Coordinate between rendering and styling layers
 *
 * Non-responsibilities:
 * - Visual styling (colors, fonts, spacing) → Styling Layer
 * - WebGL rendering logic → Rendering Layer
 * - Data fetching or processing → Data Layer
 *
 * Architecture: See feature/style-guidance.md for layer separation principles.
 */

import React, { useEffect, useRef, useState, useImperativeHandle, useMemo } from 'react'
import { useCamera, type Viewport } from '../hooks/useCamera'
import { useDebounce } from '../hooks/useDebounce'
import { useTileLoader } from '../hooks/useTileLoader'
import { PointRenderer, type Point } from '../renderer/PointRenderer'
import { getNodeColor } from '../styling/nodeStyles'
import { DebugOverlay } from './DebugOverlay'

// Helper to convert NodeColor or RGB string to RGBA tuple
function colorToRgba(color: string | [number, number, number, number] | undefined): [number, number, number, number] | undefined {
  if (!color) return undefined
  if (Array.isArray(color)) return color

  // Parse rgb(r, g, b) string
  const match = color.match(/rgb\((\d+),\s*(\d+),\s*(\d+)\)/)
  if (match) {
    return [parseInt(match[1]), parseInt(match[2]), parseInt(match[3]), 255]
  }

  // Default fallback
  return [200, 200, 200, 255]
}

interface CanvasProps {
  onViewportChange?: (viewport: Viewport) => void
}

/**
 * Debug API for testing (exposed as window.__graph)
 * Allows tests to inspect and control canvas state
 */
interface DebugAPI {
  getCamera: () => { x: number; y: number; zoom: number }
  getWorldBounds: () => { minX: number; maxX: number; minY: number; maxY: number }
  getCanvasDimensions: () => { width: number; height: number }
  fitToBounds: (bounds: { minX: number; maxX: number; minY: number; maxY: number }) => void
  setCamera: (x: number, y: number, zoom: number) => void
  renderOnce: () => Promise<void>
  isStable: () => boolean
  getLoadedTiles: () => Map<string, any>
}

export const Canvas = React.forwardRef<any, CanvasProps>(({ onViewportChange }, ref) => {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const glRef = useRef<WebGLRenderingContext | null>(null)
  const rendererRef = useRef<PointRenderer | null>(null)
  const frameIdRef = useRef<number>(0)
  const canvasDimsRef = useRef({ width: 800, height: 600, bufferWidth: 800, bufferHeight: 600 })
  const [fps, setFps] = useState(0)
  const [pointCount, setPointCount] = useState(0)
  const { camera, pan, zoom, getViewport, reset, setZoom } = useCamera()

  // Track latest camera state for render loop
  const cameraRef = useRef(camera)
  useEffect(() => {
    cameraRef.current = camera
  }, [camera])

  const isDraggingRef = useRef(false)
  const lastMouseRef = useRef({ x: 0, y: 0 })

  // Load tiles based on viewport and zoom
  // Use CSS dimensions for viewport calculation (consistent with pan)
  const viewport = useMemo(
    () => getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height),
    [] // Empty dependency - canvas dimensions set on mount
  )
  const { items: tileItems, tiles: loadedTiles } = useTileLoader(viewport, camera.zoom)

  // Expose reset method to parent
  useImperativeHandle(ref, () => ({
    resetCamera: () => reset()
  }))

  // Set up debug API for testing
  useEffect(() => {
    const debugAPI: DebugAPI = {
      getCamera: () => ({
        x: camera.x,
        y: camera.y,
        zoom: camera.zoom,
      }),
      getCanvasDimensions: () => {
        // Get the actual current canvas dimensions
        const canvas = canvasRef.current
        if (canvas) {
          return {
            width: canvas.clientWidth,
            height: canvas.clientHeight,
          }
        }
        return {
          width: canvasDimsRef.current.width,
          height: canvasDimsRef.current.height,
        }
      },
      getWorldBounds: () => {
        // Use actual current canvas dimensions
        const canvas = canvasRef.current
        const width = canvas?.clientWidth || canvasDimsRef.current.width
        const height = canvas?.clientHeight || canvasDimsRef.current.height
        
        const vp = getViewport(width, height)
        return {
          minX: vp.x,
          maxX: vp.x + vp.width,
          minY: vp.y,
          maxY: vp.y + vp.height,
        }
      },
      fitToBounds: (bounds) => {
        const width = bounds.maxX - bounds.minX
        const height = bounds.maxY - bounds.minY
        const canvas = canvasRef.current
        const canvasWidth = canvas?.clientWidth || canvasDimsRef.current.width
        const canvasHeight = canvas?.clientHeight || canvasDimsRef.current.height
        const zoomX = canvasWidth / width
        const zoomY = canvasHeight / height
        const newZoom = Math.min(zoomX, zoomY)
        const centerX = (bounds.minX + bounds.maxX) / 2
        const centerY = (bounds.minY + bounds.maxY) / 2

        // Use cameraRef to get current state for calculation
        const currentCamera = cameraRef.current
        const panDx = centerX - currentCamera.x
        const panDy = centerY - currentCamera.y

        setZoom(newZoom)
        // Schedule pan after zoom update with microtask
        Promise.resolve().then(() => {
          pan(panDx, panDy)
        })
      },
      setCamera: (x, y, newZoom) => {
        const currentCamera = cameraRef.current
        const panDx = x - currentCamera.x
        const panDy = y - currentCamera.y

        setZoom(newZoom)
        // Schedule pan after zoom update
        Promise.resolve().then(() => {
          pan(panDx, panDy)
        })
      },
      renderOnce: async () => {
        // Advance fake timers to trigger one frame
        return new Promise((resolve) => {
          setTimeout(resolve, 0)
        })
      },
      isStable: () => {
        // For now, always return true
        // In real implementation, check if any tiles are loading
        return true
      },
      getLoadedTiles: () => loadedTiles,
    }

    // Expose on window for testing
    if (typeof window !== 'undefined') {
      (window as any).__graph = debugAPI
    }

    return () => {
      if (typeof window !== 'undefined') {
        delete (window as any).__graph
      }
    }
  }, [camera, setZoom, pan, getViewport, loadedTiles])

  // Debounced viewport change notification
  const notifyViewportChange = useDebounce((viewport: Viewport) => {
    if (onViewportChange) {
      onViewportChange(viewport)
    }
  }, 100)

  useEffect(() => {
    console.log('[Canvas] Main effect triggered - initializing WebGL and renderer')
    const canvas = canvasRef.current
    if (!canvas) return

    // Initialize WebGL context
    const gl = canvas.getContext('webgl2') || canvas.getContext('webgl')
    if (!gl) {
      console.error('WebGL not supported')
      return
    }
    glRef.current = gl

    // Resize handler
    const handleResize = () => {
      const dpr = window.devicePixelRatio || 1
      const clientWidth = canvas.clientWidth
      const clientHeight = canvas.clientHeight
      
      canvas.width = clientWidth * dpr
      canvas.height = clientHeight * dpr
      
      // Track BOTH CSS and buffer dimensions
      canvasDimsRef.current = {
        width: clientWidth,      // CSS dimension (for camera/pan)
        height: clientHeight,    // CSS dimension (for camera/pan)
        bufferWidth: canvas.width,      // Buffer dimension (for WebGL)
        bufferHeight: canvas.height,    // Buffer dimension (for WebGL)
      }
      
      gl.viewport(0, 0, canvas.width, canvas.height)
    }

    handleResize()
    window.addEventListener('resize', handleResize)

    // Create renderer
    const renderer = new PointRenderer(gl)
    rendererRef.current = renderer
    console.log('[Canvas] Renderer created')

    // Mouse event handlers
    const handleMouseDown = (e: MouseEvent) => {
      isDraggingRef.current = true
      lastMouseRef.current = { x: e.clientX, y: e.clientY }
      canvas.style.cursor = 'grabbing'
    }

    const handleMouseMove = (e: MouseEvent) => {
      if (!isDraggingRef.current) return

      const dx = e.clientX - lastMouseRef.current.x
      const dy = e.clientY - lastMouseRef.current.y
      lastMouseRef.current = { x: e.clientX, y: e.clientY }

      pan(-dx, -dy)
    }

    const handleMouseUp = () => {
      isDraggingRef.current = false
      canvas.style.cursor = 'grab'
    }

    const handleWheel = (e: WheelEvent) => {
      e.preventDefault()

      const rect = canvas.getBoundingClientRect()
      const x = ((e.clientX - rect.left) / rect.width) * 2 - 1
      const y = ((e.clientY - rect.top) / rect.height) * -2 + 1

      const cam = cameraRef.current
      // Convert NDC mouse position to world space coordinates
      // Use CSS dimensions since pan is in CSS pixels
      const cssWidth = canvas.clientWidth
      const cssHeight = canvas.clientHeight
      const worldX = cam.x + (x * cssWidth) / (2 * cam.zoom)
      const worldY = cam.y + (y * cssHeight) / (2 * cam.zoom)

      zoom(e.deltaY, worldX, worldY)
    }

    canvas.style.cursor = 'grab'
    canvas.addEventListener('mousedown', handleMouseDown)
    canvas.addEventListener('mousemove', handleMouseMove)
    canvas.addEventListener('mouseup', handleMouseUp)
    canvas.addEventListener('mouseleave', handleMouseUp)
    canvas.addEventListener('wheel', handleWheel, { passive: false })

    // FPS tracking
    let frameCount = 0
    let lastTime = performance.now()

    // Render loop
    const render = () => {
      const now = performance.now()
      frameCount++

      // Update FPS every second
      if (now - lastTime >= 1000) {
        setFps(Math.round((frameCount * 1000) / (now - lastTime)))
        frameCount = 0
        lastTime = now
      }

      // Clear to dark background
      gl.clearColor(0.1, 0.1, 0.1, 1.0)
      gl.clear(gl.COLOR_BUFFER_BIT)

      // Render points (use ref for latest camera state)
      if (rendererRef.current) {
        const cam = cameraRef.current
        // Use buffer dimensions for rendering
        const bufferWidth = canvasDimsRef.current.bufferWidth
        const bufferHeight = canvasDimsRef.current.bufferHeight
        rendererRef.current.render(
          bufferWidth,
          bufferHeight,
          cam.x,
          cam.y,
          cam.zoom
        )
      }

      frameIdRef.current = requestAnimationFrame(render)
    }

    // Notify viewport changes
    const viewport = getViewport(canvas.clientWidth, canvas.clientHeight)
    notifyViewportChange(viewport)

    render()

    return () => {
      console.log('[Canvas] Cleanup - disposing renderer')
      cancelAnimationFrame(frameIdRef.current)
      window.removeEventListener('resize', handleResize)
      canvas.removeEventListener('mousedown', handleMouseDown)
      canvas.removeEventListener('mousemove', handleMouseMove)
      canvas.removeEventListener('mouseup', handleMouseUp)
      canvas.removeEventListener('mouseleave', handleMouseUp)
      canvas.removeEventListener('wheel', handleWheel)
      if (rendererRef.current) {
        rendererRef.current.dispose()
        rendererRef.current = null
      }
    }
  }, []) // Empty deps - only run once on mount

  // Update points when tile items change
  useEffect(() => {
    console.log('[Canvas] Tile items effect triggered, items.length:', tileItems?.length || 0, 'renderer exists:', !!rendererRef.current)

    if (!rendererRef.current) {
      console.warn('[Canvas] No renderer yet, skipping setPoints')
      return
    }

    if (!tileItems || tileItems.length === 0) {
      console.warn('[Canvas] No tile items loaded')
      return
    }

    // Convert tile items to points with colors based on item kind
    // PARTITION items are colored differently from NODE items
    const points: Point[] = tileItems.map(item => {
      const rawColor = item.kind === 'PARTITION' ? 'rgb(100, 150, 255)' : getNodeColor('default')
      return {
        x: item.x,
        y: item.y,
        color: colorToRgba(rawColor)
      }
    })

    console.log('[Canvas] Setting', points.length, 'tile items as points')
    rendererRef.current.setPoints(points)
    setPointCount(points.length)
  }, [tileItems])

  return (
    <div style={{ position: 'relative', width: '100%', height: '100%' }}>
      <canvas
        ref={canvasRef}
        style={{
          width: '100%',
          height: '100%',
          display: 'block'
        }}
      />
      <DebugOverlay
        fps={fps}
        zoom={camera.zoom}
        cameraX={camera.x}
        cameraY={camera.y}
        pointCount={pointCount}
      />
    </div>
  )
})

Canvas.displayName = 'Canvas'
