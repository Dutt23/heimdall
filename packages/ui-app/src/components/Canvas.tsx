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
import { useViewportIndex } from '../hooks/useViewportIndex'
import { useSelection } from '../hooks/useSelection'
import { PointRenderer, type Point } from '../renderer/PointRenderer'
import { getNodeColor } from '../styling/nodeStyles'
import { DebugOverlay } from './DebugOverlay'
import { screenToWorld } from '../utils/coordinates'
import { Tooltip } from './Tooltip'
import { SelectionRectangle } from './SelectionRectangle'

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
  hitTest: (x: number, y: number) => { id: string; kind: string } | null
  getWasmStats: () => { itemCount: number; queryTimeMs: number } | null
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

  // Use WASM spatial index for viewport culling
  const { visibleItems, hitTest: wasmHitTest, stats: wasmStats } = useViewportIndex(
    tileItems,
    viewport
  )

  // Selection state management
  const { selectedIds, isSelected, select, selectRect, clearSelection } = useSelection()

  // Hover/tooltip state
  const [hoveredItem, setHoveredItem] = useState<any>(null)
  const [tooltipPosition, setTooltipPosition] = useState<{ x: number; y: number } | null>(null)
  const hoverTimeoutRef = useRef<number | null>(null)

  // Rectangle selection state
  const [selectionRect, setSelectionRect] = useState<{
    startX: number
    startY: number
    endX: number
    endY: number
  } | null>(null)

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
      hitTest: (x, y) => {
        const item = wasmHitTest(x, y)
        return item ? { id: item.id, kind: item.kind } : null
      },
      getWasmStats: () => wasmStats,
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
  }, [camera, setZoom, pan, getViewport, loadedTiles, wasmHitTest, wasmStats, selectedIds, select, clearSelection])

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

    // Track click start position to distinguish from drag (5px threshold)
    const clickStartRef = useRef<{ x: number; y: number } | null>(null)
    const inRectSelectModeRef = useRef(false)

    // Mouse event handlers
    const handleMouseDown = (e: MouseEvent) => {
      clickStartRef.current = { x: e.clientX, y: e.clientY }
      isDraggingRef.current = true
      lastMouseRef.current = { x: e.clientX, y: e.clientY }

      // Check for rectangle selection mode (Cmd on Mac, Ctrl on Windows/Linux)
      if (e.metaKey || e.ctrlKey) {
        inRectSelectModeRef.current = true
        const canvasRect = canvas.getBoundingClientRect()
        const [worldX, worldY] = screenToWorld(e.clientX, e.clientY, cameraRef.current, canvasRect)
        setSelectionRect({
          startX: worldX,
          startY: worldY,
          endX: worldX,
          endY: worldY
        })
        canvas.style.cursor = 'crosshair'
      } else {
        inRectSelectModeRef.current = false
        canvas.style.cursor = 'grabbing'
      }
    }

    const handleMouseMove = (e: MouseEvent) => {
      if (!isDraggingRef.current) return

      if (inRectSelectModeRef.current) {
        // Update rectangle selection bounds
        const canvasRect = canvas.getBoundingClientRect()
        const [worldX, worldY] = screenToWorld(e.clientX, e.clientY, cameraRef.current, canvasRect)
        setSelectionRect(prev => {
          if (!prev) return null
          return {
            startX: prev.startX,
            startY: prev.startY,
            endX: worldX,
            endY: worldY
          }
        })
      } else {
        // Normal pan
        const dx = e.clientX - lastMouseRef.current.x
        const dy = e.clientY - lastMouseRef.current.y
        lastMouseRef.current = { x: e.clientX, y: e.clientY }
        pan(-dx, -dy)
      }

      // Hover tooltips during hover (not dragging)
      if (hoverTimeoutRef.current) {
        clearTimeout(hoverTimeoutRef.current)
      }
      hoverTimeoutRef.current = window.setTimeout(() => {
        if (!isDraggingRef.current && canvasRef.current && !inRectSelectModeRef.current) {
          const [worldX, worldY] = screenToWorld(e.clientX, e.clientY, cameraRef.current, canvas.getBoundingClientRect())
          const hitItem = wasmHitTest(worldX, worldY)
          setHoveredItem(hitItem)
          setTooltipPosition(hitItem ? { x: e.clientX, y: e.clientY } : null)
        }
      }, 100)
    }

    const handleMouseUp = (e: MouseEvent) => {
      isDraggingRef.current = false
      canvas.style.cursor = 'grab'

      if (inRectSelectModeRef.current && selectionRect && tileItems) {
        // Complete rectangle selection
        selectRect(tileItems, selectionRect.startX, selectionRect.startY, selectionRect.endX, selectionRect.endY)
        setSelectionRect(null)
        inRectSelectModeRef.current = false
      } else if (clickStartRef.current) {
        // Check if this was a click (mouse didn't move much)
        const dx = e.clientX - clickStartRef.current.x
        const dy = e.clientY - clickStartRef.current.y
        const dragDistance = Math.sqrt(dx * dx + dy * dy)

        if (dragDistance < 5) {
          // This is a click, not a drag
          const [worldX, worldY] = screenToWorld(e.clientX, e.clientY, cameraRef.current, canvas.getBoundingClientRect())
          const hitItem = wasmHitTest(worldX, worldY)

          if (hitItem) {
            select(hitItem.id, e.shiftKey) // Multi-select if shift is held
          } else if (!e.shiftKey) {
            clearSelection() // Clear selection on empty click
          }
        }
      }
      clickStartRef.current = null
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
    canvas.addEventListener('mouseleave', (e: Event) => {
      handleMouseUp(e as MouseEvent)
      setHoveredItem(null)
      setTooltipPosition(null)
      if (hoverTimeoutRef.current) {
        clearTimeout(hoverTimeoutRef.current)
      }
    })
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
      if (hoverTimeoutRef.current) {
        clearTimeout(hoverTimeoutRef.current)
      }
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

  // Update points when visible items change
  // Note: Using WASM-filtered visibleItems instead of all tileItems for viewport culling
  useEffect(() => {
    console.log('[Canvas] Visible items effect triggered, visibleItems.length:', visibleItems?.length || 0, 'totalItems:', tileItems?.length || 0, 'renderer exists:', !!rendererRef.current)

    if (!rendererRef.current) {
      console.warn('[Canvas] No renderer yet, skipping setPoints')
      return
    }

    if (!visibleItems || visibleItems.length === 0) {
      console.warn('[Canvas] No visible items to render')
      rendererRef.current.setPoints([])
      setPointCount(0)
      return
    }

    // Convert VISIBLE tile items to points with colors based on item kind
    // PARTITION items are colored differently from NODE items
    // This reduces GPU workload by only uploading visible items
    const points: Point[] = visibleItems.map(item => {
      const rawColor = item.kind === 'PARTITION' ? 'rgb(100, 150, 255)' : getNodeColor('default')
      return {
        x: item.x,
        y: item.y,
        color: colorToRgba(rawColor),
        isSelected: isSelected(item.id)
      }
    })

    console.log('[Canvas] Setting', points.length, 'visible items as points (culled from', tileItems?.length || 0, ')')
    rendererRef.current.setPoints(points)
    setPointCount(points.length)
  }, [visibleItems, tileItems?.length, isSelected])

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
      <SelectionRectangle
        rect={selectionRect}
        camera={camera}
        canvasWidth={canvasDimsRef.current.width}
        canvasHeight={canvasDimsRef.current.height}
      />
      <Tooltip item={hoveredItem} position={tooltipPosition} />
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
