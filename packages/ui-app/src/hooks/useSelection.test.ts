import { describe, it, expect } from 'vitest'
import { renderHook, act } from '@testing-library/react'
import { useSelection } from './useSelection'
import type { TileItem } from '@heimdall/api-contracts'

describe('useSelection', () => {
  it('starts with empty selection', () => {
    const { result } = renderHook(() => useSelection())
    expect(result.current.selectedIds.size).toBe(0)
  })

  it('selects a single item', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.select('item-1')
    })

    expect(result.current.selectedIds.has('item-1')).toBe(true)
    expect(result.current.isSelected('item-1')).toBe(true)
  })

  it('replaces selection when selecting without multi flag', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.select('item-1')
      result.current.select('item-2', false)
    })

    expect(result.current.selectedIds.has('item-1')).toBe(false)
    expect(result.current.selectedIds.has('item-2')).toBe(true)
    expect(result.current.selectedIds.size).toBe(1)
  })

  it('adds to selection when multi flag is true', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.select('item-1')
      result.current.select('item-2', true)
    })

    expect(result.current.selectedIds.has('item-1')).toBe(true)
    expect(result.current.selectedIds.has('item-2')).toBe(true)
    expect(result.current.selectedIds.size).toBe(2)
  })

  it('toggles selection state', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.toggle('item-1')
    })
    expect(result.current.isSelected('item-1')).toBe(true)

    act(() => {
      result.current.toggle('item-1')
    })
    expect(result.current.isSelected('item-1')).toBe(false)
  })

  it('selects multiple items at once', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.selectMultiple(['item-1', 'item-2', 'item-3'])
    })

    expect(result.current.selectedIds.size).toBe(3)
    expect(result.current.isSelected('item-1')).toBe(true)
    expect(result.current.isSelected('item-2')).toBe(true)
    expect(result.current.isSelected('item-3')).toBe(true)
  })

  it('appends to existing selection with selectMultiple', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.select('item-1')
      result.current.selectMultiple(['item-2', 'item-3'])
    })

    expect(result.current.selectedIds.size).toBe(3)
  })

  it('clears all selections', () => {
    const { result } = renderHook(() => useSelection())

    act(() => {
      result.current.selectMultiple(['item-1', 'item-2', 'item-3'])
    })
    expect(result.current.selectedIds.size).toBe(3)

    act(() => {
      result.current.clearSelection()
    })
    expect(result.current.selectedIds.size).toBe(0)
  })

  it('selects items within rectangle bounds', () => {
    const { result } = renderHook(() => useSelection())

    const items: TileItem[] = [
      { id: 'a', x: 50, y: 50, kind: 'PARTITION', radius: 5 },
      { id: 'b', x: 150, y: 150, kind: 'NODE', radius: 5 },
      { id: 'c', x: 250, y: 250, kind: 'PARTITION', radius: 5 },
      { id: 'd', x: 75, y: 75, kind: 'NODE', radius: 5 }
    ]

    // Rectangle from (0,0) to (200,200) - should select a, b, d
    act(() => {
      result.current.selectRect(items, 0, 0, 200, 200)
    })

    expect(result.current.isSelected('a')).toBe(true)
    expect(result.current.isSelected('b')).toBe(true)
    expect(result.current.isSelected('c')).toBe(false)
    expect(result.current.isSelected('d')).toBe(true)
  })

  it('handles rectangle selection with reversed coordinates', () => {
    const { result } = renderHook(() => useSelection())

    const items: TileItem[] = [
      { id: 'a', x: 50, y: 50, kind: 'PARTITION', radius: 5 },
      { id: 'b', x: 150, y: 150, kind: 'NODE', radius: 5 }
    ]

    // Rectangle specified with reversed coordinates
    act(() => {
      result.current.selectRect(items, 200, 200, 0, 0)
    })

    expect(result.current.isSelected('a')).toBe(true)
    expect(result.current.isSelected('b')).toBe(true)
  })

  it('adds to selection with selectRect (does not clear)', () => {
    const { result } = renderHook(() => useSelection())

    const items: TileItem[] = [
      { id: 'a', x: 50, y: 50, kind: 'PARTITION', radius: 5 },
      { id: 'b', x: 150, y: 150, kind: 'NODE', radius: 5 },
      { id: 'c', x: 250, y: 250, kind: 'PARTITION', radius: 5 }
    ]

    act(() => {
      result.current.select('c') // Pre-select c
      result.current.selectRect(items, 0, 0, 200, 200) // Select a, b
    })

    // Should have all three: pre-selected c + new a, b
    expect(result.current.selectedIds.size).toBe(3)
    expect(result.current.isSelected('a')).toBe(true)
    expect(result.current.isSelected('b')).toBe(true)
    expect(result.current.isSelected('c')).toBe(true)
  })

  it('handles empty rectangle', () => {
    const { result } = renderHook(() => useSelection())

    const items: TileItem[] = [
      { id: 'a', x: 50, y: 50, kind: 'PARTITION', radius: 5 }
    ]

    act(() => {
      result.current.selectRect(items, 200, 200, 300, 300) // No items in range
    })

    expect(result.current.selectedIds.size).toBe(0)
  })

  it('includes items on rectangle boundaries', () => {
    const { result } = renderHook(() => useSelection())

    const items: TileItem[] = [
      { id: 'a', x: 0, y: 0, kind: 'PARTITION', radius: 5 },
      { id: 'b', x: 100, y: 100, kind: 'NODE', radius: 5 }
    ]

    // Exact boundary rectangle
    act(() => {
      result.current.selectRect(items, 0, 0, 100, 100)
    })

    expect(result.current.isSelected('a')).toBe(true)
    expect(result.current.isSelected('b')).toBe(true)
  })
})
