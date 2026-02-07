/**
 * Debug Overlay Component
 *
 * Styling Layer: This component handles visual presentation of debug stats.
 * It receives semantic state only and contains no interaction or rendering logic.
 *
 * Architecture: See feature/style-guidance.md for layer separation principles.
 */

import React from 'react'

export interface DebugOverlayProps {
  fps: number
  zoom: number
  cameraX: number
  cameraY: number
  pointCount: number
}

export function DebugOverlay({ fps, zoom, cameraX, cameraY, pointCount }: DebugOverlayProps) {
  return (
    <div
      style={{
        position: 'absolute',
        top: 8,
        left: 8,
        background: 'rgba(0, 0, 0, 0.7)',
        padding: '4px 8px',
        borderRadius: 4,
        fontSize: 11,
        fontFamily: 'monospace',
        color: '#fff',
        lineHeight: 1.4
      }}
    >
      <div style={{ color: fps >= 55 ? '#0f0' : '#f00' }}>{fps} FPS</div>
      <div>Zoom: {zoom.toFixed(2)}x</div>
      <div>Pos: ({cameraX.toFixed(0)}, {cameraY.toFixed(0)})</div>
      <div>Points: {pointCount}</div>
    </div>
  )
}
