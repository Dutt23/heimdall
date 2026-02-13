import { Modal } from './Modal'
import '../styling/KeyboardReference.css'

interface ShortcutItem {
  keys: string[]
  description: string
}

interface ShortcutCategory {
  category: string
  items: ShortcutItem[]
}

const shortcuts: ShortcutCategory[] = [
  {
    category: 'Camera',
    items: [
      { keys: ['↑', '↓', '←', '→'], description: 'Pan camera' },
      { keys: ['+', '='], description: 'Zoom in' },
      { keys: ['-'], description: 'Zoom out' },
      { keys: ['0'], description: 'Reset zoom' }
    ]
  },
  {
    category: 'Selection',
    items: [
      { keys: ['Click'], description: 'Select item' },
      { keys: ['Shift', 'Click'], description: 'Multi-select item' },
      { keys: ['Cmd/Ctrl', 'Drag'], description: 'Rectangle select' },
      { keys: ['Cmd/Ctrl', 'A'], description: 'Select all visible' },
      { keys: ['Escape'], description: 'Clear selection' },
      { keys: ['F'], description: 'Focus on selection' }
    ]
  },
  {
    category: 'Actions',
    items: [
      { keys: ['Delete', 'Backspace'], description: 'Delete selected items' },
      { keys: ['Cmd/Ctrl', 'Z'], description: 'Undo' },
      { keys: ['Cmd/Ctrl', 'Shift', 'Z'], description: 'Redo' },
      { keys: ['Right-Click'], description: 'Context menu' }
    ]
  },
  {
    category: 'Help',
    items: [{ keys: ['?'], description: 'Show keyboard shortcuts' }]
  }
]

interface KeyboardReferenceProps {
  isOpen: boolean
  onClose: () => void
}

export function KeyboardReference({ isOpen, onClose }: KeyboardReferenceProps) {
  return (
    <Modal isOpen={isOpen} onClose={onClose} title="Keyboard Shortcuts">
      <div className="shortcuts-grid">
        {shortcuts.map((category) => (
          <div key={category.category} className="shortcut-category">
            <h3>{category.category}</h3>
            {category.items.map((item, i) => (
              <div key={i} className="shortcut-row">
                <div className="shortcut-keys">
                  {item.keys.map((key) => (
                    <kbd key={key}>{key}</kbd>
                  ))}
                </div>
                <div className="shortcut-description">{item.description}</div>
              </div>
            ))}
          </div>
        ))}
      </div>
    </Modal>
  )
}
