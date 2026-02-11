import { defineConfig, devices } from '@playwright/test'

/**
 * Playwright Configuration for UI Testing
 *
 * Tests the Canvas component in a real browser environment.
 * Uses Chrome with software rendering for deterministic visual output.
 *
 * Key configuration:
 * - Single browser (Chrome) for consistency
 * - Software GPU mode (--disable-gpu) for deterministic rendering
 * - Headless mode for CI
 * - Screenshots on failure for debugging
 */
export default defineConfig({
  testDir: './src/test/playwright',
  testMatch: '*.spec.ts',

  // Single browser for deterministic testing
  use: {
    ...devices['Desktop Chrome'],
    // Set fixed viewport to ensure consistent canvas sizing
    // Canvas will be: (viewport.width - 300px sidebar) x viewport.height
    viewport: { width: 1600, height: 900 },
    // Software rendering for determinism
    launchArgs: ['--disable-gpu'],
  },

  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],

  webServer: {
    command: 'npm run dev',
    url: 'http://localhost:3000',
    reuseExistingServer: !process.env.CI,
    timeout: 120000,
  },

  fullyParallel: false, // Run tests sequentially to avoid port conflicts
  workers: 1,

  reporter: [['html', { outputFolder: 'playwright-report' }]],

  // Timeouts
  timeout: 30000,
  expect: {
    timeout: 5000,
  },
})
