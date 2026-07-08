import { defineConfig } from 'vitest/config'
import react from '@vitejs/plugin-react'

/**
 * Deterministic test environment for viewport UI testing
 *
 * Fixed parameters:
 * - Canvas size: 1280×720 (constant, no resizing)
 * - Device pixel ratio: 1 (no scaling)
 * - Time: Frozen (use vi.useFakeTimers())
 * - Animations: Disabled (prefers-reduced-motion)
 * - Random: Seeded (Math.random() is deterministic)
 */
export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    exclude: [
      'node_modules',
      'dist',
      'src/test/playwright/**', // Exclude Playwright tests
    ],
    pool: 'forks',
    poolOptions: {
      forks: {
        singleFork: true,
      },
    },
    coverage: {
      provider: 'v8',
      reporter: ['text', 'json', 'html'],
      exclude: [
        'node_modules/',
        'src/test/',
      ],
    },
  },
  resolve: {
    alias: {
      '@': '/src',
    },
  },
})
