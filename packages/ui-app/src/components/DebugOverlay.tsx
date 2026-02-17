/**
 * Debug Overlay Component - Enhanced Navigation HUD
 *
 * Displays real-time debug information with collapsible sections:
 * - Performance metrics (FPS)
 * - Camera state (zoom, position, LOD mode)
 * - Viewport data statistics
 *
 * Architecture: See feature/style-guidance.md for layer separation principles.
 */

import { useState } from 'react'

export interface DebugOverlayProps {
  fps: number
  zoom: number
  cameraX: number
  cameraY: number
  pointCount: number
  visibleCount?: number
  selectedCount?: number
  queryTimeMs?: number
}

const LOD_THRESHOLD = 0.8

export function DebugOverlay({
  fps,
  zoom,
  cameraX,
  cameraY,
  pointCount,
  visibleCount = 0,
  selectedCount = 0,
  queryTimeMs = 0
}: DebugOverlayProps) {
  const [isCollapsed, setIsCollapsed] = useState(false)
  const isDetailMode = zoom >= LOD_THRESHOLD
  const lodMode = isDetailMode ? '🔍 Detail' : '📊 Overview'

  // Calculate zoom percentage for visual bar (0.1x to 10x range)
  const minZoom = 0.1
  const maxZoom = 10
  const zoomPercent = ((Math.log(zoom) - Math.log(minZoom)) / (Math.log(maxZoom) - Math.log(minZoom))) * 100

  return (
    <div
      style={{
        position: 'absolute',
        top: 8,
        left: 8,
        background: 'rgba(0, 0, 0, 0.8)',
        border: '1px solid rgba(255, 255, 255, 0.1)',
        padding: '0px',
        borderRadius: 4,
        fontSize: 11,
        fontFamily: 'monospace',
        color: '#ccc',
        lineHeight: 1.5,
        zIndex: 50
      }}
    >
      {/* Header with collapse button */}
      <div
        onClick={() => setIsCollapsed(!isCollapsed)}
        style={{
          padding: '4px 8px',
          borderBottom: '1px solid rgba(255, 255, 255, 0.05)',
          cursor: 'pointer',
          display: 'flex',
          alignItems: 'center',
          gap: '6px',
          userSelect: 'none'
        }}
      >
        <span style={{ color: '#64b5f6', fontWeight: 'bold' }}>
          {isCollapsed ? '▶' : '▼'} HUD
        </span>
      </div>

      {!isCollapsed && (
        <>
          {/* Performance section */}
          <div style={{ padding: '4px 8px', borderBottom: '1px solid rgba(255, 255, 255, 0.05)' }}>
            <div style={{ color: fps >= 55 ? '#4ade80' : '#ef4444' }}>
              ● {fps} FPS
            </div>
            {queryTimeMs > 0 && (
              <div style={{ color: queryTimeMs > 10 ? '#fbbf24' : '#4ade80' }}>
                ◆ Query: {queryTimeMs}ms
              </div>
            )}
          </div>

          {/* Zoom section with visual bar */}
          <div style={{ padding: '4px 8px', borderBottom: '1px solid rgba(255, 255, 255, 0.05)' }}>
            <div>{zoom.toFixed(2)}x {lodMode}</div>

            {/* Zoom bar with LOD threshold indicator */}
            <div
              style={{
                width: '100%',
                height: '8px',
                background: 'rgba(100, 181, 246, 0.1)',
                borderRadius: '2px',
                marginTop: '2px',
                border: '1px solid rgba(100, 181, 246, 0.2)',
                position: 'relative',
                overflow: 'hidden'
              }}
            >
              {/* Filled portion */}
              <div
                style={{
                  height: '100%',
                  width: `${zoomPercent}%`,
                  background: isDetailMode
                    ? 'rgba(100, 181, 246, 0.6)'
                    : 'rgba(100, 181, 246, 0.3)',
                  transition: 'all 0.1s ease',
                  borderRadius: '1px'
                }}
              />

              {/* LOD threshold marker */}
              <div
                style={{
                  position: 'absolute',
                  top: 0,
                  left: `${((Math.log(LOD_THRESHOLD) - Math.log(minZoom)) / (Math.log(maxZoom) - Math.log(minZoom))) * 100}%`,
                  width: '2px',
                  height: '100%',
                  background: 'rgba(255, 165, 0, 0.8)',
                  boxShadow: '0 0 2px rgba(255, 165, 0, 1)'
                }}
              />
            </div>
          </div>

          {/* Position section */}
          <div style={{ padding: '4px 8px', borderBottom: '1px solid rgba(255, 255, 255, 0.05)' }}>
            <div>Pos: ({cameraX.toFixed(0)}, {cameraY.toFixed(0)})</div>
          </div>

          {/* Data statistics */}
          <div style={{ padding: '4px 8px', borderBottom: '1px solid rgba(255, 255, 255, 0.05)' }}>
            <div>
              Items: {pointCount}
              {visibleCount > 0 && <span style={{ color: '#888' }}> | Vis: {visibleCount}</span>}
            </div>
            {selectedCount > 0 && (
              <div style={{ color: '#fbbf24' }}>Sel: {selectedCount}</div>
            )}
          </div>

          {/* Help section */}
          <div style={{ padding: '4px 8px', fontSize: '9px', color: '#666' }}>
            <div>F: Fit Sel | Shift+F: Fit All</div>
            <div>M: Minimap | T: Tags | ?: Help</div>
          </div>
        </>
      )}
    </div>
  )
}
