# Ruflo Inter-Agent Communication Protocol

## Overview

This document defines how Ruflo agents in the Heimdall project coordinate work, manage dependencies, and communicate progress without blocking each other or creating merge conflicts.

**Key Design Principles:**
- **Asynchronous communication** - Agents don't wait on each other (unless explicit dependency gate)
- **Explicit dependency declaration** - What blocks what is clearly defined
- **Immutable API contracts** - APIs are versioned and locked before downstream agents depend
- **Parallel safety** - Multiple agents can work simultaneously on different packages
- **Failure isolation** - One agent's failure doesn't halt the entire pipeline

---

## 1. MESSAGE TYPES & FORMATS

### 1.1 Agent Status Message

**Purpose:** Agent announces what it's doing and when it will be ready

```json
{
  "type": "STATUS",
  "agentId": "tester-backend-001",
  "agentRole": "Tester",
  "timestamp": "2026-03-30T12:00:00Z",
  "phase": "Phase 3 - Testing Infrastructure",
  "currentTask": "auth-service API integration tests",
  "progress": {
    "completed": 12,
    "total": 34,
    "percentComplete": 35
  },
  "estimatedCompletion": "2026-04-01T18:00:00Z",
  "blockers": [],
  "nextMilestone": "Complete auth-service compute_pairs tests",
  "outputPath": "/tmp/tester-agent-001/output/"
}
```

**Broadcast to:** All agents subscribed to agent-status channel
**Frequency:** Every 4 hours or on major milestone
**Required:** Yes (allows other agents to know when to unblock)

---

### 1.2 Dependency Gate Message

**Purpose:** Agent signals it needs X to be complete before proceeding

```json
{
  "type": "DEPENDENCY_GATE",
  "requesterId": "frontend-coder-2b",
  "requesterRole": "Graphics Specialist",
  "dependsOn": {
    "providerId": "frontend-coder-1",
    "providerRole": "Views Specialist",
    "requirement": "API_CONTRACT_STABLE",
    "details": "Need stable View API shape before implementing edge queries",
    "targetMilestone": "Phase 5D views/selector component complete",
    "acceptanceCriteria": [
      "useViewContext() hook exported and typed",
      "View interface stable (no breaking changes)",
      "View switching mechanism complete",
      "localStorage persistence tested"
    ],
    "timeout": "2026-04-05T18:00:00Z"
  },
  "fallback": "Implement mocks until real API available"
}
```

**Sent to:** Provider agent directly + orchestrator
**Response:** Provider acknowledges and provides ETA
**Timeout:** If ETA missed, both agents consult orchestrator for decision (proceed with mocks, delay, split work)

---

### 1.3 API Contract Registry Entry

**Purpose:** Agent publishes what APIs they've created/changed (for other agents to depend on)

```json
{
  "type": "API_CONTRACT",
  "publisherId": "frontend-coder-1",
  "publisherRole": "Views Specialist",
  "timestamp": "2026-03-31T14:00:00Z",
  "contract": {
    "name": "View System API",
    "version": "1.0.0",
    "stability": "STABLE",
    "exports": [
      {
        "name": "useViewContext",
        "type": "React Hook",
        "signature": "() => { currentView, setView, availableViews }",
        "location": "packages/ui-app/src/hooks/useViewContext.ts",
        "tests": "packages/ui-app/src/hooks/useViewContext.test.ts"
      },
      {
        "name": "View",
        "type": "TypeScript Type",
        "signature": "{ id, name, filterKey, filterValue }",
        "location": "packages/api-contracts/src/types/view.ts"
      },
      {
        "name": "ViewSelector Component",
        "type": "React Component",
        "props": "{ onChange: (view: View) => void }",
        "location": "packages/ui-app/src/components/ViewSelector.tsx",
        "tests": "packages/ui-app/src/components/ViewSelector.test.ts"
      }
    ],
    "breakingChanges": [],
    "dependencies": [],
    "notes": "View API complete and ready for downstream consumption"
  }
}
```

**Published to:** API Registry (shared document + Slack notification)
**Consumed by:** Downstream agents checking for unblocking conditions
**Versioning:** Semantic versioning (major.minor.patch)
  - `BREAKING` changes = new major version
  - New features = new minor version
  - Bug fixes = new patch version

---

### 1.4 Test Results Message

**Purpose:** Tester agent publishes test coverage and status

```json
{
  "type": "TEST_RESULTS",
  "testerId": "tester-backend-001",
  "timestamp": "2026-04-01T18:00:00Z",
  "targetPackage": "auth-service",
  "results": {
    "totalTests": 45,
    "passed": 45,
    "failed": 0,
    "skipped": 0,
    "coverage": {
      "lines": 78,
      "branches": 72,
      "functions": 81
    },
    "testDuration": "12.3s"
  },
  "blockers": [],
  "canMerge": true,
  "unresolvedIssues": [],
  "nextSteps": "Ready for production deployment"
}
```

**Published to:** All agents + orchestrator
**Consumption:** Code Review agent uses this to decide merge eligibility
**Failure Mode:** If failed, trigger diagnostic agent

---

### 1.5 Merge Request Message

**Purpose:** Agent requests code review and merge approval

```json
{
  "type": "MERGE_REQUEST",
  "requesterId": "frontend-coder-1",
  "pullRequestId": "heimdall/pr/42",
  "targetBranch": "main",
  "sourceBranch": "sd/phase-5d-views",
  "description": "Implement Phase 5D - Multiple Views System",
  "changes": {
    "filesChanged": 12,
    "insertions": 650,
    "deletions": 45
  },
  "dependencies": {
    "testsRequired": ["Phase 5D view component tests"],
    "testStatus": "ALL_PASSING"
  },
  "blockedBy": [],
  "unblocks": [
    {
      "agentId": "frontend-coder-2a",
      "requirement": "API_CONTRACT_STABLE",
      "readyToUnblock": true
    }
  ],
  "reviewers": ["code-review-agent"],
  "riskLevel": "MEDIUM"
}
```

**Sent to:** Code Review Agent
**Review Criteria:**
  - All tests pass
  - No merge conflicts
  - Meets acceptance criteria for unblocking agents
  - Code quality standards met

---

## 2. DEPENDENCY GRAPH & BLOCKING RULES

### 2.1 Critical Path Dependencies

```
┌─────────────────────────────────────────────────────────┐
│ Phase 2: Testing Infrastructure (P0)                    │
│ Duration: 34h (parallel agents)                         │
│ Status: Can start immediately                           │
├─────────────────────────────────────────────────────────┤
│  ├─ Tester-1: auth-service tests (16h)                  │
│  ├─ Tester-2: data-client tests (8h)                    │
│  ├─ Tester-3: viewport-wasm tests (6h)                  │
│  └─ Tester-4: heimdall-core tests (4h)                  │
│                                                          │
│  ✓ UNBLOCKS: All Phase 3 feature work                   │
└─────────────────────────────────────────────────────────┘
                           ↓
┌─────────────────────────────────────────────────────────┐
│ Phase 3: Feature Implementation                         │
├─────────────────────────────────────────────────────────┤
│ Coder-1: Phase 5D Views (20h)                           │
│ ├─ Task: Implement ViewSelector component              │
│ ├─ Task: Create useViewContext hook                     │
│ ├─ Task: View API types                                 │
│ └─ UNBLOCKS: Coder-2a (API contracts ready)            │
│                                                          │
│                ↓                                         │
│ Coder-2a: Edge API Integration (4h)                     │
│ ├─ Task: Implement /v1/partitions/:id/representatives  │
│ └─ UNBLOCKS: Coder-2b (API available)                  │
│                                                          │
│                ↓                                         │
│ Coder-2b: Edge WebGL Rendering (8h)                     │
│ ├─ Task: WebGL line shader                              │
│ ├─ Task: Edge visualization                             │
│ └─ UNBLOCKS: Coder-3 (edge infrastructure ready)       │
│                                                          │
│ Coder-3: Phase 5F Neighbors (12h)                       │
│ ├─ Task: Neighbors modal                                │
│ └─ Task: Blast radius visualization                     │
│                                                          │
│ Performance: Phase 6 (30h, parallel with features)      │
│ ├─ Task: Profiling                                      │
│ ├─ Task: GPU optimization                               │
│ └─ Task: Animations & responsive design                 │
└─────────────────────────────────────────────────────────┘
                           ↓
┌─────────────────────────────────────────────────────────┐
│ Code Review & Integration (Continuous)                  │
│ ├─ Verify all tests pass                                │
│ ├─ Check no regressions                                 │
│ ├─ Merge to main when criteria met                      │
│ └─ Trigger dependent agents                             │
└─────────────────────────────────────────────────────────┘
```

### 2.2 Explicit Blocking Rules

**Rule 1: Testing is prerequisite for features**
```
IF Testing phase (Phase 2) is not 80%+ complete
THEN Feature agents cannot merge to main
ELSE Feature agents can merge after code review
```

**Rule 2: Phase 5D must be stable before 5E starts**
```
IF Phase 5D (Views) API contracts are STABLE
THEN Phase 5E (Edges) agent unblocks
ELSE Phase 5E agent implements with mocks
```

**Rule 3: One agent cannot write to another's package without sync**
```
IF Coder-1 is working on useViewContext hook
THEN Coder-2a cannot modify that file simultaneously
ELSE Risk of merge conflicts
```

**Rule 4: Code Review gates merges**
```
IF Code Review agent finds failing tests OR code quality issues
THEN Block merge, notify originating agent
ELSE Approve and merge
```

---

## 3. ASYNC MESSAGING PATTERNS

### 3.1 Status Poll Pattern

**Agent announces status, other agents react asynchronously**

```
Timeline:

T+0h   Coder-1 starts Phase 5D work
       Sends: STATUS {phase: "5D", task: "ViewSelector", progress: 0%}

T+4h   Coder-1 publishes API_CONTRACT {name: "useViewContext", stability: "BETA"}
       Coder-2a sees this and starts preparing (but doesn't implement yet)

T+8h   Coder-1 reaches milestone: Views/selector complete
       Sends: STATUS {phase: "5D", progress: 50%, blockers: []}
       Coder-2a notes "API getting closer to stable"

T+12h  Coder-1 completes Phase 5D
       Sends: MERGE_REQUEST + API_CONTRACT {stability: "STABLE"}
       Coder-2a is unblocked: begins edge API implementation

T+16h  Coder-2a publishes API_CONTRACT {name: "Edge API", stability: "BETA"}
       Coder-2b waits for STABLE signal

T+20h  Coder-2a completes API implementation + publishes STABLE API_CONTRACT
       Coder-2b is unblocked: begins WebGL rendering
```

**No agent waits synchronously.** Agents poll status asynchronously and self-unblock.

### 3.2 Fallback Pattern

**If dependency not met by deadline, proceed with mocks**

```
Coder-2a needs: Phase 5D Views API
Deadline: 2026-04-05
Current time: 2026-04-04, no API published yet

Coder-2a decision:
├─ Option 1: Wait 24 more hours (risk missing deadline)
├─ Option 2: Implement with mock Views
│           ├─ Create mock useViewContext hook
│           ├─ Implement edge logic with mock views
│           └─ Replace mocks when real API available (merge conflict risk)
└─ Option 3: Escalate to orchestrator (orchestrator decides)

Best practice: Proceed with mocks, plan rebase for integration
```

### 3.3 Integration Point Pattern

**Agents sync at clear merge/integration points**

```
Integration Point 1: All Phase 2 tests pass
  → Trigger Phase 3 kickoff
  → Notify all feature agents they can start

Integration Point 2: Phase 5D merge to main
  → Code Review verifies tests pass
  → Merge to main
  → Trigger Coder-2a unblocking
  → Coder-2a starts edge API implementation

Integration Point 3: Phase 5D + 5E both merge
  → Combined verification test (Views + Edges work together)
  → Release to staging environment
  → Performance agent measures impact
```

---

## 4. API CONTRACT REGISTRY

### 4.1 Central Registry Location

**File:** `.omc/ruflo-state/api-registry.json`

**Structure:**
```json
{
  "lastUpdated": "2026-03-30T12:00:00Z",
  "contracts": [
    {
      "id": "view-api-v1.0.0",
      "name": "View System API",
      "version": "1.0.0",
      "stability": "STABLE",
      "publisherId": "frontend-coder-1",
      "publishedAt": "2026-03-31T14:00:00Z",
      "exports": [
        {
          "name": "useViewContext",
          "type": "Hook",
          "location": "packages/ui-app/src/hooks/useViewContext.ts"
        }
      ],
      "dependents": ["frontend-coder-2a", "frontend-coder-2b"],
      "breakingChanges": []
    },
    {
      "id": "edge-api-v1.0.0",
      "name": "Edge Rendering API",
      "version": "1.0.0",
      "stability": "BETA",
      "publisherId": "frontend-coder-2a",
      "publishedAt": "2026-04-01T12:00:00Z",
      "exports": [...],
      "dependents": ["frontend-coder-2b", "frontend-coder-3"],
      "breakingChanges": []
    }
  ],
  "blockedAgents": [
    {
      "agentId": "frontend-coder-2b",
      "waitingFor": "edge-api-v1.0.0",
      "stability": "STABLE"
    }
  ]
}
```

### 4.2 Contract Versioning Rules

**STABLE** - Ready for production consumption
- No breaking changes expected
- Downstream agents can depend on it
- Changes require major version bump

**BETA** - Works but may change
- Breaking changes possible
- Downstream agents use with caution
- Can change minor version without warning

**ALPHA** - Experimental, not ready
- May change significantly
- Only used if dependency gate overridden
- Not for public consumption

---

## 5. FAILURE & RECOVERY PATTERNS

### 5.1 Test Failure Recovery

```
Event: Tester agent reports failing tests in auth-service

Response:
1. Tester publishes TEST_RESULTS {failed: 3, blocker: true}
2. Orchestrator notifies diagnostic agent
3. Diagnostic agent investigates failures
4. Diagnostic agent creates PR with fixes OR escalates to domain expert
5. Tester re-runs tests
6. If passing: continue. If not: hold + escalate
```

### 5.2 Merge Conflict Recovery

```
Event: Coder-1 and Coder-2a both modified packages/api-contracts/src/types/

Prevent:
- Rule: Only 1 agent per package (unless explicitly coordinated)
- Coder-1 owns: useViewContext, View types
- Coder-2a owns: Edge API types, Representatives interface

If conflict occurs:
1. Code Review agent detects merge conflict
2. Blocks merge with message: "Merge conflict with [other agent's work]"
3. Orchestrator coordinates rebase/resolution
4. Originating agents collaborate async (commit to shared branch)
```

### 5.3 Dependency Timeout Recovery

```
Event: Coder-2a waiting for Phase 5D API, deadline passed

Thresholds:
- 24h before deadline: Warn agent
- At deadline: Trigger fallback pattern
- 48h after deadline: Escalate to orchestrator

Coder-2a decision tree:
├─ Has mock API available? → Proceed with mocks, plan rebase
├─ Can reuse old API version? → Use with caution, test compatibility
└─ No fallback available? → Escalate to orchestrator
```

---

## 6. COMMUNICATION CHANNELS

### 6.1 Real-time Notifications

**Slack Channel:** `#heimdall-agents`
- STATUS messages (summarized)
- MERGE_REQUEST notifications
- Blocker alerts
- Milestone announcements

**Slack Message Format:**
```
🤖 Frontend Coder #1 [Views]
Phase 5D: 65% complete (13/20 hours)
📍 Current: Implementing view switching logic
✅ Next milestone: API stable
⏰ ETA: 2026-04-02 14:00 UTC
```

### 6.2 Persistent State

**Location:** `.omc/ruflo-state/`

Files:
- `api-registry.json` - API contract registry
- `agent-status.json` - Current status of all agents
- `dependency-gates.json` - What's blocking what
- `integration-log.json` - History of integrations

**Updated by:** Each agent after significant progress
**Read by:** All agents (to check dependencies) + Orchestrator (to coordinate)

### 6.3 Integration Dashboard

**Tool:** GitHub project board or similar
**Columns:**
- Not Started
- In Progress
- Blocked (waiting for dependency)
- Review
- Merged
- Done

**Updated by:** Code Review agent + agents on merge completion

---

## 7. ORCHESTRATION RULES

### 7.1 Orchestrator Responsibilities

The "orchestrator" is the human operator or automated coordination system:

1. **Gate Opening** - When dependencies are met, explicitly unblock downstream agents
2. **Conflict Resolution** - If two agents need same code, orchestrator prioritizes
3. **Fallback Decision** - If dependency timeout, orchestrator decides: wait, use mocks, replan
4. **Escalation** - When automated rules don't handle situation, escalate to human

### 7.2 Automated Gate Opening

```bash
# When Phase 5D tests pass, automatically unblock Phase 5E
if api_registry.get("view-api-v1.0.0").stability == "STABLE":
    dependency_gates.remove("frontend-coder-2b")
    slack.notify("#heimdall-agents", "✅ Phase 5D unblocked Phase 5E!")
    frontend-coder-2b.resume()
```

### 7.3 Human-In-Loop Decisions

When automated gates can't decide:

```
Situation: Coder-2a API deadline missed
Automated system cannot decide: proceed with mocks? delay? replan?

Escalation message:
{
  "severity": "HIGH",
  "decision": "REQUIRED",
  "options": [
    "Proceed with mocks (merge conflict risk)",
    "Delay Coder-2b start (schedule slip)",
    "Have Coder-1 fast-track API completion (context switch)"
  ],
  "recommendation": "Proceed with mocks, budget 4h for rebase"
}
```

---

## 8. IMPLEMENTATION CHECKLIST

- [ ] Create `.omc/ruflo-state/` directory for shared state
- [ ] Initialize `api-registry.json` with empty contracts
- [ ] Set up Slack channel `#heimdall-agents`
- [ ] Create GitHub project board for agent tracking
- [ ] Implement STATUS message broadcasting
- [ ] Implement DEPENDENCY_GATE checking
- [ ] Create API_CONTRACT validation logic
- [ ] Set up TEST_RESULTS aggregation
- [ ] Implement MERGE_REQUEST workflow
- [ ] Create orchestrator decision rules
- [ ] Document fallback patterns for each agent
- [ ] Set up monitoring/alerts for missed deadlines

---

## 9. EXAMPLE: Full Communication Flow

**Phase 2 → Phase 3 Transition**

```
T+0h     Orchestrator: "Phase 2 (Testing) starting"
         All Tester agents: spawn

T+24h    Tester-1: STATUS {progress: 50%, task: "auth-service compute_pairs tests"}
         Tester-2: STATUS {progress: 35%, task: "data-client batching tests"}
         Tester-3: STATUS {progress: 40%, task: "viewport-wasm FFI tests"}

T+34h    All Testers: PUBLISH TEST_RESULTS
         Tester-1: auth-service 78% coverage ✅
         Tester-2: data-client 70% coverage ✅
         Tester-3: viewport-wasm 80% coverage ✅
         Tester-4: heimdall-core 65% coverage ✅

         Code Review Agent: Verifies all results, sends unblock signal

T+35h    Orchestrator: "Phase 2 complete. Unblocking Phase 3."

         Frontend Coder-1: SPAWN (Phase 5D)
         Perf Engineer: SPAWN (Phase 6)

         Send message to Slack:
         "✅ Testing infrastructure ready. Phase 3 agents starting."

T+35:30h Coder-1: STATUS {phase: "5D", task: "ViewSelector skeleton", progress: 5%}
         Perf: STATUS {phase: "6", task: "Profiling auth-service", progress: 10%}

...

T+59h    Coder-1: PUBLISH API_CONTRACT {name: "useViewContext", stability: "STABLE"}

         Orchestrator & Coder-2a: Detect unblock condition
         Coder-2a: RESUME (now unblocked)

         Message to Slack:
         "🔓 Phase 5D Views API stable. Unblocking Phase 5E edge implementation."

T+63h    Coder-1: PUBLISH MERGE_REQUEST {pr: "heimdall/pr/42"}
         Code Review Agent: Verifies tests, approves

T+63:15h Code Review: MERGE to main
         Sync Coder-2a branch from main (rebase if needed)

         Message to Slack:
         "✅ PR #42 merged. Phase 5D complete."
```

This keeps all agents informed without any blocking communication.
