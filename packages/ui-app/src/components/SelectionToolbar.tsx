import '../styling/SelectionToolbar.css'

interface SelectionToolbarProps {
  selectedCount: number
  onClear: () => void
  onFocus: () => void
  onDelete: () => void
}

export function SelectionToolbar({
  selectedCount,
  onClear,
  onFocus,
  onDelete
}: SelectionToolbarProps) {
  if (selectedCount === 0) return null

  return (
    <div className="selection-toolbar">
      <div className="selection-count">
        {selectedCount} item{selectedCount !== 1 ? 's' : ''} selected
      </div>
      <div className="selection-actions">
        <button onClick={onFocus} title="Focus (F)" className="toolbar-btn">
          🎯 Focus
        </button>
        <button onClick={onClear} title="Clear (Esc)" className="toolbar-btn">
          ✖️ Clear
        </button>
        <button onClick={onDelete} className="toolbar-btn danger" title="Delete (Del)">
          🗑️ Delete
        </button>
      </div>
    </div>
  )
}
