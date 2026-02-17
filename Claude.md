⚡ **[Quick Start Guide](QUICK_REFERENCE.md)** - 5-minute daily reference for running servers, testing, git, and debugging

---

## 🚦 Optimal Session Workflow - FOLLOW THIS EVERY TIME

**MANDATORY: Use this decision tree for EVERY task to maximize efficiency and minimize cost.**

### Step 1: Understand Context
```
✅ Check feature/ folder first: Look for feature definition file
✅ Check claude-mem: Search for relevant past work
✅ Read user request carefully
✅ Identify task complexity: Simple fix? Multi-step implementation? Research?
```

### Step 2: Choose Approach Based on Task Type

#### For Implementation Tasks (Adding features, refactoring, fixes):

**DECISION POINT: Is this non-trivial? (More than simple 1-2 file change?)**

**YES → Use Plan Mode:**
```python
# MANDATORY for:
# - New features
# - Multiple valid approaches
# - Multi-file changes (3+ files)
# - Architectural decisions
# - Anything you'd normally ask questions about

EnterPlanMode()
# 1. Spawn Haiku Explore agents to understand codebase
# 2. Design approach
# 3. Present plan with AskUserQuestion if choices needed
# 4. Get approval
ExitPlanMode(allowedPrompts=[...])
```

**NO → Skip to implementation (but still use Haiku agents!)**

#### For Research Tasks (Understanding code, finding issues):
```python
# Use Haiku Explore agents (NOT Sonnet Read tool!)
Task(subagent_type="Explore", model="haiku",
     prompt="Find and analyze error handling in reindex code")
```

### Step 3: Implementation Workflow

**CRITICAL: Before starting any iteration, identify work that can be parallelized and launch agents concurrently.**

**Pre-Implementation Planning:**
1. **Identify parallel-safe tasks** - Which tasks have no dependencies on each other?
2. **Launch agents in parallel** - Use SINGLE message with multiple Task calls
3. **Plan comprehensive testing** - Testing is NOT optional, plan it upfront

**MANDATORY ORDER:**

1. **Create Tasks** (if 3+ steps):
```python
TaskCreate(subject="...", description="...", activeForm="...")
```

2. **Spawn Parallel Haiku Agents** for exploration:
```python
# In SINGLE message, launch multiple agents:
Task(subagent_type="Explore", model="haiku", prompt="Read file A")
Task(subagent_type="Explore", model="haiku", prompt="Read file B")
Task(subagent_type="Explore", model="haiku", prompt="Find pattern C")
```

3. **Ask Questions** if decisions needed:
```python
AskUserQuestion(
    questions=[{
        "question": "Which approach for retry logic?",
        "header": "Retry",
        "options": [...]
    }]
)
```

4. **Write Code** with Sonnet (Edit/Write tools)

5. **Compile/Test with Haiku** (MANDATORY - DO NOT SKIP):
```python
Task(subagent_type="Bash", model="haiku",
     prompt="Compile metadata-io and report errors")
Task(subagent_type="Bash", model="haiku",
     prompt="Run ParallelReindexOrchestratorTest")
```

**Testing Requirements:**
- ✅ Run existing tests after ANY code change
- ✅ Add new tests for new functionality (when non-trivial)
- ✅ Verify with manual testing (examples, UI interaction)
- ✅ Check for regressions in related functionality
- ❌ NEVER skip testing to "save time" - bugs cost more to fix later

**Comprehensive Testing Checklist:**
```
[ ] Unit tests pass (if applicable)
[ ] Integration tests pass
[ ] Manual verification done
[ ] Edge cases tested
[ ] Performance verified (benchmarks for perf-sensitive code)
[ ] No regressions in related functionality
```

6. **Update Tasks**:
```python
TaskUpdate(taskId="1", status="completed")
```

7. **Update Memory** (for learnings):
```markdown
# Write to ~/.claude/projects/.../memory/MEMORY.md
- Critical gotchas discovered
- Configuration values chosen and why
- Patterns to follow/avoid
```

### Step 4: Cost Check

**Before using Sonnet directly, verify:**
- ❓ Could this use a Haiku agent instead?
- ❓ Am I about to Read a file? (Use Haiku Explore!)
- ❓ Am I about to run Bash? (Use Haiku Bash agent!)
- ❓ Am I doing anything other than Edit/Write? (Probably Haiku!)

### Anti-Patterns to AVOID:

❌ Reading files with Read tool (uses Sonnet!)
❌ Running builds/tests with Bash directly (uses Sonnet!)
❌ Jumping to implementation without plan mode for complex work
❌ Making architectural decisions without AskUserQuestion
❌ Not creating tasks for multi-step work
❌ Not updating memory with learnings
❌ **Sequential work when tasks can be parallelized**
❌ **Skipping testing to "save time" - bugs cost more to fix later**
❌ **Not identifying parallel work at iteration start**

### Example: Perfect Session

```
User: "Implement parallel Redis optimization"

Step 1: Context gathering
  - Check feature/parallel-redis-optimization.md ✅
  - Check claude-mem for past work ✅

Step 2: This is complex → EnterPlanMode ✅
  - Spawn 3 Haiku agents to explore code in parallel ✅
  - Design approach ✅
  - AskUserQuestion about config values ✅
  - Get approval ✅

Step 3: Pre-Implementation Planning ✅
  - Identify parallel tasks:
    * Task A: Implement connection pooling (independent)
    * Task B: Add pipeline batching (independent)
    * Task C: Update query logic (depends on A & B)
  - Launch A & B in parallel with SINGLE message:
    Task(Bash, haiku, "Implement connection pooling")
    Task(Bash, haiku, "Implement pipeline batching")
  - Plan tests: Unit tests for pooling, integration for full flow

Step 4: Implementation
  - TaskCreate for 5 sub-tasks ✅
  - Write code with Sonnet ✅
  - Compile/test with Haiku agents (MANDATORY) ✅
    * Run existing test suite
    * Add new tests for pooling logic
    * Verify with benchmarks
  - TaskUpdate as completed ✅

Step 5: Update feature/parallel-redis-optimization.md with decisions ✅
Step 6: Update MEMORY.md with learnings ✅

Cost: ~$3-5 (mostly Haiku)
Time: Faster (parallel agents + comprehensive testing catches bugs early)
Quality: Better (user approval, tracked progress, well-tested)
```

## Parallelization Strategy (MANDATORY)

**CRITICAL RULE: Before starting any iteration, identify tasks that can run in parallel and launch agents concurrently in a SINGLE message.**

### How to Identify Parallel Work

**Step 1: List all tasks for the iteration**
```
Example iteration tasks:
1. Read FileA.ts to understand structure
2. Read FileB.ts to understand API
3. Implement feature X in FileA.ts
4. Implement feature Y in FileB.ts
5. Add tests for X
6. Add tests for Y
```

**Step 2: Build dependency graph**
```
Task 1 (Read FileA) → Task 3 (Implement X) → Task 5 (Test X)
Task 2 (Read FileB) → Task 4 (Implement Y) → Task 6 (Test Y)

No dependency between Task 1 and Task 2 → CAN PARALLELIZE
No dependency between Task 5 and Task 6 → CAN PARALLELIZE
```

**Step 3: Launch parallel tasks in SINGLE message**
```python
# ✅ CORRECT: Single message with multiple agents
Task(Explore, haiku, "Read FileA.ts and summarize structure")
Task(Explore, haiku, "Read FileB.ts and summarize API")

# ❌ WRONG: Sequential messages
Task(Explore, haiku, "Read FileA.ts")
# Wait for result...
Task(Explore, haiku, "Read FileB.ts")
# Wait for result...
```

### Parallelization Patterns

**Pattern 1: File Exploration**
```python
# Reading multiple independent files
Task(Explore, haiku, "Read Canvas.tsx")
Task(Explore, haiku, "Read PointRenderer.ts")
Task(Explore, haiku, "Read useCamera.ts")
# All 3 run simultaneously, results come back together
```

**Pattern 2: Testing Multiple Modules**
```python
# Running tests for independent modules
Task(Bash, haiku, "Run Canvas component tests")
Task(Bash, haiku, "Run PointRenderer tests")
Task(Bash, haiku, "Run useCamera hook tests")
```

**Pattern 3: Implementation + Testing**
```python
# After implementing, test in parallel
Task(Bash, haiku, "Compile TypeScript")
Task(Bash, haiku, "Run unit tests")
Task(Bash, haiku, "Run integration tests")
```

**Pattern 4: Code Generation**
```python
# Generating multiple independent components
Task(Bash, haiku, "Generate mock data for users")
Task(Bash, haiku, "Generate mock data for documents")
Task(Bash, haiku, "Generate mock data for groups")
```

### When NOT to Parallelize

❌ **Tasks with dependencies:**
```python
# WRONG: These depend on each other
Task(Bash, haiku, "Build package")
Task(Bash, haiku, "Run tests")  # Needs build to complete first!

# RIGHT: Chain with && or run sequentially
Task(Bash, haiku, "Build package && run tests")
```

❌ **Shared state modification:**
```python
# WRONG: Both modify same file
Task(Edit, sonnet, "Update FileA.ts")
Task(Edit, sonnet, "Update FileA.ts")  # Conflict!

# RIGHT: Do sequentially or in single edit
```

### Performance Impact

**Without parallelization:**
```
Task 1: 10 seconds
Task 2: 10 seconds
Task 3: 10 seconds
Total: 30 seconds
```

**With parallelization:**
```
Task 1, 2, 3: All launch simultaneously
Total: 10 seconds (3x faster!)
```

**Cost stays the same, but time is 3x faster**

## Comprehensive Testing Requirements (MANDATORY)

**CRITICAL RULE: Testing is NOT optional. Every code change must be tested before considering work complete.**

### Testing Checklist (Complete ALL items)

```
Before marking ANY task complete:

[ ] Existing tests pass
    → Run: cargo test -- --test-threads=1
    → Run: pnpm test (for frontend)
    → Run: make test (for project-specific)

[ ] New tests added (if functionality is non-trivial)
    → Unit tests for new functions/classes
    → Integration tests for new features
    → Edge case coverage

[ ] Manual verification done
    → Run examples: cargo run --example ...
    → Test UI interactions manually
    → Verify visual output

[ ] Performance verified (for perf-sensitive code)
    → Run benchmarks: make wrk-*
    → Check no regressions
    → Document before/after numbers

[ ] No regressions
    → Test related functionality still works
    → Check side effects
    → Verify backward compatibility
```

### When to Add Tests

**✅ ALWAYS add tests for:**
- New algorithms or logic
- State management (hooks, stores)
- Data transformations
- API endpoints
- Critical user workflows
- Bug fixes (test that catches the bug)

**✅ Consider tests for:**
- Utility functions (if non-trivial)
- Complex UI interactions
- Edge cases in existing code

**❌ Can skip tests for:**
- Trivial boilerplate (configs, simple types)
- Visual-only components (no logic)
- Temporary scaffolding

### Testing Cost Optimization

**Use Haiku agents to run tests:**
```python
# ✅ CHEAP: Haiku runs tests
Task(Bash, haiku, "Run test suite and report results")
Cost: ~$0.01

# ❌ EXPENSIVE: Sonnet runs tests
Bash(command="cargo test")
Cost: ~$0.10 (10x more expensive)
```

**Run tests in parallel:**
```python
# Launch multiple test suites simultaneously
Task(Bash, haiku, "Run unit tests")
Task(Bash, haiku, "Run integration tests")
Task(Bash, haiku, "Run benchmark verification")
# All run concurrently, results come back together
```

### Test Failure Protocol

**When tests fail:**
1. **Stop immediately** - Don't continue implementation
2. **Read failure output** - Use Haiku Explore agent
3. **Fix the bug** - Use Sonnet to fix
4. **Re-run tests** - Use Haiku Bash agent
5. **Only continue when green** - All tests must pass

**Never skip this:**
```
❌ WRONG:
    Tests fail → "I'll fix it later" → Continue to next task
    Result: Accumulating bugs, harder to debug

✅ RIGHT:
    Tests fail → Fix immediately → Verify green → Continue
    Result: Clean, working code at each step
```

### Example: Comprehensive Testing Session

```
User: "Add caching to data fetcher"

Step 1: Identify parallel work
  - Read current fetcher code (Task A)
  - Read cache interface docs (Task B)
  → Launch A & B in parallel ✅

Step 2: Implementation
  - Write cache wrapper ✅
  - Add tests immediately:
    * Test cache hit
    * Test cache miss
    * Test cache eviction
    * Test concurrent access

Step 3: Testing (parallel)
  - Task(Bash, haiku, "Run new cache tests")
  - Task(Bash, haiku, "Run existing fetcher tests")
  - Task(Bash, haiku, "Run integration tests")
  → All 3 test suites run simultaneously ✅

Step 4: Manual verification
  - Run example with caching enabled
  - Verify performance improvement
  - Check cache stats ✅

Step 5: Only mark complete when ALL tests pass ✅
```

**This approach:**
- ✅ Finds bugs immediately (cheap to fix)
- ✅ Prevents regressions
- ✅ Saves cost (bugs are expensive to fix later)
- ✅ Maintains code quality

## Model Selection and Cost Optimization

**CRITICAL COST RULE:** Sonnet is 50x more expensive than Haiku. Default to Haiku for ALL tasks except actual code writing.

**CRITICAL COMMUNICATION RULE:** ALWAYS ask clarifying questions for vague requests BEFORE starting expensive work.

### MANDATORY Pre-Flight Checklist

Before using Sonnet directly (Read/Bash tools), ask:
1. ❓ Am I reading a file? → **Use Haiku Explore agent**
2. ❓ Am I running a build/compile? → **Use Haiku Bash agent**
3. ❓ Am I running tests? → **Use Haiku Bash agent**
4. ❓ Am I searching/grepping code? → **Use Haiku Explore agent**
5. ❓ Am I checking output/logs? → **Use Haiku Bash agent**

**Only use Sonnet directly for:**
- Writing/editing code (Edit/Write tools)
- Synthesizing findings from multiple Haiku agents
- Complex architectural decisions

### When to Use Each Model:

**ALWAYS use Haiku (cheap, fast) for:**
- ✅ Reading ANY file (use Explore agent, not Read tool)
- ✅ ALL compilation and build checks
- ✅ ALL test execution
- ✅ File searches and exploration
- ✅ Running grep/glob operations
- ✅ Simple data analysis (parsing logs, JSON, etc.)
- ✅ Basic code pattern searches
- ✅ ANY straightforward bash command

**Use Sonnet for:**
- ✅ Complex code requiring trade-off reasoning
- ✅ Performance-critical code (cache lines, memory layout)
- ✅ Novel algorithms with edge cases
- ✅ Complex state management
- ✅ Architectural decisions and planning
- ✅ Debugging complex issues
- ✅ Refactoring with many interactions

**Haiku CAN write code when:**
- ✅ Boilerplate / CRUD endpoints (pattern-based)
- ✅ Type definitions / schemas (mechanical)
- ✅ Test fixtures / mock data (repetitive)
- ✅ Configuration files (standard patterns)
- ✅ Simple utility functions (clear requirements)
- ✅ Data transformations (map/reduce patterns)
- ✅ Simple React components (no complex state)
- ✅ Shader variants (similar patterns)

**Decision rule:**
- Clear requirements + established pattern = Haiku ✅
- Requires reasoning about trade-offs = Sonnet ✅

### Cost Optimization Strategy:

**Default workflow:**
1. Spawn Haiku agents for ALL exploration/research/testing
2. Let Haiku agents return findings
3. Use Sonnet ONLY to synthesize and write code
4. Launch multiple Haiku agents in parallel for speed

**Examples:**

```python
# ✅ CORRECT: Read file with Haiku
Task(
    subagent_type="Explore",
    model="haiku",
    prompt="Read ParallelReindexOrchestrator.java and summarize its structure"
)

# ✅ CORRECT: Compile with Haiku
Task(
    subagent_type="Bash",
    model="haiku",
    prompt="Compile metadata-io module and report any errors"
)

# ✅ CORRECT: Run tests with Haiku
Task(
    subagent_type="Bash",
    model="haiku",
    prompt="Run ParallelReindexOrchestratorTest and report results"
)

# ❌ WRONG: Using Sonnet to read files
Read(file_path="...") # This uses Sonnet! Use Haiku Explore agent instead

# ❌ WRONG: Using Sonnet to compile
Bash(command="./gradlew compileJava") # This uses Sonnet! Use Haiku Bash agent instead
```

**Cost Impact Example:**
- Sonnet read (1000 lines): ~$0.50
- Haiku read (1000 lines): ~$0.01
- **Savings: 50x cheaper with Haiku**

---

## Cost Optimization Strategies

### 1. Ask Clarifying Questions FIRST (Critical!)

**NEVER start expensive Sonnet work on vague requests.**

**Vague request examples:**
```
❌ "Make the UI better"
❌ "Optimize this"
❌ "Add a feature for graphs"
❌ "Improve performance"
❌ "Fix the caching"
```

**What to do:**
```
✅ Use AskUserQuestion to clarify:

"I can help optimize this. Which aspect should I focus on?

1. Socket stalls (reduce network bottlenecks)
2. CPU usage (optimize hot loops)
3. Memory usage (reduce allocations)
4. Rendering performance (GPU optimization)

Or do you want me to profile first to identify the bottleneck?"
```

**Before implementing, confirm:**
- What exactly should be built?
- What are the constraints/requirements?
- Which approach does the user prefer?
- Are there existing patterns to follow?

**Cost impact:**
```
Without clarification:
- Implement approach A: 100k tokens
- User: "That's not what I meant"
- Rewrite with approach B: 100k tokens
Total: 200k tokens = $3.00

With clarification:
- Ask question: 1k tokens
- User clarifies: "Approach B"
- Implement once: 100k tokens
Total: 101k tokens = $1.51

Savings: $1.49 (50% reduction)
```

### 2. Reference Feature Documentation First

**Before asking questions, check if answer exists in docs:**

```
✅ Check these first:
- feature/ folder (feature definitions)
- Claude.md (development conventions)
- docs/ folder (architecture docs)
- README.md (project overview)
```

**Example efficient flow:**
```
User: "Implement bounded fetcher"

❌ WRONG: Ask "What's a bounded fetcher?"

✅ RIGHT:
1. Check feature/ui-performance.md
2. Find section on socket stall prevention
3. See bounded fetcher pattern
4. Implement following the doc
5. Ask ONLY if doc is unclear
```

**Cost impact:**
```
Without checking docs:
- Ask what bounded means: back-and-forth
- Explain requirements: 10k tokens
- Implement: 100k tokens
Total: 110k tokens

With checking docs:
- Read cached doc: 10k tokens × $0.30/M = $0.003
- Implement: 100k tokens
Total: 100k tokens (doc read nearly free due to caching)

Savings: 10k tokens + avoided iteration
```

### 3. Small Iterations Always

**From Development Methodology section - this saves massive costs:**

```
✅ DO:
1. Change 1 function (50 lines)
2. Compile
3. Test
4. Works → next change

❌ DON'T:
1. Change 5 files (500 lines)
2. Compile → 50 errors
3. Spend 200k tokens debugging
4. Rewrite large sections
```

**Cost comparison:**
```
Small iterations:
- Write 50 lines: 5k tokens
- Test: Haiku agent $0.001
- Repeat 10 times
Total: 50k tokens = $0.75

Large batch:
- Write 500 lines: 50k tokens
- Debugging: 150k tokens (finding issues)
- Rewriting: 100k tokens
Total: 300k tokens = $4.50

Savings: $3.75 (83% reduction)
```

### 4. Use Haiku for Everything Except Writing Code

**Haiku is 12-50x cheaper:**

```javascript
// ✅ File exploration (Haiku Explore agent)
Task(
  subagent_type="Explore",
  model="haiku",
  prompt="Find all files that implement caching"
)

// ✅ Testing (Haiku Bash agent)
Task(
  subagent_type="Bash",
  model="haiku",
  prompt="Run test suite and report failures"
)

// ✅ Simple verification (Haiku Explore agent)
Task(
  subagent_type="Explore",
  model="haiku",
  prompt="Check if bounded fetcher exists in codebase"
)

// ❌ WRONG: Using Sonnet for these
Read(file_path="...") // Sonnet! Use Haiku Explore instead
Bash(command="cargo test") // Sonnet! Use Haiku Bash instead
```

**Cost savings:**
```
Session with Sonnet Read/Bash: $60
Same session with Haiku agents: $8
Savings: $52 (87% reduction)
```

### 5. Batch Work in Single Sessions

**Prompt caching persists ~5 minutes:**

```
✅ Good session structure:
- Implement feature A
- Test feature A
- Implement feature B (cache still hot)
- Test feature B
- Implement feature C (cache still hot)
[All subsequent reads are 90% cheaper]

❌ Bad session structure:
- Implement feature A [End session]
- [Next day] Implement feature B [Cache cold]
- [Next day] Implement feature C [Cache cold]
[Every session re-reads everything at full price]
```

**Cost impact:**
```
Single session (cache hot):
- First read: 10k tokens × $3.75/M (write)
- Next 9 reads: 90k tokens × $0.30/M (cached)
Total: $0.0375 + $0.027 = $0.0645

Multiple sessions (cache cold):
- 10 reads: 100k tokens × $3.75/M
Total: $0.375

Savings: $0.31 per 100k tokens (83% reduction)
```

### 6. Parallel Haiku Agents (Fast + Cheap)

**Instead of sequential Sonnet operations:**

```javascript
// ❌ WRONG: Sequential Sonnet
Read("file1.ts") // Wait...
Read("file2.ts") // Wait...
Read("file3.ts") // Wait...
// Cost: 3 × Sonnet price
// Time: 3 × round-trip delay

// ✅ RIGHT: Parallel Haiku
// In SINGLE message:
Task(Explore, haiku, "Read file1.ts")
Task(Explore, haiku, "Read file2.ts")
Task(Explore, haiku, "Read file3.ts")
// Cost: 3 × Haiku price (92% cheaper)
// Time: 1 × round-trip (3x faster)
```

### 7. Use Plan Mode for Complex Features

**Plan mode uses cheap Haiku agents for exploration:**

```
Complex feature workflow:

1. EnterPlanMode
2. Spawn 3 Haiku Explore agents (parallel)
3. Design approach
4. AskUserQuestion if choices needed
5. Get approval
6. ExitPlanMode
7. Implement with Sonnet (only once, correctly)

Cost: ~$2 (mostly Haiku)
vs
No plan mode: ~$8 (trial and error with Sonnet)

Savings: $6 (75% reduction)
```

### 8. Leverage Memory System

**Avoid re-explaining concepts:**

```
First time:
User: "Why SoA instead of AoA?"
Me: [Explain cache lines, SIMD, GPU - 5k tokens]

Later:
User: "Apply SoA to node buffer"
Me: [Search claude-mem, find explanation]
    [Implement directly - 500 tokens]

Savings: 90% by referencing memory
```

## Cost Optimization Checklist

**Before starting ANY feature:**

```
[ ] Is the request clear and specific?
    → NO: Use AskUserQuestion to clarify
    → YES: Proceed

[ ] Does documentation exist?
    → YES: Read feature/ docs first
    → NO: Ask user for requirements

[ ] Is this complex (3+ files)?
    → YES: Use EnterPlanMode
    → NO: Proceed with small iterations

[ ] What needs exploration?
    → Use Haiku Explore agents (NOT Sonnet Read)

[ ] What needs testing?
    → Use Haiku Bash agents (NOT Sonnet Bash)

[ ] Can work be batched?
    → YES: Do related tasks in same session
    → NO: That's fine, but keep session alive

[ ] Is approach clear?
    → NO: Ask user to choose
    → YES: Implement incrementally
```

## Communication Patterns

**When user request is vague:**

```javascript
❌ WRONG:
User: "Optimize this"
Me: [Starts optimizing randomly]

✅ RIGHT:
User: "Optimize this"
Me: "I can help optimize. Let me check what's needed..."

[Use Haiku Explore agent to analyze]

Me: "I found 3 potential optimizations:

1. Socket stalls (15ms of 19ms) - Biggest impact
2. Memory allocations (2,000 per request) - Medium impact
3. CPU hot loop (5% of time) - Small impact

Which should I prioritize? Or should I tackle #1 first
since it's the bottleneck?"
```

**When multiple approaches exist:**

```javascript
✅ Use AskUserQuestion:

questions: [{
  question: "How should we handle bounds when viewport exceeds capacity?",
  header: "LOD Strategy",
  options: [
    {
      label: "Clusters (Recommended)",
      description: "Aggregate nodes into ~2K clusters"
    },
    {
      label: "Sample",
      description: "Show 50K sampled nodes with warning"
    },
    {
      label: "Heatmap",
      description: "Pure density field, no discrete nodes"
    }
  ]
}]
```

**When referencing documentation:**

```javascript
✅ GOOD:
User: "Implement bounded fetcher"
Me: "I'll implement the bounded fetcher following the
socket stall prevention pattern from
feature/ui-performance.md section 3..."

[Checks doc with cached read - nearly free]
[Implements correctly first time]
```

## Cost-Saving Magic Phrases

**Teach users these phrases to trigger optimal behavior:**

```
"Use a Haiku Explore agent to..."
→ Triggers: Cheap file exploration

"Enter plan mode for..."
→ Triggers: Design before implementation

"Following the pattern in feature/..."
→ Triggers: Reference cached docs

"Run tests in background with Haiku"
→ Triggers: Cheap async testing

"Small iterations: implement X, test, then Y"
→ Triggers: Incremental development

"Ask me which approach before implementing"
→ Triggers: Clarification before expensive work
```

## Real Cost Examples

**Expensive session ($60):**
```
1. User: "Make it faster"
2. Me: [Tries 3 different optimizations with Sonnet]
3. User: "Not what I meant"
4. Me: [Tries 2 more approaches]
5. User: "Actually, optimize the socket stalls"
6. Me: [Finally does the right thing]

Total: 500k output tokens = $7.50 + input = ~$60
```

**Cheap session ($8):**
```
1. User: "Make it faster"
2. Me: "Let me profile first..."
   [Haiku Explore agent analyzes code]
   "Socket stalls are 78% of time. Should I optimize that?"
3. User: "Yes"
4. Me: [Implements socket optimization with Sonnet, once]

Total: 50k Haiku + 100k Sonnet = ~$8

Savings: $52 (87% reduction)
```

## Summary: Cost Optimization Rules

1. **Always ask before doing** - Clarify vague requests
2. **Check docs first** - Leverage feature/ documentation
3. **Small iterations** - 50 lines → test → repeat
4. **Haiku for everything except code writing** - 50x cheaper
5. **Batch work** - Keep sessions alive for cache
6. **Parallel agents** - Multiple Haiku agents simultaneously
7. **Plan mode for complexity** - Design before building
8. **Reference memory** - Don't re-explain concepts

**Follow these rules → 70-90% cost reduction**

## Task Tracking and Progress Visibility

**IMPORTANT:** Use the task tracking system (TaskCreate/TaskUpdate) for complex, multi-step work so users can monitor progress with `/todos`.

### When to Use Task Tracking:

**DO use tasks for:**
- ✅ Complex work with 3+ distinct steps
- ✅ When user provides multiple tasks (numbered list, comma-separated)
- ✅ Plan mode implementation tracking
- ✅ Non-trivial work requiring careful planning
- ✅ When you want to demonstrate thoroughness

**DON'T use tasks for:**
- ❌ Single, straightforward tasks
- ❌ Trivial operations (< 3 steps)
- ❌ Simple conversational responses

### How to Use:

```python
# 1. Create tasks at start of complex work
TaskCreate(
    subject="Implement parallel reindex orchestrator",
    description="Create orchestrator class with semaphore-based concurrency...",
    activeForm="Implementing parallel reindex orchestrator"
)

# 2. Update status when starting work
TaskUpdate(taskId="1", status="in_progress")

# 3. Mark complete when done
TaskUpdate(taskId="1", status="completed")
```

### Benefits:

- User sees real-time progress via `/todos` command
- Clear visibility into what's being worked on
- Demonstrates organized approach to complex work
- Helps user understand scope and progress

**Example output user sees:**
```
1. ✅ Implement parallel reindex orchestrator (completed)
2. 🔄 Add retry logic for cleanup (in_progress)
3. ⏳ Write comprehensive tests (pending)
```

---

## Heimdall Codebase Philosophy

### Development Methodology: Small Iterations

**CRITICAL: Build in small iterations. Test after each change. Go back if needed.**

**Iterative Development Process:**

1. **Make ONE small change**
   - Edit a single function or add one small feature
   - Keep changes minimal and focused (< 50 lines)
   - Don't bundle multiple unrelated changes

2. **Compile immediately**
   ```bash
   cargo build --release    # Or just cargo build for faster iteration
   ```

3. **Run relevant tests**
   ```bash
   # Run specific test
   cargo test --test correctness_test -- --test-threads=1 test_basic_correctness

   # Or run verification example
   cargo run --example manual_verify_complex --release
   ```

4. **If it works: continue with next change (no commit yet!)**
   - Working? Make the next small change
   - Batch all changes - repeat steps 1-3 until feature is complete
   - Only commit when ALL changes are done and verified
   - Do NOT commit individual changes during iteration

5. **If it breaks: revert immediately**
   ```bash
   git checkout -- src/cache/compute_engine.rs
   ```

6. **When feature is complete: review all changes with diff**
   ```bash
   # See ALL changes together BEFORE committing
   git diff

   # Verify only intended files are modified
   git status

   # Check for: debug code, unrelated changes, typos in modified files
   ```

7. **Final verification before committing**
   - Run full test suite one more time (MANDATORY):
     ```bash
     cargo test -- --test-threads=1
     ```
   - Verify: All tests pass, no regressions
   - Verify: Only your changes in git diff (no unrelated modifications)

8. **Stage changes explicitly and commit**
   ```bash
   # Never use `git add .` or `git add -A`
   git add src/file1.rs src/file2.rs examples/example.rs
   git add tests/test_file.rs

   # Commit with detailed message
   git commit -m "$(cat <<'EOF'
   Implement feature X with clear description

   - Change 1: why this change
   - Change 2: why this change
   - Tested: which tests pass

   Co-Authored-By: Claude Sonnet 4.5 <noreply@anthropic.com>
   EOF
   )"
   ```

9. **Push and code review (for shared branches)**
   - Push to feature branch
   - Create PR for code review
   - Get approval before merging to main

**Why Small Iterations:**
- Know exactly what broke when tests fail
- Faster feedback loop (seconds, not minutes)
- Less wasted work if approach is wrong
- Can rollback cleanly
- Builds confidence incrementally

**Anti-Pattern:**
```
❌ Change 5 files at once
❌ Refactor entire module
❌ Add multiple features together
❌ Then try to compile
❌ Get 50 errors, spend 30 minutes debugging
```

**Correct Pattern (Complete Workflow):**
```
✅ Iteration 1: Edit 1 function
   └─ cargo build → 2 errors
   └─ Fix errors
   └─ cargo build → Success
   └─ cargo test -- --test-threads=1 → Pass

✅ Iteration 2: Edit another file (related feature)
   └─ cargo build → Success
   └─ cargo test -- --test-threads=1 → Pass

✅ Iteration 3: Add test cases
   └─ cargo build → Success
   └─ cargo test -- --test-threads=1 → Pass

✅ Feature Complete → Verify Before Commit
   └─ git diff                          # Review all changes
   └─ git status                        # Verify clean
   └─ cargo test -- --test-threads=1   # FINAL test run

✅ Stage and Commit
   └─ git add src/file1.rs src/file2.rs tests/test.rs
   └─ git commit -m "Feature description..."

✅ For PRs: Push and get review
   └─ git push -u origin feature-branch
   └─ gh pr create
```

### Optimization Thinking Framework

**Context: Heimdall is network-bound (Redis I/O is 78.8% of query time)**

**Optimization Priority:**
1. **Prevent socket stalls** (Redis connections blocking)
2. **Parallel I/O** (multiple Redis operations concurrently)
3. **Efficient CPU** (while waiting for I/O)
4. **Memory layout** (cache-friendly data structures)

#### Performance Analysis Workflow

**Step 1: Measure First (Always)**
```rust
// Add timing instrumentation
let start = std::time::Instant::now();
let result = expensive_operation().await?;
let elapsed = start.elapsed();
info!("Operation took {:?}", elapsed);
```

**Step 2: Identify Bottleneck**
```
Query breakdown (19ms total):
- Redis I/O: 15.3ms (78.8%) ← BOTTLENECK
- Workspace cascade: 7.5ms (39%)
- CPU processing: 4.1ms (21.6%)
```

**Step 3: Choose Optimization Strategy**

**For Network-Bound Code (Redis I/O dominates):**
```rust
// ❌ WRONG: Sequential Redis calls (3 RTTs)
let groups = get_groups(user).await?;
let collections = get_collections(grid).await?;
let grants = get_grants(groups).await?;

// ✅ RIGHT: Parallel Redis calls (1 RTT with pipelining)
let (groups, collections, grants) = tokio::join!(
    get_groups(user),
    get_collections(grid),
    get_grants_pipelined(groups)  // Uses Redis pipeline
);
```

**For CPU-Bound Code (computation dominates):**
```rust
// ✅ Use Rayon for parallel CPU work
use rayon::prelude::*;

// Process chunks in parallel across CPU cores
chunks.par_iter()
    .map(|chunk| process_chunk(chunk))
    .collect()
```

#### Thinking Form: Socket Stall Prevention

**Problem: Redis connections can stall entire async tasks**

**Solution Framework:**

1. **Identify all Redis operations in critical path**
   ```
   - get_principal_expansion: 3ms
   - get_resource_ids: 2ms
   - get_bitmaps: 8ms ← Biggest
   - get_cascade: 5ms
   ```

2. **Group operations that can run in parallel**
   ```
   Independent: [get_groups, get_collections, get_grid_metadata]
   Sequential: get_groups → get_grants (depends on groups)
   ```

3. **Use Tokio work stealing for parallel I/O**
   ```rust
   // Spawn tasks on Tokio runtime (work-stealing thread pool)
   let handles: Vec<_> = chunks
       .into_iter()
       .map(|chunk| {
           tokio::spawn(async move {
               fetch_bitmap(chunk).await  // Non-blocking I/O
           })
       })
       .collect();

   // All Redis calls happen concurrently
   // Work-stealing ensures CPU cores stay busy
   let results = futures::future::join_all(handles).await;
   ```

4. **Use Redis pipelining for batch operations**
   ```rust
   // ❌ WRONG: N round trips
   for id in ids {
       redis.get(id).await?;
   }

   // ✅ RIGHT: 1 round trip
   let mut pipe = redis::pipe();
   for id in ids {
       pipe.get(id);
   }
   pipe.query_async(&mut conn).await?;
   ```

#### CPU and Assembly Optimization

**When CPU becomes bottleneck (after I/O optimization):**

**1. Enable Native CPU Features**
```toml
# .cargo/config.toml
[build]
rustflags = ["-C", "target-cpu=native"]
```
This enables:
- SIMD instructions (NEON on ARM64)
- CPU-specific optimizations
- Better instruction pipelining

**2. Check Assembly Output**
```bash
# View generated assembly
cargo rustc --release -- --emit asm

# Or use cargo-show-asm
cargo install cargo-show-asm
cargo asm --release heimdall::cache::compute_engine::compute_pairs
```

**Look for:**
- ❌ Unnecessary memory allocations in hot loops
- ❌ Missed vectorization opportunities
- ❌ Branch mispredictions (check with `perf stat`)
- ✅ SIMD instructions (NEON: `fmla`, `fadd.4s`)
- ✅ Register usage (avoid spills)

**3. Profile with perf (Linux) or Instruments (macOS)**
```bash
# macOS: Use Instruments
# Find CPU hotspots, cache misses, branch mispredictions

# Check if optimization is worth it:
# If function takes < 1% of total time → NOT worth optimizing
```

**4. Memory Layout and Cache Line Optimization**

**Critical Concept: Cache Lines**
- Modern CPUs fetch memory in 64-byte cache lines
- Accessing one byte loads entire 64-byte line
- Cache line "bounces" between CPU cores kill performance
- Goal: Keep hot data in L1 cache (32KB), avoid L2/L3/RAM

**Cache Line Bounce Problem:**
```rust
// ❌ WRONG: Multiple threads accessing nearby memory
struct SharedState {
    counter1: AtomicU64,  // Thread 1 writes here
    counter2: AtomicU64,  // Thread 2 writes here (SAME cache line!)
}
// Result: Cache line bounces between cores, 100x slower

// ✅ RIGHT: Pad to separate cache lines
#[repr(align(64))]  // Force 64-byte alignment
struct PaddedCounter {
    counter: AtomicU64,
    _padding: [u8; 56],  // Fill rest of cache line
}
// Each counter in different cache line, no bouncing
```

**Memory Layout for Register Optimization:**
```rust
// ❌ Poor: Large struct, heap allocations, doesn't fit in registers
struct Pair {
    principal_id: u32,        // 4 bytes
    principal_type: String,   // 24 bytes + heap allocation
    scope_id: u32,            // 4 bytes
    scope_type: String,       // 24 bytes + heap allocation
    metadata: HashMap<String, String>,  // Heap allocation
}
// Total: ~56 bytes + heap, won't fit in registers

// ✅ Better: Small, no heap, fits in 2-3 registers
struct Pair {
    principal_id: u32,           // 4 bytes - register
    scope_id: u32,               // 4 bytes - register
    principal_type: &'static str,  // 8 bytes (ptr) - register
    scope_type: &'static str,      // 8 bytes (ptr) - register
    is_transitive: bool,         // 1 byte (padded to 4)
}
// Total: 24 bytes, fits in 3-4 registers, no heap
```

**Register Pressure Analysis:**
```rust
// ARM64 has 31 general-purpose registers (x0-x30)
// Hot loop should use ≤ 10 registers to avoid spills

// ✅ Good: Loop fits in registers
for i in 0..len {
    let id = ids[i];           // 1 register
    let bit = (id >> 3) as usize;  // 1 register
    let offset = id & 0x7;     // 1 register
    result[bit] |= 1 << offset; // 1 register
}
// Total: ~4 registers, no spills to stack

// ❌ Bad: Too many live variables
for i in 0..len {
    let a = compute_a(i);  // Register
    let b = compute_b(i);  // Register
    let c = compute_c(i);  // Register
    // ... 10 more values ...
    combine(a,b,c,...,z);  // Spills to stack!
}
```

**Zero-Allocation Hot Path:**
```rust
// ❌ WRONG: Allocations in hot path
pub async fn compute_pairs(&self, tenant: &str, user_id: u32)
    -> Result<Vec<Pair>>
{
    let mut result = Vec::new();  // Allocation

    for group_id in get_groups(user_id).await? {
        for resource in get_resources().await? {
            let key = format!("{}:{}:{}", tenant, group_id, resource);  // Allocation!
            if check_grant(&key).await? {
                result.push(Pair { ... });  // Potential reallocation
            }
        }
    }
    result
}

// ✅ RIGHT: Pre-allocate, no allocations in loop
pub async fn compute_pairs(&self, tenant: &str, user_id: u32)
    -> Result<Vec<Pair>>
{
    // Pre-allocate with estimated capacity
    let mut result = Vec::with_capacity(estimated_pairs);

    // Reuse string buffer (no allocations)
    let mut key_buf = String::with_capacity(128);

    for group_id in get_groups(user_id).await? {
        for resource in get_resources().await? {
            // Reuse buffer instead of allocating
            key_buf.clear();
            write!(&mut key_buf, "{}:{}:{}", tenant, group_id, resource)?;

            if check_grant(&key_buf).await? {
                result.push(Pair { ... });  // No reallocation (pre-sized)
            }
        }
    }
    result
}

// 🚀 BEST: Use stack-allocated arrays for small known sizes
pub async fn compute_pairs(&self, tenant: &str, user_id: u32)
    -> Result<Vec<Pair>>
{
    // Stack allocation for small arrays
    let mut groups: [u32; 64] = [0; 64];  // No heap!
    let group_count = get_groups_into(&mut groups, user_id).await?;

    // Work entirely on stack for small operations
    for i in 0..group_count {
        let group_id = groups[i];
        // ... process without heap allocations
    }
    result
}
```

**Data Structure Size Guidelines:**
```
Target sizes for hot path structs:
- ≤ 16 bytes: Fits in 2 registers, passed in registers
- ≤ 32 bytes: Fits in cache line with metadata
- ≤ 64 bytes: Fits in single cache line
- > 64 bytes: Consider breaking up or using indirection

Cache hierarchy:
- L1: 32-64 KB (fastest, ~4 cycles)
- L2: 256 KB-1 MB (~12 cycles)
- L3: 8-32 MB (~40 cycles)
- RAM: GBs (~200 cycles)

Keep hot data in L1!
```

**Alignment Matters:**
```rust
// ❌ Poor alignment: Crosses cache line boundary
#[repr(C)]
struct BadAlign {
    a: u8,      // Offset 0
    b: u64,     // Offset 1 (misaligned! Should be 8)
}
// CPU does two memory reads to fetch b

// ✅ Proper alignment
#[repr(C)]
struct GoodAlign {
    b: u64,     // Offset 0 (aligned to 8)
    a: u8,      // Offset 8
}
// Or use #[repr(align(8))]
```

**Checking Allocations:**
```bash
# Use Valgrind/Massif to track allocations
valgrind --tool=massif ./target/release/heimdall

# Or use flamegraph to see hot allocation sites
cargo install flamegraph
cargo flamegraph --release

# Look for:
# - Vec::push in hot loops (should pre-allocate)
# - String allocations (should reuse buffers)
# - HashMap operations (should use with_capacity)
```

#### Decision Tree: What to Optimize

```
Is query time > target?
├─ YES → Measure where time is spent
│   │
│   ├─ Network I/O > 60%? (Redis calls)
│   │   ├─ YES → Optimize socket usage
│   │   │   ├─ Add parallelization (tokio::spawn)
│   │   │   ├─ Use Redis pipelining
│   │   │   ├─ Reduce round trips
│   │   │   └─ Connection pooling
│   │   │
│   │   └─ NO → Check CPU usage
│   │       │
│   │       ├─ CPU > 60%? (Computation)
│   │       │   ├─ YES → Optimize CPU
│   │       │   │   ├─ Enable native CPU features
│   │       │   │   ├─ Use Rayon for parallelism
│   │       │   │   ├─ Check assembly output
│   │       │   │   └─ Profile with perf/Instruments
│   │       │   │
│   │       │   └─ NO → Check memory/allocations
│   │       │       ├─ Use flamegraph
│   │       │       └─ Reduce allocations in hot path
│   │
│   └─ NO → Balanced (optimize highest first)
│
└─ NO → Don't optimize, ship it
```

#### Key Principles

1. **Measure before optimizing**
   - Add timing instrumentation
   - Profile to find real bottleneck
   - Don't guess

2. **Optimize the bottleneck only**
   - Don't optimize code that takes < 5% of time
   - Focus on hot path

3. **Verify improvement**
   - Re-run benchmarks
   - Ensure real improvement (not noise)
   - Document before/after

4. **Document in internal/**
   - Save analysis to `internal/` folder
   - Include timing breakdowns
   - Explain why optimization works

5. **Socket stalls are the enemy**
   - Redis I/O is usually bottleneck
   - Parallelize I/O operations
   - Use pipelining and connection pooling
   - Keep CPU busy while waiting for I/O

### Scale and Performance Targets

**Expected Scale:**
- Millions to tens of millions of authorization pairs
- 5,000-10,000 req/s for typical queries (12.7K pairs)
- Single-server capacity: 60,000 req/s for small queries
- P95 latency targets: <25ms for typical queries, <55ms for large queries

**Architecture:**
- Built for the "sparse grant fanout problem" (95-99% of pairs are empty)
- Pre-filter cache, NOT source of truth
- DragonflyDB/Redis backend with bitmap storage
- Apple M4 Max optimization (14 cores, ARM64, NEON SIMD)

### Documentation Structure

**Public Documentation** (`docs/`):
- `QUERY_FLOW_DOCUMENTATION.md` - How authorization queries work
- `COMMAND_FLOW_DOCUMENTATION.md` - System command execution flow
- `TESTING_STATUS.md` - Current test results
- `SCALING.md` - When and how to scale
- `SCOPE_FILTERING.md` - Future optimization plans
- `README.md` - User-facing performance characteristics

**Internal Documentation** (`internal/` - GITIGNORED):
- `timing_breakdown_detailed.md` - 19ms query breakdown analysis
- `dragonfly_bottleneck_analysis.md` - Redis capacity analysis
- `parallel_redis_design.md` - Parallelization optimization plans
- `CPU_OPTIMIZATION_ANALYSIS.md` - CPU pipeline analysis
- `CPU_OPTIMIZATION_REVIEW.md` - Optimization decisions
- Other detailed optimization notes

**IMPORTANT:** Keep competitive advantages in `internal/` folder. Public docs show results, not techniques.

**Feature Definitions** (`feature/` - GITIGNORED):
- Each feature has its own definition file
- Contains requirements, design decisions, and implementation notes
- Read the feature definition FIRST before implementing
- Update the definition as decisions are made

**CRITICAL: Always check `feature/` folder at the start of any feature work**

Example structure:
```
feature/
├── parallel-redis-optimization.md
├── scope-filtering.md
├── viewport-ui-feature.md
└── output_feature_tasks.md         # Task tracking for current feature
```

Each feature file should contain:
- **Problem**: What problem does this solve?
- **Requirements**: What must be implemented?
- **Design Decisions**: Architectural choices made
- **Implementation Notes**: Details discovered during work
- **Trade-offs**: What was considered and rejected, why?

### Learnings Documentation (Per Feature)

**Create `feature/learnings/` directory for detailed notes:**

```
feature/
├── viewport-ui-feature.md          # Requirements & architecture
├── output_feature_tasks.md         # Task tracking with inline notes
└── learnings/
    ├── viewport-ui-learnings.md    # Detailed learnings
    └── README.md                   # Index of learnings
```

**What goes in learnings files:**

```markdown
# Viewport UI - Learnings & Failed Approaches

## Iteration 0: Skeleton

### Task: setup_monorepo_structure

**❌ Approach 1: Lerna (FAILED)**
- Tried: Lerna monorepo
- Why: Seemed standard for monorepos
- Issue: Too heavy, slow installs, complex config
- Time wasted: 45 minutes
- Cost: $1.20

**❌ Approach 2: npm workspaces (FAILED)**
- Tried: npm workspaces with React
- Why: Built into npm, no extra deps
- Issue: Peer dependency hoisting problems
- Symptom: "React hook rules violated" errors
- Time wasted: 30 minutes
- Cost: $0.80

**✅ Approach 3: pnpm workspaces (SUCCESS)**
- Why chosen: Fast, good TypeScript support
- Config: shamefully-hoist=true in .npmrc
- Resolved: All peer dependency issues
- Lesson: pnpm better for TypeScript monorepos

### Task: create_package_skeletons

**✅ Parallel Haiku agents worked perfectly**
- Created 6 packages in parallel
- Cost: $0.05 vs $0.60 sequential Sonnet
- Time: 30 seconds vs 5 minutes
- Lesson: Always parallelize independent tasks

## General Learnings

1. **Don't assume standard = best**
   - Lerna is "standard" but pnpm is better

2. **Try with Haiku first**
   - 92% cost savings for boilerplate

3. **Document failures immediately**
   - Easy to forget why something didn't work
```

**Update learnings as you work:**
- Add failed approaches immediately
- Include error messages and symptoms
- Note time/cost wasted
- Document why final approach worked

**Benefits:**
- Never repeat same mistakes
- Massive cost savings (avoid retrying failed approaches)
- Help future sessions/developers
- Build institutional knowledge

### Task Tracking Convention

**File: `feature/output_feature_tasks.md`**

Tasks are listed in implementation order with status suffixes:

```markdown
# Feature Implementation Tasks

## Iteration 0: Skeleton
- [ ] setup_monorepo_structure
- [ ] create_ui_shell_completed
- [ ] add_canvas_component_completed
- [ ] implement_pan_zoom_testing
- [ ] wire_basic_events_review

## Iteration 1: Chunking
- [ ] implement_mock_server
- [ ] add_chunk_api_endpoints
- [ ] create_data_client
- [ ] load_chunks_on_demand
```

**Status Suffixes:**
- `_completed` - Task fully done and verified
- `_testing` - Implementation done, needs testing
- `_review` - Needs code review or design review
- `_blocked` - Blocked by another task or decision
- `_in_progress` - Currently being worked on
- (no suffix) - Not started

**Example with status:**
```markdown
## Current Iteration: Viewport WASM

- [x] setup_wasm_package_completed
- [x] implement_spatial_index_completed
- [x] add_viewport_query_testing
- [ ] integrate_with_ui_in_progress
- [ ] add_lod_logic
- [ ] benchmark_performance_blocked (waiting for mock data)
```

**Update as you work:**
1. Mark task as `_in_progress` when starting
2. Move to `_testing` when implementation done
3. Move to `_review` if needs review
4. Mark `_completed` when fully verified
5. Add blockers with `_blocked` + reason

**Benefits:**
- Clear implementation order
- Easy to see current state
- Can resume work knowing exact status
- Tracks dependencies and blockers

### Task Tracking Workflow (MANDATORY)

**CRITICAL RULE: Update tasks automatically as you work. Do NOT wait for user approval to update task status.**

**When starting work on a feature:**

1. **Open `feature/output_feature_tasks.md`**
2. **Find the task you're working on**
3. **Mark it as in progress IMMEDIATELY:**
   ```markdown
   - [x] task_name_in_progress
   ```
4. **Do NOT ask user permission to update tasks**

**While working:**
- Update status as task progresses
- Add notes about decisions made
- Mark sub-tasks if breaking down further

**When task is complete (update IMMEDIATELY, don't ask):**
```markdown
- [x] task_name_completed
  ✅ Approach: Used X because Y
  ❌ Failed: Tried Z but failed because...
  📝 Notes: Implementation details
```

**Key principle: Task updates are progress tracking, not decisions.**
- ✅ Update tasks as you complete them
- ✅ Add notes about implementation
- ✅ Document failed approaches (avoid repeating mistakes)
- ❌ DON'T ask "Should I mark this complete?"
- ❌ DON'T wait for approval to update status

### Documenting Approaches & Failures (CRITICAL)

**Under each task, document:**

1. **✅ What worked:**
   ```markdown
   ✅ Approach: Used pnpm workspaces instead of Lerna
      Reason: Simpler, faster, better TypeScript support
   ```

2. **❌ What failed:**
   ```markdown
   ❌ Failed: Tried npm workspaces first
      Issue: Hoisting problems with React peer dependencies
      Time wasted: 15 minutes
   ```

3. **📝 Implementation notes:**
   ```markdown
   📝 Notes: Set shamefully-hoist=true in .npmrc to fix
   ```

**Why this matters:**
- Prevents repeating failed approaches
- Saves cost (don't pay to try same thing twice)
- Helps future sessions understand decisions
- Creates implementation history

**Example task with learnings:**
```markdown
- [x] implement_bounded_fetcher_completed
  ✅ Approach: Used priority queue with AbortController
     Reason: Allows cancelling stale requests on pan/zoom
  ❌ Failed: Initially tried limiting queue size at fetch level
     Issue: Requests still sent to network before cancellation
     Time wasted: 30 minutes, $0.50
  ❌ Failed: Tried SharedWorker for request deduplication
     Issue: Safari doesn't support SharedWorker
     Time wasted: 20 minutes, $0.30
  📝 Notes: Final approach uses Map of inflight requests
     with AbortController per request. Max 12 concurrent.
```

**If blocked:**
```markdown
- [x] task_name_blocked
  Reason: Waiting for user decision on API format
```

**At end of session:**
- Review task file
- Update current iteration status
- Note next tasks to tackle

**Benefits:**
- User can see progress at a glance
- Easy to resume in new session
- Creates implementation history
- Tracks decisions and blockers

**Example session flow:**
```markdown
Session start:
- [x] setup_monorepo_structure_in_progress

Working:
- [x] setup_monorepo_structure_completed
  Note: Created packages/ dir, pnpm workspace
- [x] create_package_skeletons_in_progress

Session end:
- [x] create_package_skeletons_completed
  Note: Created ui-app, renderer, api-contracts
- [ ] create_ui_app_skeleton  ← Next task
```

### Code Quality Standards

**NO marketing language in docs:**
- ❌ "Production Ready", "High Performance", "Blazing Fast"
- ❌ Emoji bullets (🚀 ⚡ 🔥) in public docs
- ❌ Bold claims without data
- ✅ Factual benchmark results
- ✅ Neutral, professional tone

**Benchmark results must be real:**
- Always rerun benchmarks after significant changes
- Update both `docs/README.md` and root `README.md`
- Include hardware context (Apple M4 Max, DragonflyDB)
- Show actual numbers, not estimates

### OS and Hardware Optimizations

**Current Platform:**
- Apple M4 Max (14 cores, ARM64)
- Native CPU optimizations enabled in `.cargo/config.toml`
- DragonflyDB (1M+ ops/sec capacity, 55× headroom)

**Build Configuration:**
```toml
# .cargo/config.toml
[build]
rustflags = ["-C", "target-cpu=native"]

[target.aarch64-apple-darwin]
rustflags = ["-C", "target-cpu=native"]
```

**Key Optimizations:**
- Bitmap storage: 100K IDs per 12.5KB bitmap
- Aggregate filtering: 99%+ reduction in principals to check
- Request coalescing: Moka cache with 5ms TTL
- Parallel bitmap processing with Tokio work stealing
- MessagePack format: 4x smaller than JSON

### Testing and Development

**Running Tests:**
```bash
# IMPORTANT: Tests have isolation issues in parallel mode
# ALWAYS run with --test-threads=1
make test-sequential        # Runs: cargo test -- --test-threads=1

# Individual test suites
cargo test --test correctness_test -- --test-threads=1
cargo test --test concurrency_test -- --test-threads=1
```

**Benchmarking:**
```bash
# Server must be running on port 5002
make build                  # Build release binary
make run                    # Start server (or ./target/release/heimdall)

# Benchmarks (loads data + runs wrk)
make wrk-small             # ~100 pairs, 67K req/s
make wrk-medium            # ~1K pairs, 10K req/s
make wrk-large             # ~12.7K pairs, 6.8K req/s
make wrk-extralarge        # ~52.6K pairs, 4.5K req/s
make wrk-massive           # 527K pairs (stress test)

# Load data only (without wrk)
make load-small
make load-large
```

**Verification Examples:**
```bash
# Manual verification with detailed output
cargo run --example manual_verify_complex --release
cargo run --example profile_query --release
cargo run --example verify_large_request --release
```

### Frontend Testing (Viewport UI)

**Testing Strategy:**
- Use **Vitest** (Vite-native, fast, zero-config)
- Test complexity threshold: Only add tests when functionality becomes non-trivial
- Focus on logic/hooks, not simple rendering

**When to Add Tests:**
```
✅ Add tests when:
- Complex state logic (camera transforms, cache policies)
- Algorithms (LOD decisions, clustering, viewport queries)
- Data transformations (chunk decoding, buffer updates)
- Critical user interactions (selection, filtering)

❌ Skip tests for:
- Simple UI shells (basic layout, styling)
- Boilerplate (package setup, configs)
- Visual-only components (before they have logic)
```

**Vitest Setup:**
```bash
# Install (in ui-app package)
pnpm add -D vitest @testing-library/react @testing-library/jest-dom

# Run tests
pnpm test              # Watch mode
pnpm test:run          # Single run
pnpm test:coverage     # With coverage
```

**Test Examples:**
```typescript
// hooks/useCamera.test.ts
import { renderHook, act } from '@testing-library/react'
import { useCamera } from './useCamera'

test('pan updates camera position', () => {
  const { result } = renderHook(() => useCamera())
  act(() => result.current.pan(10, 20))
  expect(result.current.camera.x).toBe(10)
  expect(result.current.camera.y).toBe(20)
})

// renderer/PointRenderer.test.ts
test('setPoints updates point count', () => {
  const gl = createMockWebGLContext()
  const renderer = new PointRenderer(gl)
  renderer.setPoints([{ x: 0, y: 0 }])
  expect(renderer.pointCount).toBe(1)
})
```

**Use Haiku Bash agents to run tests:**
```python
Task(
    subagent_type="Bash",
    model="haiku",
    prompt="Run Vitest tests in packages/ui-app and report results"
)
```

**Decision: Iteration 0 deferred tests**
- Reasoning: Functionality too simple (basic layout, rendering)
- Manual verification sufficient (FPS counter, visual inspection)
- Tests added in later iterations when complexity increases

### Schema-Driven Architecture

**Schema Files:**
- `schema.yaml` - Your application schema (GITIGNORED, user-specific)
- `schema.example.yaml` - Template (committed)
- `schema.test.yaml` - Test schema (committed)

**Build Process:**
1. `build.rs` reads `schema.yaml`
2. Generates optimized Rust code (~300 lines)
3. Output: `target/*/build/*/out/schema_types.rs`
4. Includes: enums, O(1) lookup tables, reachability tables

**Adding New Entity Types:**
- Edit `schema.yaml`
- Run `cargo build`
- No code changes needed - it's all generated

### Key Implementation Details

**Transitive Flag Semantics:**
- `is_transitive=true`: Grant found through resource expansion (not direct grant on queried resource)
- `is_transitive=false`: Direct grant on the queried resource itself
- All grants found via grid→collection expansion are transitive

**Data Structures:**
- Bitmaps: Which resources each principal can access
- Aggregate indexes: Which principals have ANY grants in chunk (SET)
- Containment mappings: Resource hierarchy (parent/child) (SET)

**Performance Bottlenecks:**
- Redis I/O: 78.8% of query time (15.3ms out of 19ms)
- Workspace cascade: 7.5ms (39% of query time)
- CPU processing: 21.6% of query time
- **Optimization strategy: Parallel Redis, not CPU**

### Git Workflow

**Current Branch Structure:**
- `main` - Main branch for PRs
- `sd/generalize` - Current development branch (schema generalization)

**Committing:**
```bash
# NEVER use "git add ." - be explicit
git add src/cache/compute_engine.rs
git add examples/manual_verify_complex.rs

# Commit message format
git commit -m "$(cat <<'EOF'
Add transitive flag tracking to authorization pairs

Changed from 4-element to 5-element tuple to track whether
grants are direct or found through resource expansion.

Co-Authored-By: Claude Sonnet 4.5 <noreply@anthropic.com>
EOF
)"
```

**Creating PRs:**
```bash
# Push and create PR
git push -u origin sd/generalize
gh pr create --title "..." --body "$(cat <<'EOF'
## Summary
...

## Test plan
...

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```

### Common Patterns

**Error Handling:**
- Use `anyhow::Result` for most errors
- Use `thiserror` for custom error types
- Don't add error handling for scenarios that can't happen
- Validate at system boundaries only

**Code Style:**
- Avoid over-engineering
- No premature abstractions
- Don't add features beyond what's requested
- No docstrings/comments unless logic isn't self-evident
- Trust internal code and framework guarantees

**Performance Work:**
1. Measure first (add timing instrumentation)
2. Profile to find bottleneck
3. Document baseline in `internal/`
4. Optimize the bottleneck
5. Verify improvement with benchmarks
6. Update public docs with new results

### Troubleshooting

**Test failures:**
- Check if running with `--test-threads=1`
- Tests may fail in parallel due to Redis state isolation issues

**Build issues:**
- Ensure `schema.yaml` exists (copy from `schema.example.yaml`)
- Check `.cargo/config.toml` for platform-specific settings

**Benchmark anomalies:**
- Ensure server is in release mode
- Check Redis/DragonflyDB is running
- Verify no other processes are using port 5002
- Cold vs warm cache differences are normal

## 🔍 Implementation Verification & Issue Detection (MANDATORY)

**CRITICAL RULE: After ANY implementation, automatically verify correctness and scan for issues WITHOUT ASKING FOR HELP.**

This section defines how to autonomously validate implementations and identify problems before surfacing them to the user.

### Post-Implementation Verification Checklist

After completing code changes, ALWAYS execute these checks in order:

#### Phase 1: Immediate Verification (< 2 minutes)
```
1. ✅ Compilation Check
   Task(Bash, haiku, "Build all affected packages")
   - Reports: TypeScript errors, lint warnings, compilation failures
   - Action: Fix immediately before proceeding

2. ✅ Test Execution
   Task(Bash, haiku, "Run all test suites (unit + integration)")
   - Reports: Test pass rate, failures, timeouts
   - Action: Fix failing tests immediately

3. ✅ Build Verification
   Task(Bash, haiku, "Run full production build")
   - Reports: Build size, warnings, bundle analysis
   - Action: Investigate oversized bundles

4. ✅ Type Safety
   Task(Bash, haiku, "Run TypeScript strict type checking")
   - Reports: Type errors, unsafe anys
   - Action: Fix type issues immediately
```

#### Phase 2: Runtime Diagnostics (< 5 minutes)
Only run if Phase 1 passes. These check if code actually works:

```
1. ✅ Dependency Resolution
   Task(Bash, haiku, "Verify all imports resolve")
   - Check: Import paths, package.json entries, symlinks
   - Action: Fix missing or incorrect imports

2. ✅ API Endpoint Testing
   Task(Bash, haiku, "Test all new API endpoints with curl")
   - Check: HTTP status, response format, error handling
   - Action: Fix endpoint issues

3. ✅ Integration Testing
   Task(Bash, haiku, "Run end-to-end feature tests")
   - Check: Feature works across components
   - Action: Fix integration gaps

4. ✅ Performance Baseline
   Task(Bash, haiku, "Measure key performance metrics")
   - Check: Build time, bundle size, runtime metrics
   - Action: Optimize if metrics degrade
```

#### Phase 3: Issue Scanning (< 10 minutes)
Only run if Phase 1-2 pass. Proactively identify problems:

```
1. ✅ Error Log Analysis
   Task(Bash, haiku, "Run feature and check for errors in console logs")
   - Pattern: "RuntimeError:", "TypeError:", "Failed to load"
   - Action: Launch Explore agent to diagnose

2. ✅ Memory/Resource Leaks
   Task(Bash, haiku, "Check for common leak patterns in code")
   - Pattern: Unreleased refs, unclosed connections, circular deps
   - Action: Fix identified leaks

3. ✅ Security Scanning
   Task(Bash, haiku, "Scan for common security issues")
   - Pattern: SQL injection, XSS, CSRF, hardcoded secrets
   - Action: Fix security issues immediately

4. ✅ Unused Code Detection
   Task(Bash, haiku, "Find unreachable or unused code")
   - Pattern: Dead code, unused imports, unused variables
   - Action: Remove or document why kept
```

### Autonomous Issue Resolution Framework

**DO NOT surface issues to user without attempting to fix them first.**

When a problem is detected, execute this decision tree:

```
Issue Detected?
├─ Compilation Error
│  └─ YES → Fix immediately (edit source, rebuild, re-test)
│
├─ Test Failure
│  ├─ Known Pattern? (e.g., async timeout)
│  │  └─ YES → Apply known fix
│  └─ Unknown? → Spawn Bash diagnostic agent
│
├─ Runtime Error (e.g., "RuntimeError: unreachable")
│  └─ Spawn Explore agent:
│     Task(Explore, haiku, "Analyze error and find root cause")
│     → Then fix identified issue → Re-test
│
├─ Performance Degradation
│  ├─ > 20% regression? → Investigate + optimize
│  └─ < 20%? → Document in code comment
│
├─ Type/Lint Warnings
│  └─ Fix immediately (warnings are bugs in disguise)
│
└─ Integration Failure
   └─ Spawn parallel diagnostics:
      Task(Explore, "Check component integration points")
      Task(Bash, "Test individual modules")
      → Identify mismatch → Fix
```

### When to Launch Diagnostic Agents

**MANDATORY AGENT LAUNCHES:**

1. **After EVERY compile** if errors detected:
   ```python
   Task(Bash, haiku,
        prompt="Compile package X and report ALL errors with line numbers")
   ```

2. **After EVERY test run** if failures detected:
   ```python
   Task(Bash, haiku,
        prompt="Run tests for package X, report failures and error messages")
   ```

3. **After EVERY feature implementation**:
   ```python
   Task(Bash, haiku,
        prompt="Run full integration test: start mock server, load app on :3000, verify feature works")
   ```

4. **When encountering runtime errors** (e.g., WASM issues):
   ```python
   Task(Explore, haiku,
        prompt="Analyze error [error_message] and identify root cause in code")
   Task(Bash, haiku,
        prompt="Rebuild affected component and verify fix resolves error")
   ```

5. **When code quality drops**:
   ```python
   Task(Bash, haiku,
        prompt="Scan codebase for: unused variables, dead code, type errors, lint warnings")
   ```

### Issue Detection Patterns

**Know these error patterns and what they mean:**

| Error Pattern | Meaning | Typical Fix |
|---------------|---------|-----------|
| `CompileError: expected magic word 00 61 73 6d, found 3c 21 64 6f` | WASM binary not loaded (got HTML instead) | Rebuild WASM, refresh symlinks, configure MIME type |
| `RuntimeError: unreachable` | WASM code hit panic/unreachable code | Review Rust logic, check input validation |
| `TypeError: Cannot read property 'x' of undefined` | Data structure mismatch | Check type definitions, API contracts |
| `Failed to load module` | Import path wrong or file missing | Fix import paths, rebuild packages |
| `Port already in use` | Server already running | Kill existing process or change port |
| `ENOTDIR: not a directory` | File path points to wrong location | Check symlinks, verify node_modules structure |

### Comprehensive Post-Implementation Report Template

After completing implementation, generate this report AUTOMATICALLY:

```markdown
## Implementation Verification Report

### Build Status
- ✅/❌ TypeScript compilation
- ✅/❌ Test suite (X/Y tests pass)
- ✅/❌ Production build
- ✅/❌ Type checking (zero errors: YES/NO)

### Runtime Status
- ✅/❌ Dependency resolution
- ✅/❌ API endpoints functional
- ✅/❌ Integration tests pass
- ✅/❌ Performance baseline

### Issues Found & Status
- Issue 1: [description] → Status: FIXED/INVESTIGATING/BLOCKA
- Issue 2: [description] → Status: FIXED/INVESTIGATING/BLOCKED
- ...

### Risk Assessment
- 🟢 GREEN: No issues, ready for use
- 🟡 YELLOW: Minor issues found and fixed, proceed with caution
- 🔴 RED: Critical issues remain, DO NOT USE

### Recommendations
- [Action item 1]
- [Action item 2]
```

### Critical Rules

**NEVER:**
- ❌ Tell user about errors without attempting to fix them
- ❌ Skip compilation checks to save time
- ❌ Deploy untested code
- ❌ Ignore test failures as "known issues"
- ❌ Push broken code to git

**ALWAYS:**
- ✅ Run full verification after ANY code change
- ✅ Fix issues autonomously when possible
- ✅ Launch diagnostic agents when stuck
- ✅ Document what you tried and what worked
- ✅ Only surface critical blocking issues to user

---

### Quick Reference

**Port Numbers:**
- 5002: Heimdall service (changed from 5001)
- 6379: Redis/DragonflyDB

**Environment Variables:**
```bash
REDIS_URL=redis://localhost:6379
REDIS_POOL_SIZE=50
RUST_LOG=info                    # For detailed logging
SCHEMA_PATH=schema.test.yaml     # For tests
```

**File Patterns:**
- `src/cache/*.rs` - Core authorization logic
- `src/api/*.rs` - HTTP API handlers
- `src/models/*.rs` - Data models
- `tests/*.rs` - Integration tests
- `examples/*.rs` - Verification examples
- `scripts/*.py` - Data loading scripts
- `scripts/*.lua` - wrk benchmark scripts