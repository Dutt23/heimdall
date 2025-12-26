# Performance Bottleneck Analysis

Systematic investigation of performance bottlenecks and how they were identified.

**Test Date**: December 26, 2024
**Dataset**: Extra-large (52,600 pairs, 1.3MB MessagePack payload)
**Environment**: M1/M2 Mac (14 cores), localhost, Dragonfly Redis

---

## Performance Baseline

### Single Request
```
Client-measured: 58ms
├─ Server processing: 32ms
│  ├─ Compute pairs: 31ms
│  └─ Serialize: 0ms (cached after first request)
└─ Network: 26ms
```

### Under Load (100 Concurrent Users)
```
Client-measured: 580ms median (10x slower than single request!)
Server processing: 0ms (cache hits)
Network delay: 580ms
```

**Observation**: Server processes in 0ms, yet client sees 580ms. The bottleneck is not processing.

---

## Investigation Process

### Step 1: Suspected Serialization Bottleneck

**Hypothesis**: Serializing 52,600 pairs was blocking async runtime

**Test**:
- Measured MessagePack serialization: ~5ms per request
- With 100 concurrent: 5ms × 100 / 14 cores = ~36ms queue time (expected)
- Actual: 580ms (16x worse than expected)

**Finding**: Offloading serialization to `spawn_blocking` helped slightly, but not enough

**Conclusion**: ❌ Serialization is NOT the primary bottleneck

---

### Step 2: Suspected Internal Processing Bottleneck

**Hypothesis**: Bitmap operations or Redis calls were slow

**Test**: Added detailed timing logs to `compute_engine.rs`

**Measured Breakdown (52,600 pairs)**:
```
⏱ Step 1 (get groups): 2.2ms
⏱ Step 2 (expand resource): 36.9ms
  ├─ Collections: 21.2ms
  │  ├─ Fetch bitmaps: 17.4ms  ← SLOW!
  │  └─ Bitmap AND: 1.9ms
  ├─ Workspace cascade: 11.9ms
  └─ Portfolio cascade: 1.8ms
⏱ Deduplication: 5.3ms
⏱ TOTAL: 44.5ms
```

**Finding**: Fetching 51 bitmaps took 17.4ms (638 KB @ only 36 MB/s)

**Root Cause**: Used `join_all(futures)` - spawned 51 concurrent GET commands instead of 1 pipelined call

**Fix**: Changed `redis_wrapper.rs:68-109` to use Redis pipelining:
```rust
// Before: 51 × conn.get(key) - each acquires connection
let futures = keys.map(|k| self.get_bitmap(k));
join_all(futures)  // 17.4ms

// After: 1 pipelined call
let mut pipe = redis::pipe();
for key in keys { pipe.get(key); }
pipe.query_async()  // 0.05ms
```

**Result**: Bitmap fetching 334x faster (17.4ms → 0.05ms)
**New internal time**: 44.5ms → 27ms

**Conclusion**: ✅ Fixed, but under load still slow

---

### Step 3: Suspected Response Caching Would Help

**Hypothesis**: Caching pre-serialized responses would eliminate compute + serialize time

**Implementation**: Added Moka cache for serialized responses (30s TTL)

**Test**: 100 concurrent users, same query

**Results**:
```
Cache hit rate: 99.9% (only first request is cache miss)
Server time (from logs): 0ms (cache hits)
Client-measured: 580ms median
```

**Finding**: Even with server returning response in 0ms, client still sees 580ms!

**Conclusion**: ✅ Caching works, but doesn't solve the load problem

---

### Step 4: Network Bottleneck Investigation

**Hypothesis**: Network send is the bottleneck

**Test**: Added timing headers to response
```rust
X-Processing-Time-Ms: <server time>
X-Compute-Time-Ms: <compute time>
X-Serialize-Time-Ms: <serialize time>
X-Cache-Hit: true/false
```

**Measured**:
```
100 concurrent users:
├─ Server processing: 0ms (cache hit)
├─ Client total: 580ms
└─ Network delay: 580ms (100% of time!)
```

**Analysis**:
```
Payload: 1.3MB per response
Concurrent users: 100
Total in-flight: 130MB simultaneously

Observed throughput: 1.3MB / 580ms = 2.2 MB/s
Expected on localhost: 100-1000 MB/s

Ratio: 45-450x SLOWER than expected
```

**Conclusion**: ✅ Network/HTTP send is the bottleneck

---

## Root Cause: TCP Connection Saturation

**Why it's slow**:

1. **100 simultaneous TCP connections** on localhost
2. Each trying to send 1.3MB
3. **TCP send buffers saturate** (default ~256KB per connection)
4. **Backpressure**: Server waits for client to drain buffers
5. **HTTP/1.1**: No multiplexing, each connection blocked

**Calculation**:
```
100 connections × 1.3MB = 130MB to send
Localhost bandwidth: ~1 GB/s
Expected time: 130MB / 1GB/s = 130ms
Actual time: 580ms (4.5x slower)

Overhead from:
- Connection setup/teardown
- HTTP framing
- TCP window scaling
- Send buffer contention
```

---

## Why Small Datasets Don't Have This Problem

**Small dataset (542 pairs, 15KB)**:
```
100 connections × 15KB = 1.5MB total
Fits in send buffers easily
Result: 1ms median ✅
```

**Large dataset (52,600 pairs, 1.3MB)**:
```
100 connections × 1.3MB = 130MB total
Exceeds send buffers
Result: 580ms median ⚠️
```

---

## Optimizations Applied

| Optimization | Impact | Before → After |
|--------------|--------|----------------|
| **Pipelined bitmap fetching** | Eliminates 51 sequential GETs | 17.4ms → 0.05ms |
| **Response caching** | Eliminates compute + serialize on cache hits | 45ms → 0ms |
| **Offloaded serialization** | Prevents blocking Tokio workers | Minor improvement |

**Combined**: Single request 60ms → 30ms (2x faster)

---

## Remaining Bottleneck: Network Send

**For 52,600 pairs @ 100 concurrent users**:
```
Server: 0ms (cached)
Network: 580ms (bottleneck)
Total: 580ms
```

**Not fixable without**:
1. **Pagination**: Reduce payload size (1.3MB → 100KB per page)
2. **Streaming**: Send incrementally (helps perceived latency)
3. **HTTP/2**: Better multiplexing (moderate improvement)
4. **Client optimization**: Connection pooling, persistent connections

---

## Performance Summary

| Dataset | Pairs | Size | 10 Users | 100 Users | 500 Users | Throughput @ 100 | Bottleneck |
|---------|-------|------|----------|-----------|-----------|------------------|------------|
| Small | 542 | 15KB | 1ms | 1ms | 1ms | 284 req/s | None |
| Medium | 1,437 | 40KB | 11ms | 13ms | 1,400ms | 111 req/s | Network @ 500 |
| Large | 13,301 | 400KB | 11ms | 11ms | 1,100ms | 111 req/s | Network @ 500 |
| Extra-large | 52,600 | 1.3MB | 26ms | 580ms | N/A | 47 req/s | Network @ 100 |

### Why We're Certain It's Network Send

**Evidence**:
1. Server processing (from logs): **0-35ms**
2. Client total time (Locust): **580ms**
3. Gap: **545ms** - this is NOT in server processing
4. TCP send buffer: **131KB** << **1.3MB** payload (10x overflow per connection)
5. Small payloads (15KB) have **no bottleneck** (1ms even at 500 users)
6. **Throughput calculation**: 1.3MB / 580ms = 2.2 MB/s (abnormally slow for localhost)

**OS-Level Indicators**:
- TCP send buffer: 131KB per connection
- 100 connections × 1.3MB = 130MB must be sent
- Only 100 × 131KB = 13.1MB fits in buffers
- Remaining 116.9MB causes blocking send() calls

**Conclusion**:
- Up to 13,301 pairs: Performs excellently (<20ms) up to 100 concurrent users
- 52,600+ pairs: Network-bound, requires pagination for high concurrency

---

## Attempted Optimizations

### TCP Buffer Tuning ❌ Made It Worse
**Tested**: Increased send/receive buffers from 131KB → 2MB
**Result**: 580ms → 740ms (27% worse)

**Why larger buffers hurt latency**:

1. **Bufferbloat**: Larger buffers queue more data before network can clear it
   - 131KB buffer: Limits queueing, faster feedback to application
   - 2MB buffer: Allows deep queuing, increases latency

2. **Memory pressure**: 100 connections × 2MB = 200MB buffers vs 13MB
   - More memory allocation/management overhead
   - Kernel spends more time managing buffer pools

3. **TCP behavior**:
   - Send buffer is data queued **before** sending
   - Larger buffer = more data waits in queue = higher latency
   - With 100 concurrent 1.3MB sends, queueing dominates

**Optimal buffer size**: Match BDP (Bandwidth-Delay Product)
- Localhost: Very low delay, so small buffers are better
- Over internet: Larger buffers may help

### Tokio Worker Threads ❌ No Improvement
**Tested**: Increased from 14 → 28 workers
**Result**: No change
**Reason**: Not CPU-bound, network-bound

## Potential Network Optimizations (Not Tested)

### OS-Level (macOS/Linux)
```bash
# TCP Congestion Control
sysctl net.ipv4.tcp_congestion_control=bbr  # Linux only

# TCP Fast Open
sysctl net.inet.tcp.fastopen=3  # macOS

# Window scaling
sysctl net.inet.tcp.win_scale_factor=8

# Delayed ACK
sysctl net.inet.tcp.delayed_ack=0
```

### Kernel Offloads
- **GSO** (Generic Segmentation Offload): Offload TCP segmentation to NIC
- **GRO** (Generic Receive Offload): Batch incoming packets
- **TSO** (TCP Segmentation Offload): Hardware-accelerated segmentation

**Note**: Most require hardware NIC support, limited on localhost/loopback

### Application-Level
1. **HTTP/2**: Single connection, multiplexing (requires client support)
2. **Streaming responses**: Gradual send (Axum supports `Body::from_stream`)
3. **Pagination**: Reduce payload size (API change)
4. **Connection pooling**: Client-side optimization

## Recommendations

### For Typical Workloads (<13K pairs)
Current implementation handles 100+ concurrent users with 1-13ms latency

### For Large Workloads (50K+ pairs)
1. **Pagination** (most practical)
2. **Streaming responses** (best user experience)
3. **HTTP/2** (requires client support)

### Not Recommended
- TCP buffer tuning: Tested, no improvement
- More Tokio workers: Tested, no improvement
- Framework switch: Won't fix network bottleneck
