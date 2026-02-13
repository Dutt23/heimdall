/**
 * useSelection Hook - Selection State Management
 *
 * Manages selection state for graph items with support for:
 * - Single selection
 * - Multi-select (Shift+click)
 * - Rectangle selection
 * - Batch operations
 *
 * Design follows useCamera pattern with mutable ref-based state.
 */

import { useState, useCallback } from 'react'
import type { TileItem } from '@heimdall/api-contracts'

export interface UseSelectionResult {
  selectedIds: Set<string>
  isSelected: (id: string) => boolean
  select: (id: string, multi?: boolean) => void
  toggle: (id: string) => void
  selectMultiple: (ids: string[]) => void
  clearSelection: () => void
  selectRect: (items: TileItem[], x1: number, y1: number, x2: number, y2: number) => void
}

export function useSelection(): UseSelectionResult {
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set())

  const isSelected = useCallback(
    (id: string) => selectedIds.has(id),
    [selectedIds]
  )

  const select = useCallback(
    (id: string, multi: boolean = false) => {
      setSelectedIds(prev => {
        const next = new Set(prev)
        if (!multi) {
          // Single selection: clear others
          next.clear()
        }
        next.add(id)
        return next
      })
    },
    []
  )

  const toggle = useCallback(
    (id: string) => {
      setSelectedIds(prev => {
        const next = new Set(prev)
        if (next.has(id)) {
          next.delete(id)
        } else {
          next.add(id)
        }
        return next
      })
    },
    []
  )

  const selectMultiple = useCallback(
    (ids: string[]) => {
      setSelectedIds(prev => {
        const next = new Set(prev)
        for (const id of ids) {
          next.add(id)
        }
        return next
      })
    },
    []
  )

  const clearSelection = useCallback(
    () => {
      setSelectedIds(new Set())
    },
    []
  )

  const selectRect = useCallback(
    (items: TileItem[], x1: number, y1: number, x2: number, y2: number) => {
      // Normalize rectangle bounds
      const minX = Math.min(x1, x2)
      const maxX = Math.max(x1, x2)
      const minY = Math.min(y1, y2)
      const maxY = Math.max(y1, y2)

      // Find items within rectangle
      const itemsInRect: string[] = []
      for (const item of items) {
        if (
          item.x >= minX &&
          item.x <= maxX &&
          item.y >= minY &&
          item.y <= maxY
        ) {
          itemsInRect.push(item.id)
        }
      }

      // Update selection
      setSelectedIds(prev => {
        const next = new Set(prev)
        for (const id of itemsInRect) {
          next.add(id)
        }
        return next
      })
    },
    []
  )

  return {
    selectedIds,
    isSelected,
    select,
    toggle,
    selectMultiple,
    clearSelection,
    selectRect
  }
}
