import { describe, it, expect, beforeEach } from 'vitest'
import { MemoryChunkCache } from './cache'
import type { Chunk } from './types'

function makeChunk(id: string): Chunk {
  return {
    id,
    nodes: [{ id: `n-${id}`, x: 1, y: 2, type: 'default', chunkId: id }],
    edges: [{ id: `e-${id}`, src: `n-${id}`, dst: `n-${id}`, chunkId: id }],
  }
}

describe('MemoryChunkCache', () => {
  let cache: MemoryChunkCache

  beforeEach(() => {
    cache = new MemoryChunkCache()
  })

  describe('get', () => {
    it('returns undefined for missing key', () => {
      expect(cache.get('nonexistent')).toBeUndefined()
    })

    it('returns stored chunk after set', () => {
      const chunk = makeChunk('c1')
      cache.set('c1', chunk)
      expect(cache.get('c1')).toEqual(chunk)
    })

    it('returns the exact same object reference', () => {
      const chunk = makeChunk('c2')
      cache.set('c2', chunk)
      expect(cache.get('c2')).toBe(chunk)
    })
  })

  describe('set', () => {
    it('overwrites existing value', () => {
      const chunk1 = makeChunk('c1')
      const chunk2 = { ...makeChunk('c1'), nodes: [] }
      cache.set('c1', chunk1)
      cache.set('c1', chunk2)
      expect(cache.get('c1')).toBe(chunk2)
    })

    it('stores multiple chunks independently', () => {
      const a = makeChunk('a')
      const b = makeChunk('b')
      cache.set('a', a)
      cache.set('b', b)
      expect(cache.get('a')).toBe(a)
      expect(cache.get('b')).toBe(b)
    })
  })

  describe('has', () => {
    it('returns false when key not present', () => {
      expect(cache.has('missing')).toBe(false)
    })

    it('returns true after set', () => {
      cache.set('x', makeChunk('x'))
      expect(cache.has('x')).toBe(true)
    })

    it('returns false after clear', () => {
      cache.set('x', makeChunk('x'))
      cache.clear()
      expect(cache.has('x')).toBe(false)
    })
  })

  describe('clear', () => {
    it('removes all entries', () => {
      cache.set('a', makeChunk('a'))
      cache.set('b', makeChunk('b'))
      cache.clear()
      expect(cache.size()).toBe(0)
      expect(cache.get('a')).toBeUndefined()
      expect(cache.get('b')).toBeUndefined()
    })

    it('is safe to call on empty cache', () => {
      expect(() => cache.clear()).not.toThrow()
    })
  })

  describe('size', () => {
    it('starts at 0', () => {
      expect(cache.size()).toBe(0)
    })

    it('increments with each new key', () => {
      cache.set('a', makeChunk('a'))
      expect(cache.size()).toBe(1)
      cache.set('b', makeChunk('b'))
      expect(cache.size()).toBe(2)
    })

    it('does not increment on overwrite', () => {
      cache.set('a', makeChunk('a'))
      cache.set('a', makeChunk('a'))
      expect(cache.size()).toBe(1)
    })

    it('resets to 0 after clear', () => {
      cache.set('a', makeChunk('a'))
      cache.set('b', makeChunk('b'))
      cache.clear()
      expect(cache.size()).toBe(0)
    })
  })

  describe('ChunkCache interface compliance', () => {
    it('implements all required interface methods', () => {
      expect(typeof cache.get).toBe('function')
      expect(typeof cache.set).toBe('function')
      expect(typeof cache.has).toBe('function')
      expect(typeof cache.clear).toBe('function')
    })
  })
})
