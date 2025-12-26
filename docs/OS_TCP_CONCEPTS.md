# OS TCP Concepts Explained

Understanding TCP/IP stack behavior that affects our performance.

---

## TCP Delayed ACK

**What it is**: TCP receiver waits before sending ACK, hoping to piggyback on return data

**How it works**:
```
Client sends data to server:
  Packet 1 arrives → Wait up to 200ms for more data or response
  Packet 2 arrives → Send ACK immediately (can't delay 2 packets)
  OR after 200ms → Send ACK even if no more data
```

**macOS setting**:
```bash
sysctl net.inet.tcp.delayed_ack
# Output: 3 (default)
# Values:
#   0 = disabled (ACK every packet immediately)
#   1 = enabled (standard delay)
#   2 = more aggressive delay
#   3 = compatibility mode
```

**Why it exists**:
- Reduces ACK packets (saves bandwidth)
- Example: Without delayed ACK, 100 data packets = 100 ACKs
- With delayed ACK: 100 data packets = 50 ACKs (every other packet)

**Trade-off**:
- ✅ **Benefit**: Fewer ACK packets (50% reduction)
- ❌ **Cost**: Adds up to 200ms latency per ACK

**On loopback** (our case):
- Bandwidth is not a concern (infinite)
- Latency matters
- Disabling delayed ACK should help... but it didn't

**Why disabling didn't help us**:
- We're sending large responses (1.3MB)
- Many packets per response (1.3MB / 1.5KB MTU = ~900 packets)
- ACKs aren't the bottleneck, send buffer is

---

## Send-Q vs Recv-Q

**From netstat output**:
```
Proto  Recv-Q  Send-Q  Local Address     Foreign Address    State
tcp4   12700   2049510 127.0.0.1.5001    127.0.0.1.54321   ESTABLISHED
       ^^^^^^  ^^^^^^^
```

### Send-Q (Our Bottleneck!)

**Definition**: Bytes in kernel send buffer waiting to be transmitted

**Location in stack**:
```
Application (Rust)
    ↓ send() returns
[Send Buffer - 131KB] ← Send-Q counts THIS
    ↓ Kernel transmits
Network
```

**What high Send-Q means**:
- Application generated data faster than network can transmit
- Data queued in kernel
- Future send() calls will BLOCK until space available

**Our observation**:
```
Send-Q: 0        (most of the time - drains fast)
Send-Q: 34MB     (spikes when burst of responses generated)
```

**Why it spikes**:
```
100 connections × 1.3MB response = 130MB to send
OS send buffers: 100 × 131KB = 13MB capacity
Overflow: 130MB - 13MB = 117MB waits in queue
Takes: 0.7s to drain at ~48 MB/s
```

### Recv-Q

**Definition**: Bytes received by kernel but not yet read() by application

**Location in stack**:
```
Network
    ↓ Kernel receives
[Receive Buffer - 131KB] ← Recv-Q counts THIS
    ↓ Application calls read()
Application
```

**In our monitoring**:
```
Recv-Q: 12,700-25,400 bytes (on server socket)
```

**This is**: HTTP request bodies from Locust to server
- Small (~200 bytes per request)
- Some pileup because server processes requests slower than they arrive
- Not a bottleneck (small amount)

---

## Why Loopback Is Different

**Physical network**:
```
App → OS → NIC hardware → Wire → Remote NIC → Remote OS → Remote App
          ^^^^^^^^^^^^^^^
          Hardware queues, transmission time
```

**Loopback** (lo0):
```
App → OS kernel memory copy → OS → App
      ^^^^^^^^^^^^^^^^^^^^
      No hardware, still has TCP/IP stack processing
```

**What loopback still has**:
- ✅ TCP/IP protocol processing (segmentation, ACKs, flow control)
- ✅ Send/receive buffers
- ✅ Socket locks and contention

**What loopback doesn't have**:
- ❌ Physical transmission delay
- ❌ Network congestion
- ❌ Hardware queues (NIC TX/RX rings)

**Result**: Loopback is FAST but still limited by:
1. Send buffer size (131KB per connection)
2. Kernel processing (TCP stack overhead)
3. Memory copy operations
4. Socket contention with many connections

---

## Our Specific Bottleneck

**Problem**: 100 connections trying to send 1.3MB each simultaneously

**What happens**:
```
Time 0ms: Server generates 100 responses (130MB total)
Time 0-5ms: Server calls send() on all 100 connections
  ↓
Connections 1-26: Data fits in send buffers (26 × 131KB = 3.4MB)
  → send() returns immediately
  ↓
Connections 27-100: Send buffers full
  → send() BLOCKS waiting for space
  ↓
Kernel drains buffers at ~48 MB/s
  ↓
Time 700ms: All send buffers drained, all send() calls returned
```

**Why 48 MB/s throughput**:
- Not bandwidth limited (loopback is ~GB/s)
- Limited by:
  - Kernel scheduling 100 connections
  - TCP processing overhead per packet
  - Memory copy operations
  - Context switching between connections

---

## What We Can't Fix (macOS Limitations)

**Can't tune on macOS**:
- ❌ qdisc (packet scheduler) - Linux only
- ❌ TCP congestion control algorithm - hardcoded NewReno
- ❌ NIC offloads (TSO/GSO/GRO) - no NIC on loopback
- ❌ initcwnd (initial congestion window) - not exposed

**Already tried**:
- ❌ TCP buffer size increase - made it worse (bufferbloat)
- ❌ Delayed ACK disable - no improvement
- ❌ More Tokio workers - not CPU bound

---

## Solutions That Would Work

### 1. Pagination (Most Practical)
```
Instead of: 1 response × 1.3MB = 130MB @ 100 users
Do: 13 pages × 100KB = 13MB @ 100 users
Result: 10x less data, stays in send buffers
Expected: 350ms → 35ms
```

### 2. Streaming Response
```rust
// Current: Buffer entire 1.3MB, then send
return bytes;

// Streaming: Send in chunks
for chunk in chunks {
    yield chunk;  // Send 100KB at a time
}
```
**Benefit**: Spreads send over time, reduces burst

### 3. HTTP/2
- Single TCP connection, multiplexed streams
- Better buffer management
- May help but not tested

### 4. Production Environment
- Real network vs loopback (different characteristics)
- Distributed clients (no 100 connections from one machine)
- Better hardware offloads

---

## Conclusion

**Bottleneck location**: OS send buffers (confirmed via netstat Send-Q monitoring)

**Root cause**: 100 connections × 1.3MB burst = 130MB exceeds send buffer capacity (13MB)

**Can't fix with OS tuning** on macOS loopback

**Real solution**: Reduce payload size (pagination) or spread over time (streaming)

**Current performance**:
- ≤13K pairs: 2-20ms @ 100 users (no send buffer issues)
- 52K pairs: 350ms @ 100 users (send buffer saturation)
