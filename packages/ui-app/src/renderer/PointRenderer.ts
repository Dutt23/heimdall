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
}

export class PointRenderer {
  private gl: WebGLRenderingContext
  private program: WebGLProgram | null = null
  private positionBuffer: WebGLBuffer | null = null
  private colorBuffer: WebGLBuffer | null = null
  private pointCount = 0

  constructor(gl: WebGLRenderingContext) {
    this.gl = gl
    this.initialize()
  }

  private initialize() {
    const gl = this.gl

    // Vertex shader
    const vertexShaderSource = `
      attribute vec2 a_position;
      attribute vec4 a_color;
      varying vec4 v_color;
      uniform vec2 u_resolution;
      uniform vec2 u_camera;
      uniform float u_zoom;

      void main() {
        vec2 pos = (a_position - u_camera) * u_zoom;
        vec2 clipSpace = (pos / u_resolution) * 2.0 - 1.0;
        gl_Position = vec4(clipSpace * vec2(1, -1), 0, 1);
        gl_PointSize = 5.0;
        v_color = a_color;
      }
    `

    // Fragment shader
    const fragmentShaderSource = `
      precision mediump float;
      varying vec4 v_color;

      void main() {
        vec2 coord = gl_PointCoord - vec2(0.5);
        if (length(coord) > 0.5) {
          discard;
        }
        gl_FragColor = v_color;
      }
    `

    // Compile shaders
    const vertexShader = this.compileShader(gl.VERTEX_SHADER, vertexShaderSource)
    const fragmentShader = this.compileShader(gl.FRAGMENT_SHADER, fragmentShaderSource)

    if (!vertexShader || !fragmentShader) {
      console.error('Failed to compile shaders')
      return
    }

    // Create program
    const program = gl.createProgram()
    if (!program) return

    gl.attachShader(program, vertexShader)
    gl.attachShader(program, fragmentShader)
    gl.linkProgram(program)

    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error('Failed to link program:', gl.getProgramInfoLog(program))
      return
    }

    this.program = program

    // Create buffers
    this.positionBuffer = gl.createBuffer()
    this.colorBuffer = gl.createBuffer()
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
    if (!this.positionBuffer || !this.colorBuffer) return

    // Extract positions and colors
    const positions: number[] = []
    const colors: number[] = []

    for (const point of points) {
      positions.push(point.x, point.y)
      const color = point.color || [1, 1, 1, 1]
      colors.push(...color)
    }

    // Upload position data
    gl.bindBuffer(gl.ARRAY_BUFFER, this.positionBuffer)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(positions), gl.STATIC_DRAW)

    // Upload color data
    gl.bindBuffer(gl.ARRAY_BUFFER, this.colorBuffer)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(colors), gl.STATIC_DRAW)

    this.pointCount = points.length
  }

  render(width: number, height: number, cameraX: number, cameraY: number, zoom: number) {
    const gl = this.gl
    if (!this.program || !this.positionBuffer || !this.colorBuffer || this.pointCount === 0) {
      return
    }

    gl.useProgram(this.program)

    // Set uniforms
    const resolutionLoc = gl.getUniformLocation(this.program, 'u_resolution')
    const cameraLoc = gl.getUniformLocation(this.program, 'u_camera')
    const zoomLoc = gl.getUniformLocation(this.program, 'u_zoom')

    gl.uniform2f(resolutionLoc, width, height)
    gl.uniform2f(cameraLoc, cameraX, cameraY)
    gl.uniform1f(zoomLoc, zoom)

    // Bind position buffer
    const positionLoc = gl.getAttribLocation(this.program, 'a_position')
    gl.bindBuffer(gl.ARRAY_BUFFER, this.positionBuffer)
    gl.enableVertexAttribArray(positionLoc)
    gl.vertexAttribPointer(positionLoc, 2, gl.FLOAT, false, 0, 0)

    // Bind color buffer
    const colorLoc = gl.getAttribLocation(this.program, 'a_color')
    gl.bindBuffer(gl.ARRAY_BUFFER, this.colorBuffer)
    gl.enableVertexAttribArray(colorLoc)
    gl.vertexAttribPointer(colorLoc, 4, gl.FLOAT, false, 0, 0)

    // Draw points
    gl.drawArrays(gl.POINTS, 0, this.pointCount)
  }

  dispose() {
    const gl = this.gl
    if (this.positionBuffer) gl.deleteBuffer(this.positionBuffer)
    if (this.colorBuffer) gl.deleteBuffer(this.colorBuffer)
    if (this.program) gl.deleteProgram(this.program)
  }
}
