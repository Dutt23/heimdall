# Playwright Test Failures Analysis

## Summary
**11 out of 19 tests failing** - All failures are related to incorrect canvas dimension assumptions in the debug API and test expectations.

## Test Results
```
✅ Passed: 8 tests
❌ Failed: 11 tests
⏱️  Duration: 18.9 seconds
```

## Root Cause

The tests assume the canvas is **1280x720** pixels, but the actual dimensions are:

| Component | Size |
|-----------|------|
| Browser Viewport (playwright.config.ts) | 1600 × 900 |
| Side Panel (App.css) | 300px wide |
| **Canvas Actual Size** | **1300 × 900** |

### Why 1300×900?
- Playwright viewport: 1600px wide
- App has 2-column layout: `.canvas-container` (flex: 1) + `.side-panel` (width: 300px)
- Canvas gets: 1600 - 300 = **1300px** width
- Canvas gets full viewport height: **900px**

## Issues in the Code

### Issue 1: Canvas.tsx Debug API - Line 166-170
**Problem:** Uses hardcoded 1280×720 fallback instead of reading actual canvas dimensions

```typescript
// ❌ WRONG
getWorldBounds: () => {
  const vp = getViewport(canvasRef.current?.width || 1280, canvasRef.current?.height || 720)
  return {
    minX: vp.x,
    maxX: vp.x + vp.width,
    minY: vp.y,
    maxY: vp.y + vp.height,
  }
}
```

The problem: `canvasRef.current?.width` IS being set correctly by the resize handler, but the fallback values (1280, 720) don't match the actual layout.

### Issue 2: Canvas.tsx Debug API - Line 180-186
**Problem:** `fitToBounds` hardcodes canvas dimensions

```typescript
// ❌ WRONG
fitToBounds: (bounds) => {
  const width = bounds.maxX - bounds.minX
  const height = bounds.maxY - bounds.minY
  const canvasWidth = canvasRef.current?.width || 1280  // Should use actual dimension
  const canvasHeight = canvasRef.current?.height || 720
  // ...
}
```

### Issue 3: Canvas.tsx Debug API - Line 199-206
**Problem:** `setCamera` also hardcodes canvas dimensions

```typescript
// ❌ WRONG
setCamera: (x, y, newZoom) => {
  // ... but doesn't use canvasWidth/canvasHeight, just passes to setZoom/pan
  setZoom(newZoom)
  Promise.resolve().then(() => {
    pan(panDx, panDy)
  })
}
```

### Issue 4: canvas.spec.ts - Line 109-111
**Problem:** Test hardcodes expected width/height based on 1280×720

```typescript
// ❌ WRONG
const expectedWidth = 1280 / camera.zoom
const expectedHeight = 720 / camera.zoom
const actualWidth = bounds.maxX - bounds.minX
const actualHeight = bounds.maxY - bounds.minY

expect(actualWidth).toBeCloseTo(expectedWidth, 0)  // Expects 1280, gets 1300
expect(actualHeight).toBeCloseTo(expectedHeight, 0)  // Expects 720, gets 900
```

## Failing Tests Breakdown

### Layer B: State Tests - Canvas.spec.ts

1. **viewport is centered on first load** (Line 47)
   - Expected width: 1280, Received: 1300
   - Difference: 20px

2. **loads tiles on initial render** (Line 74)
   - Likely passing if tiles load, but affected by dimension mismatch

3. **pan updates camera position** (Line 86)
   - Camera movement calculation affected by zoom math

4. **pan up/down changes y position** (Line 102)
   - Same issue as above

5. **pan scales with zoom level** (Line 118)
   - Scales with wrong canvas dimensions

6. **zoom in increases zoom level** (Line 144)
   - Zoom math affected by viewport size

7. **zoom out decreases zoom level** (Line 155)
   - Same issue

8. **zoom respects bounds** (Line 191)
   - Bounds checking fails with wrong dimensions

9. **viewport bounds always match canvas and zoom** (Line 225)
   - Expected: 980px (1280 / 1.306 zoom), Received: 300px
   - Direct calculation error from wrong dimensions

10. **fitToBounds centers view on bounds** (Line 267)
    - Expected: 500, Received: 3333.33
    - Uses hardcoded canvas dimensions in calculation

11. **setCamera updates camera position and zoom** (Line 298)
    - Expected: 500, Received: 250
    - Uses hardcoded dimensions for calculations

### Layer C: Visual Regression - visual.spec.ts
- Snapshots: 3 tests (passed)
- Visual consistency: 2 tests (passed)
- These pass because they don't depend on exact dimension calculations

## Impact

The dimension mismatch causes:
1. **Viewport centering tests fail** - Wrong canvas size means wrong viewport math
2. **Pan/zoom tests fail** - Camera movement calculations use wrong scale factors
3. **Bounds tests fail** - Expected bounds don't match actual canvas dimensions
4. **Debug API tests fail** - `fitToBounds` and `setCamera` use hardcoded values

## Solution Strategy

### Fix 1: Update Canvas.tsx (Debug API)
- Replace all hardcoded dimension fallbacks (1280, 720) with actual canvas dimensions
- The canvas element DOES have correct `width` and `height` properties set by the resize handler
- Just ensure we always have a valid dimension available

### Fix 2: Update canvas.spec.ts (Tests)
- Instead of hardcoding 1280×720, calculate expected dimensions dynamically
- Use `page.viewportSize()` to get viewport dimensions
- Account for sidebar width (300px) to calculate canvas width

### Fix 3: Consider Playwright Config
- Optionally change viewport size to exactly 1600×900 to match expectations
- Or use 1600×900 with 300px sidebar to get clean 1300×900 canvas
- Current config is correct; tests just need to use actual dimensions

## Recommended Fix Priority

1. **High:** Fix Canvas.tsx debug API hardcoded fallbacks (lines 166-206)
2. **High:** Fix canvas.spec.ts hardcoded width/height expectations
3. **Medium:** Add `getCanvasDimensions` to debug API for test visibility
4. **Low:** Add comments explaining the math for future maintainers

## Verification

After fixes, all 11 failing tests should pass because:
- Viewport calculations will use correct canvas dimensions (1300×900)
- Pan/zoom math will use correct scale factors
- Bounds calculations will expect correct viewport size
- Debug API will report consistent dimensions
