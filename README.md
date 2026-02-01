# Heimdall: Schema-Driven Authorization System

Authorization cache service built with Rust, Redis/DragonflyDB, and bitmap-based storage.

Heimdall is a schema-driven authorization system that generates optimized Rust code at compile time. Define your entity types (users, teams, documents, etc.) in a YAML schema, and Heimdall automatically generates type-safe code with O(1) lookups and intelligent path pruning.

---

## Key Features

- **Schema-Driven**: Define entities in YAML, get optimized Rust code
- **Build-Time Optimization**: Pre-computes reachability, generates O(1) lookup tables
- **Bitmap Storage**: Efficient relationship storage using Redis bitmaps
- **Aggregate Filtering**: Reduces principals to check by 99%+
- **Type-Safe**: Compile-time validation of entity types and relationships
- **Generic**: Works with any entity types, no hardcoded domains
- **Redis-Backed**: Uses DragonflyDB/Redis for distributed caching

---

## Quick Start

### 1. Define Your Schema

```bash
# Copy the example schema
cp schema.example.yaml schema.yaml
```

```yaml
# schema.yaml - Define your authorization model
version: "1.0"

entity_types:
  - name: "user"
    category: "principal"
  - name: "team"
    category: "principal"
  - name: "document"
    category: "resource"
  - name: "folder"
    category: "resource"

relationships:
  - name: "membership"
    subject_types: ["user"]
    resource_types: ["team"]
    storage_strategy: "set"      # Low cardinality

  - name: "grants"
    subject_types: ["user", "team"]
    resource_types: ["document", "folder"]
    storage_strategy: "bitmap"   # High cardinality
    uses_aggregates: true        # Enable filtering
    bidirectional: true

principal_expansion:
  - from: "user"
    to: "team"
    via_relationship: "membership"

resource_hierarchy:
  - child: "document"
    parents:
      - type: "folder"
        via_relationship: "containment"
```

### 2. Build (Generates Optimized Code)

```bash
cargo build --release
```

**What happens:**
1. build.rs reads your schema.yaml
2. Generates enums for entity types
3. Creates O(1) lookup tables
4. Computes reachability paths
5. Compiles everything into your binary

### 3. Run

```bash
cargo run --release
```

Your custom entity types are now available via the API!

---

## Build-Time Code Generation

### What Gets Generated

When you run `cargo build`, Heimdall generates ~300 lines of optimized Rust code from your schema:

#### 1. Type-Safe Enums

```rust
// Generated from your schema
pub enum PrincipalType {
    User = 0,
    Team = 1,
}

pub enum ResourceType {
    Document = 0,
    Folder = 1,
}
```

#### 2. O(1) Lookup Tables

```rust
// Constant-time relationship lookups (no hash maps!)
pub const fn lookup_principal_to_resource(
    principal: PrincipalType,
    resource: ResourceType,
) -> Option<RelationshipType> {
    // Array access: ~1-2 CPU cycles
    LOOKUP_TABLE[principal as usize][resource as usize]
}
```

#### 3. Reachability Table (Path Pruning)

```rust
// Pre-computed at build time from your schema
pub const REACHABILITY_TABLE: [[ReachabilityPaths; 2]; 2] = [
    [
        // User → Document
        ReachabilityPaths {
            direct_grant: true,      // user CAN grant to document
            via_expansion: true,     // user → team → document exists
            via_hierarchy: true,     // user → folder exists
            via_both: true           // user → team → folder exists
        },
        // ... other combinations
    ],
];

// Runtime: O(1) fast reject
let paths = REACHABILITY_TABLE[User][Document];
if !paths.any_path_exists() {
    return vec![];  // No point checking!
}
```

#### 4. Schema Configuration

```rust
// What types can this principal expand to?
impl PrincipalType {
    pub const fn expand_to(self) -> &'static [(PrincipalType, RelationshipType)] {
        match self {
            Self::User => &[(PrincipalType::Team, RelationshipType::Membership)],
            Self::Team => &[],
        }
    }
}

// What are the parent types?
impl ResourceType {
    pub const fn parent_types(self) -> &'static [(ResourceType, RelationshipType)] {
        match self {
            Self::Document => &[(ResourceType::Folder, RelationshipType::Containment)],
            Self::Folder => &[],
        }
    }
}
```

### Build Process

```
┌─────────────────────┐
│   schema.yaml       │  ← Your entity definitions (YAML)
└──────────┬──────────┘
           │ cargo build
           ↓
┌─────────────────────┐
│    build.rs         │  ← Rust build script
│  - Validates schema │      - Checks file exists
│  - Parses YAML      │      - Validates structure
│  - Computes paths   │      - Graph traversal
│  - Generates code   │      - Creates lookup tables
└──────────┬──────────┘
           ↓
┌─────────────────────┐
│  schema_types.rs    │  ← Generated Rust code (~300 lines)
│  - Type-safe enums  │      in target/debug/build/.../out/
│  - Const functions  │
│  - Lookup tables    │
└──────────┬──────────┘
           │ rustc
           ↓
┌─────────────────────┐
│   Your Binary       │  ← Optimized with schema baked in
│  - Zero runtime cost│
│  - Type safety      │
│  - O(1) lookups     │
└─────────────────────┘
```

**Key Benefits:**
- Zero runtime overhead - All lookups are compile-time constants
- Type safety - Compiler catches invalid entity types
- Fast builds - Only regenerates when schema changes
- No dynamic parsing - Schema is compiled, not loaded at runtime

See [SCHEMA.md](SCHEMA.md) for detailed schema documentation.

---

## Executive Summary

Heimdall solves the **sparse grant fanout problem** - when checking if principals (users/groups) can access resources (documents/folders), most permission checks return empty, but you still need to query for all combinations.

**Performance** (Apple M4 Max, 14 cores, DragonflyDB):
- Small (~100 pairs): 67,390 req/s, 1.91ms mean latency
- Medium (~1K pairs): 10,746 req/s, 8.09ms mean latency
- Large (~12.7K pairs): 6,804 req/s, 13.25ms mean latency

**Latency Percentiles (Small Dataset)**:
- P50: 1.03ms | P95: 5.27ms | P99: 7.78ms

**vs Naive Traversal**: Reduces 250K queries to 500-13K pairs

---

## Table of Contents

- [Key Features](#key-features)
- [Quick Start](#quick-start)
- [Build-Time Code Generation](#build-time-code-generation)
  - [What Gets Generated](#what-gets-generated)
  - [Build Process](#build-process)
- [The Problem: Sparse Grant Fanout](#the-problem-sparse-grant-fanout)
- [The Solution](#the-solution)
- [Performance Results](#performance-results)
- [How It Works](#how-it-works)
- [API Reference](#api-reference)
- [Configuration](#configuration)
- [Trade-offs & Limitations](#trade-offs--limitations)
- [Schema Documentation](#schema-documentation)

---

## The Problem: Sparse Grant Fanout

### Naive Authorization Check

When checking if a subject can access a container resource with many nested resources:

```
Subject belongs to: 50 groups
Container has: 5,000 nested resources

Naive approach:
for each group (50):
    for each resource (5,000):
        query_database(group, resource)  # Check for permission grant

Total queries: 250,000
Actual grants: ~500-13,000 (0.3-5%)
Wasted queries: 95-99.7%
```

### The Core Problem

**Grant Sparsity**: In typical authorization systems, only a tiny fraction of (principal, resource) pairs have actual permission grants.

| Scenario | Possible Pairs | Actual Grants | Waste |
|----------|----------------|---------------|-------|
| 10 principals × 100 resources | 1,000 | ~500 | **50%** |
| 50 principals × 1K resources | 50,000 | ~1,500 | **97%** |
| 50 principals × 5K resources | 250,000 | ~13K | **94.8%** |

**Problem**: You must query the database for all 250K pairs to find the 13K that actually have grants.

---

## The Solution

### Pre-Filter with Bitmap Cache

heimdall acts as a **pre-filter** that tells your authorization service which pairs to check:

```
┌─────────────────────────────────────────────────────────────┐
│ Authorization Service                                        │
│                                                              │
│  1. Call cache.computePairs(subject, resource)              │
│     ↓                                                        │
│  2. Cache returns: 500-13K pairs (instead of 250K)          │
│     ↓                                                        │
│  3. Query database for those pairs only                     │
│     ↓                                                        │
│  4. Return effective permissions                            │
└─────────────────────────────────────────────────────────────┘

Result: 250K queries → 500-13K queries (18-500x reduction)
```

### Division of Responsibility

| System | Question | Returns | Source of Truth |
|--------|----------|---------|-----------------|
| **heimdall** | "Which pairs exist?" | `[(principal_1, resource_100), ...]` | No |
| **Your Auth Service** | "What permissions?" | `{"role": "editor", "granted_by": ...}` | Yes |

The cache identifies *existence* of grants; your service queries the database for actual permission details.

---

## Performance Results

**Environment**: Apple M4 Max (14 cores, ARM64), DragonflyDB, localhost
**Test Tool**: wrk (HTTP benchmarking tool)
**Format**: MessagePack serialization

### Benchmark Results (100 Connections, 30s Duration)

| Dataset | Pairs | Throughput | Mean Latency | P50 | P95 | P99 | Success Rate |
|---------|-------|------------|--------------|-----|-----|-----|--------------|
| wrk-small | ~100 | 67,390 req/s | 1.91ms | 1.03ms | 5.27ms | 7.78ms | 100% |
| wrk-medium | ~1K | 10,746 req/s | 8.09ms | 9.79ms | 14.73ms | 18.54ms | 100% |
| wrk-large | ~12.7K | 6,804 req/s | 13.25ms | 15.80ms | 23.22ms | 34.93ms | 100% |
| wrk-extralarge | ~52.6K | 4,557 req/s | 34.45ms | 35.08ms | 53.97ms | 64.41ms | 100% |
| wrk-massive | 527.5K | 377 req/s | 218.33ms | 218.65ms | 323.42ms | 376.30ms | 99.9% |

### Observations

- Throughput scales inversely with payload size
- P95 latency stays reasonable up to ~50K pairs
- Massive dataset (527K pairs) represents stress test, not typical workload
- Single-server capacity: ~5,000-10,000 req/s for typical queries

---

## How It Works

### High-Level Algorithm

```
1. Get subject's principals (user + groups)      → 50 principals
2. Get resource's nested items in chunks         → [chunk_1, chunk_2]
3. For each chunk:
   a. Load aggregate filter                      → 500 principals have ANY grants
   b. Filter to subject's principals             → 10 relevant principals
   c. Fetch bitmaps (resource + principals)      → 11 bitmaps via pipeline
   d. Bitmap AND in parallel                     → Extract exact resource IDs
4. For hierarchical resources, cascade upward    → Parent containers
5. Return validated (principal, resource) pairs
```

**Result**: Typical queries return 100-13K pairs in 2-13ms

### Key Optimizations

| Optimization | Impact |
|--------------|--------|
| **Aggregate filters** | 99.95%+ reduction in principals to check |
| **Bitmap intersection** | Parallel processing across all CPU cores |
| **Pipelined Redis ops** | Fixed 6-8 RTTs regardless of data size |
| **Response caching** | Request coalescing (5ms TTL) |
| **MessagePack format** | 4x smaller payloads than JSON |
| **HashSet deduplication** | 14x faster than sort+dedup |

### Data Structures

- **Bitmaps**: Store which resources each principal has grants on (100K IDs per 12.5KB bitmap)
- **Aggregate indexes**: Track which principals have ANY grants in each chunk (SET)
- **Containment mappings**: Resource hierarchy (parent/child relationships) (SET)

---

## API Reference

### POST /compute-pairs

Computes all (principal, scope) pairs where grants exist.

**Request**:
```json
{
  "tenant_id": "123",
  "subject_srn": "user:u_742",
  "resource_srn": "container:r_9001",
  "format": "msgpack"
}
```

**Parameters**:
- `tenant_id`: Multi-tenant identifier
- `subject_srn`: Subject identifier (e.g., "user:u_742")
- `resource_srn`: Resource identifier (e.g., "container:r_9001")
- `format`: "json" or "msgpack" (optional, defaults to msgpack)

**Response**:
```json
{
  "pairs": [
    {
      "principal_id": 10,
      "principal_type": "group",
      "scope_id": 100420,
      "scope_type": "resource",
      "is_transitive": true
    }
  ],
  "total_pairs": 1
}
```

**Performance**: 2-35ms median depending on result size (100-50K pairs)

---

### POST /bitmap/add-batch

Load relationships into cache (batch operation).

**Request**:
```json
{
  "relationships": [
    {
      "tenant_id": "123",
      "subject_srn": "user:u_742",
      "resource_srn": "group:g_10"
    },
    {
      "tenant_id": "123",
      "subject_srn": "group:g_10",
      "resource_srn": "resource:r_100000"
    }
  ]
}
```

**Limits**: Up to 1,000 relationships per request

---

### GET /health

Health check endpoint.

---

## Quick Start

### Prerequisites

- Rust 1.70+ (`rustup install stable`)
- Redis 7+ or DragonflyDB (`docker run -p 6379:6379 redis:7`)

### Installation

```bash
# Clone repo
git clone https://github.com/dutt23/heimdall.git
cd heimdall

# Build release binary
cargo build --release

# Run service
cargo run --release
```

Service starts on `http://localhost:5001`

### Run Tests

```bash
# Unit tests
cargo test

# Load tests
make benchmark               # Small, Medium, Large datasets
make wrk-extralarge         # Extra-large dataset (52K pairs)
```

---

## Configuration

### Environment Variables

```bash
# .env file

# Redis connection
REDIS_URL=redis://localhost:6379
REDIS_POOL_SIZE=50              # Connection pool size

# Optimization
USE_FETCH_TO_RUST=true          # Enable parallel bitmap processing
BITMAP_CACHE_TTL_SECS=5         # Bitmap cache TTL

# Tokio runtime
TOKIO_WORKER_THREADS=14         # Match CPU core count

# Response format
DEFAULT_RESPONSE_FORMAT=msgpack # "json" or "msgpack"
```

### Performance Tuning

For high concurrency (100+ concurrent users):
```bash
REDIS_POOL_SIZE=50
TOKIO_WORKER_THREADS=28         # 2x CPU cores for I/O workload
```

---

## Trade-offs & Limitations

### When to Use

**Good fit**:
- High grant sparsity (>95% of possible pairs are empty)
- Large-scale checks (1,000+ resources per query)
- Read-heavy workload (10:1 or higher read:write ratio)
- Reducing database queries by 95-99%

**Not a good fit**:
- Dense grants (>50% of pairs have grants)
- Small-scale checks (<100 resources)
- Write-heavy workload
- Complex permission logic (time-based, conditional, etc.)

### Limitations

| Limitation | Impact | Mitigation |
|------------|--------|------------|
| **Eventual consistency** | Cache may lag behind database | Sync updates for critical operations |
| **Memory bounded** | Redis memory limits scale | Use LFU eviction, scale horizontally |
| **Over-inclusive results** | May return pairs without grants (after deletes) | Authorization service validates |
| **Static grants only** | No dynamic/conditional permissions | Authorization service handles complex logic |

### Failure Modes

**Redis unavailable**: Your authorization service falls back to full traversal (slower, but functional)

**Cache returns wrong data**: Authorization service validates all pairs against database (false positives filtered)

---

## Production Deployment

### Resource Requirements

| Resource | Specification |
|----------|---------------|
| **Memory** | 20 GB Redis for 1M users, 100K resources |
| **CPU** | 2 vCPU (Rust service), 4+ vCPU (Redis) |
| **Network** | <5ms latency between cache and Redis |

### Deployment

```bash
# 1. Deploy Redis
docker run -d -p 6379:6379 redis:7

# 2. Deploy cache service
docker build -t heimdall .
docker run -d -p 5001:5001 --env-file .env heimdall

# 3. Integrate with your authorization service
# Make HTTP requests to http://heimdall:5001/compute-pairs
```

### Monitoring

**Key metrics**:
- Query latency (P50/P95/P99)
- Redis memory usage
- Cache hit rate
- Pair count distribution (detect anomalies)

---

## Architecture

### Sparse Grant Problem

This cache is specifically designed for the "sparse grant problem" in authorization systems:
- **M principals** (users + groups they belong to)
- **N resources** (nested hierarchies)
- **M × N possible pairs** to check
- Only **0.3-5%** actually have grants
- Must query database for all M×N to find the few with grants

### Bitmap Approach

Each principal (group) gets a bitmap:
- 1 bit per resource ID (100,000 IDs = 12.5 KB)
- Chunk resources into ranges (0-99,999, 100,000-199,999, etc.)
- Query: Fetch relevant bitmaps, perform bitwise AND, extract set bits

### Aggregate Filtering

For each chunk, maintain a SET of principals that have ANY grants:
- Drastically reduces bitmaps to fetch
- Example: 100,000 possible principals → 500 relevant principals (99.5% reduction)

---

## Schema Documentation

### Schema Files

| File | Purpose | In Git? |
|------|---------|---------|
| `schema.yaml` | **YOUR application schema** - Define your entity types | ❌ No (in .gitignore) |
| `schema.example.yaml` | Template and example schema | ✅ Yes |
| `schema.test.yaml` | Schema used by integration tests | ✅ Yes |
| [SCHEMA.md](SCHEMA.md) | Comprehensive schema documentation | ✅ Yes |

### Creating Your Schema

1. **Copy the example:**
   ```bash
   cp schema.example.yaml schema.yaml
   ```

2. **Define your entities:**
   - Principal types (users, teams, roles, etc.)
   - Resource types (documents, folders, projects, etc.)
   - Relationships between them
   - Storage strategies (SET vs BITMAP)

3. **Build:**
   ```bash
   cargo build  # Validates and compiles schema
   ```

4. **Test:**
   ```bash
   SCHEMA_PATH=schema.test.yaml cargo test
   ```

See [SCHEMA.md](SCHEMA.md) for:
- Schema structure and syntax
- Storage strategy selection (SET vs BITMAP)
- When to use aggregate filtering
- Example schemas for different use cases
- Validation and error messages

### Generated Code Location

```bash
# View generated code
cat target/debug/build/heimdall-*/out/schema_types.rs

# ~300 lines of optimized Rust code including:
# - Entity type enums
# - Relationship lookups
# - Reachability tables
# - Configuration methods
```

---

## Documentation

| Document | Purpose |
|----------|---------|
| [README.md](README.md) | This file - overview and getting started |
| [SCHEMA.md](SCHEMA.md) | **Schema documentation** - how to define entity types |
| [BENCHMARK_RESULTS.md](BENCHMARK_RESULTS.md) | Detailed performance benchmarks |
| [docs/QUERY_FLOW_DOCUMENTATION.md](docs/QUERY_FLOW_DOCUMENTATION.md) | Technical deep-dive |

---

## License

MIT License - see LICENSE file for details

---

## Contributing

Contributions welcome! Please open an issue first to discuss proposed changes.

---

## Acknowledgments

Built with:
- [Rust](https://www.rust-lang.org/) - Systems programming language
- [Axum](https://github.com/tokio-rs/axum) - Web framework
- [Redis](https://redis.io/) / [DragonflyDB](https://www.dragonflydb.io/) - In-memory data store
- [MessagePack](https://msgpack.org/) - Efficient serialization format
