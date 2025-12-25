#!/usr/bin/env python3
"""
Simple load test for authz-cache (doesn't require locust)

Usage:
    python3 simple_load_test.py
    python3 simple_load_test.py --users 10 --duration 60
"""

import requests
import time
import threading
import statistics
import argparse
from collections import defaultdict

# Configuration
RUST_URL = "http://localhost:5001"
TENANT_ID = "123"

# Results tracking
results = {
    "success": [],
    "failure": [],
    "times": [],
    "pair_counts": []
}
results_lock = threading.Lock()


def worker(worker_id, duration, queries_per_second):
    """Worker thread that makes requests"""
    start_time = time.time()
    end_time = start_time + duration
    request_count = 0

    print(f"Worker {worker_id}: Starting")

    while time.time() < end_time:
        request_start = time.time()

        # Make request
        try:
            resp = requests.post(
                f"{RUST_URL}/compute-pairs",
                json={
                    "tenant_id": TENANT_ID,
                    "subject_srn": "user:u_742",
                    "resource_srn": "grid:r_9001"
                },
                timeout=10
            )

            elapsed_ms = (time.time() - request_start) * 1000

            with results_lock:
                if resp.status_code == 200:
                    data = resp.json()
                    pair_count = len(data.get("pairs", []))
                    results["success"].append(1)
                    results["times"].append(elapsed_ms)
                    results["pair_counts"].append(pair_count)
                else:
                    results["failure"].append(1)

        except Exception as e:
            with results_lock:
                results["failure"].append(1)

        request_count += 1

        # Rate limiting
        if queries_per_second > 0:
            sleep_time = (1.0 / queries_per_second) - (time.time() - request_start)
            if sleep_time > 0:
                time.sleep(sleep_time)

    print(f"Worker {worker_id}: Completed {request_count} requests")


def print_stats():
    """Print statistics"""
    total_requests = len(results["success"]) + len(results["failure"])
    success_count = len(results["success"])
    failure_count = len(results["failure"])

    print("\n" + "="*70)
    print("LOAD TEST RESULTS")
    print("="*70)

    print(f"\nRequests:")
    print(f"  Total: {total_requests}")
    print(f"  Success: {success_count} ({success_count/total_requests*100:.1f}%)")
    print(f"  Failure: {failure_count} ({failure_count/total_requests*100:.1f}%)")

    if results["times"]:
        times = results["times"]
        times.sort()

        print(f"\nResponse Times:")
        print(f"  Min: {min(times):.2f}ms")
        print(f"  Max: {max(times):.2f}ms")
        print(f"  Mean: {statistics.mean(times):.2f}ms")
        print(f"  Median: {statistics.median(times):.2f}ms")
        print(f"  P95: {times[int(len(times) * 0.95)]:.2f}ms")
        print(f"  P99: {times[int(len(times) * 0.99)]:.2f}ms")

    if results["pair_counts"]:
        pairs = results["pair_counts"]
        print(f"\nPairs Returned:")
        print(f"  Min: {min(pairs)}")
        print(f"  Max: {max(pairs)}")
        print(f"  Mean: {statistics.mean(pairs):.0f}")
        print(f"  Median: {int(statistics.median(pairs))}")

    print("\n" + "="*70 + "\n")


def main():
    parser = argparse.ArgumentParser(description="Simple load test for authz-cache")
    parser.add_argument("--users", type=int, default=10, help="Number of concurrent users (default: 10)")
    parser.add_argument("--duration", type=int, default=30, help="Test duration in seconds (default: 30)")
    parser.add_argument("--qps", type=int, default=0, help="Queries per second per user (0 = unlimited, default: 0)")
    args = parser.parse_args()

    print("="*70)
    print("AUTHZ-CACHE LOAD TEST")
    print("="*70)
    print(f"Configuration:")
    print(f"  URL: {RUST_URL}")
    print(f"  Concurrent users: {args.users}")
    print(f"  Duration: {args.duration}s")
    print(f"  QPS per user: {args.qps if args.qps > 0 else 'unlimited'}")
    print("="*70)

    # Check if service is running
    try:
        resp = requests.get(f"{RUST_URL}/health", timeout=2)
        if resp.status_code != 200:
            print(f"\nERROR: Service returned {resp.status_code}")
            return
        print("\n✓ Service is running")
    except Exception as e:
        print(f"\nERROR: Cannot connect to {RUST_URL}")
        print(f"  {e}")
        print("\nMake sure the Rust service is running:")
        print("  cd /Users/sdutt/Documents/work/smartsheet/authz-cache")
        print("  cargo run --release")
        return

    # Load test data
    print("\nLoading small test data...")
    import subprocess
    subprocess.run(["redis-cli", "FLUSHALL"], capture_output=True)
    subprocess.run(
        ["python3", "scripts/benchmark.py"],
        cwd="/Users/sdutt/Documents/work/smartsheet/authz-cache",
        capture_output=True
    )
    print("✓ Test data loaded")

    print(f"\nStarting {args.users} workers...\n")
    start_time = time.time()

    # Start workers
    threads = []
    for i in range(args.users):
        t = threading.Thread(target=worker, args=(i+1, args.duration, args.qps))
        t.start()
        threads.append(t)

    # Wait for completion
    for t in threads:
        t.join()

    elapsed = time.time() - start_time

    # Print results
    print_stats()

    total_requests = len(results["success"]) + len(results["failure"])
    print(f"Total duration: {elapsed:.2f}s")
    print(f"Throughput: {total_requests / elapsed:.2f} req/s\n")


if __name__ == "__main__":
    main()
