import { Canvas } from './components/Canvas'
import type { Viewport } from './hooks/useCamera'
import { useRef } from 'react'
import './App.css'

function App() {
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
          onViewportChange={handleViewportChange}
        />
      </div>
      <div className="side-panel">
        <h2>Graph Explorer</h2>
        <div className="side-panel-content">
          <p style={{ fontSize: '12px', color: '#999' }}>
            Tiles load automatically as you pan and zoom.
          </p>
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
        </div>
      </div>
    </div>
  )
}

export default App
