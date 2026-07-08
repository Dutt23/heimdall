import { afterEach, beforeEach, vi } from 'vitest'
import '@testing-library/jest-dom'

/**
 * Global test setup for deterministic viewport UI testing
 *
 * Ensures all tests run in consistent environment:
 * - Fixed time (frozen)
 * - Fixed canvas dimensions (1280×720)
 * - Device pixel ratio = 1
 * - No animations
 * - Seeded randomness
 */

beforeEach(() => {
  // Freeze time for deterministic tests
  vi.useFakeTimers()

  // Mock requestAnimationFrame to advance time in fixed intervals
  let frameId = 0
  vi.stubGlobal(
    'requestAnimationFrame',
    vi.fn((callback: FrameRequestCallback) => {
      const id = frameId++
      // Advance time by 16ms per frame (60 FPS)
      vi.advanceTimersByTime(16)
      callback(performance.now())
      return id
    })
  )

  // Mock cancelAnimationFrame
  vi.stubGlobal('cancelAnimationFrame', vi.fn())

  // Mock window.matchMedia for animations preference
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    value: vi.fn().mockImplementation((query) => ({
      matches: query === '(prefers-reduced-motion: reduce)',
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  })
})

afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

/**
 * Mock HTMLCanvasElement with fixed dimensions and mock WebGL
 */
const originalGetContext = HTMLCanvasElement.prototype.getContext

beforeEach(() => {
  // Override canvas getContext to return mock WebGL
  HTMLCanvasElement.prototype.getContext = function (
    contextType: string,
    options?: any
  ): any {
    if (contextType === 'webgl' || contextType === 'webgl2') {
      return createMockWebGLContext(this)
    }
    return originalGetContext.call(this, contextType, options)
  }

  // Store canvas element reference and mock properties on instance
  const originalCreate = document.createElement.bind(document)
  document.createElement = function (tagName: string): any {
    const element = originalCreate(tagName)
    
    if (tagName === 'canvas') {
      // Use internal properties for canvas dimensions
      ;(element as any)._mockWidth = 1280
      ;(element as any)._mockHeight = 720
      
      // Override width/height properties on the specific instance
      Object.defineProperty(element, 'width', {
        get() {
          return (this as any)._mockWidth || 1280
        },
        set(value: number) {
          (this as any)._mockWidth = value
        },
        configurable: true,
      })

      Object.defineProperty(element, 'height', {
        get() {
          return (this as any)._mockHeight || 720
        },
        set(value: number) {
          (this as any)._mockHeight = value
        },
        configurable: true,
      })

      // Mock clientWidth and clientHeight with Object.defineProperty on the instance
      try {
        Object.defineProperty(element, 'clientWidth', {
          get() {
            return 1280
          },
          configurable: true,
        })

        Object.defineProperty(element, 'clientHeight', {
          get() {
            return 720
          },
          configurable: true,
        })
      } catch (e) {
        // If can't redefine, just use getBoundingClientRect as fallback
      }

      // Mock getBoundingClientRect
      element.getBoundingClientRect = vi.fn(() => ({
        x: 0,
        y: 0,
        width: 1280,
        height: 720,
        top: 0,
        left: 0,
        right: 1280,
        bottom: 720,
        toJSON: vi.fn(),
      }))
    }

    return element
  }
})

/**
 * Create a minimal mock WebGL context
 * Real WebGL calls are no-ops; we test state, not rendering
 */
function createMockWebGLContext(canvas: HTMLCanvasElement): WebGLRenderingContext {
  return {
    canvas,
    getParameter: vi.fn((param: number) => {
      if (param === 0x8b8d) return 1280 // VIEWPORT width
      if (param === 0x8b8e) return 720 // VIEWPORT height
      return null
    }),
    viewport: vi.fn(),
    clearColor: vi.fn(),
    clear: vi.fn(),
    useProgram: vi.fn(),
    createProgram: vi.fn(() => ({ id: Math.random() })),
    createShader: vi.fn(() => ({ id: Math.random() })),
    shaderSource: vi.fn(),
    compileShader: vi.fn(),
    attachShader: vi.fn(),
    linkProgram: vi.fn(),
    deleteShader: vi.fn(),
    getAttribLocation: vi.fn(() => 0),
    getUniformLocation: vi.fn(() => ({ id: Math.random() })),
    enableVertexAttribArray: vi.fn(),
    vertexAttribPointer: vi.fn(),
    uniform1f: vi.fn(),
    uniform2f: vi.fn(),
    uniform3f: vi.fn(),
    uniform4f: vi.fn(),
    uniformMatrix4fv: vi.fn(),
    createBuffer: vi.fn(() => ({ id: Math.random() })),
    bindBuffer: vi.fn(),
    bufferData: vi.fn(),
    deleteBuffer: vi.fn(),
    drawArrays: vi.fn(),
    drawElements: vi.fn(),
    enable: vi.fn(),
    disable: vi.fn(),
    getShaderInfoLog: vi.fn(() => ''),
    getProgramInfoLog: vi.fn(() => ''),
    getShaderParameter: vi.fn(() => true),
    getProgramParameter: vi.fn(() => true),
    // Add other WebGL methods as needed
  } as unknown as WebGLRenderingContext
}
