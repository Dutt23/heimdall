import { describe, it, expect } from 'vitest'
import {
  tagToString,
  parseTagString,
  tagsEqual,
  tagMatches,
  getTagKeys,
  getTagValuesByKey,
  sortTags
} from './tagHelpers'
import { Tag } from '@heimdall/api-contracts'

describe('tagHelpers', () => {
  describe('tagToString', () => {
    it('should format tag without namespace', () => {
      const tag: Tag = { namespace: '', key: 'priority', value: 'high' }
      expect(tagToString(tag)).toBe('priority=high')
    })

    it('should format tag with namespace', () => {
      const tag: Tag = { namespace: 'org', key: 'company', value: 'acme' }
      expect(tagToString(tag)).toBe('org:company=acme')
    })
  })

  describe('parseTagString', () => {
    it('should parse tag without namespace', () => {
      const result = parseTagString('priority=high')
      expect(result).toEqual({ namespace: '', key: 'priority', value: 'high' })
    })

    it('should parse tag with namespace', () => {
      const result = parseTagString('org:company=acme')
      expect(result).toEqual({ namespace: 'org', key: 'company', value: 'acme' })
    })

    it('should return null for invalid format', () => {
      expect(parseTagString('invalid')).toBeNull()
    })
  })

  describe('tagsEqual', () => {
    it('should return true for equal tags', () => {
      const tag1: Tag = { namespace: 'org', key: 'company', value: 'acme' }
      const tag2: Tag = { namespace: 'org', key: 'company', value: 'acme' }
      expect(tagsEqual(tag1, tag2)).toBe(true)
    })

    it('should return false for different namespace', () => {
      const tag1: Tag = { namespace: 'org', key: 'company', value: 'acme' }
      const tag2: Tag = { namespace: '', key: 'company', value: 'acme' }
      expect(tagsEqual(tag1, tag2)).toBe(false)
    })

    it('should return false for different value', () => {
      const tag1: Tag = { namespace: 'org', key: 'company', value: 'acme' }
      const tag2: Tag = { namespace: 'org', key: 'company', value: 'globex' }
      expect(tagsEqual(tag1, tag2)).toBe(false)
    })
  })

  describe('tagMatches', () => {
    it('should match exact tag', () => {
      const tag: Tag = { namespace: '', key: 'priority', value: 'high' }
      expect(tagMatches(tag, 'priority=high')).toBe(true)
    })

    it('should match partial tag', () => {
      const tag: Tag = { namespace: '', key: 'priority', value: 'high' }
      expect(tagMatches(tag, 'priority')).toBe(true)
      expect(tagMatches(tag, 'high')).toBe(true)
    })

    it('should be case insensitive', () => {
      const tag: Tag = { namespace: '', key: 'priority', value: 'high' }
      expect(tagMatches(tag, 'PRIORITY')).toBe(true)
    })
  })

  describe('getTagKeys', () => {
    it('should extract unique keys', () => {
      const tags: Tag[] = [
        { namespace: '', key: 'priority', value: 'high' },
        { namespace: '', key: 'priority', value: 'low' },
        { namespace: '', key: 'type', value: 'service' }
      ]
      const keys = getTagKeys(tags)
      expect(keys.size).toBe(2)
      expect(keys.has('priority')).toBe(true)
      expect(keys.has('type')).toBe(true)
    })
  })

  describe('getTagValuesByKey', () => {
    it('should extract values for a key', () => {
      const tags: Tag[] = [
        { namespace: '', key: 'priority', value: 'high' },
        { namespace: '', key: 'priority', value: 'low' },
        { namespace: '', key: 'type', value: 'service' }
      ]
      const values = getTagValuesByKey(tags, 'priority')
      expect(values.size).toBe(2)
      expect(values.has('high')).toBe(true)
      expect(values.has('low')).toBe(true)
    })
  })

  describe('sortTags', () => {
    it('should sort tags by namespace, key, then value', () => {
      const tags: Tag[] = [
        { namespace: '', key: 'z', value: 'z' },
        { namespace: 'a', key: 'a', value: 'a' },
        { namespace: '', key: 'a', value: 'z' }
      ]
      const sorted = sortTags(tags)
      expect(sorted[0]).toEqual({ namespace: '', key: 'a', value: 'z' })
      expect(sorted[1]).toEqual({ namespace: '', key: 'z', value: 'z' })
      expect(sorted[2]).toEqual({ namespace: 'a', key: 'a', value: 'a' })
    })
  })
})
