/**
 * ZoomControls Component - Floating zoom control buttons
 *
 * Provides quick access to zoom operations:
 * - Fit All: Zoom to show all loaded data
 * - Fit Selection: Zoom to show selected items
 * - Reset: Zoom to 1.0x
 * - Zoom In/Out: Increment/decrement zoom level
 */

import React from 'react'
import './ZoomControls.css'

interface ZoomControlsProps {
  onFitAll: () => void
  onFitSelection: () => void
  onReset: () => void
  onZoomIn: () => void
  onZoomOut: () => void
  hasSelection: boolean
}

export const ZoomControls: React.FC<ZoomControlsProps> = ({
  onFitAll,
  onFitSelection,
  onReset,
  onZoomIn,
  onZoomOut,
  hasSelection
}) => {
  return (
    <div className="zoom-controls">
      <button
        className="zoom-button"
        onClick={onFitAll}
        title="Fit all loaded items (Shift+F)"
        aria-label="Fit all loaded items"
      >
        ⊡
      </button>

      <button
        className="zoom-button"
        onClick={onFitSelection}
        title="Fit selected items (F)"
        aria-label="Fit selected items"
        disabled={!hasSelection}
      >
        ⊗
      </button>

      <button
        className="zoom-button"
        onClick={onReset}
        title="Reset zoom to 1.0x (R)"
        aria-label="Reset zoom"
      >
        ◯
      </button>

      <div className="zoom-divider" />

      <button
        className="zoom-button"
        onClick={onZoomIn}
        title="Zoom in (Scroll up or +)"
        aria-label="Zoom in"
      >
        +
      </button>

      <button
        className="zoom-button"
        onClick={onZoomOut}
        title="Zoom out (Scroll down or -)"
        aria-label="Zoom out"
      >
        −
      </button>
    </div>
  )
}
