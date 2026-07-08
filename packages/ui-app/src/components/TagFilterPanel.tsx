import React, { useState, useMemo } from 'react'
import { Tag } from '@heimdall/api-contracts'
import { TagIndex } from '../hooks/useTagIndex'
import { FilterMode } from '../hooks/useTagFilter'
import { tagToString, tagMatches, sortTags } from '../utils/tagHelpers'
import '../styling/TagFilterPanel.css'

interface TagFilterPanelProps {
  isOpen: boolean
  onClose: () => void
  selectedTags: Tag[]
  onSelectTag?: (tag: Tag) => void
  onDeselectTag: (tag: Tag) => void
  onToggleTag: (tag: Tag) => void
  onClearFilters: () => void
  filterMode: FilterMode
  onSetFilterMode: (mode: FilterMode) => void
  tagIndex: TagIndex
}

/**
 * Right sidebar for tag-based filtering
 * Displays available tags with autocomplete and AND/OR mode toggle
 */
export const TagFilterPanel: React.FC<TagFilterPanelProps> = ({
  isOpen,
  onClose,
  selectedTags,
  onDeselectTag,
  onToggleTag,
  onClearFilters,
  filterMode,
  onSetFilterMode,
  tagIndex
}) => {
  const [searchInput, setSearchInput] = useState('')

  // Get filtered tags based on search input
  const filteredTags = useMemo(() => {
    if (searchInput.trim() === '') {
      return sortTags(tagIndex.allTags)
    }

    return sortTags(
      tagIndex.allTags.filter(tag => tagMatches(tag, searchInput))
    ).slice(0, 20) // Limit to 20 results for performance
  }, [searchInput, tagIndex.allTags])

  // Check if a tag is selected
  const isTagSelected = (tag: Tag) => {
    return selectedTags.some(
      t =>
        t.namespace === tag.namespace &&
        t.key === tag.key &&
        t.value === tag.value
    )
  }

  if (!isOpen) {
    return null
  }

  return (
    <div className="tag-filter-panel">
      <div className="tag-filter-header">
        <div className="tag-filter-title">
          <span>🏷️</span>
          <h3>Tags</h3>
        </div>
        <button
          className="tag-filter-close"
          onClick={onClose}
          title="Close (T)"
        >
          ✕
        </button>
      </div>

      <div className="tag-filter-body">
        {/* Search input */}
        <div className="tag-filter-search">
          <input
            type="text"
            placeholder="Search tags..."
            value={searchInput}
            onChange={e => setSearchInput(e.target.value)}
            className="tag-filter-input"
          />
        </div>

        {/* Filter mode toggle */}
        <div className="tag-filter-mode">
          <label>Mode:</label>
          <div className="mode-buttons">
            <button
              className={`mode-button ${filterMode === 'AND' ? 'active' : ''}`}
              onClick={() => onSetFilterMode('AND')}
              title="Show items with ALL selected tags"
            >
              AND
            </button>
            <button
              className={`mode-button ${filterMode === 'OR' ? 'active' : ''}`}
              onClick={() => onSetFilterMode('OR')}
              title="Show items with ANY selected tag"
            >
              OR
            </button>
          </div>
        </div>

        {/* Tags list */}
        <div className="tag-filter-list">
          {filteredTags.length === 0 ? (
            <div className="tag-filter-empty">
              {searchInput.trim() === ''
                ? 'No tags available'
                : 'No matching tags'}
            </div>
          ) : (
            filteredTags.map((tag, idx) => (
              <div key={idx} className="tag-filter-item">
                <input
                  type="checkbox"
                  id={`tag-${idx}`}
                  checked={isTagSelected(tag)}
                  onChange={() => onToggleTag(tag)}
                  className="tag-filter-checkbox"
                />
                <label htmlFor={`tag-${idx}`} className="tag-filter-label">
                  <span className="tag-filter-text">{tagToString(tag)}</span>
                  <span className="tag-filter-count">
                    ({(tagIndex.byTag.get(tagToString(tag)) || new Set()).size})
                  </span>
                </label>
              </div>
            ))
          )}
        </div>

        {/* Clear filters button */}
        {selectedTags.length > 0 && (
          <div className="tag-filter-actions">
            <button
              className="tag-filter-clear"
              onClick={onClearFilters}
              title="Clear all selected filters"
            >
              Clear Filters ({selectedTags.length})
            </button>
          </div>
        )}
      </div>

      {/* Selected tags summary */}
      {selectedTags.length > 0 && (
        <div className="tag-filter-selected">
          <div className="selected-label">Selected: {selectedTags.length}</div>
          <div className="selected-tags">
            {sortTags(selectedTags).map((tag, idx) => (
              <button
                key={idx}
                className="selected-tag"
                onClick={() => onDeselectTag(tag)}
                title="Click to remove"
              >
                {tagToString(tag)}
                <span className="selected-tag-remove">✕</span>
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}

export default TagFilterPanel
