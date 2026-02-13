import { Tag } from '@heimdall/api-contracts'

/**
 * Convert a tag to its string representation
 * Format: "key=value" or "namespace:key=value" if namespace is present
 */
export function tagToString(tag: Tag): string {
  if (tag.namespace) {
    return `${tag.namespace}:${tag.key}=${tag.value}`
  }
  return `${tag.key}=${tag.value}`
}

/**
 * Parse a tag string back to a Tag object
 * Supports formats: "key=value" and "namespace:key=value"
 */
export function parseTagString(tagStr: string): Tag | null {
  // Try "namespace:key=value" format
  const colonMatch = tagStr.match(/^(.+):(.+)=(.+)$/)
  if (colonMatch) {
    return {
      namespace: colonMatch[1],
      key: colonMatch[2],
      value: colonMatch[3]
    }
  }

  // Try "key=value" format
  const eqMatch = tagStr.match(/^(.+)=(.+)$/)
  if (eqMatch) {
    return {
      namespace: '',
      key: eqMatch[1],
      value: eqMatch[2]
    }
  }

  return null
}

/**
 * Check if two tags are equal
 */
export function tagsEqual(tag1: Tag, tag2: Tag): boolean {
  return (
    tag1.namespace === tag2.namespace &&
    tag1.key === tag2.key &&
    tag1.value === tag2.value
  )
}

/**
 * Check if a tag matches a filter string (supports partial matching)
 * Filter examples: "company", "company=acme", "org:company"
 */
export function tagMatches(tag: Tag, filter: string): boolean {
  const lowerFilter = filter.toLowerCase()
  const lowerValue = tagToString(tag).toLowerCase()

  // Exact match
  if (lowerValue === lowerFilter) {
    return true
  }

  // Partial match for autocomplete
  return lowerValue.includes(lowerFilter)
}

/**
 * Get unique tag keys from a list of tags
 */
export function getTagKeys(tags: Tag[]): Set<string> {
  return new Set(tags.map(tag => tag.key))
}

/**
 * Get unique tag values for a given key
 */
export function getTagValuesByKey(tags: Tag[], key: string): Set<string> {
  return new Set(
    tags
      .filter(tag => tag.key === key)
      .map(tag => tag.value)
  )
}

/**
 * Sort tags for consistent display
 */
export function sortTags(tags: Tag[]): Tag[] {
  return [...tags].sort((a, b) => {
    // Sort by namespace first
    if (a.namespace !== b.namespace) {
      return a.namespace.localeCompare(b.namespace)
    }
    // Then by key
    if (a.key !== b.key) {
      return a.key.localeCompare(b.key)
    }
    // Then by value
    return a.value.localeCompare(b.value)
  })
}
