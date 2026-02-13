import { useEffect } from 'react'

export interface KeyboardShortcutsConfig {
  // Camera controls
  onPanUp?: () => void
  onPanDown?: () => void
  onPanLeft?: () => void
  onPanRight?: () => void
  onZoomIn?: () => void
  onZoomOut?: () => void
  onResetZoom?: () => void

  // Selection controls
  onDelete?: () => void
  onClearSelection?: () => void
  onSelectAll?: () => void
  onFocusSelection?: () => void

  // History controls
  onUndo?: () => void
  onRedo?: () => void

  // UI controls
  onShowHelp?: () => void
  onToggleTagPanel?: () => void
}

export function useKeyboardShortcuts(config: KeyboardShortcutsConfig) {
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Ignore if typing in input/textarea
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) {
        return
      }

      // Arrow keys: Pan camera
      if (e.key === 'ArrowUp' && config.onPanUp) {
        e.preventDefault()
        config.onPanUp()
      } else if (e.key === 'ArrowDown' && config.onPanDown) {
        e.preventDefault()
        config.onPanDown()
      } else if (e.key === 'ArrowLeft' && config.onPanLeft) {
        e.preventDefault()
        config.onPanLeft()
      } else if (e.key === 'ArrowRight' && config.onPanRight) {
        e.preventDefault()
        config.onPanRight()
      }
      // Zoom: +/- keys
      else if ((e.key === '=' || e.key === '+') && config.onZoomIn) {
        e.preventDefault()
        config.onZoomIn()
      } else if (e.key === '-' && config.onZoomOut) {
        e.preventDefault()
        config.onZoomOut()
      } else if (e.key === '0' && config.onResetZoom) {
        e.preventDefault()
        config.onResetZoom()
      }
      // Selection: Delete, Escape, Cmd+A, F
      else if ((e.key === 'Delete' || e.key === 'Backspace') && config.onDelete) {
        e.preventDefault()
        config.onDelete()
      } else if (e.key === 'Escape' && config.onClearSelection) {
        e.preventDefault()
        config.onClearSelection()
      } else if ((e.key === 'a' || e.key === 'A') && (e.metaKey || e.ctrlKey) && config.onSelectAll) {
        e.preventDefault()
        config.onSelectAll()
      } else if ((e.key === 'f' || e.key === 'F') && config.onFocusSelection) {
        e.preventDefault()
        config.onFocusSelection()
      }
      // History: Undo/Redo
      else if (e.key === 'z' && (e.metaKey || e.ctrlKey) && !e.shiftKey && config.onUndo) {
        e.preventDefault()
        config.onUndo()
      } else if (
        ((e.key === 'z' && (e.metaKey || e.ctrlKey) && e.shiftKey) ||
          (e.key === 'y' && e.ctrlKey)) &&
        config.onRedo
      ) {
        e.preventDefault()
        config.onRedo()
      }
      // Help: Show keyboard reference
      else if (e.key === '?' && config.onShowHelp) {
        e.preventDefault()
        config.onShowHelp()
      }
      // UI: Toggle tag panel
      else if ((e.key === 't' || e.key === 'T') && config.onToggleTagPanel) {
        e.preventDefault()
        config.onToggleTagPanel()
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [config])
}
