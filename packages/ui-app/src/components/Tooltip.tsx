/**
 * Tooltip Component - Item Information Display
 *
 * Shows hover information about graph items:
 * - Item ID
 * - Item type (PARTITION, NODE)
 * - Position in world coordinates
 *
 * Uses ReactDOM.createPortal for positioning outside canvas.
 */

import { ReactNode } from 'react'
import ReactDOM from 'react-dom'
import type { TileItem } from '@heimdall/api-contracts'
import './Tooltip.css'

export interface TooltipProps {
  item: TileItem | null
  position: { x: number; y: number } | null
}

export function Tooltip({ item, position }: TooltipProps): ReactNode {
  if (!item || !position) return null

  return ReactDOM.createPortal(
    <div
      className="graph-tooltip"
      style={{
        position: 'fixed',
        left: `${position.x + 15}px`,
        top: `${position.y + 15}px`,
        pointerEvents: 'none',
        zIndex: 10000
      }}
    >
      <div className="tooltip-content">
        <div className="tooltip-row">
          <span className="tooltip-label">ID:</span>
          <span className="tooltip-value">{item.id}</span>
        </div>
        <div className="tooltip-row">
          <span className="tooltip-label">Type:</span>
          <span className="tooltip-value">{item.kind}</span>
        </div>
        <div className="tooltip-row">
          <span className="tooltip-label">Position:</span>
          <span className="tooltip-value">
            ({item.x.toFixed(1)}, {item.y.toFixed(1)})
          </span>
        </div>
      </div>
    </div>,
    document.body
  )
}
