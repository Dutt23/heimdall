import { describe, it, expect, beforeEach } from 'vitest'
import { IdMapper } from './idMapper'

describe('IdMapper', () => {
  let mapper: IdMapper

  beforeEach(() => {
    mapper = new IdMapper()
  })

  describe('Basic Registration', () => {
    it('registers a string ID and returns u64', () => {
      const stringId = 'partition:123'
      const u64Id = mapper.register(stringId)

      expect(typeof u64Id).toBe('bigint')
      expect(u64Id).toBeGreaterThanOrEqual(0n)
    })

    it('returns same u64 for same string ID (deterministic)', () => {
      const stringId = 'node:456'
      const u64Id1 = mapper.register(stringId)
      const u64Id2 = mapper.register(stringId)

      expect(u64Id1).toBe(u64Id2)
    })

    it('returns different u64 for different string IDs', () => {
      const u64Id1 = mapper.register('partition:1')
      const u64Id2 = mapper.register('partition:2')

      expect(u64Id1).not.toBe(u64Id2)
    })
  })

  describe('Bidirectional Mapping', () => {
    it('converts string → u64 → string (identity)', () => {
      const stringId = 'partition:789'
      const u64Id = mapper.register(stringId)
      const recovered = mapper.getString(u64Id)

      expect(recovered).toBe(stringId)
    })

    it('getU64 returns registered u64 ID', () => {
      const stringId = 'node:999'
      const registered = mapper.register(stringId)
      const retrieved = mapper.getU64(stringId)

      expect(retrieved).toBe(registered)
    })

    it('getString returns undefined for unregistered u64', () => {
      mapper.register('partition:1')
      const result = mapper.getString(99999n)

      expect(result).toBeUndefined()
    })

    it('getU64 returns undefined for unregistered string', () => {
      mapper.register('partition:1')
      const result = mapper.getU64('unregistered:id')

      expect(result).toBeUndefined()
    })
  })

  describe('Query Methods', () => {
    it('hasU64 returns true for registered u64', () => {
      const u64Id = mapper.register('partition:1')
      expect(mapper.hasU64(u64Id)).toBe(true)
    })

    it('hasU64 returns false for unregistered u64', () => {
      expect(mapper.hasU64(999999n)).toBe(false)
    })

    it('hasString returns true for registered string', () => {
      mapper.register('partition:1')
      expect(mapper.hasString('partition:1')).toBe(true)
    })

    it('hasString returns false for unregistered string', () => {
      expect(mapper.hasString('unregistered:id')).toBe(false)
    })

    it('size returns correct count', () => {
      expect(mapper.size()).toBe(0)

      mapper.register('partition:1')
      expect(mapper.size()).toBe(1)

      mapper.register('partition:2')
      expect(mapper.size()).toBe(2)

      // Re-registering same ID shouldn't increase size
      mapper.register('partition:1')
      expect(mapper.size()).toBe(2)
    })
  })

  describe('Batch Operations', () => {
    it('handles multiple registrations', () => {
      const ids = ['partition:1', 'partition:2', 'node:1', 'node:2', 'node:3']
      const mapped = ids.map(id => mapper.register(id))

      // All should map back
      for (let i = 0; i < ids.length; i++) {
        expect(mapper.getString(mapped[i])).toBe(ids[i])
      }

      expect(mapper.size()).toBe(5)
    })

    it('maintains consistency across mixed operations', () => {
      const u64a = mapper.register('a')
      const u64b = mapper.register('b')
      const u64c = mapper.register('a') // Re-register

      expect(u64a).toBe(u64c)
      expect(u64a).not.toBe(u64b)
      expect(mapper.getString(u64a)).toBe('a')
      expect(mapper.getString(u64b)).toBe('b')
    })
  })

  describe('Clear Operation', () => {
    it('clears all registered IDs', () => {
      mapper.register('partition:1')
      mapper.register('node:2')
      expect(mapper.size()).toBe(2)

      mapper.clear()
      expect(mapper.size()).toBe(0)
      expect(mapper.hasString('partition:1')).toBe(false)
    })

    it('allows re-registering after clear', () => {
      mapper.register('partition:1')
      mapper.clear()

      const u64 = mapper.register('partition:1')
      expect(mapper.getString(u64)).toBe('partition:1')
    })
  })

  describe('Hash Function Properties', () => {
    it('handles empty string', () => {
      const u64 = mapper.register('')
      expect(mapper.getString(u64)).toBe('')
    })

    it('handles long strings', () => {
      const longId = 'partition:' + 'x'.repeat(100)
      const u64 = mapper.register(longId)
      expect(mapper.getString(u64)).toBe(longId)
    })

    it('handles special characters', () => {
      const ids = [
        'partition:123:456',
        'node@domain.com',
        'edge:a-b:c-d',
        'item\\with\\slashes'
      ]

      for (const id of ids) {
        const u64 = mapper.register(id)
        expect(mapper.getString(u64)).toBe(id)
      }
    })

    it('produces different hashes for single character difference', () => {
      const u64a = mapper.register('partition:123')
      const u64b = mapper.register('partition:124')

      expect(u64a).not.toBe(u64b)
    })

    it('produces different hashes for reversed strings', () => {
      const u64a = mapper.register('abc')
      const u64b = mapper.register('cba')

      expect(u64a).not.toBe(u64b)
    })
  })

  describe('Real-world Patterns', () => {
    it('maps typical partition IDs', () => {
      const ids = [
        'partition:0:0:0',
        'partition:1:0:0',
        'partition:0:1:0',
        'partition:0:0:1'
      ]

      const u64Ids = ids.map(id => mapper.register(id))

      // All should be unique
      const uniqueU64 = new Set(u64Ids)
      expect(uniqueU64.size).toBe(ids.length)

      // All should round-trip
      for (let i = 0; i < ids.length; i++) {
        expect(mapper.getString(u64Ids[i])).toBe(ids[i])
      }
    })

    it('maps typical node IDs', () => {
      const ids = [
        'node:user:123',
        'node:resource:456',
        'node:group:789'
      ]

      const u64Ids = ids.map(id => mapper.register(id))

      for (let i = 0; i < ids.length; i++) {
        expect(mapper.getString(u64Ids[i])).toBe(ids[i])
      }
    })
  })
})
