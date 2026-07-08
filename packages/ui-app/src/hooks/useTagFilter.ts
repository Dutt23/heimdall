import { useMemo } from 'react'
import { TileItem, Tag } from '@heimdall/api-contracts'
import { TagIndex, getNodesByTagsOR, getNodesByTagsAND } from './useTagIndex'

/**
 * Filter mode for combining multiple tags
 */
export type FilterMode = 'AND' | 'OR'

/**
 * Filter items by selected tags with configurable AND/OR logic
 *
 * AND mode: Item must have ALL selected tags (intersection)
 * OR mode: Item must have ANY selected tag (union)
 */
export function useTagFilter(
  items: TileItem[],
  selectedTags: Tag[],
  tagIndex: TagIndex,
  mode: FilterMode
): TileItem[] {
  return useMemo(() => {
    // If no tags selected, return all items
    if (selectedTags.length === 0) {
      return items
    }

    // Get node IDs that match the filter
    const matchingNodeIds =
      mode === 'AND'
        ? getNodesByTagsAND(tagIndex, selectedTags)
        : getNodesByTagsOR(tagIndex, selectedTags)

    // Filter items to only those with matching IDs
    return items.filter(item => matchingNodeIds.has(item.id))
  }, [items, selectedTags, tagIndex, mode])
}

/**
 * Hook to manage tag filter state and operations
 */
export interface TagFilterState {
  selectedTags: Tag[]
  filterMode: FilterMode
  selectTag: (tag: Tag) => void
  deselectTag: (tag: Tag) => void
  toggleTag: (tag: Tag) => void
  setSelectedTags: (tags: Tag[]) => void
  setFilterMode: (mode: FilterMode) => void
  clearFilters: () => void
  hasFilters: boolean
}

/**
 * Manages tag filter state for a Canvas
 */
export function useTagFilterState(): TagFilterState {
  const [selectedTags, setSelectedTags] = React.useState<Tag[]>([])
  const [filterMode, setFilterMode] = React.useState<FilterMode>('AND')

  const selectTag = (tag: Tag) => {
    setSelectedTags(prev => {
      // Check if tag already selected
      if (
        prev.some(
          t =>
            t.namespace === tag.namespace &&
            t.key === tag.key &&
            t.value === tag.value
        )
      ) {
        return prev
      }
      return [...prev, tag]
    })
  }

  const deselectTag = (tag: Tag) => {
    setSelectedTags(prev =>
      prev.filter(
        t =>
          !(
            t.namespace === tag.namespace &&
            t.key === tag.key &&
            t.value === tag.value
          )
      )
    )
  }

  const toggleTag = (tag: Tag) => {
    const isSelected = selectedTags.some(
      t =>
        t.namespace === tag.namespace &&
        t.key === tag.key &&
        t.value === tag.value
    )
    if (isSelected) {
      deselectTag(tag)
    } else {
      selectTag(tag)
    }
  }

  return {
    selectedTags,
    filterMode,
    selectTag,
    deselectTag,
    toggleTag,
    setSelectedTags,
    setFilterMode,
    clearFilters: () => {
      setSelectedTags([])
    },
    hasFilters: selectedTags.length > 0
  }
}

// Add React import for the hook
import React from 'react'
