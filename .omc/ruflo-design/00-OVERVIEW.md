# Ruflo Integration Strategy for Heimdall - Complete Design

## Executive Summary

This document set provides a complete design for integrating Ruflo (AI agent orchestration framework) into Heimdall to parallelize development work across 7 specialized agents. The design includes:

1. **Inter-Agent Communication Protocol** - How agents coordinate work asynchronously
2. **Detailed Agent Specifications** - Role, responsibilities, success criteria for each agent
3. **Deployment Timeline** - Phase-by-phase execution plan
4. **Dependency Management** - What blocks what, gating rules, fallback patterns

**Key Outcome:** Reduce 57 hours of sequential work (4 weeks) to 3 weeks with parallel agents while maintaining code quality and preventing merge conflicts.

---

## Problem Statement

**Current State (Sequential Development):**
- 1 developer (dutt23) on feature branch for 37 days
- Test coverage: 24% (27/110 files tested)
- 5 packages with 0% test coverage
- 56 pending feature tasks (73% of scope remaining)
- Critical path: Phase 5D (20h) → 5E (25h) → 5F (12h) → 6 (30h) = 87 hours minimum

**Bottleneck:** Single developer can't parallelize, testing lags feature development, merge risk from large commits.

**Solution:** Deploy 7 specialized Ruflo agents working in parallel:
- 4 Tester agents (Phase 2 - Test infrastructure)
- 4 Coder agents (Phase 3 - Features)
- 1 Performance Engineer (Phases 3-6 - Optimization)
- 1 Code Review Agent (Continuous - Quality gating)

---

## Architecture Overview

### Agent Roles & Timeline

```
PHASE 2: Testing Infrastructure (34 hours, parallel)
├─ Tester-1 (auth-service):     16h  │ 34h total
├─ Tester-2 (data-client):      8h   │ running
├─ Tester-3 (viewport-wasm):    6h   │ in
├─ Tester-4 (heimdall-core):    4h   │ parallel
└─ Unblocks all Phase 3 work

PHASE 3: Feature Implementation (44 hours, staggered)
├─ Coder-1 (Views):              20h  │ Starts Day 2
├─ Coder-2a (Edge API):          4h   │ Starts Day 4 (unblocked)
├─ Coder-2b (WebGL Rendering):   8h   │ Starts Day 5 (unblocked)
├─ Coder-3 (Neighbors):          12h  │ Starts Day 7 (unblocked)
└─ Unblocks Phase 6 (Performance)

PERF ENGINEER: Phase 6 (30 hours, parallel with Phase 3)
└─ Starts Day 2, runs in parallel with feature work

CODE REVIEW: Continuous (ongoing)
└─ Monitors all PRs, gates merges, detects regressions

Timeline:
Week 1: Phase 2 (34h) + Coder-1 starts (20h)
Week 2: Coder-1 finishes, Coder-2a-2b run in parallel, Perf Engineer continues
Week 3: Coder-2b + Coder-3 overlap, Phase 6 finishing touches
Result: ~3 weeks vs 4+ weeks sequential
```

### Communication Model

**Asynchronous, Non-Blocking:**
- Agents poll status asynchronously (every 4 hours)
- Explicit dependency gates (what must be STABLE before downstream starts)
- Fallback patterns (use mocks if dependency delayed)
- API contracts versioned (BETA → STABLE transition)
- Slack notifications for key milestones

**Key Messages:**
- `STATUS` - Agent reports progress
- `API_CONTRACT` - Agent publishes new APIs with stability level
- `DEPENDENCY_GATE` - Agent declares what it needs before proceeding
- `TEST_RESULTS` - Tester publishes coverage and pass/fail status
- `MERGE_REQUEST` - Coder requests code review + merge approval

---

## Phase Breakdown

### Phase 2: Testing Infrastructure (Days 1-2)

**Goal:** Close test coverage gap from 24% → 55%+ before feature work

**Parallel Tester Agents:**
1. **Tester-1 (auth-service)** - 16h
   - Missing: compute_pairs API integration tests
   - Target: auth-service 34% → 80% coverage
   - Unblocks: All downstream (critical service)

2. **Tester-2 (data-client)** - 8h
   - Missing: All tests (0% coverage)
   - Target: data-client 0% → 70% coverage
   - Unblocks: Frontend data layer tests

3. **Tester-3 (viewport-wasm)** - 6h
   - Missing: WASM FFI, JavaScript integration
   - Target: viewport-wasm 33% → 80% coverage
   - Unblocks: Graphics coders (know spatial index works)

4. **Tester-4 (heimdall-core)** - 4h
   - Missing: Multi-level hierarchy, scale tests
   - Target: heimdall-core 60% → 80% coverage
   - Unblocks: Feature agents (math foundation solid)

**Success Criteria:**
- All tests passing on CI
- Coverage targets met
- No flaky tests
- Performance baselines established

**Communication:**
- STATUS messages every 4h to Slack
- TEST_RESULTS published on completion
- All agents publish simultaneously
- Code Review agent verifies all pass before Phase 3 kickoff

---

### Phase 3: Feature Implementation (Days 2-21)

**Goal:** Implement Phases 5D, 5E, 5F with clear dependency gates

#### Coder-1: Views System (20h, Days 2-4)

**Task:** Implement Phase 5D (Multiple Views)
- Design View types (byType, byTag, byCompany, byOwner)
- Create useViewContext hook
- Build ViewSelector component
- Implement partition remapping per view
- View-specific coloring system
- localStorage persistence
- 15+ tests

**Outputs:**
- API_CONTRACT {name: "View API", stability: "STABLE"}
- 20 test cases, >80% coverage
- PR ready to merge

**Unblocks:** Coder-2a (once API published as STABLE)

---

#### Coder-2a: Edge API Integration (4h, Days 4-5)

**Task:** Phase 5E API layer
- Mock representatives endpoint
- useRepresentativeNodes hook
- Canvas integration
- 6+ tests

**Outputs:**
- API_CONTRACT {name: "Edge Data API", stability: "STABLE"}
- Working data pipeline from API to WebGL
- PR ready to merge

**Blocked By:** Coder-1 API stable
**Unblocks:** Coder-2b (once API available)

---

#### Coder-2b: WebGL Edge Rendering (8h, Days 5-7)

**Task:** Phase 5E WebGL layer
- Edge shader implementation
- EdgeRenderer class
- Representative node highlighting
- 10+ tests

**Outputs:**
- Working edge visualization
- Performance: 1K edges @ 60 FPS
- PR ready to merge

**Blocked By:** Coder-2a API available
**Unblocks:** Coder-3 (edges infrastructure complete)

---

#### Coder-3: Node Neighbors (12h, Days 7-10)

**Task:** Phase 5F complete
- NeighborsModal component
- useNodeNeighbors hook
- Blast radius visualization
- 15+ tests

**Outputs:**
- Working neighbors exploration
- Blast radius highlighting
- PR ready to merge

**Blocked By:** Coder-2b edges complete
**Unblocks:** Phase 6 cleanup

---

#### Performance Engineer: Optimization (30h, Days 2-21)

**Parallel with feature work:**
- Day 2-5: Profile auth-service and viewport rendering
- Day 5-10: Implement GPU optimization (frustum culling, instancing)
- Day 10-15: Smooth animations + responsive design
- Day 15-21: Accessibility audit + monitoring setup

**Outputs:**
- Baseline performance metrics
- 60 FPS with 100K items
- Mobile responsive design
- WCAG AA compliance
- Continuous monitoring setup

---

### Code Review: Continuous Quality Gating

**Responsibilities:**
- Every PR: build, test, coverage, lint checks
- Block merge if: tests fail, coverage regressed, lint errors
- Auto-merge if: all checks pass (simple PRs)
- Detect regressions on main branch
- Notify agents of unblock conditions

**Success Criteria:**
- 0 bad code merges to main
- Regressions caught within 5 minutes of merge
- Dependent agents notified automatically

---

## Dependency Graph

```
Phase 2: All Testers (Parallel)
  ├─ Tester-1 (auth-service)
  ├─ Tester-2 (data-client)
  ├─ Tester-3 (viewport-wasm)
  └─ Tester-4 (heimdall-core)
         ↓ All pass
      Unblock Phase 3

Phase 3: Features (Staggered)
  Coder-1 (Views) ────────────────→ API_CONTRACT STABLE
                                          ↓
                                    Unblock Coder-2a
  Coder-2a (Edge API) ────────→ API_CONTRACT STABLE
                                    ↓
                              Unblock Coder-2b
  Coder-2b (WebGL) ────────→ EDGE INFRA COMPLETE
                                    ↓
                              Unblock Coder-3
  Coder-3 (Neighbors) ───→ Phase 5F COMPLETE

Perf Engineer (Parallel with all above)
  Profiling → Optimization → Responsive Design → A11y
         ↓
      Phase 6 Complete

Code Review (Continuous)
  Every PR: Build ✓, Test ✓, Coverage ✓
  Gate merges: Pass all checks → Approve + Merge
  Detect regressions: Monitor main branch
```

---

## Communication Protocol Summary

### Message Types

1. **STATUS** - Every 4h or on milestone
   - Current task, progress %, ETA
   - Any blockers
   - Next milestone

2. **API_CONTRACT** - When API ready
   - API name, version, stability (BETA/STABLE)
   - Public exports + locations
   - Breaking changes
   - Dependents notified

3. **DEPENDENCY_GATE** - When blocked
   - What I need, who provides it
   - Deadline, fallback plan
   - If deadline missed, escalate

4. **TEST_RESULTS** - When testing complete
   - Pass/fail count, coverage %
   - Can merge? (yes/no + reason)
   - Any unresolved issues

5. **MERGE_REQUEST** - When ready for review
   - PR link, target branch
   - What this unblocks
   - Risk assessment (LOW/MEDIUM/HIGH)

### Communication Channels

- **Slack #heimdall-agents** - Real-time notifications + summaries
- **.omc/ruflo-state/** - Persistent state + API registry
- **GitHub PRs** - Code review + merge decisions
- **Performance dashboard** - Continuous monitoring

---

## Success Metrics

### Delivery Metrics
- ✅ All 56 pending tasks completed in 3 weeks (vs 4-5 sequential)
- ✅ Test coverage: 24% → 60%+
- ✅ 0 bad code merges to main
- ✅ 0 merge conflicts between agents
- ✅ All PRs automated (no manual coordination)

### Quality Metrics
- ✅ Performance: 60 FPS with 100K items
- ✅ Mobile responsive (375px-3840px)
- ✅ WCAG AA accessibility compliance
- ✅ 0 regressions on main branch
- ✅ All tests passing before merge

### Team Metrics
- ✅ 7 agents working in parallel
- ✅ 0 blocking dependencies (all gated asynchronously)
- ✅ <30 min average merge time (auto-merge for simple PRs)
- ✅ <5 min regression detection time

---

## Risks & Mitigations

| Risk | Impact | Mitigation |
|------|--------|-----------|
| **Coder-1 API breaks** | Coder-2a blocked | Use mocks temporarily, plan rebase |
| **Merge conflicts** | Manual resolution needed | 1 agent per package ownership |
| **Test failure** | Phase 2 incomplete | Diagnostic agent investigates |
| **Performance regression** | Optimization work blocked | Continuous monitoring catches early |
| **Dependency timeout** | Fallback needed | Use mock data, proceed with integration later |

---

## Files in This Design Set

1. **01-INTER_AGENT_PROTOCOL.md**
   - How agents communicate (message types, formats)
   - Dependency gates and blocking rules
   - API contract registry
   - Failure & recovery patterns
   - Orchestration rules

2. **02-AGENT_SPECIFICATIONS.md**
   - Detailed spec for each agent
   - Tasks, tools, success criteria
   - Integration points
   - Communication templates
   - Output artifacts

3. **00-OVERVIEW.md** (this file)
   - Executive summary
   - Phase breakdown
   - Dependency graph
   - Risk mitigation
   - Success metrics

---

## Implementation Checklist

**Pre-Deployment (Days -1 to 0):**
- [ ] Merge `sd/ui_validations` to main (unblock branch)
- [ ] Create `.omc/ruflo-state/` directory
- [ ] Initialize `api-registry.json` (empty)
- [ ] Create Slack channel `#heimdall-agents`
- [ ] Configure GitHub status checks (CI/CD)
- [ ] Verify Redis running for tests
- [ ] Verify mock server ready
- [ ] Assign human orchestrator

**Phase 2 Kickoff (Day 1):**
- [ ] Spawn all 4 Tester agents
- [ ] Monitor STATUS messages
- [ ] Verify tests passing
- [ ] Publish TEST_RESULTS when complete

**Phase 3 Kickoff (Day 2, after Phase 2 pass):**
- [ ] Spawn Coder-1 (Views)
- [ ] Spawn Performance Engineer
- [ ] Monitor dependency gates
- [ ] Unblock Coder-2a when API STABLE
- [ ] Unblock Coder-2b when Edge API STABLE
- [ ] Unblock Coder-3 when Edge rendering COMPLETE

**Continuous (All phases):**
- [ ] Code Review agent monitors all PRs
- [ ] Slack notifications for key events
- [ ] API registry updated in real-time
- [ ] Performance metrics tracked
- [ ] Regressions detected and reported

---

## Next Steps

1. **Review & Approve** this design (all 3 documents)
2. **Setup Infrastructure**
   - Create `.omc/ruflo-state/` + files
   - Slack channel `#heimdall-agents`
   - GitHub status checks
3. **Merge Main Branch** (unblock from `sd/ui_validations`)
4. **Deploy Phase 2 Testers** (all 4 in parallel)
5. **Monitor & Unblock** Phase 3 as Phase 2 completes

---

## Summary

This design provides:

✅ **Clear agent roles** - Each agent has specific, measurable responsibilities
✅ **Parallel execution** - No circular dependencies, staggered blocking rules
✅ **Async communication** - Agents don't wait for each other (except explicit gates)
✅ **Fallback patterns** - If dependency missed, continue with mocks
✅ **Quality gating** - Code Review agent prevents bad merges
✅ **Continuous monitoring** - Regressions caught within minutes
✅ **Risk mitigation** - Documented failure scenarios and recovery

**Result:** 3-week timeline with 7 parallel agents, higher code quality, lower merge risk than sequential development.

The protocol and specifications are production-ready and can be deployed immediately after merging `sd/ui_validations` to main.
