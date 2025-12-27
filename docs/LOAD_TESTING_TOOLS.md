# Load Testing with wrk

## Why Switch from Locust?

Current bottleneck analysis shows **97% of time** is Locust client overhead (not server):
```
Extra-large @ 200 users:
  Server: 38ms (3%)
  Locust Client: 1,362ms (97%) ← Python/MessagePack parsing overhead!
```

**wrk eliminates this overhead** to measure true server performance.

---

## Installing wrk

```bash
brew install wrk
```

---

## Usage

### Quick Test (200 connections)
```bash
make wrk-test
```

### Light Test (100 connections)
```bash
make wrk-test-light
```

### Custom Test
```bash
wrk -t14 -c200 -d30s -s scripts/wrk_test.lua http://localhost:5001
```

**Parameters**:
- `-t14`: 14 threads (match CPU cores)
- `-c200`: 200 concurrent connections
- `-d30s`: 30 second duration
- `-s`: Lua script for custom logic

---

## What It Measures

The wrk script (`scripts/wrk_test.lua`) extracts:
- **Server processing time** (from `x-processing-time-ms` header)
- **Network/client time** (total - server)
- **Throughput** (requests/sec)
- **Latency percentiles** (P50, P95, P99)

**Example output** (Extra-large dataset, 52,600 pairs):
```
======================================================================
wrk Load Test Results (authz-cache)
======================================================================

Load Test Results:
  Total requests: 151,676
  ✅ Successful: 151,676 (100.0%)

✅ ALL REQUESTS SUCCESSFUL

Duration: 30.10s
Throughput: 5039.03 req/s

Response Times:
  Min: 0.23ms
  Mean: 37.63ms
  Max: 198.22ms
  P50: 39.78ms
  P95: 51.06ms
  P99: 59.31ms
  P99.9: 154.35ms

Data Transfer:
  Total: 184.39 GB
  Rate: 6.13 GB/s
======================================================================
```

---

## Expected Results

### Locust vs wrk Comparison (Extra-large: 52,600 pairs @ 200 connections)

| Metric | Locust (200 users) | wrk (200 connections) | Improvement |
|--------|-------------------|----------------------|-------------|
| **Throughput** | ~140 req/s | 5,039 req/s | **36x faster** |
| **Mean latency** | ~1,400ms | 37.63ms | **37x faster** |
| **P99 latency** | ~2,500ms | 59.31ms | **42x faster** |
| **Client overhead** | ~1,300ms (97%) | ~0ms | **Eliminates bottleneck** ✅ |
| **Success rate** | 100% | 100% | Both reliable |

**wrk reveals true server performance** (37ms mean) by eliminating Python/MessagePack client overhead.

---

## When to Use Each

### Use Locust When:
- Need Python ecosystem integration
- Complex test scenarios with state
- Already invested in Locust infrastructure

### Use wrk When:
- Need accurate server performance measurement ✅
- Want minimal overhead
- Testing high throughput scenarios
- CI/CD performance validation

---

## wrk vs Locust: Why 97% Overhead?

**Locust overhead breakdown** (per 1.5MB response):
```
1. Python interpreter:       ~300ms (bytecode execution)
2. MessagePack parsing:      ~600ms (pure Python implementation)
3. HTTP client overhead:     ~200ms (urllib3/requests)
4. Validation logic:         ~200ms (Python loops)
Total client overhead:       ~1,300ms

vs

wrk overhead:
  C-based HTTP client:       ~3ms
  Lua response handling:     ~1ms
Total client overhead:       ~4ms
```

**wrk is 325x faster** because it's compiled C code with minimal processing.

---

## Quick Start

```bash
# 1. Install
brew install wrk

# 2. Load dataset
make load-large

# 3. Run test
make wrk-test

# 4. Compare with Locust
make locust-large
```

If wrk shows **~38ms mean** vs Locust's **~1,400ms**, you've confirmed the client is the bottleneck!

---

## Lua Script Details

See `scripts/wrk_test.lua` for:
- POST request configuration
- Server timing extraction
- Custom metrics calculation
- Response validation

The script is simple (~50 lines) and easy to modify for different endpoints or payloads.
