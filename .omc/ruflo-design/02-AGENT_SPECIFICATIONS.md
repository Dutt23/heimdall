# Ruflo Agent Specifications for Heimdall

## Overview

This document defines the detailed specifications for each Ruflo agent deployed in Heimdall, including responsibilities, tools, success criteria, and integration patterns.

**Agent Deployment Timeline:**
- **Phase 2 (Testing):** 4 Tester agents (sequential, then parallel)
- **Phase 3 (Features):** 4 Coder agents (staggered, dependency-gated)
- **Performance:** 1 Performance Engineer (parallel with Phase 3)
- **Integration:** 1 Code Review Agent (continuous throughout)

---

## AGENT CATALOG

### 1. TESTER AGENTS (Backend Specialist)

#### 1.1 Tester-1: auth-service Integration Tests

**Agent ID:** `tester-backend-auth`

**Role:** Authorization service testing specialist

**Responsibility:**
Close test coverage gap in auth-service from 34% → 80% by implementing missing integration tests for the compute-pairs API.

**Duration:** 16 hours

**Tools Available:**
- Cargo (Rust build system)
- Vitest / Jest for integration test framework setup
- Git (for branching, committing)
- Redis client (for manual testing)
- curl / HTTP client (for API testing)
- Profiling tools (perf, flamegraph)

**Phase 2 Tasks:**

```
Task 2.1: Analyze auth-service test gaps
├─ Input: packages/auth-service/
├─ Output: Test gap analysis (missing integration tests)
├─ Success: Identify all untested public APIs (compute_pairs, bitmap handlers)
├─ Time: 1h

Task 2.2: Create integration test suite skeleton
├─ Input: auth-service structure
├─ Output: tests/integration_tests.rs with helper functions
├─ Success: Can spawn test server + make HTTP requests
├─ Time: 2h

Task 2.3: Test compute_pairs endpoint
├─ Requirements:
│  ├─ Happy path: Request returns correct pairs
│  ├─ Request coalescing: Identical concurrent requests return same result
│  ├─ Cache behavior: Repeat request uses cache (compare timing)
│  ├─ Error handling: Invalid SRN returns 400, Redis down returns 503
│  ├─ Response formats: JSON and MessagePack both work
│  ├─ Large payloads: 10K pairs returned correctly
│  └─ Concurrency: 100 concurrent requests, no panics
├─ Output: tests/compute_pairs_integration.rs
├─ Success: All 8 test cases pass, >80% branch coverage
├─ Time: 6h

Task 2.4: Test bitmap endpoints
├─ Requirements:
│  ├─ POST /bitmap/add: Single relationship stored
│  ├─ POST /bitmap/add-batch: 100K items added atomically
│  ├─ Bitmap correctness: AND/OR operations return correct bits
│  ├─ Race conditions: Concurrent adds don't corrupt state
│  └─ Cleanup: Old bitmaps evicted from cache
├─ Output: tests/bitmap_integration.rs
├─ Success: All 5 test cases pass
├─ Time: 4h

Task 2.5: Performance regression testing
├─ Requirements:
│  ├─ Baseline: Measure compute_pairs latency (should be <100ms)
│  ├─ Load test: 100 req/s for 10s, no timeouts
│  ├─ Memory: No unbounded growth under sustained load
│  └─ Redis: Verify pipelined requests reduce round trips
├─ Output: benchmarks/compute_pairs_bench.rs + baseline.txt
├─ Success: Baseline established, CI can regression-test
├─ Time: 3h

Final: Branch coverage 78%+, all tests passing, PR ready
```

**Success Criteria:**

```
✅ Test Completion:
  - 15+ new test cases covering compute_pairs API
  - 8+ new test cases covering bitmap operations
  - All tests pass on CI (Cargo test --test-threads=1)
  - Branch coverage ≥ 78% for auth-service

✅ Integration:
  - Tests runnable on CI without manual setup
  - Tests respect redis-url environment variable
  - Cleanup: Tests don't leave Redis state dirty
  - Speed: Full test suite runs in < 30s

✅ Documentation:
  - Test file has comment explaining what each test does
  - README.md updated with test running instructions
  - Any new test helpers documented

✅ Gating:
  - All tests passing before merge
  - No flaky tests (run 3x, all pass)
  - Performance baseline established
```

**Acceptance Criteria for Merge:**

```
BEFORE merge, verify:
□ cargo test --test-threads=1 (all passing)
□ Code Review agent approval
□ No new cargo warnings
□ Test naming convention followed (test_api_endpoint_behavior)
□ Each test has comment explaining what it tests
□ Branch coverage reported: auth-service ≥ 78%
```

**Output Artifacts:**

```
Created/Modified:
- packages/auth-service/tests/integration_tests.rs (NEW)
- packages/auth-service/tests/compute_pairs_integration.rs (NEW)
- packages/auth-service/tests/bitmap_integration.rs (NEW)
- packages/auth-service/benchmarks/compute_pairs_bench.rs (NEW)
- packages/auth-service/README.md (UPDATED with test instructions)

Deliverables:
- PR #XX: auth-service integration test suite
- Test results summary
- Performance baseline numbers
```

**Blocking This Agent:**

```
IF Redis not running on localhost:6379
THEN Tests fail with connection error
ELSE Tests proceed normally

Mitigation: Use docker-compose for test environment
```

**Integration Points:**

```
Unblocks: All Phase 3 feature agents (can start feature work)
Blocked By: None (can start immediately)
Merges: Main branch after Code Review approval
Publishing: TEST_RESULTS message to protocol
```

**Failure Recovery:**

```
IF tests fail during initial run:
├─ Analyze failure (use diagnostic agent)
├─ Fix root cause (likely Redis connectivity or schema issue)
├─ Re-run tests
└─ If still failing, escalate to domain expert

IF performance regresses:
├─ Investigate: Is it test-environment noise or real regression?
├─ If real: Debug and fix before merging
└─ Document baseline for future comparison
```

**Communication Template:**

```
Every 4 hours, publish STATUS message:

{
  "agentId": "tester-backend-auth",
  "phase": "Phase 2 - Testing Infrastructure",
  "currentTask": "Testing compute_pairs concurrency",
  "progress": {"completed": 8, "total": 16, "percentComplete": 50},
  "estimatedCompletion": "2026-04-01T18:00:00Z",
  "blockers": [],
  "nextMilestone": "Complete bitmap operation tests"
}

On completion, publish TEST_RESULTS message:

{
  "type": "TEST_RESULTS",
  "testerId": "tester-backend-auth",
  "targetPackage": "auth-service",
  "results": {
    "totalTests": 23,
    "passed": 23,
    "failed": 0,
    "coverage": {"lines": 78, "branches": 72, "functions": 81}
  },
  "canMerge": true
}
```

---

#### 1.2 Tester-2: data-client Test Suite

**Agent ID:** `tester-frontend-data`

**Role:** Frontend data layer testing specialist

**Responsibility:**
Create comprehensive test suite for data-client package (currently 0% coverage). Focus on fetch, cache, and error handling logic.

**Duration:** 8 hours

**Tools Available:**
- Vitest (TypeScript testing)
- Mock HTTP server (mock-server package)
- Node.js environment
- Git

**Phase 2 Tasks:**

```
Task 2.1: Setup Vitest in data-client
├─ Create vitest.config.ts
├─ Install @testing-library/react (even though data-client is lib)
├─ Setup coverage reporting
├─ Success: vitest runs, 0 tests found
├─ Time: 1h

Task 2.2: Test ChunkFetcher core functionality
├─ Requirements:
│  ├─ fetchSummary returns GraphSummary on 200
│  ├─ fetchChunks returns chunks from cache on hit
│  ├─ fetchChunks fetches from network on miss
│  ├─ Batching: 100 items with batchSize=50 makes 2 requests
│  ├─ Request coalescing: Two concurrent fetches with same ID return same promise
│  └─ Error handling: 4xx/5xx errors reject promise
├─ Output: src/__tests__/ChunkFetcher.test.ts
├─ Success: 8 test cases, all passing
├─ Time: 3h

Task 2.3: Test caching behavior
├─ Requirements:
│  ├─ Cache.get returns cached value
│  ├─ Cache.set stores value
│  ├─ Cache.has correctly reports existence
│  ├─ Cache.clear empties cache
│  ├─ Cache.size accurate
│  ├─ TTL expiration (if implemented)
│  └─ Memory doesn't grow unbounded
├─ Output: src/__tests__/MemoryChunkCache.test.ts
├─ Success: 7 test cases, memory test passes
├─ Time: 2h

Task 2.4: Test error scenarios
├─ Requirements:
│  ├─ Invalid JSON response raises error
│  ├─ Network timeout handled
│  ├─ Malformed chunk format rejected
│  ├─ Invalid summary structure caught
│  └─ Error messages are helpful
├─ Output: src/__tests__/errors.test.ts
├─ Success: 5 test cases covering all error paths
├─ Time: 2h

Final: 20+ tests, 70%+ coverage, all passing
```

**Success Criteria:**

```
✅ Coverage:
  - data-client coverage ≥ 70% (lines + branches)
  - All public methods have tests
  - Error paths covered

✅ Test Quality:
  - Tests run in < 5s
  - No flaky tests (run 5x, all pass)
  - Meaningful assertions (not just "does not throw")

✅ Integration:
  - Mock server used for network tests
  - No real HTTP calls in tests
  - Tests can run offline

✅ Documentation:
  - Each test has comment explaining scenario
  - README.md has "Running tests" section
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ pnpm test (all passing)
□ Coverage report shows ≥ 70%
□ Code Review approval
□ No console warnings/errors during test run
```

**Output Artifacts:**

```
Created:
- src/__tests__/ChunkFetcher.test.ts
- src/__tests__/MemoryChunkCache.test.ts
- src/__tests__/errors.test.ts
- vitest.config.ts
- Updated package.json with test script

Deliverables:
- PR #XX: data-client test suite
- Coverage report (screenshots or summary)
```

**Integration Points:**

```
Unblocks: Frontend Coder agents (confident data layer works)
Blocked By: None
Merges: Main branch
Publishing: TEST_RESULTS message
```

---

#### 1.3 Tester-3: viewport-wasm WASM FFI Tests

**Agent ID:** `tester-wasm-viewport`

**Role:** WebAssembly integration testing specialist

**Responsibility:**
Test WASM module integration with JavaScript, ensuring JSON serialization, large datasets, and edge cases work correctly.

**Duration:** 6 hours

**Tools Available:**
- Vitest
- WASM toolchain (wasm-pack)
- Node.js
- Chrome DevTools (for WASM debugging if needed)

**Phase 2 Tasks:**

```
Task 2.1: Setup WASM testing environment
├─ Create tests/wasm_integration.ts
├─ Import WASM module
├─ Verify module loads correctly
├─ Success: Can call WASM functions from tests
├─ Time: 1h

Task 2.2: Test JSON serialization round-trips
├─ Requirements:
│  ├─ insert_items: JSON in → WASM processes → can query back
│  ├─ query_visible: Large result set serializes to JSON without data loss
│  ├─ hit_test: Single result serializes correctly
│  ├─ Edge cases: Empty arrays, null values, negative numbers
│  └─ Performance: JSON round-trip < 10ms for 1K items
├─ Output: tests/json_serialization.test.ts
├─ Success: 6 test cases passing
├─ Time: 2h

Task 2.3: Test large datasets
├─ Requirements:
│  ├─ Insert 10K items without panic
│  ├─ Query with 10K items responds in < 50ms
│  ├─ Memory doesn't grow unbounded with each insert
│  ├─ Hit test works with 10K items
│  └─ Grid cell balancing works (items distributed evenly)
├─ Output: tests/large_dataset.test.ts
├─ Success: 4 test cases, performance benchmarks established
├─ Time: 2h

Task 2.4: Test edge cases
├─ Requirements:
│  ├─ Negative coordinates handled
│  ├─ Very large coordinates (> 1M world units)
│  ├─ Zero-sized items (radius = 0)
│  ├─ Overlapping items at same location
│  └─ Remove/update nonexistent items doesn't panic
├─ Output: tests/edge_cases.test.ts
├─ Success: 8 test cases, all passing
├─ Time: 1h

Final: ~18 tests, 80%+ coverage, WASM safely integrated
```

**Success Criteria:**

```
✅ Integration:
  - WASM module loads in tests
  - JSON round-trips work correctly
  - No data loss in serialization
  - No panics with edge case inputs

✅ Performance:
  - 10K item queries: < 50ms
  - JSON serialization: < 10ms
  - No memory leaks detected

✅ Safety:
  - Invalid JSON rejected gracefully
  - Out-of-bounds coordinates handled
  - Grid integrity maintained
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ pnpm test (all viewport-wasm tests passing)
□ No WASM panics or memory errors
□ Performance benchmarks meet targets
□ Code Review approval
```

**Output Artifacts:**

```
Created:
- tests/wasm_integration.test.ts
- tests/json_serialization.test.ts
- tests/large_dataset.test.ts
- tests/edge_cases.test.ts
- WASM_TESTING.md (documentation)

Deliverables:
- PR #XX: viewport-wasm WASM FFI tests
- Performance benchmarks
```

---

#### 1.4 Tester-4: heimdall-core Library Tests

**Agent ID:** `tester-core-spatial`

**Role:** Core spatial math testing specialist

**Responsibility:**
Ensure heimdall-core spatial calculations (partition coords, hierarchy) are correct at scale. Current coverage is ~60%, improve to 80%+.

**Duration:** 4 hours

**Tools Available:**
- Cargo
- Rust testing framework
- Criterion benchmarks (if performance critical)

**Phase 2 Tasks:**

```
Task 2.1: Audit existing tests
├─ Review current test coverage
├─ Identify gap areas
├─ Success: Know exactly what's missing
├─ Time: 0.5h

Task 2.2: Add multi-level hierarchy tests
├─ Requirements:
│  ├─ Parent-child relationships stable across levels
│  ├─ Level 0 (root) behavior correct
│  ├─ Deep levels (8+) coordinate correctly
│  ├─ No off-by-one errors in child indices
│  └─ Hierarchy invariants maintained (parent coords contain children)
├─ Output: tests/hierarchy_tests.rs
├─ Success: 5+ test cases passing
├─ Time: 1.5h

Task 2.3: Add performance/scale tests
├─ Requirements:
│  ├─ 100K partition coordinate generation < 1s
│  ├─ No memory allocations in hot loop
│  ├─ Determinism check: Same seed = same coordinates
│  └─ Cache-friendliness: coordinates fit in registers
├─ Output: benches/spatial_math_bench.rs
├─ Success: Benchmarks established, no regressions vs baseline
├─ Time: 1.5h

Task 2.4: Add edge case tests
├─ Requirements:
│  ├─ S0=26 boundary conditions
│  ├─ Negative world coordinates
│  ├─ Wraparound behavior
│  └─ Jitter determinism (same input = same jitter)
├─ Output: Updated tests/mod.rs
├─ Success: 4+ edge case tests passing
├─ Time: 0.5h

Final: 80%+ coverage, performance validated
```

**Success Criteria:**

```
✅ Coverage:
  - heimdall-core ≥ 80% line coverage
  - All public functions tested
  - Edge cases covered

✅ Correctness:
  - Multi-level hierarchies verified
  - Determinism guaranteed (same input = same output)
  - No panics with edge inputs

✅ Performance:
  - 100K coordinates generated in < 1s
  - Memory efficient (no unbounded allocations)
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ cargo test --release (all passing)
□ cargo bench (baseline established)
□ Coverage ≥ 80%
□ Code Review approval
```

---

### 2. CODER AGENTS (Feature Implementation)

#### 2.1 Coder-1: Frontend Views Specialist

**Agent ID:** `coder-frontend-views`

**Role:** Phase 5D Views system implementation specialist

**Responsibility:**
Implement Phase 5D (Multiple Views) feature - design, build, and test the view system that allows users to organize graph by different dimensions (byType, byTag, byCompany, byOwner).

**Duration:** 20 hours

**Tools Available:**
- React / TypeScript development
- Vitest for component testing
- Git for branching and committing
- Mock server for testing different view configurations
- TailwindCSS (or existing styling)

**Phase 3 Tasks:**

```
Task 3.1: Design View System API
├─ Requirements:
│  ├─ View interface: { id, name, filterKey, filterValue }
│  ├─ useViewContext hook: () => { currentView, setView, availableViews }
│  ├─ Multiple view types: byType, byTag, byCompany, byOwner
│  ├─ Default view on app load
│  └─ Persistence: Views list saved to localStorage
├─ Output: packages/api-contracts/src/types/view.ts
├─ Success: Types match what downstream agents expect
├─ Time: 2h
├─ Publish: API_CONTRACT {name: "View API", stability: "BETA"}

Task 3.2: Implement useViewContext hook
├─ Requirements:
│  ├─ Initialize available views from mock data
│  ├─ Current view stored in state + localStorage
│  ├─ setView triggers partition remapping
│  ├─ Easy for downstream to consume
│  └─ Re-renders only when view changes
├─ Output: packages/ui-app/src/hooks/useViewContext.ts
├─ Success: Hook exports correct types, no hook rule violations
├─ Time: 2h

Task 3.3: Build ViewSelector component
├─ Requirements:
│  ├─ Dropdown showing available views
│  ├─ Current view highlighted
│  ├─ Click to switch view
│  ├─ Styling matches existing UI (dark theme, blue accents)
│  └─ Loading state while view switches
├─ Output: packages/ui-app/src/components/ViewSelector.tsx + CSS
├─ Success: Component renders, all views selectable, matches wireframe
├─ Time: 3h

Task 3.4: Implement partition remapping per view
├─ Requirements:
│  ├─ When view changes, re-query partitions with new filter
│  ├─ Cache old view data (quick re-select)
│  ├─ Update Canvas rendering with new partition colors
│  ├─ Smooth transition (no jarring color changes)
│  └─ Each view has its own color palette
├─ Output: packages/ui-app/src/utils/viewRemapping.ts
├─ Success: Partitions recolor when view changes, old colors restore when switching back
├─ Time: 4h

Task 3.5: Implement view-specific coloring
├─ Requirements:
│  ├─ byType view: Uses existing type-based colors
│  ├─ byTag view: Uses tag color system (already exists)
│  ├─ byCompany view: New colors based on company ID
│  ├─ byOwner view: New colors based on owner ID
│  └─ Color consistency: Same value always same color
├─ Output: packages/ui-app/src/utils/viewColors.ts
├─ Success: Colors remain stable as user pans/zooms, different views have distinct colors
├─ Time: 3h

Task 3.6: Add localStorage persistence
├─ Requirements:
│  ├─ On app load, restore active view
│  ├─ On view change, save to localStorage
│  ├─ Fallback to default if localStorage corrupt
│  ├─ Key: 'heimdall_active_view'
│  └─ Sync across tabs (if browser supports)
├─ Output: Updated useViewContext hook
├─ Success: App remembers user's last view after reload
├─ Time: 1h

Task 3.7: Test Phase 5D implementation
├─ Requirements:
│  ├─ Unit tests for useViewContext hook
│  ├─ Component tests for ViewSelector (user interactions)
│  ├─ Integration tests for partition remapping
│  ├─ Snapshot tests for color assignments
│  ├─ Edge case: No available views, corrupted localStorage
│  └─ Performance: View switching < 300ms
├─ Output: __tests__/useViewContext.test.ts, ViewSelector.test.ts, integration.test.ts
├─ Success: 15+ tests, >80% coverage, all passing
├─ Time: 5h

Final: Phase 5D complete, API stable, all tests passing
```

**Success Criteria:**

```
✅ Functionality:
  - All 4 view types work (byType, byTag, byCompany, byOwner)
  - View switching updates UI in < 300ms
  - Colors consistent across re-selects
  - localStorage persistence works

✅ Code Quality:
  - useViewContext hook no React rule violations
  - TypeScript strict mode, no 'any' types
  - All new functions have unit tests
  - Code follows existing patterns

✅ Performance:
  - View switch: < 300ms
  - No memory leaks (check with DevTools)
  - localStorage reads/writes < 10ms

✅ Testing:
  - 15+ tests, >80% branch coverage
  - All tests pass on CI
  - No flaky tests
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ All Phase 5D tests passing
□ API_CONTRACT published as STABLE
□ No TypeScript errors
□ Code Review approval
□ ViewSelector renders and is usable
□ View switching works smoothly (manual test)

On completion:
□ Publish API_CONTRACT {name: "View API", stability: "STABLE"}
□ Send MERGE_REQUEST message
□ Notify Coder-2a of unblock
```

**Output Artifacts:**

```
Created:
- packages/api-contracts/src/types/view.ts
- packages/ui-app/src/hooks/useViewContext.ts
- packages/ui-app/src/components/ViewSelector.tsx
- packages/ui-app/src/components/ViewSelector.css
- packages/ui-app/src/utils/viewRemapping.ts
- packages/ui-app/src/utils/viewColors.ts
- packages/ui-app/src/__tests__/useViewContext.test.ts
- packages/ui-app/src/__tests__/ViewSelector.test.ts

Branch: sd/phase-5d-views
PR: #XX (Phase 5D - Multiple Views System)

Deliverables:
- Working views system with 4 view types
- Full test coverage
- API_CONTRACT for downstream agents
- LocalStorage persistence
```

**Blocking This Agent:**

```
IF Tests not passing:
  → Debug and fix before pushing
IF API shape changes after Coder-2a starts:
  → Coordinate rebase with Coder-2a
  → Notify via DEPENDENCY_GATE message
```

**Integration Points:**

```
Blocked By: Tester agents (need tests passing)
Unblocks: Coder-2a (once API_CONTRACT is STABLE)
Merges: Main branch after Code Review
Publishing: API_CONTRACT + MERGE_REQUEST + STATUS messages
Communication: Slack updates every 4h
```

**Communication Template:**

```
STATUS message (every 4h):
{
  "agentId": "coder-frontend-views",
  "phase": "Phase 3 - Features (5D)",
  "currentTask": "Implementing partition remapping",
  "progress": {"completed": 12, "total": 20, "percentComplete": 60},
  "estimatedCompletion": "2026-04-02T14:00:00Z",
  "blockers": [],
  "nextMilestone": "Color system + persistence"
}

On API stabilization:
{
  "type": "API_CONTRACT",
  "publisherId": "coder-frontend-views",
  "contract": {
    "name": "View System API",
    "version": "1.0.0",
    "stability": "STABLE",
    "exports": [
      {"name": "useViewContext", "location": "packages/ui-app/src/hooks/useViewContext.ts"},
      {"name": "View", "location": "packages/api-contracts/src/types/view.ts"},
      {"name": "ViewSelector", "location": "packages/ui-app/src/components/ViewSelector.tsx"}
    ]
  }
}
```

---

#### 2.2 Coder-2a: Graphics API Integration Specialist

**Agent ID:** `coder-graphics-edges-api`

**Role:** Edge API and representative node integration specialist

**Responsibility:**
Implement API layer for Phase 5E - integrate `/v1/partitions/:id/representatives` endpoint, fetch representative node data, expose to downstream WebGL renderer.

**Duration:** 4 hours

**Tools Available:**
- TypeScript / React
- Mock server (for testing)
- API contracts (defined in api-contracts package)
- Git

**Phase 3 Tasks (Starts after Coder-1 unblocks):**

```
Task 3.8: Setup mock representatives endpoint
├─ Requirements:
│  ├─ Mock server endpoint: GET /v1/partitions/:id/representatives
│  ├─ Returns: { nodes: [Node], edges: [AggEdge] }
│  ├─ Include weight, rank, directionality
│  └─ Different data for different partitions
├─ Output: packages/mock-server/src/routes/representatives.ts
├─ Success: Endpoint returns realistic representative data
├─ Time: 1h

Task 3.9: Create data fetching hook
├─ Requirements:
│  ├─ useRepresentativeNodes(partitionId, limit=10)
│  ├─ Fetches from /v1/partitions/:id/representatives
│  ├─ Caches result
│  ├─ Error handling: Network error, invalid ID
│  └─ Loading state management
├─ Output: packages/ui-app/src/hooks/useRepresentativeNodes.ts
├─ Success: Hook usable in components, returns typed data
├─ Time: 1.5h

Task 3.10: Integrate with Canvas
├─ Requirements:
│  ├─ Canvas detects when partition is focused
│  ├─ Calls useRepresentativeNodes
│  ├─ Stores representative data in state
│  ├─ Passes to WebGL renderer
│  └─ Handles loading/error states
├─ Output: Updated packages/ui-app/src/components/Canvas.tsx
├─ Success: Canvas fetches and passes rep nodes to renderer
├─ Time: 1.5h

Task 3.11: Test API integration
├─ Requirements:
│  ├─ Unit tests for data fetching hook
│  ├─ Mock server tests for endpoint
│  ├─ Integration tests for Canvas + hook
│  ├─ Error scenarios tested
│  └─ Caching behavior verified
├─ Output: src/__tests__/useRepresentativeNodes.test.ts
├─ Success: All tests passing, edge cases covered
├─ Time: 1h

Final: API layer complete, data flows to renderer
```

**Success Criteria:**

```
✅ API Integration:
  - Mock endpoint works and returns valid data
  - useRepresentativeNodes hook fetches correctly
  - Error handling works (network errors, timeouts)
  - Caching improves performance (cache hit < 1ms)

✅ Code Quality:
  - Strict TypeScript (no 'any' types)
  - Follows existing data-client patterns
  - All functions have tests

✅ Performance:
  - First fetch: < 100ms
  - Cached fetch: < 1ms
  - No memory leaks
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ All tests passing
□ Mock endpoint working
□ No TypeScript errors
□ Code Review approval

INTEGRATION:
□ Publish API_CONTRACT for edge node data
□ Notify Coder-2b of unblock (API available)
□ Send MERGE_REQUEST
```

**Output Artifacts:**

```
Created:
- packages/mock-server/src/routes/representatives.ts
- packages/ui-app/src/hooks/useRepresentativeNodes.ts
- packages/ui-app/src/__tests__/useRepresentativeNodes.test.ts

Modified:
- packages/ui-app/src/components/Canvas.tsx (integrate hook)

Branch: sd/phase-5e-edges-api
PR: #XX (Phase 5E API - Representatives)

API_CONTRACT published for:
- Edge node data types
- Representative node interface
- Aggregated edge interface
```

**Integration Points:**

```
Blocked By: Coder-1 (needs useViewContext + stable View API)
Unblocks: Coder-2b (WebGL renderer can now use real data)
Merges: Main branch
Publishing: API_CONTRACT + MERGE_REQUEST messages
```

---

#### 2.3 Coder-2b: Graphics WebGL Specialist

**Agent ID:** `coder-graphics-webgl-render`

**Role:** WebGL edge rendering specialist

**Responsibility:**
Implement WebGL rendering for edges (lines between nodes), aggregated edge visualization (top-M by weight), representative node highlighting.

**Duration:** 8 hours

**Tools Available:**
- TypeScript / React
- WebGL (already used in renderer)
- GLSL (shaders)
- Canvas/OffscreenCanvas
- Three.js or raw WebGL (depends on existing setup)

**Phase 3 Tasks (Starts after Coder-2a API ready):**

```
Task 3.12: Create edge shader
├─ Requirements:
│  ├─ Line shader: Render edges as lines or ribbons
│  ├─ Color by direction (incoming/outgoing)
│  ├─ Thickness by weight (thicker = higher weight)
│  ├─ Alpha by rank (transparent for low-rank edges)
│  └─ Anti-aliasing for smooth lines
├─ Output: packages/renderer/shaders/edge.glsl (vertex + fragment)
├─ Success: Lines render smoothly, weight/rank affect appearance
├─ Time: 2.5h

Task 3.13: Implement edge rendering component
├─ Requirements:
│  ├─ EdgeRenderer class: Manages edge geometry + shader
│  ├─ addEdges(edges: AggEdge[]): Build WebGL buffers
│  ├─ removeEdges(ids: string[]): Update buffers
│  ├─ setVisible(visible: boolean): Toggle rendering
│  ├─ Performance: 1K+ edges render smoothly (60 FPS)
│  └─ Memory: Edge data in GPU VRAM, not RAM
├─ Output: packages/renderer/src/EdgeRenderer.ts
├─ Success: Can render 1K edges at 60 FPS
├─ Time: 3h

Task 3.14: Representative node highlighting
├─ Requirements:
│  ├─ Representative nodes displayed with special styling
│  ├─ Different color/glow than regular nodes
│  ├─ Size by score (higher score = larger)
│  ├─ Labels for top-5 reps
│  └─ Smooth transition in/out
├─ Output: Updated PointRenderer or new RepresentativeRenderer
├─ Success: Rep nodes visually distinct, sized correctly
├─ Time: 1.5h

Task 3.15: Integration + testing
├─ Requirements:
│  ├─ EdgeRenderer integrates with Canvas
│  ├─ Rep nodes display and update on view change
│  ├─ Performance benchmarked (FPS, memory)
│  ├─ Visual regression tests (screenshots)
│  └─ Error handling for missing data
├─ Output: Updated Canvas.tsx, performance benchmarks
├─ Success: No visual regressions, 60 FPS maintained
├─ Time: 1h

Final: Edges render beautifully, performance validated
```

**Success Criteria:**

```
✅ Rendering:
  - Edges display between representative nodes
  - Color/thickness reflect weight and direction
  - Rep nodes highlighted and sized by score
  - Smooth animations on transitions

✅ Performance:
  - 1K edges at 60 FPS (desktop)
  - 500 edges at 60 FPS (mobile)
  - GPU memory < 50MB for typical dataset
  - No frame drops on pan/zoom

✅ Quality:
  - Shaders compile without errors
  - No WebGL memory leaks
  - Visual consistency with existing UI
  - Works on multiple GPUs (Intel, AMD, Apple)
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ Edges render visually correct
□ Performance: 60 FPS at 1K edges
□ Rep nodes highlighted
□ All tests passing
□ Code Review approval
□ Visual regression tests pass (no unexpected color/position changes)
```

**Output Artifacts:**

```
Created:
- packages/renderer/shaders/edge.glsl
- packages/renderer/src/EdgeRenderer.ts
- packages/ui-app/src/__tests__/EdgeRenderer.integration.test.ts
- benchmarks/edge_rendering.benchmark.ts

Modified:
- packages/ui-app/src/components/Canvas.tsx (integrate EdgeRenderer)
- packages/renderer/src/PointRenderer.ts (update rep node rendering)

Branch: sd/phase-5e-edges-webgl
PR: #XX (Phase 5E WebGL - Edge Rendering)

Deliverables:
- Working edge visualization
- Performance benchmarks
- Visual regression baseline
```

**Integration Points:**

```
Blocked By: Coder-2a (needs edge API + data)
Unblocks: Coder-3 (edges infrastructure ready for neighbors)
Merges: Main branch
Publishing: MERGE_REQUEST message
```

---

#### 2.4 Coder-3: Frontend Neighbors Specialist

**Agent ID:** `coder-frontend-neighbors`

**Role:** Node neighbors exploration specialist

**Responsibility:**
Implement Phase 5F (Node Neighbors) - modal showing connected nodes, relationship type filtering, pagination, blast radius visualization.

**Duration:** 12 hours

**Tools Available:**
- React / TypeScript
- Vitest for testing
- Mock server for test data
- TailwindCSS for styling

**Phase 3 Tasks (Starts after Coder-2b edge infrastructure ready):**

```
Task 3.16: Design neighbors modal
├─ Requirements:
│  ├─ Modal showing incoming + outgoing connections
│  ├─ Filter by relationship type (optional)
│  ├─ Direction filter (incoming/outgoing/both)
│  ├─ Pagination (50 per page)
│  ├─ Click to view neighbor's own neighbors (drill down)
│  └─ Visual: Blast radius - highlight all reachable nodes
├─ Output: Wireframe + component interface
├─ Success: Design matches existing UI patterns
├─ Time: 1.5h

Task 3.17: Create NeighborsModal component
├─ Requirements:
│  ├─ Display node's neighbors in paginated list
│  ├─ Show relationship type, directionality, strength
│  ├─ Filter controls (relationship type, direction)
│  ├─ Loading state while fetching
│  ├─ Close on ESC or click outside
│  └─ Matches existing UI theme (dark, blue accents)
├─ Output: packages/ui-app/src/components/NeighborsModal.tsx
├─ Success: Modal renders, filters work, pagination works
├─ Time: 3h

Task 3.18: Create neighbors data fetching
├─ Requirements:
│  ├─ useNodeNeighbors(nodeId, type?, direction?)
│  ├─ Fetches GET /v1/nodes/:id/neighbors
│  ├─ Returns paginated list
│  ├─ Caches results
│  ├─ Error handling
│  └─ Loading state management
├─ Output: packages/ui-app/src/hooks/useNodeNeighbors.ts
├─ Success: Hook fetches and paginates correctly
├─ Time: 2h

Task 3.19: Implement blast radius
├─ Requirements:
│  ├─ Graph traversal: Find all nodes reachable from selection
│  ├─ Color differently: Direct neighbors (cyan), 2-hop (light blue), 3+ hop (faint)
│  ├─ Highlight edges in path
│  ├─ Performance: Traversal < 100ms for 10K nodes
│  └─ Reset on close modal
├─ Output: packages/ui-app/src/utils/blastRadius.ts
├─ Success: Blast radius highlights correctly, performance good
├─ Time: 3h

Task 3.20: Integration + testing
├─ Requirements:
│  ├─ Click on node → Modal opens with neighbors
│  ├─ Filter and paginate
│  ├─ Blast radius highlights
│  ├─ Click on neighbor → Open their neighbors (nested)
│  ├─ Unit tests for hooks + modal
│  ├─ Integration tests for blast radius
│  └─ Stress test: 100K neighbors pagination
├─ Output: src/__tests__/ files, updated Canvas.tsx
├─ Success: Full flow works, performance validated
├─ Time: 2.5h

Final: Phase 5F complete, neighbors feature fully working
```

**Success Criteria:**

```
✅ Features:
  - Neighbors modal opens on node click
  - Relationship filtering works
  - Direction filtering works
  - Pagination shows correct neighbors
  - Blast radius highlights path and colors correctly

✅ Performance:
  - Modal opens in < 500ms
  - Filter updates in < 100ms
  - Blast radius calculation < 100ms (10K nodes)
  - Pagination instant (cached)

✅ UX:
  - Modal matches existing UI theme
  - Intuitive filter controls
  - Keyboard navigation (ESC to close)
  - Mobile responsive

✅ Testing:
  - 15+ tests covering all features
  - >80% code coverage
  - No flaky tests
```

**Acceptance Criteria for Merge:**

```
BEFORE merge:
□ All tests passing
□ Modal renders and is functional
□ Filters work correctly
□ Blast radius displays correctly
□ Code Review approval
□ Performance meets targets
```

**Output Artifacts:**

```
Created:
- packages/ui-app/src/components/NeighborsModal.tsx
- packages/ui-app/src/components/NeighborsModal.css
- packages/ui-app/src/hooks/useNodeNeighbors.ts
- packages/ui-app/src/utils/blastRadius.ts
- packages/ui-app/src/__tests__/NeighborsModal.test.ts
- packages/ui-app/src/__tests__/useNodeNeighbors.test.ts
- packages/ui-app/src/__tests__/blastRadius.test.ts

Modified:
- packages/ui-app/src/components/Canvas.tsx (integrate modal)

Branch: sd/phase-5f-neighbors
PR: #XX (Phase 5F - Node Neighbors)

Deliverables:
- Working neighbors exploration feature
- Blast radius visualization
- Full test coverage
```

**Integration Points:**

```
Blocked By: Coder-2b (needs edge infrastructure for blast radius)
Unblocks: Phase 6 (neighbors feature complete)
Merges: Main branch
Publishing: MERGE_REQUEST message
```

---

### 3. PERFORMANCE ENGINEER AGENT

#### 3.1 Performance Engineer: Optimization & Profiling

**Agent ID:** `perf-engineer-optimization`

**Role:** Performance optimization and profiling specialist

**Responsibility:**
Profile Heimdall under load, identify bottlenecks, optimize rendering pipeline, implement smooth animations, ensure mobile responsiveness.

**Duration:** 30 hours (parallel with feature work)

**Tools Available:**
- Chrome DevTools (Performance, Memory, Lighthouse)
- WebGL profiler
- Benchmarking tools (wrk for server, Chrome benchmarks for client)
- Accessibility checker (axe, WAVE)
- Responsive design tester

**Phase 3-6 Tasks (Concurrent with features):**

```
Task 4.1: Profile auth-service performance
├─ Requirements:
│  ├─ Load test: 100 req/s for 30s, measure latency P50/P95/P99
│  ├─ Memory baseline: Baseline memory with 10K bitmaps
│  ├─ Identify bottleneck: Is it Redis I/O, CPU, or memory?
│  ├─ Document baseline
│  └─ Create monitoring dashboard
├─ Output: docs/performance/auth_service_baseline.md + graphs
├─ Success: Baseline established, no regressions vs previous
├─ Time: 3h

Task 4.2: Profile viewport rendering
├─ Requirements:
│  ├─ Load 100K items into viewport
│  ├─ Measure FPS during pan/zoom/selection
│  ├─ Memory growth analysis
│  ├─ GPU vs CPU bottleneck identification
│  ├─ Identify jank sources
│  └─ Document baseline
├─ Output: docs/performance/rendering_baseline.md + profiles
├─ Success: Know exactly where performance is lost
├─ Time: 3h

Task 4.3: GPU optimization (frustum culling, instancing)
├─ Requirements:
│  ├─ Implement frustum culling: Only render visible items
│  ├─ Instancing: Render 1K items with 1 draw call (not 1K)
│  ├─ Level-of-detail: Simpler geometry at zoom out
│  ├─ Target: 60 FPS with 100K items
│  └─ Before/after FPS comparison
├─ Output: Updated renderer code + benchmark results
├─ Success: 60 FPS maintained with 100K items (previously maybe 20 FPS)
├─ Time: 6h

Task 4.4: Smooth animations
├─ Requirements:
│  ├─ Pan/zoom animations using requestAnimationFrame
│  ├─ Selection feedback: Smooth transition colors
│  ├─ Modal transitions: Smooth slide-in/out
│  ├─ No frame drops during animations
│  ├─ Duration guidelines (pan 200ms, zoom 300ms)
│  └─ Easing functions (ease-in-out for natural motion)
├─ Output: packages/ui-app/src/animations/ directory
├─ Success: All animations smooth, no jank
├─ Time: 4h

Task 4.5: Responsive design
├─ Requirements:
│  ├─ Mobile: 375px width (iPhone SE)
│  ├─ Tablet: 768px width (iPad)
│  ├─ Desktop: 1920px width
│  ├─ Touch-friendly: Buttons 44x44 minimum
│  ├─ Performance on mobile: 30 FPS acceptable, no timeout
│  └─ Lighthouse score ≥ 80
├─ Output: Updated CSS with responsive breakpoints
├─ Success: App usable on all screen sizes, touches don't trigger desktop behavior
├─ Time: 4h

Task 4.6: Accessibility (WCAG 2.1)
├─ Requirements:
│  ├─ ARIA labels on interactive elements
│  ├─ Color contrast ratios ≥ 4.5:1 (normal text), 3:1 (UI)
│  ├─ Keyboard navigation works (Tab, Enter, Escape)
│  ├─ Focus indicators visible
│  ├─ Screen reader testing (VoiceOver on macOS)
│  └─ Axe report: 0 critical/serious issues
├─ Output: Accessibility audit report
├─ Success: WCAG AA compliance achieved
├─ Time: 3h

Task 4.7: Continuous monitoring
├─ Requirements:
│  ├─ Performance regression tests in CI
│  ├─ Lighthouse audit on every PR
│  ├─ Load test on main branch weekly
│  ├─ Memory leak detection
│  ├─ Alerts if P99 latency > threshold
│  └─ Dashboard visible to team
├─ Output: CI configuration + monitoring setup
├─ Success: Regressions caught automatically
├─ Time: 4h

Final: Heimdall optimized and responsive
```

**Success Criteria:**

```
✅ Performance:
  - Auth service: P50 < 30ms, P95 < 50ms, P99 < 100ms
  - Viewport: 60 FPS with 100K items
  - Load time: < 3s (Lighthouse)
  - Mobile: Acceptable 30 FPS (not every frame needs 60)

✅ Responsiveness:
  - Works on iPhone 5 (375px) to 4K (3840px)
  - Touch interactions don't trigger hover states
  - Font sizes readable on mobile
  - Buttons easily tappable (44x44 minimum)

✅ Accessibility:
  - WCAG AA compliance (no critical issues)
  - Keyboard navigation complete
  - Screen reader friendly
  - Color contrast sufficient

✅ Monitoring:
  - Regressions caught in CI
  - Baseline documented
  - Alerts configured
  - Performance visible to team
```

**Acceptance Criteria for Completion:**

```
□ All performance baselines established
□ 60 FPS achieved with 100K items
□ Mobile responsive and accessible
□ WCAG AA compliance verified
□ Monitoring active on main branch
□ No regressions vs baseline
```

**Output Artifacts:**

```
Documentation:
- docs/performance/auth_service_baseline.md
- docs/performance/rendering_baseline.md
- docs/performance/optimization_guide.md
- ACCESSIBILITY_AUDIT.md

Code:
- Updated renderer (frustum culling + instancing)
- Animation utilities
- Responsive CSS updates
- ARIA labels + a11y improvements

Monitoring:
- .github/workflows/performance.yml (CI tests)
- Lighthouse integration
- Performance dashboard URL
- Alert configuration
```

**Communication:**

```
Every 2 days, publish STATUS message with:
- Current bottleneck being optimized
- Performance metrics (FPS, latency, memory)
- Estimated completion
- Any blockers

Example:
{
  "agentId": "perf-engineer-optimization",
  "phase": "Phase 6 - Performance & Polish",
  "currentTask": "Implementing frustum culling",
  "metrics": {
    "renderingFPS": {"before": 25, "after": 55},
    "memoryUsage": "120MB (no growth with pan/zoom)"
  },
  "progress": {"completed": 10, "total": 30, "percentComplete": 33},
  "estimatedCompletion": "2026-04-15T14:00:00Z"
}
```

---

### 4. CODE REVIEW AGENT (Continuous Integration)

#### 4.1 Code Review Agent: Quality Gatekeeper

**Agent ID:** `reviewer-quality-gate`

**Role:** Automated code review and merge gatekeeper

**Responsibility:**
Continuously monitor incoming PRs, verify tests pass, check code quality, ensure no regressions, gate merges based on criteria.

**Duration:** Ongoing (parallel with all other phases)

**Tools Available:**
- GitHub API (for PR management)
- Cargo (for build/test)
- TypeScript compiler
- Linters (eslint, clippy)
- Coverage tools
- Regression detection

**Responsibilities:**

```
For every incoming PR:

1. AUTOMATED CHECKS (5 minutes)
   ├─ [ ] Build succeeds (cargo build, pnpm build)
   ├─ [ ] Tests pass (cargo test, pnpm test)
   ├─ [ ] Coverage not regressed (report %)
   ├─ [ ] Lint warnings resolved (no new warnings)
   ├─ [ ] TypeScript strict mode passes
   ├─ [ ] No security vulnerabilities (cargo audit)
   └─ [ ] Merge conflicts resolved

2. QUALITY CHECKS (15 minutes)
   ├─ [ ] Code follows existing patterns
   ├─ [ ] Comments explain why (not what)
   ├─ [ ] API contracts versioned correctly
   ├─ [ ] Backwards compatibility (or version bumped)
   ├─ [ ] Performance not regressed (benchmark if applicable)
   └─ [ ] Documentation updated

3. GATING DECISION (Automatic)
   ├─ IF all checks pass:
   │  └─ Approve + auto-merge to main
   ├─ ELSE IF failures are simple:
   │  └─ Comment with suggestions (agent can fix)
   ├─ ELSE:
   │  └─ Request human review

4. POST-MERGE VERIFICATION
   ├─ [ ] Main branch tests still pass
   ├─ [ ] No new regressions on main
   ├─ [ ] Dependent agents can unblock (if applicable)
   └─ [ ] Smoke test (quick e2e check)
```

**Success Criteria:**

```
✅ All PRs meeting criteria pass checks
✅ No bad code merges to main
✅ Regressions caught and reported
✅ Teams unblocked quickly (auto-merge for simple PRs)
✅ Human review only for complex changes
```

**Output:**

```
For each PR:
- GitHub check status (green ✅ or red ❌)
- Comment with test results + coverage %
- Approval status (approved/needs review)
- Merge status (merged/waiting for fixes)

Slack notifications:
- PR #XX ready to review
- Tests failing in PR #XX (blocked)
- PR #XX approved and merged
- Main branch regression detected
```

---

## AGENT COORDINATION MATRIX

| Agent | Blocked By | Unblocks | Duration | Merge Target | Priority |
|-------|-----------|----------|----------|-------------|----------|
| Tester-1 (auth) | None | All Phase 3 | 16h | main | 🔴 P0 |
| Tester-2 (data-client) | None | Frontend coders | 8h | main | 🔴 P0 |
| Tester-3 (wasm) | None | Frontend coders | 6h | main | 🔴 P0 |
| Tester-4 (core) | None | Frontend coders | 4h | main | 🔴 P0 |
| Coder-1 (Views) | All Testers | Coder-2a | 20h | main | 🔴 P1 |
| Coder-2a (Edge API) | Coder-1 | Coder-2b | 4h | main | 🟠 P1 |
| Coder-2b (WebGL) | Coder-2a | Coder-3 | 8h | main | 🟠 P1 |
| Coder-3 (Neighbors) | Coder-2b | Phase 6 | 12h | main | 🟡 P2 |
| Perf Engineer | None | Final release | 30h | main | 🟡 P2 |
| Code Reviewer | None | All agents | Ongoing | main | 🔴 P0 |

---

## DEPLOYMENT CHECKLIST

**Before starting Phase 2:**

- [ ] Slack channel `#heimdall-agents` created
- [ ] `.omc/ruflo-state/` directory initialized
- [ ] API registry created and empty
- [ ] All agents have access to git repository
- [ ] Redis running for test environment
- [ ] Mock server configured for test data
- [ ] CI/CD configured to run tests on PRs
- [ ] Performance baseline established
- [ ] Human orchestrator assigned (decision maker)

**Phase 2 Kickoff:**

- [ ] All 4 Tester agents spawn simultaneously
- [ ] Status messages broadcast to Slack
- [ ] API registry monitoring active
- [ ] Dependency gates ready

**Phase 3 Kickoff (after Phase 2 tests pass):**

- [ ] Coder-1 (Views) starts immediately
- [ ] Performance Engineer starts profiling
- [ ] Coder-2a waits for Coder-1 API contract
- [ ] Coder-2b waits for Coder-2a implementation
- [ ] Coder-3 waits for Coder-2b completion

---

## NEXT STEPS

1. Review and approve this agent specification document
2. Set up communication infrastructure (Slack channel, API registry)
3. Configure testing environment (Redis, mock server)
4. Onboard first 4 Tester agents
5. Monitor Phase 2 progress
6. Unblock Phase 3 when tests complete

All agents are ready to deploy. The protocol is designed for parallel execution with clear dependency gates and asynchronous communication.
