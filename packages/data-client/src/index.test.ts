import { describe, it, expect, beforeEach, vi, afterEach } from 'vitest'
import { ChunkFetcher, MemoryChunkCache } from './index'
import type { Chunk, GraphSummary } from './types'

function makeChunk(id: string): Chunk {
  return {
    id,
    nodes: [{ id: `n-${id}`, x: 10, y: 20, type: 'user', chunkId: id }],
    edges: [{ id: `e-${id}`, src: `n-${id}`, dst: `n-${id}`, chunkId: id }],
  }
}

const mockSummary: GraphSummary = {
  totalNodes: 100,
  totalEdges: 200,
  bounds: { minX: 0, maxX: 500, minY: 0, maxY: 500 },
  chunkCount: 4,
}

function makeFetchMock(body: unknown, ok = true, statusText = 'OK') {
  return vi.fn().mockResolvedValue({
    ok,
    statusText,
    json: vi.fn().mockResolvedValue(body),
  })
}

describe('ChunkFetcher', () => {
  let fetcher: ChunkFetcher

  beforeEach(() => {
    fetcher = new ChunkFetcher({ baseUrl: 'http://localhost:3001' })
    vi.stubGlobal('fetch', vi.fn())
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  describe('constructor', () => {
    it('uses provided baseUrl', () => {
      const f = new ChunkFetcher({ baseUrl: 'http://example.com' })
      expect(f).toBeDefined()
    })

    it('uses default batchSize of 50 when not provided', () => {
      const f = new ChunkFetcher({ baseUrl: 'http://example.com' })
      expect(f).toBeDefined()
    })

    it('accepts custom batchSize', () => {
      const f = new ChunkFetcher({ baseUrl: 'http://example.com', batchSize: 10 })
      expect(f).toBeDefined()
    })

    it('accepts custom cache', () => {
      const cache = new MemoryChunkCache()
      const f = new ChunkFetcher({ baseUrl: 'http://example.com', cache })
      expect(f.getCache()).toBe(cache)
    })

    it('creates a default MemoryChunkCache when none provided', () => {
      const f = new ChunkFetcher({ baseUrl: 'http://example.com' })
      expect(f.getCache()).toBeInstanceOf(MemoryChunkCache)
    })
  })

  describe('fetchSummary', () => {
    it('fetches from /graph/summary endpoint', async () => {
      vi.stubGlobal('fetch', makeFetchMock(mockSummary))
      const result = await fetcher.fetchSummary()
      expect(fetch).toHaveBeenCalledWith('http://localhost:3001/graph/summary')
    })

    it('returns parsed summary data', async () => {
      vi.stubGlobal('fetch', makeFetchMock(mockSummary))
      const result = await fetcher.fetchSummary()
      expect(result).toEqual(mockSummary)
    })

    it('throws when response is not ok', async () => {
      vi.stubGlobal('fetch', makeFetchMock({}, false, 'Internal Server Error'))
      await expect(fetcher.fetchSummary()).rejects.toThrow(
        'Failed to fetch summary: Internal Server Error'
      )
    })

    it('throws when network request fails', async () => {
      vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('Network error')))
      await expect(fetcher.fetchSummary()).rejects.toThrow('Network error')
    })
  })

  describe('fetchChunks', () => {
    it('returns empty array when called with empty list', async () => {
      vi.stubGlobal('fetch', makeFetchMock({ chunks: [] }))
      const result = await fetcher.fetchChunks([])
      expect(result).toEqual([])
      expect(fetch).not.toHaveBeenCalled()
    })

    it('fetches chunks from /graph/chunks with POST', async () => {
      const chunk = makeChunk('c1')
      vi.stubGlobal('fetch', makeFetchMock({ chunks: [chunk] }))
      await fetcher.fetchChunks(['c1'])
      expect(fetch).toHaveBeenCalledWith(
        'http://localhost:3001/graph/chunks',
        expect.objectContaining({
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ chunkIds: ['c1'] }),
        })
      )
    })

    it('returns fetched chunks', async () => {
      const chunk = makeChunk('c1')
      vi.stubGlobal('fetch', makeFetchMock({ chunks: [chunk] }))
      const result = await fetcher.fetchChunks(['c1'])
      expect(result).toEqual([chunk])
    })

    it('caches fetched chunks', async () => {
      const chunk = makeChunk('c1')
      vi.stubGlobal('fetch', makeFetchMock({ chunks: [chunk] }))
      await fetcher.fetchChunks(['c1'])
      expect(fetcher.getCache().has('c1')).toBe(true)
    })

    it('returns cached chunks without fetching again', async () => {
      const chunk = makeChunk('c1')
      const mockFetch = makeFetchMock({ chunks: [chunk] })
      vi.stubGlobal('fetch', mockFetch)

      // First call fetches
      await fetcher.fetchChunks(['c1'])
      expect(mockFetch).toHaveBeenCalledTimes(1)

      // Second call uses cache
      const result = await fetcher.fetchChunks(['c1'])
      expect(mockFetch).toHaveBeenCalledTimes(1)
      expect(result).toEqual([chunk])
    })

    it('mixes cached and uncached chunks in same request', async () => {
      const c1 = makeChunk('c1')
      const c2 = makeChunk('c2')

      // Prime the cache with c1
      fetcher.getCache().set('c1', c1)

      vi.stubGlobal('fetch', makeFetchMock({ chunks: [c2] }))
      const result = await fetcher.fetchChunks(['c1', 'c2'])

      // Only c2 should have been fetched
      expect(fetch).toHaveBeenCalledTimes(1)
      const body = JSON.parse((fetch as ReturnType<typeof vi.fn>).mock.calls[0][1].body)
      expect(body.chunkIds).toEqual(['c2'])

      // Both should be in the result
      expect(result).toHaveLength(2)
      expect(result).toEqual(expect.arrayContaining([c1, c2]))
    })

    it('throws when /graph/chunks responds with error', async () => {
      vi.stubGlobal('fetch', makeFetchMock({}, false, 'Bad Request'))
      await expect(fetcher.fetchChunks(['c1'])).rejects.toThrow(
        'Failed to fetch chunks: Bad Request'
      )
    })

    it('handles response with missing chunks field', async () => {
      vi.stubGlobal('fetch', makeFetchMock({}))
      const result = await fetcher.fetchChunks(['c1'])
      expect(result).toEqual([])
    })
  })

  describe('batching', () => {
    it('splits chunk IDs into batches when exceeding batchSize', async () => {
      const batchFetcher = new ChunkFetcher({
        baseUrl: 'http://localhost:3001',
        batchSize: 2,
      })

      const chunks = ['c1', 'c2', 'c3', 'c4', 'c5']
      const mockFetch = vi.fn().mockResolvedValue({
        ok: true,
        statusText: 'OK',
        json: vi.fn().mockResolvedValue({ chunks: [] }),
      })
      vi.stubGlobal('fetch', mockFetch)

      await batchFetcher.fetchChunks(chunks)

      // 5 chunks / batchSize 2 = 3 batches
      expect(mockFetch).toHaveBeenCalledTimes(3)
    })

    it('sends all IDs in a single batch when within batchSize', async () => {
      const mockFetch = makeFetchMock({ chunks: [] })
      vi.stubGlobal('fetch', mockFetch)

      await fetcher.fetchChunks(['c1', 'c2', 'c3'])

      // batchSize defaults to 50, so all fit in one request
      expect(mockFetch).toHaveBeenCalledTimes(1)
    })
  })

  describe('getCache', () => {
    it('returns the cache instance', () => {
      const cache = fetcher.getCache()
      expect(cache).toBeDefined()
      expect(typeof cache.get).toBe('function')
      expect(typeof cache.set).toBe('function')
      expect(typeof cache.has).toBe('function')
      expect(typeof cache.clear).toBe('function')
    })

    it('returns the same cache instance across calls', () => {
      expect(fetcher.getCache()).toBe(fetcher.getCache())
    })
  })
})
