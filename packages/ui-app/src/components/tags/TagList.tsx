import React, { useMemo } from 'react'
import { Tag } from '@heimdall/api-contracts'
import { sortTags } from '../../utils/tagHelpers'
import { TagBadge } from './TagBadge'
import '../../styling/TagList.css'

export interface TagListProps {
  tags: Tag[]
  maxDisplay?: number
  onSelectTag?: (tag: Tag) => void
  onRemoveTag?: (tag: Tag) => void
  compact?: boolean
  showAll?: boolean
}

export const TagList: React.FC<TagListProps> = React.memo(({
  tags,
  maxDisplay = 5,
  onSelectTag,
  onRemoveTag,
  compact = false,
  showAll = false,
}) => {
  // Early return for empty tags
  if (!tags || tags.length === 0) {
    return null
  }

  // Memoize sorted tags to avoid re-sorting on every render
  const sortedTags = useMemo(() => sortTags(tags), [tags])

  // Determine which tags to display and whether we have overflow
  const displayedTags = useMemo(() => {
    if (showAll) {
      return sortedTags
    }
    return sortedTags.slice(0, maxDisplay)
  }, [sortedTags, maxDisplay, showAll])

  const hasOverflow = sortedTags.length > maxDisplay && !showAll
  const overflowCount = sortedTags.length - maxDisplay

  return (
    <div className={`tag-list ${compact ? 'tag-list-compact' : ''}`}>
      {displayedTags.map((tag, index) => (
        <TagBadge
          key={`${tag.namespace}-${tag.key}-${tag.value}-${index}`}
          tag={tag}
          onSelect={onSelectTag}
          onRemove={onRemoveTag}
          compact={compact}
        />
      ))}
      {hasOverflow && (
        <div className="tag-overflow-badge" title={`+${overflowCount} more tags`}>
          +{overflowCount}
        </div>
      )}
    </div>
  )
})

TagList.displayName = 'TagList'
