import { Canvas } from './components/Canvas'
import type { Viewport } from './hooks/useCamera'
import { useDataLoader } from './hooks/useDataLoader'
import { useRef } from 'react'
import './App.css'

function App() {
  const {
    summary,
    nodes,
    edges,
    loadedChunkCount,
    totalChunkCount,
    loading,
    loadMore,
    hasMore
  } = useDataLoader()

  const canvasRef = useRef<any>(null)

  const handleViewportChange = (viewport: Viewport) => {
    console.log('Viewport changed:', viewport)
  }

  const resetView = () => {
    if (canvasRef.current?.resetCamera) {
      canvasRef.current.resetCamera()
    }
  }

  return (
    <div className="app">
      <div className="canvas-container">
        <Canvas
          ref={canvasRef}
          nodes={nodes}
          onViewportChange={handleViewportChange}
        />
      </div>
      <div className="side-panel">
        <h2>Graph Data</h2>
        <div className="side-panel-content">
          {summary && (
            <>
              <p><strong>Total Nodes:</strong> {summary.totalNodes.toLocaleString()}</p>
              <p><strong>Total Edges:</strong> {summary.totalEdges.toLocaleString()}</p>
              <p><strong>Loaded Nodes:</strong> {nodes.length.toLocaleString()}</p>
              <p><strong>Chunks:</strong> {loadedChunkCount} / {totalChunkCount}</p>
              <p><strong>Bounds:</strong></p>
              <p style={{ fontSize: '11px', marginLeft: '8px' }}>
                X: [{summary.bounds.minX.toFixed(0)}, {summary.bounds.maxX.toFixed(0)}]<br/>
                Y: [{summary.bounds.minY.toFixed(0)}, {summary.bounds.maxY.toFixed(0)}]
              </p>
            </>
          )}
          <button
            onClick={resetView}
            style={{
              marginTop: '16px',
              padding: '8px 16px',
              background: '#28a745',
              color: '#fff',
              border: 'none',
              borderRadius: '4px',
              cursor: 'pointer',
              fontSize: '13px',
              width: '100%'
            }}
          >
            Reset View
          </button>
          {hasMore && (
            <button
              onClick={() => loadMore(10)}
              disabled={loading}
              style={{
                marginTop: '8px',
                padding: '8px 16px',
                background: loading ? '#555' : '#007bff',
                color: '#fff',
                border: 'none',
                borderRadius: '4px',
                cursor: loading ? 'not-allowed' : 'pointer',
                fontSize: '13px',
                width: '100%'
              }}
            >
              {loading ? 'Loading...' : 'Load More Chunks'}
            </button>
          )}
        </div>
      </div>
    </div>
  )
}

export default App
