import { useCallback, useState } from 'react'

export interface Command {
  execute: () => void
  undo: () => void
  description: string
}

export function useHistory() {
  const [history, setHistory] = useState<Command[]>([])
  const [currentIndex, setCurrentIndex] = useState(-1)

  // Max 50 commands to prevent unbounded memory growth
  const MAX_HISTORY = 50

  const execute = useCallback((command: Command) => {
    command.execute()

    // Add command to history and discard redo stack
    setHistory((prev) => {
      const newHistory = [...prev.slice(0, currentIndex + 1), command]
      // Enforce max history size
      if (newHistory.length > MAX_HISTORY) {
        newHistory.shift()
      }
      return newHistory
    })

    setCurrentIndex((prev) => {
      const newIndex = prev + 1
      return Math.min(newIndex, MAX_HISTORY - 1)
    })
  }, [currentIndex])

  const undo = useCallback(() => {
    setHistory((prev) => {
      if (currentIndex < 0 || currentIndex >= prev.length) return prev

      const command = prev[currentIndex]
      try {
        command.undo()
      } catch (e) {
        console.error('Undo failed:', e)
      }

      setCurrentIndex((idx) => Math.max(-1, idx - 1))
      return prev
    })
  }, [currentIndex])

  const redo = useCallback(() => {
    setHistory((prev) => {
      if (currentIndex >= prev.length - 1) return prev

      const nextCommand = prev[currentIndex + 1]
      try {
        nextCommand.execute()
      } catch (e) {
        console.error('Redo failed:', e)
      }

      setCurrentIndex((idx) => Math.min(prev.length - 1, idx + 1))
      return prev
    })
  }, [currentIndex])

  const canUndo = currentIndex >= 0
  const canRedo = currentIndex < history.length - 1

  return {
    execute,
    undo,
    redo,
    canUndo,
    canRedo,
    history,
    historyIndex: currentIndex
  }
}
