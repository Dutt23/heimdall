import { useMemo } from 'react'
import { TileItem, Tag } from '@heimdall/api-contracts'
import { tagToString } from '../utils/tagHelpers'

/**
 * Tag index for fast lookups and filtering
 */
export interface TagIndex {
  /** Map from nodeId to its tags */
  byNodeId: Map<string, Tag[]>
  /** Map from "namespace:key=value" to Set of nodeIds */
  byTag: Map<string, Set<string>>
  /** Set of all namespaces */
  namespaces: Set<string>
  /** Map from key to Set of values */
  keys: Map<string, Set<string>>
  /** All unique tags */
  allTags: Tag[]
}

/**
 * Build an inverted index for fast tag lookups
 * Supports O(1) tag-to-nodes lookups and tag value discovery
 */
export function useTagIndex(items: TileItem[]): TagIndex {
  return useMemo(() => {
    const byNodeId = new Map<string, Tag[]>()
    const byTag = new Map<string, Set<string>>()
    const namespaces = new Set<string>()
    const keys = new Map<string, Set<string>>()
    const tagSet = new Set<string>()

    // Build index
    for (const item of items) {
      if (!item.tags || item.tags.length === 0) {
        continue
      }

      byNodeId.set(item.id, item.tags)

      for (const tag of item.tags) {
        // Track namespace
        if (tag.namespace) {
          namespaces.add(tag.namespace)
        }

        // Track key -> values mapping
        if (!keys.has(tag.key)) {
          keys.set(tag.key, new Set())
        }
        keys.get(tag.key)!.add(tag.value)

        // Track tag string -> nodeIds mapping
        const tagStr = tagToString(tag)
        if (!byTag.has(tagStr)) {
          byTag.set(tagStr, new Set())
        }
        byTag.get(tagStr)!.add(item.id)

        // Track all unique tags
        tagSet.add(tagStr)
      }
    }

    // Convert tag strings back to Tag objects for allTags
    const allTags: Tag[] = []
    for (const tagStr of tagSet) {
      const colonIdx = tagStr.lastIndexOf(':')
      const eqIdx = tagStr.lastIndexOf('=')

      if (colonIdx > 0 && eqIdx > colonIdx) {
        // Format: "namespace:key=value"
        const namespace = tagStr.substring(0, colonIdx)
        const key = tagStr.substring(colonIdx + 1, eqIdx)
        const value = tagStr.substring(eqIdx + 1)
        allTags.push({ namespace, key, value })
      } else if (eqIdx > 0) {
        // Format: "key=value"
        const key = tagStr.substring(0, eqIdx)
        const value = tagStr.substring(eqIdx + 1)
        allTags.push({ namespace: '', key, value })
      }
    }

    return {
      byNodeId,
      byTag,
      namespaces,
      keys,
      allTags: allTags.sort((a, b) => {
        // Sort by key first, then value
        if (a.key !== b.key) return a.key.localeCompare(b.key)
        return a.value.localeCompare(b.value)
      })
    }
  }, [items])
}

/**
 * Get all node IDs that have a specific tag
 */
export function getNodesByTag(index: TagIndex, tag: Tag): Set<string> {
  const tagStr = tagToString(tag)
  return index.byTag.get(tagStr) || new Set()
}

/**
 * Get all node IDs that have any of the given tags (OR logic)
 */
export function getNodesByTagsOR(index: TagIndex, tags: Tag[]): Set<string> {
  const result = new Set<string>()

  for (const tag of tags) {
    const nodeIds = getNodesByTag(index, tag)
    nodeIds.forEach(id => result.add(id))
  }

  return result
}

/**
 * Get all node IDs that have all of the given tags (AND logic)
 */
export function getNodesByTagsAND(index: TagIndex, tags: Tag[]): Set<string> {
  if (tags.length === 0) {
    return new Set()
  }

  // Start with nodes that have the first tag
  let result = new Set(getNodesByTag(index, tags[0]))

  // Intersect with nodes that have each subsequent tag
  for (let i = 1; i < tags.length; i++) {
    const nodeIds = getNodesByTag(index, tags[i])
    result = new Set([...result].filter(id => nodeIds.has(id)))
  }

  return result
}
