# Playwright Testing Quick Start

Run Playwright tests for the UI Canvas component and WASM viewport culling.

## Quick Commands

```bash
# Run ALL tests (Canvas + Visual + WASM Culling)
npm run test:playwright

# Run only Canvas state tests
npm run test:playwright canvas.spec.ts

# Run only Visual regression tests
npm run test:playwright visual.spec.ts

# Run only WASM culling tests
npm run test:playwright wasm-culling.spec.ts

# Run specific test by name
npm run test:playwright -g "viewport covers all items"

# Debug a test (browser opens, step through)
npm run test:playwright wasm-culling.spec.ts --debug

# View HTML report after running tests
npm run test:playwright
# Then open: playwright-report/index.html

# Run headless (default, no browser UI)
npm run test:playwright --headless

# Run headed (browser window opens, see interactions)
npm run test:playwright --headed
```

## Test Files

### 1. canvas.spec.ts (12 tests)
State tests for camera, panning, zooming, and debug API.
- Initial load centering
- Mouse panning
- Mouse wheel zoom
- Camera invariants
- Debug API methods

**Run:** `npm run test:playwright canvas.spec.ts`

### 2. visual.spec.ts (5 tests)
Visual regression tests with screenshots.
- Initial view snapshot
- After fitToBounds snapshot
- After pan/zoom snapshot
- Canvas visibility
- Console error check

**Run:** `npm run test:playwright visual.spec.ts`

### 3. wasm-culling.spec.ts (18 tests) ✨ NEW
Tests for WASM viewport culling performance and correctness.
- Initial load culling verification
- Viewport coverage cases (all/partial/none visible)
- Pan operations and item transitions
- Zoom operations and LOD
- GPU workload reduction
- Culling consistency
- Debug overlay information
- Stress tests at scale

**Run:** `npm run test:playwright wasm-culling.spec.ts`

## Test Anatomy

Each test follows this pattern:

1. **Navigate to app** - `await page.goto('http://localhost:3000')`
2. **Wait for Canvas** - `await page.waitForFunction(() => (window as any).__graph !== undefined)`
3. **Wait for tiles** - `await waitForCanvasStable(page, 3000)`
4. **Interact** - `await dragMouse()`, `await wheelZoom()`
5. **Assert** - `expect(value).toBe(expected)`

## Debug API Methods (window.__graph)

```typescript
// Culling stats
getWasmStats(): { itemCount: number, queryTimeMs: number }

// Camera control
getCamera(): { x: number, y: number, zoom: number }
getWorldBounds(): { minX, maxX, minY, maxY }
fitToBounds(bounds): void
setCamera(x, y, zoom): void

// Tiles
getLoadedTiles(): Map<string, TileData>

// Utilities
isStable(): boolean
renderOnce(): Promise<void>
```

## Helper Functions (fixtures.ts)

```typescript
import {
  getCameraState,        // Get camera (x, y, zoom)
  getWorldBounds,        // Get viewport bounds
  getCanvasDimensions,   // Get canvas width/height
  dragMouse,             // Simulate pan gesture
  wheelZoom,             // Simulate zoom gesture
  waitForCanvasStable,   // Wait for tiles to load
  assertViewportCentered, // Verify viewport centering
} from './fixtures'

// Usage:
const camera = await getCameraState(page)
await dragMouse(page, 500, 360, 400, 360) // Pan left 100px
const zoom = camera.zoom
```

## Common Issues

### Tests hang at startup
**Problem:** WASM module or tiles not loading.
**Solution:**
```bash
# Check dev server is running
npm run dev

# In another terminal
npm run test:playwright wasm-culling.spec.ts
```

### `window.__graph` is undefined
**Problem:** Canvas component not rendering.
**Solution:**
- Check for console errors: `npm run test:playwright visual.spec.ts -g "console errors"`
- Verify Vite dev server is running: `npm run dev`

### Tests are slow
**Problem:** System load or inefficient waits.
**Solution:**
```bash
# Run tests in isolation
npm run test:playwright wasm-culling.spec.ts --workers 1
```

### Visual snapshots don't match
**Problem:** Display differences (resolution, fonts, rendering).
**Note:** wasm-culling tests don't use visual snapshots. For visual tests:
```bash
# Update snapshots (after manual verification!)
npm run test:playwright visual.spec.ts --update-snapshots
```

## Expected Results

Each test should pass in ~2-3 seconds. Total run time:
- Canvas tests: 10-15 seconds
- Visual tests: 5-10 seconds (slower due to screenshots)
- WASM Culling tests: 30-45 seconds (18 tests)
- All tests: 45-70 seconds

Example passing output:
```
✓ 35 tests passed (1m 5s)
  ✓ Canvas - Layer B: State Tests (12 tests)
  ✓ Canvas - Layer C: Visual Regression (5 tests)
  ✓ WASM Viewport Culling - Layer B: State Tests (18 tests)
```

## Performance Baselines

| Metric | Expected |
|--------|----------|
| WASM query time | < 10ms |
| Per-test time | 1-4 seconds |
| Total suite time | 60-90 seconds |
| Canvas size | 1300x900px |

## CI Integration

Tests run in GitHub Actions or similar CI:

```yaml
- name: Run Playwright tests
  run: npm run test:playwright

- name: Upload report
  if: always()
  uses: actions/upload-artifact@v3
  with:
    name: playwright-report
    path: playwright-report/
```

## Debugging Individual Tests

### 1. Debug in browser
```bash
npm run test:playwright wasm-culling.spec.ts --debug
```
Browser opens, step through interactions.

### 2. Print debug info
```typescript
// In your test
console.log('Camera:', camera)
console.log('WASM stats:', wasmStats)
console.log('Loaded tiles:', loadedTiles)
```

### 3. Slow down test
```typescript
// Add waits between steps
await page.waitForTimeout(500) // Half second pause

// Or use step API
await test.step('Do something', async () => {
  // Code here
})
```

### 4. View screenshot on failure
```bash
npm run test:playwright
# Open: playwright-report/index.html
# Failed tests show screenshots
```

## Architecture

```
Browser Instance (Chromium)
├── Web Server (Vite dev server @ localhost:3000)
│   └── App Component
│       ├── Canvas Component
│       │   ├── useCamera Hook (state management)
│       │   ├── useTileLoader Hook (tile loading)
│       │   ├── useViewportIndex Hook (WASM culling)
│       │   ├── PointRenderer (WebGL)
│       │   └── DebugOverlay (debug info)
│       └── Debug API (window.__graph)
│
└── Playwright Test Script
    ├── Fixtures (helpers for testing)
    ├── Assertions (expect)
    └── Mouse events (drag, wheel)
```

## Resources

- **Playwright docs:** https://playwright.dev
- **Canvas tests:** See canvas.spec.ts for state testing examples
- **WASM culling tests:** See wasm-culling.spec.ts for performance testing
- **Test fixtures:** See fixtures.ts for helper functions

## Next Steps

1. Run the tests: `npm run test:playwright`
2. View the report: `open playwright-report/index.html`
3. Add new tests to wasm-culling.spec.ts for new features
4. Update snapshots if UI changes: `--update-snapshots`
