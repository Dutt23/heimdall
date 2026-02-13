/**
 * Point Renderer - Rendering Layer (Data Plane)
 *
 * Responsibilities:
 * - Efficient WebGL rendering of points
 * - GPU buffer management
 * - Shader program execution
 * - Camera transforms in vertex shader
 *
 * Non-responsibilities:
 * - Styling decisions (colors, sizes) → Styling Layer
 * - Interaction handling → Interaction Layer
 * - Business logic or state management → Control Plane
 *
 * This renderer is style-agnostic and accepts colors as numeric data.
 * Visual styling decisions should be made in the Styling Layer and
 * passed to this renderer as parameters.
 *
 * Architecture: See feature/style-guidance.md for layer separation principles.
 */

export interface Point {
  x: number
  y: number
  color?: [number, number, number, number] // RGBA
  isSelected?: boolean
}

export class PointRenderer {
  private gl: WebGLRenderingContext
  private program: WebGLProgram | null = null
  private positionBuffer: WebGLBuffer | null = null
  private colorBuffer: WebGLBuffer | null = null
  private selectionBuffer: WebGLBuffer | null = null
  private pointCount = 0

  constructor(gl: WebGLRenderingContext) {
    this.gl = gl
    console.log('[PointRenderer] Initializing with WebGL context:', gl ? 'valid' : 'invalid')
    this.initialize()
  }

  private initialize() {
    const gl = this.gl
    if (!gl) {
      console.error('[PointRenderer] No WebGL context available')
      return
    }

    // Vertex shader
    const vertexShaderSource = `
      attribute vec2 a_position;
      attribute vec4 a_color;
      attribute float a_selected;
      varying vec4 v_color;
      varying float v_selected;
      uniform vec2 u_resolution;
      uniform vec2 u_camera;
      uniform float u_zoom;

      void main() {
        vec2 pos = (a_position - u_camera) * u_zoom;
        vec2 clipSpace = (pos / u_resolution) * 2.0 - 1.0;
        gl_Position = vec4(clipSpace * vec2(1, -1), 0, 1);
        // Dynamic sizing based on zoom level
        // Linear: 3px at zoom 0.1, 23px at zoom 10.0
        float baseSize = 3.0 + (u_zoom * 2.0);
        float clampedSize = clamp(baseSize, 3.0, 12.0);
        // Selected items are 30% larger
        gl_PointSize = a_selected > 0.5 ? clampedSize * 1.3 : clampedSize;
        v_color = a_color;
        v_selected = a_selected;
      }
    `

    // Fragment shader
    const fragmentShaderSource = `
      precision mediump float;
      varying vec4 v_color;
      varying float v_selected;

      void main() {
        vec2 coord = gl_PointCoord - vec2(0.5);
        if (length(coord) > 0.5) {
          discard;
        }
        // Apply yellow tint for selected items (60% yellow, 40% original color)
        vec4 color = v_color;
        if (v_selected > 0.5) {
          color = mix(v_color, vec4(1.0, 1.0, 0.0, 1.0), 0.6);
        }
        gl_FragColor = color;
      }
    `

    // Compile shaders
    console.log('[PointRenderer] Compiling shaders...')
    const vertexShader = this.compileShader(gl.VERTEX_SHADER, vertexShaderSource)
    const fragmentShader = this.compileShader(gl.FRAGMENT_SHADER, fragmentShaderSource)

    if (!vertexShader || !fragmentShader) {
      console.error('[PointRenderer] Failed to compile shaders')
      return
    }
    console.log('[PointRenderer] Shaders compiled successfully')

    // Create program
    const program = gl.createProgram()
    if (!program) return

    gl.attachShader(program, vertexShader)
    gl.attachShader(program, fragmentShader)
    gl.linkProgram(program)

    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error('[PointRenderer] Failed to link program:', gl.getProgramInfoLog(program))
      return
    }

    this.program = program
    console.log('[PointRenderer] Program linked successfully')

    // Create buffers
    this.positionBuffer = gl.createBuffer()
    this.colorBuffer = gl.createBuffer()
    this.selectionBuffer = gl.createBuffer()
    console.log('[PointRenderer] Buffers created:', {
      position: !!this.positionBuffer,
      color: !!this.colorBuffer,
      selection: !!this.selectionBuffer
    })
  }

  private compileShader(type: number, source: string): WebGLShader | null {
    const gl = this.gl
    const shader = gl.createShader(type)
    if (!shader) return null

    gl.shaderSource(shader, source)
    gl.compileShader(shader)

    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      console.error('Shader compile error:', gl.getShaderInfoLog(shader))
      gl.deleteShader(shader)
      return null
    }

    return shader
  }

  setPoints(points: Point[]) {
    const gl = this.gl
    if (!this.positionBuffer || !this.colorBuffer || !this.selectionBuffer) {
      console.error('[PointRenderer] Buffers not initialized, skipping setPoints')
      return
    }

    // Extract positions, colors, and selection states
    const positions: number[] = []
    const colors: number[] = []
    const selection: number[] = []

    for (const point of points) {
      positions.push(point.x, point.y)
      const color = point.color || [1, 1, 1, 1]
      colors.push(...color)
      selection.push(point.isSelected ? 1.0 : 0.0)
    }

    console.log('[PointRenderer] setPoints:', {
      pointCount: points.length,
      hasPositions: positions.length > 0,
      sampleColor: points[0]?.color,
      samplePosition: [points[0]?.x, points[0]?.y]
    })

    // Upload position data
    gl.bindBuffer(gl.ARRAY_BUFFER, this.positionBuffer)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(positions), gl.STATIC_DRAW)

    // Upload color data
    gl.bindBuffer(gl.ARRAY_BUFFER, this.colorBuffer)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(colors), gl.STATIC_DRAW)

    // Upload selection data
    gl.bindBuffer(gl.ARRAY_BUFFER, this.selectionBuffer)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(selection), gl.STATIC_DRAW)

    this.pointCount = points.length
  }

  render(width: number, height: number, cameraX: number, cameraY: number, zoom: number) {
    const gl = this.gl
    if (!this.program) {
      console.error('[PointRenderer] No program, skipping render')
      return
    }
    if (!this.positionBuffer || !this.colorBuffer || !this.selectionBuffer) {
      console.error('[PointRenderer] Buffers not initialized, skipping render')
      return
    }
    if (this.pointCount === 0) {
      // Silently skip if no points - this is normal
      return
    }

    gl.useProgram(this.program)

    // Check for WebGL errors before rendering
    let err = gl.getError()
    if (err) {
      console.error('[PointRenderer] WebGL error before render:', err)
    }

    // Set uniforms
    const resolutionLoc = gl.getUniformLocation(this.program, 'u_resolution')
    const cameraLoc = gl.getUniformLocation(this.program, 'u_camera')
    const zoomLoc = gl.getUniformLocation(this.program, 'u_zoom')

    if (!resolutionLoc || !cameraLoc || !zoomLoc) {
      console.error('[PointRenderer] Failed to get uniform locations')
      return
    }

    gl.uniform2f(resolutionLoc, width, height)
    gl.uniform2f(cameraLoc, cameraX, cameraY)
    gl.uniform1f(zoomLoc, zoom)

    console.log('[PointRenderer] Uniforms set:', { width, height, cameraX, cameraY, zoom })

    // Bind position buffer
    const positionLoc = gl.getAttribLocation(this.program, 'a_position')
    if (positionLoc === -1) {
      console.error('[PointRenderer] Failed to get a_position location')
      return
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.positionBuffer)
    gl.enableVertexAttribArray(positionLoc)
    gl.vertexAttribPointer(positionLoc, 2, gl.FLOAT, false, 0, 0)

    // Bind color buffer
    const colorLoc = gl.getAttribLocation(this.program, 'a_color')
    if (colorLoc === -1) {
      console.error('[PointRenderer] Failed to get a_color location')
      return
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.colorBuffer)
    gl.enableVertexAttribArray(colorLoc)
    gl.vertexAttribPointer(colorLoc, 4, gl.FLOAT, false, 0, 0)

    // Bind selection buffer
    const selectedLoc = gl.getAttribLocation(this.program, 'a_selected')
    if (selectedLoc === -1) {
      console.error('[PointRenderer] Failed to get a_selected location')
      return
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.selectionBuffer)
    gl.enableVertexAttribArray(selectedLoc)
    gl.vertexAttribPointer(selectedLoc, 1, gl.FLOAT, false, 0, 0)

    // Draw points
    console.log('[PointRenderer] Drawing', this.pointCount, 'points')
    gl.drawArrays(gl.POINTS, 0, this.pointCount)

    // Check for errors after drawing
    const err2 = gl.getError()
    if (err2) {
      console.error('[PointRenderer] WebGL error after drawArrays:', err2)
    }
  }

  dispose() {
    const gl = this.gl
    if (this.positionBuffer) gl.deleteBuffer(this.positionBuffer)
    if (this.colorBuffer) gl.deleteBuffer(this.colorBuffer)
    if (this.selectionBuffer) gl.deleteBuffer(this.selectionBuffer)
    if (this.program) gl.deleteProgram(this.program)
  }
}
