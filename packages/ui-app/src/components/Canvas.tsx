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

import React, { useEffect, useRef, useState, useImperativeHandle, useMemo, useCallback } from 'react'
import type { Tag } from '@heimdall/api-contracts'
import { useCamera, type Viewport } from '../hooks/useCamera'
import { useDebounce } from '../hooks/useDebounce'
import { useTileLoader } from '../hooks/useTileLoader'
import { useViewportIndex } from '../hooks/useViewportIndex'
import { useSelection } from '../hooks/useSelection'
import { useKeyboardShortcuts } from '../hooks/useKeyboardShortcuts'
import { useHistory } from '../hooks/useHistory'
import { useTagIndex } from '../hooks/useTagIndex'
import { useTagFilter, useTagFilterState } from '../hooks/useTagFilter'
import { PointRenderer, type Point } from '../renderer/PointRenderer'
import { getNodeColor, getNodeColorByPriority } from '../styling/nodeStyles'
import { DebugOverlay } from './DebugOverlay'
import { screenToWorld } from '../utils/coordinates'
import { Tooltip } from './Tooltip'
import { SelectionRectangle } from './SelectionRectangle'
import { ContextMenu, type ContextMenuItem } from './ContextMenu'
import { KeyboardReference } from './KeyboardReference'
import { SelectionToolbar } from './SelectionToolbar'
import { TagFilterPanel } from './TagFilterPanel'
import { ZoomControls } from './ZoomControls'
import { Minimap } from './Minimap'
import { calculateLoadedBounds, addBoundsPadding, calculateZoomToFit, getBoundsCenter } from '../utils/bounds'

// Helper to convert NodeColor or RGB string to RGBA tuple (normalized to 0.0-1.0)
function colorToRgba(color: string | [number, number, number, number] | undefined): [number, number, number, number] | undefined {
  if (!color) return undefined
  if (Array.isArray(color)) return color

  // Parse rgb(r, g, b) string and normalize to 0.0-1.0
  const match = color.match(/rgb\((\d+),\s*(\d+),\s*(\d+)\)/)
  if (match) {
    return [
      parseInt(match[1]) / 255,
      parseInt(match[2]) / 255,
      parseInt(match[3]) / 255,
      1.0
    ]
  }

  // Default fallback (light gray)
  return [200/255, 200/255, 200/255, 1.0]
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
  const hasAutoFittedRef = useRef(false)
  const [fps, setFps] = useState(0)
  const [pointCount, setPointCount] = useState(0)
  const { camera, pan, zoom, getViewport, reset, setZoom, focusOn } = useCamera()

  // Track latest camera state for render loop
  const cameraRef = useRef(camera)
  useEffect(() => {
    cameraRef.current = camera
  }, [camera])

  const isDraggingRef = useRef(false)
  const lastMouseRef = useRef({ x: 0, y: 0 })
  const clickStartRef = useRef<{ x: number; y: number } | null>(null)
  const inRectSelectModeRef = useRef(false)
  const selectionRectRef = useRef<{ startX: number; startY: number; endX: number; endY: number } | null>(null)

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
  const { selectedIds, isSelected, select, selectRect, clearSelection, selectMultiple } = useSelection()

  // History for undo/redo
  const { execute, undo, redo, canUndo, canRedo } = useHistory()

  // Hover/tooltip state
  const [hoveredItem, setHoveredItem] = useState<any>(null)
  const [tooltipPosition, setTooltipPosition] = useState<{ x: number; y: number } | null>(null)
  const hoverTimeoutRef = useRef<number | null>(null)

  // Context menu state
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null)

  // Keyboard reference modal state
  const [showKeyboardRef, setShowKeyboardRef] = useState(false)

  // Minimap visibility state
  const [isMinimapVisible, setIsMinimapVisible] = useState(false)

  // Rectangle selection state
  const [selectionRect, setSelectionRect] = useState<{
    startX: number
    startY: number
    endX: number
    endY: number
  } | null>(null)

  // Tag filter state
  const [isTagPanelOpen, setIsTagPanelOpen] = useState(false)
  const tagFilterState = useTagFilterState()
  const tagIndex = useTagIndex(tileItems || [])
  const filteredByTags = useTagFilter(
    visibleItems || [],
    tagFilterState.selectedTags,
    tagIndex,
    tagFilterState.filterMode
  )

  // Keep selection rect ref in sync with state (for event handler closures)
  useEffect(() => {
    selectionRectRef.current = selectionRect
  }, [selectionRect])

  // Auto-fit to loaded data on initial load
  useEffect(() => {
    if (tileItems && tileItems.length > 0 && !hasAutoFittedRef.current) {
      hasAutoFittedRef.current = true

      const bounds = calculateLoadedBounds(tileItems)
      if (bounds) {
        // Add 10% padding to keep items away from edges
        const paddedBounds = addBoundsPadding(bounds, 0.1)

        // Calculate zoom level to fit viewport
        const canvas = canvasRef.current
        if (canvas) {
          const viewportWidth = canvas.clientWidth
          const viewportHeight = canvas.clientHeight
          const newZoom = calculateZoomToFit(paddedBounds, viewportWidth, viewportHeight)
          const center = getBoundsCenter(paddedBounds)

          // Schedule updates
          setZoom(newZoom)
          Promise.resolve().then(() => {
            focusOn(center.x, center.y)
          })
        }
      }
    }
  }, [tileItems, setZoom, focusOn])

  // Helper: Calculate pan amount (10% of viewport)
  const getPanAmount = useCallback(() => {
    const viewport = getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height)
    return {
      x: viewport.width * 0.1,
      y: viewport.height * 0.1
    }
  }, [getViewport])

  // Helper: Calculate center of selection
  const getSelectionCenter = useCallback(() => {
    if (selectedIds.size === 0 || !visibleItems) return null

    const selectedItems = visibleItems.filter(item => selectedIds.has(item.id))
    if (selectedItems.length === 0) return null

    const sumX = selectedItems.reduce((sum, item) => sum + item.x, 0)
    const sumY = selectedItems.reduce((sum, item) => sum + item.y, 0)

    return {
      x: sumX / selectedItems.length,
      y: sumY / selectedItems.length
    }
  }, [selectedIds, visibleItems])

  const clearSelectionWithHistory = useCallback(() => {
    const previousSelection = new Set(selectedIds)

    execute({
      execute: () => clearSelection(),
      undo: () => selectMultiple(Array.from(previousSelection)),
      description: 'Clear selection'
    })
  }, [selectedIds, clearSelection, selectMultiple, execute])

  // Fit all loaded items in viewport
  const handleFitAll = useCallback(() => {
    if (!tileItems || tileItems.length === 0) return

    const bounds = calculateLoadedBounds(tileItems)
    if (!bounds) return

    const paddedBounds = addBoundsPadding(bounds, 0.1)

    const canvas = canvasRef.current
    if (canvas) {
      const viewportWidth = canvas.clientWidth
      const viewportHeight = canvas.clientHeight
      const newZoom = calculateZoomToFit(paddedBounds, viewportWidth, viewportHeight)
      const center = getBoundsCenter(paddedBounds)

      setZoom(newZoom)
      Promise.resolve().then(() => {
        focusOn(center.x, center.y)
      })
    }
  }, [tileItems, setZoom, focusOn])

  // Fit selected items in viewport
  const handleFitSelection = useCallback(() => {
    if (selectedIds.size === 0 || !visibleItems) return

    const selectedItems = visibleItems.filter(item => selectedIds.has(item.id))
    if (selectedItems.length === 0) return

    const bounds = calculateLoadedBounds(selectedItems)
    if (!bounds) return

    const paddedBounds = addBoundsPadding(bounds, 0.1)

    const canvas = canvasRef.current
    if (canvas) {
      const viewportWidth = canvas.clientWidth
      const viewportHeight = canvas.clientHeight
      const newZoom = calculateZoomToFit(paddedBounds, viewportWidth, viewportHeight)
      const center = getBoundsCenter(paddedBounds)

      setZoom(newZoom)
      Promise.resolve().then(() => {
        focusOn(center.x, center.y)
      })
    }
  }, [selectedIds, visibleItems, setZoom, focusOn])

  // Helper: Handle tag selection from tooltip
  const handleSelectTag = useCallback((tag: Tag) => {
    tagFilterState.toggleTag(tag)
  }, [tagFilterState])

  // Memoize keyboard shortcuts config to prevent re-registering listeners on every render
  const keyboardConfig = useMemo(() => ({
    onPanUp: () => {
      const amount = getPanAmount()
      pan(0, -amount.y)
    },
    onPanDown: () => {
      const amount = getPanAmount()
      pan(0, amount.y)
    },
    onPanLeft: () => {
      const amount = getPanAmount()
      pan(-amount.x, 0)
    },
    onPanRight: () => {
      const amount = getPanAmount()
      pan(amount.x, 0)
    },
    onZoomIn: () => {
      if (canvasDimsRef.current.width > 0 && canvasDimsRef.current.height > 0) {
        const viewport = getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height)
        if (viewport && viewport.width > 0 && viewport.height > 0) {
          zoom(1, viewport.x + viewport.width / 2, viewport.y + viewport.height / 2)
        }
      }
    },
    onZoomOut: () => {
      if (canvasDimsRef.current.width > 0 && canvasDimsRef.current.height > 0) {
        const viewport = getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height)
        if (viewport && viewport.width > 0 && viewport.height > 0) {
          zoom(-1, viewport.x + viewport.width / 2, viewport.y + viewport.height / 2)
        }
      }
    },
    onResetZoom: () => reset(),
    onDelete: () => {
      if (selectedIds.size === 0) return
      clearSelectionWithHistory()
    },
    onClearSelection: () => clearSelectionWithHistory(),
    onSelectAll: () => {
      if (!visibleItems) return
      selectMultiple(visibleItems.map(item => item.id))
    },
    onFocusSelection: () => {
      const center = getSelectionCenter()
      if (center) focusOn(center.x, center.y)
    },
    onFitSelection: () => handleFitSelection(),
    onFitAll: () => handleFitAll(),
    onUndo: () => canUndo && undo(),
    onRedo: () => canRedo && redo(),
    onShowHelp: () => setShowKeyboardRef(true),
    onToggleTagPanel: () => setIsTagPanelOpen(prev => !prev),
    onToggleMinimap: () => setIsMinimapVisible(prev => !prev)
  }), [getPanAmount, pan, zoom, reset, selectedIds, clearSelectionWithHistory, visibleItems, selectMultiple, getSelectionCenter, focusOn, handleFitSelection, handleFitAll, canUndo, undo, canRedo, redo, getViewport])

  // Keyboard shortcuts integration
  useKeyboardShortcuts(keyboardConfig)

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

      if (clientWidth === 0 || clientHeight === 0) {
        return
      }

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

      if (inRectSelectModeRef.current && selectionRectRef.current && tileItems) {
        // Complete rectangle selection
        selectRect(tileItems, selectionRectRef.current.startX, selectionRectRef.current.startY, selectionRectRef.current.endX, selectionRectRef.current.endY)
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

    const handleContextMenu = (e: MouseEvent) => {
      e.preventDefault()

      // Only show menu if items are selected
      if (selectedIds.size === 0) return

      setContextMenu({ x: e.clientX, y: e.clientY })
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
    canvas.addEventListener('contextmenu', handleContextMenu)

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
      canvas.removeEventListener('contextmenu', handleContextMenu)
      if (rendererRef.current) {
        rendererRef.current.dispose()
        rendererRef.current = null
      }
    }
  }, []) // Empty deps - only run once on mount

  // Build context menu items
  const contextMenuItems: ContextMenuItem[] = useMemo(() => {
    if (selectedIds.size === 0) return []

    return [
      {
        label: `Focus (${selectedIds.size} items)`,
        icon: '🎯',
        onClick: () => {
          const center = getSelectionCenter()
          if (center) focusOn(center.x, center.y)
        }
      },
      {
        label: 'Clear Selection',
        icon: '✖️',
        onClick: () => {
          clearSelectionWithHistory()
        }
      },
      { divider: true },
      {
        label: 'Delete',
        icon: '🗑️',
        danger: true,
        onClick: () => {
          clearSelectionWithHistory()
        }
      }
    ]
  }, [selectedIds.size, getSelectionCenter, focusOn, clearSelectionWithHistory])

  // Update points when visible items change
  // Note: Using WASM-filtered visibleItems instead of all tileItems for viewport culling
  useEffect(() => {
    if (!rendererRef.current) {
      return
    }

    if (!visibleItems || visibleItems.length === 0) {
      rendererRef.current.setPoints([])
      setPointCount(0)
      return
    }

    // Filter items based on zoom level before rendering
    // Low zoom (< 0.8): Show only PARTITION bubbles (hierarchical overview)
    // High zoom (>= 0.8): Show both PARTITION and NODE (full detail)
    const zoom = cameraRef.current.zoom
    let filteredItems = visibleItems.filter(item => {
      if (zoom < 0.8) {
        return item.kind === 'PARTITION'
      }
      return true
    })

    // Apply tag filtering if tags are selected
    // This comes after zoom filtering in the pipeline
    if (tagFilterState.selectedTags.length > 0) {
      filteredItems = filteredByTags.filter(item => {
        if (zoom < 0.8) {
          return item.kind === 'PARTITION'
        }
        return true
      })
    }

    // Convert filtered items to points with colors based on item kind and tags
    // Priority: Selection yellow > Tag color > Kind color
    // PARTITION items use partition color, NODE items can be colored by tags
    const points: Point[] = filteredItems.map(item => {
      let rawColor: string | [number, number, number, number]

      if (isSelected(item.id)) {
        rawColor = [1, 1, 0, 1] // Yellow for selected
      } else if (item.tags && item.tags.length > 0) {
        // Use tag-based coloring for items with tags
        rawColor = getNodeColorByPriority(item.kind, item.tags, false)
      } else {
        // Fall back to kind-based coloring
        rawColor = item.kind === 'PARTITION' ? 'rgb(100, 150, 255)' : getNodeColor('default')
      }

      return {
        x: item.x,
        y: item.y,
        color: colorToRgba(rawColor),
        isSelected: isSelected(item.id)
      }
    })

    rendererRef.current.setPoints(points)
    setPointCount(points.length)
  }, [visibleItems, tileItems?.length, isSelected, filteredByTags, tagFilterState.selectedTags])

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
      <TagFilterPanel
        isOpen={isTagPanelOpen}
        onClose={() => setIsTagPanelOpen(false)}
        selectedTags={tagFilterState.selectedTags}
        onSelectTag={tagFilterState.selectTag}
        onDeselectTag={tagFilterState.deselectTag}
        onToggleTag={tagFilterState.toggleTag}
        onClearFilters={tagFilterState.clearFilters}
        filterMode={tagFilterState.filterMode}
        onSetFilterMode={tagFilterState.setFilterMode}
        tagIndex={tagIndex}
      />
      <SelectionRectangle
        rect={selectionRect}
        camera={camera}
        canvasWidth={canvasDimsRef.current.width}
        canvasHeight={canvasDimsRef.current.height}
      />
      <Tooltip item={hoveredItem} position={tooltipPosition} onSelectTag={handleSelectTag} />
      <SelectionToolbar
        selectedCount={selectedIds.size}
        onClear={clearSelectionWithHistory}
        onFocus={() => {
          const center = getSelectionCenter()
          if (center) focusOn(center.x, center.y)
        }}
        onDelete={() => {
          clearSelectionWithHistory()
        }}
      />
      {/* Minimap Toggle Button */}
      <button
        onClick={() => setIsMinimapVisible(prev => !prev)}
        title="Toggle minimap (M)"
        style={{
          position: 'fixed',
          top: 20,
          right: 20,
          background: isMinimapVisible ? 'rgba(100, 181, 246, 0.2)' : 'rgba(0, 0, 0, 0.8)',
          border: isMinimapVisible ? '1px solid rgba(100, 181, 246, 0.8)' : '1px solid rgba(255, 255, 255, 0.2)',
          color: isMinimapVisible ? '#64b5f6' : '#aaa',
          padding: '6px 10px',
          borderRadius: 4,
          cursor: 'pointer',
          fontSize: 12,
          fontFamily: 'monospace',
          zIndex: 101,
          transition: 'all 0.2s ease'
        }}
      >
        🗺 Map
      </button>

      <Minimap
        viewport={getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height)}
        loadedItems={tileItems || []}
        onNavigate={(x, y) => focusOn(x, y)}
        isVisible={isMinimapVisible}
      />
      <ZoomControls
        onFitAll={handleFitAll}
        onFitSelection={handleFitSelection}
        onReset={reset}
        onZoomIn={() => {
          const viewport = getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height)
          zoom(1, viewport.x + viewport.width / 2, viewport.y + viewport.height / 2)
        }}
        onZoomOut={() => {
          const viewport = getViewport(canvasDimsRef.current.width, canvasDimsRef.current.height)
          zoom(-1, viewport.x + viewport.width / 2, viewport.y + viewport.height / 2)
        }}
        hasSelection={selectedIds.size > 0}
      />
      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          items={contextMenuItems}
          onClose={() => setContextMenu(null)}
        />
      )}
      <KeyboardReference isOpen={showKeyboardRef} onClose={() => setShowKeyboardRef(false)} />
      <DebugOverlay
        fps={fps}
        zoom={camera.zoom}
        cameraX={camera.x}
        cameraY={camera.y}
        pointCount={pointCount}
        visibleCount={visibleItems?.length || 0}
        selectedCount={selectedIds.size}
        queryTimeMs={wasmStats?.queryTimeMs}
      />
    </div>
  )
})

Canvas.displayName = 'Canvas'
