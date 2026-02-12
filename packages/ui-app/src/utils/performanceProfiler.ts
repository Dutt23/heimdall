/**
 * Performance Profiler - Measurement Utilities for WASM Viewport Culling
 *
 * Measures and compares rendering performance with/without viewport culling:
 * - WASM query time (spatial index operations)
 * - Frame render time (start to GPU update)
 * - Point upload time (GPU buffer operations)
 * - Point count before/after culling
 *
 * Use cases:
 * - A/B testing culling impact on frame time
 * - Measuring WASM query performance
 * - Comparing GPU upload costs across different point counts
 * - Generating performance reports for analysis
 */

export interface PerformanceMetrics {
  // Timing measurements (milliseconds)
  wasmQueryTimeMs: number
  frameRenderTimeMs: number
  pointUploadTimeMs: number

  // Point counts
  totalPointCount: number
  culledPointCount: number

  // Calculated metrics
  cullingRatio: number // (total - culled) / total

  // Timestamps
  timestamp: number
}

export interface PerformanceReport {
  mode: 'culled' | 'unculled'
  sessionDuration: number
  metrics: PerformanceMetrics[]

  // Aggregate statistics
  avgWasmQueryTime: number
  avgFrameRenderTime: number
  avgPointUploadTime: number
  avgCullingRatio: number
  avgTotalPoints: number
  avgCulledPoints: number

  // Min/max values
  minFrameTime: number
  maxFrameTime: number
  p95FrameTime: number
  p99FrameTime: number
}

export interface ComparisonResult {
  culled: PerformanceReport
  unculled: PerformanceReport

  // Improvement metrics (positive = improvement)
  frameTimeImprovement: number // percentage
  queryTimeOverhead: number // milliseconds
  cullingEffectiveness: number // percentage of points culled
}

export class PerformanceProfiler {
  private mode: 'culled' | 'unculled' = 'culled'
  private isRecording = false
  private metrics: PerformanceMetrics[] = []
  private startTime = 0

  // Frame measurement state
  private frameStartTime = 0
  private frameRenderTimeMs = 0

  // Upload measurement state
  private uploadStartTime = 0
  private uploadTimeMs = 0

  constructor(mode: 'culled' | 'unculled' = 'culled') {
    this.mode = mode
  }

  /**
   * Start recording performance metrics
   */
  start(): void {
    if (this.isRecording) {
      console.warn('[PerformanceProfiler] Already recording')
      return
    }
    this.isRecording = true
    this.metrics = []
    this.startTime = performance.now()
    console.log(`[PerformanceProfiler] Started recording (${this.mode} mode)`)
  }

  /**
   * Stop recording and return metrics
   */
  stop(): PerformanceReport {
    if (!this.isRecording) {
      console.warn('[PerformanceProfiler] Not recording')
      return this.generateEmptyReport()
    }

    this.isRecording = false
    const endTime = performance.now()
    const duration = endTime - this.startTime

    console.log(
      `[PerformanceProfiler] Stopped recording. ` +
      `Duration: ${duration.toFixed(2)}ms, Metrics: ${this.metrics.length}`
    )

    return this.generateReport(duration)
  }

  /**
   * Record a single frame measurement
   *
   * @param params Measurement parameters from render loop
   */
  recordFrame(params: {
    wasmQueryTimeMs: number
    totalPointCount: number
    culledPointCount: number
    frameRenderTimeMs: number
    pointUploadTimeMs: number
  }): void {
    if (!this.isRecording) return

    const metric: PerformanceMetrics = {
      wasmQueryTimeMs: params.wasmQueryTimeMs,
      frameRenderTimeMs: params.frameRenderTimeMs,
      pointUploadTimeMs: params.pointUploadTimeMs,
      totalPointCount: params.totalPointCount,
      culledPointCount: params.culledPointCount,
      cullingRatio: params.totalPointCount > 0
        ? (params.totalPointCount - params.culledPointCount) / params.totalPointCount
        : 0,
      timestamp: performance.now()
    }

    this.metrics.push(metric)
  }

  /**
   * Mark the start of a frame
   */
  markFrameStart(): void {
    this.frameStartTime = performance.now()
  }

  /**
   * Mark the end of a frame and return elapsed time
   */
  markFrameEnd(): number {
    if (this.frameStartTime === 0) {
      console.warn('[PerformanceProfiler] Frame start not marked')
      return 0
    }
    this.frameRenderTimeMs = performance.now() - this.frameStartTime
    this.frameStartTime = 0
    return this.frameRenderTimeMs
  }

  /**
   * Get the last recorded frame time
   */
  getLastFrameTime(): number {
    return this.frameRenderTimeMs
  }

  /**
   * Mark the start of a GPU upload operation
   */
  markUploadStart(): void {
    this.uploadStartTime = performance.now()
  }

  /**
   * Mark the end of a GPU upload and return elapsed time
   */
  markUploadEnd(): number {
    if (this.uploadStartTime === 0) {
      console.warn('[PerformanceProfiler] Upload start not marked')
      return 0
    }
    this.uploadTimeMs = performance.now() - this.uploadStartTime
    this.uploadStartTime = 0
    return this.uploadTimeMs
  }

  /**
   * Get the last recorded upload time
   */
  getLastUploadTime(): number {
    return this.uploadTimeMs
  }

  /**
   * Get current recording state
   */
  isActive(): boolean {
    return this.isRecording
  }

  /**
   * Get number of recorded metrics
   */
  getMetricsCount(): number {
    return this.metrics.length
  }

  /**
   * Get all recorded metrics
   */
  getMetrics(): PerformanceMetrics[] {
    return [...this.metrics]
  }

  /**
   * Generate performance report from recorded metrics
   */
  private generateReport(duration: number): PerformanceReport {
    if (this.metrics.length === 0) {
      return this.generateEmptyReport()
    }

    // Calculate averages
    const avgWasmQueryTime = this.calculateAverage(
      this.metrics.map(m => m.wasmQueryTimeMs)
    )
    const avgFrameRenderTime = this.calculateAverage(
      this.metrics.map(m => m.frameRenderTimeMs)
    )
    const avgPointUploadTime = this.calculateAverage(
      this.metrics.map(m => m.pointUploadTimeMs)
    )
    const avgCullingRatio = this.calculateAverage(
      this.metrics.map(m => m.cullingRatio)
    )
    const avgTotalPoints = this.calculateAverage(
      this.metrics.map(m => m.totalPointCount)
    )
    const avgCulledPoints = this.calculateAverage(
      this.metrics.map(m => m.culledPointCount)
    )

    // Calculate percentiles for frame time
    const frameTimes = this.metrics.map(m => m.frameRenderTimeMs).sort((a, b) => a - b)
    const minFrameTime = frameTimes[0]
    const maxFrameTime = frameTimes[frameTimes.length - 1]
    const p95FrameTime = frameTimes[Math.floor(frameTimes.length * 0.95)]
    const p99FrameTime = frameTimes[Math.floor(frameTimes.length * 0.99)]

    return {
      mode: this.mode,
      sessionDuration: duration,
      metrics: this.metrics,
      avgWasmQueryTime,
      avgFrameRenderTime,
      avgPointUploadTime,
      avgCullingRatio,
      avgTotalPoints,
      avgCulledPoints,
      minFrameTime,
      maxFrameTime,
      p95FrameTime: p95FrameTime || minFrameTime,
      p99FrameTime: p99FrameTime || minFrameTime
    }
  }

  /**
   * Generate empty report for when no metrics recorded
   */
  private generateEmptyReport(): PerformanceReport {
    return {
      mode: this.mode,
      sessionDuration: 0,
      metrics: [],
      avgWasmQueryTime: 0,
      avgFrameRenderTime: 0,
      avgPointUploadTime: 0,
      avgCullingRatio: 0,
      avgTotalPoints: 0,
      avgCulledPoints: 0,
      minFrameTime: 0,
      maxFrameTime: 0,
      p95FrameTime: 0,
      p99FrameTime: 0
    }
  }

  /**
   * Calculate average of array of numbers
   */
  private calculateAverage(values: number[]): number {
    if (values.length === 0) return 0
    const sum = values.reduce((a, b) => a + b, 0)
    return sum / values.length
  }

  /**
   * Export metrics as JSON
   */
  exportJSON(): string {
    return JSON.stringify({
      mode: this.mode,
      metrics: this.metrics,
      timestamp: new Date().toISOString()
    }, null, 2)
  }

  /**
   * Export metrics as CSV
   */
  exportCSV(): string {
    if (this.metrics.length === 0) {
      return 'No metrics to export'
    }

    const headers = [
      'timestamp',
      'wasmQueryTimeMs',
      'frameRenderTimeMs',
      'pointUploadTimeMs',
      'totalPointCount',
      'culledPointCount',
      'cullingRatio'
    ]

    const rows = this.metrics.map(m => [
      m.timestamp,
      m.wasmQueryTimeMs.toFixed(3),
      m.frameRenderTimeMs.toFixed(3),
      m.pointUploadTimeMs.toFixed(3),
      m.totalPointCount,
      m.culledPointCount,
      m.cullingRatio.toFixed(4)
    ])

    const csv = [
      headers.join(','),
      ...rows.map(r => r.join(','))
    ].join('\n')

    return csv
  }

  /**
   * Set the profiling mode
   */
  setMode(mode: 'culled' | 'unculled'): void {
    this.mode = mode
  }

  /**
   * Get current mode
   */
  getMode(): 'culled' | 'unculled' {
    return this.mode
  }

  /**
   * Clear all recorded metrics
   */
  clear(): void {
    this.metrics = []
    this.isRecording = false
    this.frameStartTime = 0
    this.uploadStartTime = 0
    this.frameRenderTimeMs = 0
    this.uploadTimeMs = 0
  }
}

/**
 * Utility to compare two performance reports and compute improvement metrics
 */
export function compareReports(culled: PerformanceReport, unculled: PerformanceReport): ComparisonResult {
  const frameTimeImprovement = unculled.avgFrameRenderTime > 0
    ? ((unculled.avgFrameRenderTime - culled.avgFrameRenderTime) / unculled.avgFrameRenderTime) * 100
    : 0

  const queryTimeOverhead = culled.avgWasmQueryTime - unculled.avgWasmQueryTime

  const cullingEffectiveness = unculled.avgTotalPoints > 0
    ? (unculled.avgCulledPoints / unculled.avgTotalPoints) * 100
    : 0

  return {
    culled,
    unculled,
    frameTimeImprovement,
    queryTimeOverhead,
    cullingEffectiveness
  }
}

/**
 * Format comparison result as readable text
 */
export function formatComparison(comparison: ComparisonResult): string {
  return `
Performance Comparison Report
==============================

Frame Time Performance:
  Unculled: ${comparison.unculled.avgFrameRenderTime.toFixed(2)}ms avg
  Culled:   ${comparison.culled.avgFrameRenderTime.toFixed(2)}ms avg
  Improvement: ${comparison.frameTimeImprovement.toFixed(1)}%

WASM Query Time:
  Unculled: ${comparison.unculled.avgWasmQueryTime.toFixed(3)}ms
  Culled:   ${comparison.culled.avgWasmQueryTime.toFixed(3)}ms
  Overhead: ${comparison.queryTimeOverhead.toFixed(3)}ms

Culling Effectiveness:
  Points removed: ${comparison.cullingEffectiveness.toFixed(1)}%
  Avg total points: ${comparison.unculled.avgTotalPoints.toFixed(0)}
  Avg rendered points: ${comparison.culled.avgCulledPoints.toFixed(0)}

Frame Time Statistics:
  Culled:   min=${comparison.culled.minFrameTime.toFixed(2)}ms, max=${comparison.culled.maxFrameTime.toFixed(2)}ms, p95=${comparison.culled.p95FrameTime.toFixed(2)}ms
  Unculled: min=${comparison.unculled.minFrameTime.toFixed(2)}ms, max=${comparison.unculled.maxFrameTime.toFixed(2)}ms, p95=${comparison.unculled.p95FrameTime.toFixed(2)}ms
  `
}
