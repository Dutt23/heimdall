#!/usr/bin/env python3
"""
Load test for authz-cache SMALL SCALE ONLY

This loads ONLY small test data and tests with 10 concurrent users.
"""

import requests
import time
import threading
import statistics
import subprocess
import random

# Configuration
RUST_URL = "http://localhost:5001"
TENANT_ID = "123"
USER_ID = 742
GRID_ID = 9001

# Results
results = {"success": 0, "failure": 0, "times": [], "pair_counts": []}
lock = threading.Lock()


def load_small_data_only():
    """Load ONLY small test data"""
    print("Loading small test data (10 groups, 100 collections)...")

    # Clear Redis
    subprocess.run(["redis-cli", "FLUSHALL"], capture_output=True)

    random.seed(42)
    relationships = []

    # User memberships (10 groups)
    for g in range(1, 11):
        relationships.append({
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"group:g_{g}"
        })

    # Grid → collections (100 collections)
    for i in range(100):
        coll_id = 100000 + i
        relationships.append({
            "tenant_id": TENANT_ID,
            "subject_srn": f"grid:r_{GRID_ID}",
            "resource_srn": f"collection:c_{coll_id}"
        })

    # Group grants (50% coverage, ~5 groups per collection)
    for coll_id in range(100000, 100100):
        num_grants = 5
        granted_groups = random.sample(range(1, 11), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT_ID,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })

    # Collections → Workspaces (5:1 ratio = 20 workspaces)
    NUM_WORKSPACES = 20
    for ws_id in range(1, NUM_WORKSPACES + 1):
        for i in range(5):
            coll_id = 100000 + (ws_id - 1) * 5 + i
            if coll_id < 100100:
                relationships.append({
                    "tenant_id": TENANT_ID,
                    "subject_srn": f"collection:c_{coll_id}",
                    "resource_srn": f"workspace:w_{ws_id}"
                })

    # Workspace grants (2-3 groups per workspace)
    for ws_id in range(1, NUM_WORKSPACES + 1):
        granted_groups = random.sample(range(1, 11), 2)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT_ID,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"workspace:w_{ws_id}"
            })

    # Workspaces → Portfolios (all → 1 portfolio)
    for ws_id in range(1, NUM_WORKSPACES + 1):
        relationships.append({
            "tenant_id": TENANT_ID,
            "subject_srn": f"workspace:w_{ws_id}",
            "resource_srn": "portfolio:p_1"
        })

    # Portfolio grants (2 groups)
    for g in [1, 5]:
        relationships.append({
            "tenant_id": TENANT_ID,
            "subject_srn": f"group:g_{g}",
            "resource_srn": "portfolio:p_1"
        })

    print(f"Loading {len(relationships)} relationships...")

    # Load in batches of 1000
    resp = requests.post(
        f"{RUST_URL}/bitmap/add-batch",
        json={"relationships": relationships},
        timeout=30
    )

    if resp.status_code == 200:
        result = resp.json()
        print(f"✓ Loaded {result['succeeded']}/{result['total']} relationships")
        time.sleep(1)  # Wait for Redis
        return True
    else:
        print(f"✗ Failed: {resp.status_code}")
        return False


def worker(worker_id, duration):
    """Worker thread"""
    start_time = time.time()
    count = 0

    while time.time() - start_time < duration:
        try:
            req_start = time.time()
            resp = requests.post(
                f"{RUST_URL}/compute-pairs",
                json={
                    "tenant_id": TENANT_ID,
                    "subject_srn": f"user:u_{USER_ID}",
                    "resource_srn": f"grid:r_{GRID_ID}"
                },
                timeout=10
            )
            elapsed_ms = (time.time() - req_start) * 1000

            with lock:
                if resp.status_code == 200:
                    data = resp.json()
                    pair_count = len(data.get("pairs", []))
                    results["success"] += 1
                    results["times"].append(elapsed_ms)
                    results["pair_counts"].append(pair_count)
                else:
                    results["failure"] += 1

            count += 1

        except Exception as e:
            with lock:
                results["failure"] += 1

    print(f"Worker {worker_id}: {count} requests")


def main():
    print("="*70)
    print("LOAD TEST: SMALL SCALE (10 groups, 100 collections)")
    print("="*70)

    # Load data
    if not load_small_data_only():
        return

    print("\nStarting load test:")
    print("  - 10 concurrent users")
    print("  - 30 second duration")
    print("  - Expected: ~20ms per request, ~732 pairs")
    print()

    # Run test
    start = time.time()
    threads = []
    for i in range(10):
        t = threading.Thread(target=worker, args=(i+1, 30))
        t.start()
        threads.append(t)

    for t in threads:
        t.join()

    elapsed = time.time() - start

    # Results
    print("\n" + "="*70)
    print("RESULTS")
    print("="*70)

    total = results["success"] + results["failure"]
    print(f"\nRequests:")
    print(f"  Total: {total}")
    print(f"  Success: {results['success']} ({results['success']/total*100:.1f}%)")
    print(f"  Failure: {results['failure']}")

    if results["times"]:
        times = sorted(results["times"])
        print(f"\nResponse Times:")
        print(f"  Min: {min(times):.2f}ms")
        print(f"  Mean: {statistics.mean(times):.2f}ms")
        print(f"  Median: {statistics.median(times):.2f}ms")
        print(f"  P95: {times[int(len(times)*0.95)]:.2f}ms")
        print(f"  P99: {times[int(len(times)*0.99)]:.2f}ms")
        print(f"  Max: {max(times):.2f}ms")

    if results["pair_counts"]:
        print(f"\nPairs:")
        print(f"  Mean: {statistics.mean(results['pair_counts']):.0f}")
        print(f"  Min: {min(results['pair_counts'])}")
        print(f"  Max: {max(results['pair_counts'])}")

    print(f"\nThroughput: {total/elapsed:.2f} req/s")
    print("="*70 + "\n")


if __name__ == "__main__":
    main()
