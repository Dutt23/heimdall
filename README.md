# heimdall: Authorization Fanout Optimization

High-performance Redis-based pre-filtering cache for authorization systems using bitmaps and aggregate filters.

**Named after Heimdall**, the all-seeing Norse guardian of the Bifrost bridge who could detect threats from miles away - just like this cache identifies relevant permission grants from massive search spaces.

---

## Executive Summary

heimdall solves the **sparse grant fanout problem** - when checking if principals (users/groups) can access resources (documents/folders), most permission checks return empty, but you still need to query for all combinations.

**Performance**:
- Small (542 pairs, 15KB): **1,404 req/s @ 500 concurrent users**
- Medium (1,507 pairs, 40KB): **310 req/s @ 100 users**
- Large (13,301 pairs, 310KB): **258 req/s @ 100 users**
- Extra-large (52,600 pairs, 1.5MB): **5,080 req/s @ 200 users** (wrk)

**vs Naive Traversal**: 20-40x faster, reducing 250K queries to 500-50K

---

## Table of Contents

- [The Problem: Sparse Grant Fanout](#the-problem-sparse-grant-fanout)
- [The Solution](#the-solution)
- [Performance Results](#performance-results)
- [How It Works](#how-it-works)
- [API Reference](#api-reference)
- [Quick Start](#quick-start)
- [Configuration](#configuration)
- [Trade-offs & Limitations](#trade-offs--limitations)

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

**Environment**: M1/M2 Mac (14 cores), 8GB RAM, DragonflyDB, localhost
**Optimizations**: Pipelined bitmap fetching, response caching, MessagePack format

### Load Test Results

| Dataset | Pairs | Payload | Latency (100 users) | Peak Throughput |
|---------|-------|---------|---------------------|-----------------|
| **Small** | 542 | 15KB | 3-4ms | 1,404 req/s @ 500 users |
| **Medium** | 1,507 | 40KB | 14-19ms | 310 req/s @ 100 users |
| **Large** | 13,301 | 310KB | 18ms | 258 req/s @ 100 users |
| **Extra-large** | 52,600 | 1.5MB | 37ms | 5,080 req/s @ 200 users |

**Success Rate**: 100% (0 failures across all test scenarios)

### wrk Performance (True Server Performance)

```
Extra-large dataset (52,600 pairs @ 200 connections):
Throughput: 5,080 req/s
Mean latency: 37ms
P50: 39ms | P95: 51ms | P99: 60ms
Data transferred: 185GB @ 6.2 GB/s
```

### Bottleneck Analysis

- **Small datasets (<1K pairs)**: Server-bound, scales to 500+ concurrent users
- **Large datasets (50K+ pairs)**: Network-bound at high concurrency (100+ users)
- **Mitigation**: Response caching, pagination, or streaming for very large result sets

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

**Result**: 52,600 pairs in ~40ms with 5,080 req/s throughput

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

**Performance**: 3-450ms median @ 100 users depending on result size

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

✅ **Good fit**:
- High grant sparsity (>95% of possible pairs are empty)
- Large-scale checks (1,000+ resources per query)
- Read-heavy workload (10:1 or higher read:write ratio)
- Cost optimization (reduce database queries by 95-99%)

❌ **Not a good fit**:
- Dense grants (>50% of pairs have grants)
- Small-scale checks (<100 resources)
- Write-heavy workload
- Need for complex permission logic (time-based, conditional, etc.)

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

## Documentation

| Document | Purpose |
|----------|---------|
| [README.md](README.md) | This file - overview and getting started |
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
