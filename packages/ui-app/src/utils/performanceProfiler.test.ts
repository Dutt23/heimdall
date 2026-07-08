import { describe, it, expect, beforeEach, vi } from 'vitest'
import {
  PerformanceProfiler,
  compareReports,
  formatComparison,
  type PerformanceReport
} from './performanceProfiler'

describe('PerformanceProfiler', () => {
  let profiler: PerformanceProfiler

  beforeEach(() => {
    profiler = new PerformanceProfiler('culled')
    vi.useFakeTimers()
  })

  describe('initialization', () => {
    it('should create profiler with default mode', () => {
      expect(profiler.getMode()).toBe('culled')
      expect(profiler.isActive()).toBe(false)
    })

    it('should create profiler with specified mode', () => {
      const uncullProfiler = new PerformanceProfiler('unculled')
      expect(uncullProfiler.getMode()).toBe('unculled')
    })
  })

  describe('recording lifecycle', () => {
    it('should start recording', () => {
      profiler.start()
      expect(profiler.isActive()).toBe(true)
      expect(profiler.getMetricsCount()).toBe(0)
    })

    it('should not start if already recording', () => {
      profiler.start()
      const warnSpy = vi.spyOn(console, 'warn')
      profiler.start()
      expect(warnSpy).toHaveBeenCalledWith('[PerformanceProfiler] Already recording')
    })

    it('should stop recording', () => {
      profiler.start()
      vi.advanceTimersByTime(100)
      const report = profiler.stop()
      expect(profiler.isActive()).toBe(false)
      // Duration should be recorded (even if small with fake timers)
      expect(report.sessionDuration).toBeGreaterThanOrEqual(0)
      expect(report.sessionDuration).toBeDefined()
    })

    it('should not stop if not recording', () => {
      const warnSpy = vi.spyOn(console, 'warn')
      const report = profiler.stop()
      expect(warnSpy).toHaveBeenCalledWith('[PerformanceProfiler] Not recording')
      expect(report.metrics.length).toBe(0)
    })
  })

  describe('metric recording', () => {
    beforeEach(() => {
      profiler.start()
    })

    it('should record frame metrics', () => {
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      expect(profiler.getMetricsCount()).toBe(1)
      const metrics = profiler.getMetrics()
      expect(metrics[0].wasmQueryTimeMs).toBe(0.5)
      expect(metrics[0].totalPointCount).toBe(1000)
      expect(metrics[0].culledPointCount).toBe(200)
    })

    it('should calculate culling ratio correctly', () => {
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 300,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      const metrics = profiler.getMetrics()
      const expected = (1000 - 300) / 1000 // 0.7
      expect(metrics[0].cullingRatio).toBe(expected)
    })

    it('should record multiple frames', () => {
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      profiler.recordFrame({
        wasmQueryTimeMs: 0.6,
        totalPointCount: 1200,
        culledPointCount: 250,
        frameRenderTimeMs: 17.2,
        pointUploadTimeMs: 2.3
      })

      expect(profiler.getMetricsCount()).toBe(2)
    })

    it('should not record metrics when not active', () => {
      profiler.stop()
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      expect(profiler.getMetricsCount()).toBe(0)
    })
  })

  describe('frame timing', () => {
    it('should mark and measure frame time', () => {
      profiler.markFrameStart()
      vi.advanceTimersByTime(16.67)
      const elapsed = profiler.markFrameEnd()

      expect(elapsed).toBeGreaterThan(0)
      expect(profiler.getLastFrameTime()).toBe(elapsed)
    })

    it('should warn if frame end marked without start', () => {
      const warnSpy = vi.spyOn(console, 'warn')
      const elapsed = profiler.markFrameEnd()

      expect(warnSpy).toHaveBeenCalledWith('[PerformanceProfiler] Frame start not marked')
      expect(elapsed).toBe(0)
    })

    it('should track last frame time', () => {
      profiler.markFrameStart()
      vi.advanceTimersByTime(20)
      profiler.markFrameEnd()

      expect(profiler.getLastFrameTime()).toBeGreaterThan(0)
    })
  })

  describe('upload timing', () => {
    it('should mark and measure upload time', () => {
      profiler.markUploadStart()
      vi.advanceTimersByTime(2.5)
      const elapsed = profiler.markUploadEnd()

      expect(elapsed).toBeGreaterThan(0)
      expect(profiler.getLastUploadTime()).toBe(elapsed)
    })

    it('should warn if upload end marked without start', () => {
      const warnSpy = vi.spyOn(console, 'warn')
      const elapsed = profiler.markUploadEnd()

      expect(warnSpy).toHaveBeenCalledWith('[PerformanceProfiler] Upload start not marked')
      expect(elapsed).toBe(0)
    })
  })

  describe('reporting', () => {
    beforeEach(() => {
      profiler.start()
    })

    it('should generate report with basic structure', () => {
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      vi.advanceTimersByTime(50)
      const report = profiler.stop()

      expect(report.mode).toBe('culled')
      expect(report.sessionDuration).toBeGreaterThan(0)
      expect(report.metrics.length).toBe(1)
    })

    it('should calculate aggregate statistics', () => {
      profiler.recordFrame({
        wasmQueryTimeMs: 0.4,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.0,
        pointUploadTimeMs: 2.0
      })

      profiler.recordFrame({
        wasmQueryTimeMs: 0.6,
        totalPointCount: 1200,
        culledPointCount: 300,
        frameRenderTimeMs: 17.0,
        pointUploadTimeMs: 2.2
      })

      const report = profiler.stop()

      expect(report.avgWasmQueryTime).toBe(0.5)
      expect(report.avgFrameRenderTime).toBe(16.5)
      expect(report.avgPointUploadTime).toBe(2.1)
      expect(report.avgTotalPoints).toBe(1100)
      expect(report.avgCulledPoints).toBe(250)
    })

    it('should calculate frame time percentiles', () => {
      // Record 20 frames with increasing times
      for (let i = 0; i < 20; i++) {
        profiler.recordFrame({
          wasmQueryTimeMs: 0.5,
          totalPointCount: 1000,
          culledPointCount: 200,
          frameRenderTimeMs: 10 + i, // 10 to 29
          pointUploadTimeMs: 2.0
        })
      }

      const report = profiler.stop()

      expect(report.minFrameTime).toBe(10)
      expect(report.maxFrameTime).toBe(29)
      expect(report.p95FrameTime).toBeGreaterThan(report.minFrameTime)
      expect(report.p95FrameTime).toBeLessThanOrEqual(report.maxFrameTime)
    })

    it('should handle empty metrics gracefully', () => {
      const report = profiler.stop()

      expect(report.metrics.length).toBe(0)
      expect(report.avgFrameRenderTime).toBe(0)
      expect(report.avgWasmQueryTime).toBe(0)
    })

    it('should calculate culling ratio average', () => {
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200, // 80% culled
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 400, // 60% culled
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      const report = profiler.stop()
      const expected = (0.8 + 0.6) / 2 // 0.7
      expect(report.avgCullingRatio).toBe(expected)
    })
  })

  describe('mode management', () => {
    it('should change mode', () => {
      expect(profiler.getMode()).toBe('culled')
      profiler.setMode('unculled')
      expect(profiler.getMode()).toBe('unculled')
    })

    it('should preserve mode in report', () => {
      profiler.setMode('unculled')
      profiler.start()
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })
      const report = profiler.stop()

      expect(report.mode).toBe('unculled')
    })
  })

  describe('export functionality', () => {
    beforeEach(() => {
      profiler.start()
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })
      profiler.stop()
    })

    it('should export metrics as JSON', () => {
      const json = profiler.exportJSON()
      const parsed = JSON.parse(json)

      expect(parsed.mode).toBe('culled')
      expect(parsed.metrics.length).toBe(1)
      expect(parsed.timestamp).toBeDefined()
    })

    it('should export metrics as CSV', () => {
      const csv = profiler.exportCSV()

      expect(csv).toContain('timestamp')
      expect(csv).toContain('wasmQueryTimeMs')
      expect(csv).toContain('frameRenderTimeMs')
      expect(csv).toContain('0.5')
      expect(csv).toContain('1000')
    })

    it('should handle empty metrics in CSV export', () => {
      const emptyProfiler = new PerformanceProfiler()
      const csv = emptyProfiler.exportCSV()
      expect(csv).toBe('No metrics to export')
    })
  })

  describe('clear functionality', () => {
    it('should clear all metrics', () => {
      profiler.start()
      profiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 200,
        frameRenderTimeMs: 16.5,
        pointUploadTimeMs: 2.1
      })

      expect(profiler.getMetricsCount()).toBe(1)

      profiler.clear()

      expect(profiler.getMetricsCount()).toBe(0)
      expect(profiler.isActive()).toBe(false)
    })

    it('should reset timing state on clear', () => {
      profiler.markFrameStart()
      profiler.markUploadStart()

      profiler.clear()

      // Should not throw when marking end
      profiler.markFrameEnd()
      profiler.markUploadEnd()
    })
  })
})

describe('compareReports', () => {
  let culledReport: PerformanceReport
  let uncullecReport: PerformanceReport

  beforeEach(() => {
    // Create culled report with good performance
    const culledProfiler = new PerformanceProfiler('culled')
    culledProfiler.start()
    for (let i = 0; i < 10; i++) {
      culledProfiler.recordFrame({
        wasmQueryTimeMs: 0.5,
        totalPointCount: 1000,
        culledPointCount: 800,
        frameRenderTimeMs: 10.0,
        pointUploadTimeMs: 1.5
      })
    }
    culledReport = culledProfiler.stop()

    // Create unculled report with worse performance
    const uncullProfiler = new PerformanceProfiler('unculled')
    uncullProfiler.start()
    for (let i = 0; i < 10; i++) {
      uncullProfiler.recordFrame({
        wasmQueryTimeMs: 0.0,
        totalPointCount: 1000,
        culledPointCount: 0,
        frameRenderTimeMs: 25.0,
        pointUploadTimeMs: 5.0
      })
    }
    uncullecReport = uncullProfiler.stop()
  })

  it('should calculate frame time improvement', () => {
    const comparison = compareReports(culledReport, uncullecReport)

    // (25 - 10) / 25 * 100 = 60%
    expect(comparison.frameTimeImprovement).toBeCloseTo(60, 1)
  })

  it('should calculate query time overhead', () => {
    const comparison = compareReports(culledReport, uncullecReport)

    // 0.5 - 0.0 = 0.5ms
    expect(comparison.queryTimeOverhead).toBeCloseTo(0.5, 1)
  })

  it('should calculate culling effectiveness', () => {
    const comparison = compareReports(culledReport, uncullecReport)

    // 0 / 1000 * 100 = 0% (unculled removes 0 points)
    expect(comparison.cullingEffectiveness).toBe(0)
  })
})

describe('formatComparison', () => {
  it('should generate readable comparison text', () => {
    const culledProfiler = new PerformanceProfiler('culled')
    culledProfiler.start()
    culledProfiler.recordFrame({
      wasmQueryTimeMs: 0.5,
      totalPointCount: 1000,
      culledPointCount: 800,
      frameRenderTimeMs: 10.0,
      pointUploadTimeMs: 1.5
    })
    const culledReport = culledProfiler.stop()

    const uncullProfiler = new PerformanceProfiler('unculled')
    uncullProfiler.start()
    uncullProfiler.recordFrame({
      wasmQueryTimeMs: 0.0,
      totalPointCount: 1000,
      culledPointCount: 0,
      frameRenderTimeMs: 25.0,
      pointUploadTimeMs: 5.0
    })
    const uncullReport = uncullProfiler.stop()

    const comparison = compareReports(culledReport, uncullReport)
    const text = formatComparison(comparison)

    expect(text).toContain('Performance Comparison Report')
    expect(text).toContain('Frame Time Performance')
    expect(text).toContain('10.00ms')
    expect(text).toContain('25.00ms')
    expect(text).toContain('Improvement')
  })
})
