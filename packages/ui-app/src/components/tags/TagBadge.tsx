import React, { useMemo } from 'react'
import { Tag } from '@heimdall/api-contracts'
import { getTagKeyColor } from '../../styling/nodeStyles'
import { tagToString } from '../../utils/tagHelpers'
import '../../styling/TagBadge.css'

export interface TagBadgeProps {
  tag: Tag
  onSelect?: (tag: Tag) => void
  onRemove?: (tag: Tag) => void
  compact?: boolean
}

export const TagBadge: React.FC<TagBadgeProps> = React.memo(({
  tag,
  onSelect,
  onRemove,
  compact = false,
}) => {
  // Memoize color calculation to avoid expensive operations during pan/zoom
  const colorStyle = useMemo(() => {
    const [r, g, b] = getTagKeyColor(tag.key)
    return {
      backgroundColor: `rgba(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}, 0.15)`,
      borderColor: `rgba(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}, 0.4)`,
      color: `rgba(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)}, 1)`,
    }
  }, [tag.key])

  const tagText = useMemo(() => tagToString(tag), [tag])

  const containerClass = `tag-badge ${compact ? 'tag-badge-compact' : ''} ${onSelect || onRemove ? 'tag-badge-interactive' : ''}`

  const handleClick = (e: React.MouseEvent) => {
    e.stopPropagation()
    if (onSelect) {
      onSelect(tag)
    }
  }

  const handleRemove = (e: React.MouseEvent) => {
    e.stopPropagation()
    if (onRemove) {
      onRemove(tag)
    }
  }

  return (
    <div
      className={containerClass}
      style={colorStyle}
      onClick={handleClick}
      title={tagText}
    >
      <span className="tag-badge-text">{tagText}</span>
      {onRemove && (
        <button
          className="tag-badge-close"
          onClick={handleRemove}
          aria-label={`Remove ${tagText}`}
        >
          ✕
        </button>
      )}
    </div>
  )
})

TagBadge.displayName = 'TagBadge'
