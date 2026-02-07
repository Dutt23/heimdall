import { useState, useEffect, useCallback } from 'react'
import { ChunkFetcher, type Chunk, type GraphSummary } from '@heimdall/data-client'

const fetcher = new ChunkFetcher({
  baseUrl: 'http://localhost:3001'
})

export function useDataLoader() {
  const [summary, setSummary] = useState<GraphSummary | null>(null)
  const [loadedChunks, setLoadedChunks] = useState<Chunk[]>([])
  const [allChunkIds, setAllChunkIds] = useState<string[]>([])
  const [loading, setLoading] = useState(false)

  // Load summary and initial chunk IDs on mount
  useEffect(() => {
    const init = async () => {
      try {
        const graphSummary = await fetcher.fetchSummary()
        setSummary(graphSummary)

        // Get all chunk IDs
        const response = await fetch('http://localhost:3001/graph/chunk-ids')
        const data = await response.json()
        setAllChunkIds(data.chunkIds || [])

        // Load first 10 chunks
        if (data.chunkIds && data.chunkIds.length > 0) {
          const initialIds = data.chunkIds.slice(0, 10)
          const chunks = await fetcher.fetchChunks(initialIds)
          setLoadedChunks(chunks)
        }
      } catch (err) {
        console.error('Failed to initialize data:', err)
      }
    }

    init()
  }, [])

  // Load more chunks
  const loadMore = useCallback(async (count: number = 10) => {
    if (loading) return

    setLoading(true)
    try {
      const currentCount = loadedChunks.length
      const nextIds = allChunkIds.slice(currentCount, currentCount + count)

      if (nextIds.length > 0) {
        const newChunks = await fetcher.fetchChunks(nextIds)
        setLoadedChunks(prev => [...prev, ...newChunks])
      }
    } catch (err) {
      console.error('Failed to load more chunks:', err)
    } finally {
      setLoading(false)
    }
  }, [loadedChunks.length, allChunkIds, loading])

  // Get all nodes from loaded chunks
  const nodes = loadedChunks.flatMap(chunk => chunk.nodes)
  const edges = loadedChunks.flatMap(chunk => chunk.edges)

  return {
    summary,
    nodes,
    edges,
    loadedChunkCount: loadedChunks.length,
    totalChunkCount: allChunkIds.length,
    loading,
    loadMore,
    hasMore: loadedChunks.length < allChunkIds.length
  }
}
