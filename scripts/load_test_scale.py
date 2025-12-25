#!/usr/bin/env python3
"""
Large-scale load test for authz-cache
Tests with 1K, 5K, and 10K concurrent users using asyncio for efficiency
"""

import asyncio
import aiohttp
import time
import statistics
from collections import defaultdict
import sys

# Configuration
RUST_URL = "http://localhost:5001"
TENANT_ID = "123"
USER_ID = 742
GRID_ID = 9001

class LoadTestResults:
    def __init__(self):
        self.success = 0
        self.failure = 0
        self.times = []
        self.pair_counts = []
        self.errors = defaultdict(int)
        self.lock = asyncio.Lock()

    async def record_success(self, elapsed_ms, pair_count):
        async with self.lock:
            self.success += 1
            self.times.append(elapsed_ms)
            self.pair_counts.append(pair_count)

    async def record_failure(self, error_type):
        async with self.lock:
            self.failure += 1
            self.errors[error_type] += 1

async def make_request(session, results, semaphore):
    """Make a single request with rate limiting"""
    async with semaphore:
        try:
            start = time.time()
            async with session.post(
                f"{RUST_URL}/compute-pairs",
                json={
                    "tenant_id": TENANT_ID,
                    "subject_srn": f"user:u_{USER_ID}",
                    "resource_srn": f"grid:r_{GRID_ID}"
                },
                timeout=aiohttp.ClientTimeout(total=10)
            ) as resp:
                elapsed_ms = (time.time() - start) * 1000

                if resp.status == 200:
                    data = await resp.json()
                    pair_count = len(data.get("pairs", []))
                    await results.record_success(elapsed_ms, pair_count)
                else:
                    await results.record_failure(f"HTTP_{resp.status}")

        except asyncio.TimeoutError:
            await results.record_failure("TIMEOUT")
        except aiohttp.ClientError as e:
            await results.record_failure("CLIENT_ERROR")
        except Exception as e:
            await results.record_failure(f"ERROR_{type(e).__name__}")

async def run_load_test(concurrent_users, duration_seconds, max_concurrent=1000):
    """
    Run load test with specified concurrent users

    Args:
        concurrent_users: Number of concurrent users to simulate
        duration_seconds: How long to run the test
        max_concurrent: Maximum concurrent requests (limits memory)
    """
    print(f"\\n{'='*70}")
    print(f"LOAD TEST: {concurrent_users:,} CONCURRENT USERS")
    print(f"{'='*70}")
    print(f"Configuration:")
    print(f"  - Concurrent users: {concurrent_users:,}")
    print(f"  - Duration: {duration_seconds}s")
    print(f"  - Max concurrent requests: {max_concurrent}")
    print()

    results = LoadTestResults()

    # Create semaphore to limit concurrent requests
    semaphore = asyncio.Semaphore(max_concurrent)

    # Create connector with large pool
    connector = aiohttp.TCPConnector(
        limit=max_concurrent,
        limit_per_host=max_concurrent,
        ttl_dns_cache=300
    )

    async with aiohttp.ClientSession(connector=connector) as session:
        print("Starting load test...")
        start_time = time.time()

        tasks = []
        request_count = 0

        # Keep creating requests for the duration
        while time.time() - start_time < duration_seconds:
            # Create batch of requests
            batch_size = min(concurrent_users, max_concurrent)
            batch = [
                make_request(session, results, semaphore)
                for _ in range(batch_size)
            ]
            tasks.extend(batch)
            request_count += batch_size

            # Small delay to prevent overwhelming the event loop
            await asyncio.sleep(0.01)

            # Progress indicator
            if request_count % 10000 == 0:
                elapsed = time.time() - start_time
                print(f"  [{elapsed:.1f}s] {request_count:,} requests queued...")

        # Wait for all pending requests to complete
        print(f"\\nWaiting for {len(tasks):,} requests to complete...")
        await asyncio.gather(*tasks, return_exceptions=True)

        total_elapsed = time.time() - start_time

        # Print results
        print(f"\\n{'='*70}")
        print("RESULTS")
        print(f"{'='*70}")

        total = results.success + results.failure
        print(f"\\nRequests:")
        print(f"  Total: {total:,}")
        print(f"  Success: {results.success:,} ({results.success/total*100:.1f}%)")
        print(f"  Failure: {results.failure:,} ({results.failure/total*100:.1f}%)")

        if results.errors:
            print(f"\\nFailure Breakdown:")
            for error_type, count in sorted(results.errors.items(), key=lambda x: x[1], reverse=True)[:5]:
                print(f"  {error_type}: {count:,}")

        if results.times:
            times = sorted(results.times)
            print(f"\\nResponse Times:")
            print(f"  Min: {min(times):.2f}ms")
            print(f"  Mean: {statistics.mean(times):.2f}ms")
            print(f"  Median: {statistics.median(times):.2f}ms")
            print(f"  P95: {times[int(len(times)*0.95)]:.2f}ms")
            print(f"  P99: {times[int(len(times)*0.99)]:.2f}ms")
            print(f"  Max: {max(times):.2f}ms")

        if results.pair_counts:
            print(f"\\nPairs:")
            print(f"  Mean: {statistics.mean(results.pair_counts):.0f}")
            print(f"  Min: {min(results.pair_counts)}")
            print(f"  Max: {max(results.pair_counts)}")

        print(f"\\nThroughput:")
        print(f"  Total: {total/total_elapsed:.2f} req/s")
        print(f"  Successful: {results.success/total_elapsed:.2f} req/s")
        print(f"{'='*70}\\n")

        return {
            "concurrent_users": concurrent_users,
            "duration": total_elapsed,
            "total_requests": total,
            "success": results.success,
            "failure": results.failure,
            "success_rate": results.success/total*100 if total > 0 else 0,
            "throughput": results.success/total_elapsed,
            "latency_mean": statistics.mean(results.times) if results.times else 0,
            "latency_p95": times[int(len(times)*0.95)] if results.times else 0,
            "latency_p99": times[int(len(times)*0.99)] if results.times else 0,
            "latency_max": max(results.times) if results.times else 0,
        }

async def main():
    """Run all load tests"""
    print("\\n" + "="*70)
    print("AUTHZ-CACHE LARGE SCALE LOAD TEST")
    print("="*70)

    # Check service health
    try:
        async with aiohttp.ClientSession() as session:
            async with session.get(f"{RUST_URL}/health") as resp:
                if resp.status == 200:
                    print("✓ Service is healthy\\n")
                else:
                    print(f"✗ Service health check failed: {resp.status}")
                    return
    except Exception as e:
        print(f"✗ Cannot connect to service: {e}")
        return

    results = []

    # Test 1: Small scale (1K users)
    print("\\n" + "#"*70)
    print("TEST 1: SMALL SCALE")
    print("#"*70)
    result1 = await run_load_test(concurrent_users=1000, duration_seconds=30, max_concurrent=1000)
    results.append(result1)

    # Wait between tests
    print("\\nWaiting 10 seconds before next test...")
    await asyncio.sleep(10)

    # Test 2: Medium scale (5K users)
    print("\\n" + "#"*70)
    print("TEST 2: MEDIUM SCALE")
    print("#"*70)
    result2 = await run_load_test(concurrent_users=5000, duration_seconds=30, max_concurrent=1000)
    results.append(result2)

    # Wait between tests
    print("\\nWaiting 10 seconds before next test...")
    await asyncio.sleep(10)

    # Test 3: Large scale (10K users)
    print("\\n" + "#"*70)
    print("TEST 3: LARGE SCALE")
    print("#"*70)
    result3 = await run_load_test(concurrent_users=10000, duration_seconds=30, max_concurrent=1000)
    results.append(result3)

    # Summary
    print("\\n" + "="*70)
    print("SUMMARY")
    print("="*70)
    print(f"\\n{'Scale':<10} {'Users':<10} {'Success%':<12} {'Throughput':<15} {'Mean':<10} {'P95':<10} {'P99':<10}")
    print("-"*70)

    for r in results:
        scale = "Small" if r["concurrent_users"] == 1000 else "Medium" if r["concurrent_users"] == 5000 else "Large"
        print(f"{scale:<10} {r['concurrent_users']:<10,} {r['success_rate']:<12.1f} "
              f"{r['throughput']:<15.0f} {r['latency_mean']:<10.2f} "
              f"{r['latency_p95']:<10.2f} {r['latency_p99']:<10.2f}")

    print("="*70 + "\\n")

if __name__ == "__main__":
    # Increase file descriptor limit for macOS
    try:
        import resource
        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        resource.setrlimit(resource.RLIMIT_NOFILE, (min(10240, hard), hard))
        print(f"✓ File descriptor limit increased to {min(10240, hard)}")
    except:
        print("⚠ Could not increase file descriptor limit")

    asyncio.run(main())
