#!/usr/bin/env python3
"""
Compare Kotlin vs Rust performance with same test data
"""

import requests
import json
import time
import sys

RUST_URL = "http://localhost:5001"
KOTLIN_URL = "http://localhost:8080"

def load_test_file(filename):
    """Load test data file"""
    with open(filename, 'r') as f:
        return json.load(f)

def load_to_redis(test_data):
    """Load test data into Redis cache"""
    print("Loading data to Redis cache...")

    rels = test_data["cache_relationships"]
    resp = requests.post(
        f"{RUST_URL}/bitmap/add-batch",
        json={"relationships": rels},
        timeout=30
    )

    if resp.status_code == 200:
        result = resp.json()
        print(f"  ✓ Loaded {result['succeeded']} relationships to Redis")
        time.sleep(1)  # Wait for Redis
        return True
    else:
        print(f"  ✗ Failed: {resp.status_code}")
        return False

def benchmark_rust(test_data):
    """Benchmark Rust cache service"""
    query = test_data["test_query"]

    print("\n" + "="*70)
    print("RUST CACHE BENCHMARK")
    print("="*70)

    # Warmup
    requests.post(f"{RUST_URL}/compute-pairs", json={
        "tenant_id": query["tenant_id"],
        "subject_srn": query["user_srn"].replace("test:", "user:u_"),
        "resource_srn": query["grid_srn"].replace("test:", "grid:r_")
    }, timeout=60)

    # Run 5 times
    times = []
    pairs_count = None

    for i in range(5):
        start = time.time()
        resp = requests.post(
            f"{RUST_URL}/compute-pairs",
            json={
                "tenant_id": query["tenant_id"],
                "subject_srn": query["user_srn"].replace("test:", "user:u_"),
                "resource_srn": query["grid_srn"].replace("test:", "grid:r_")
            },
            timeout=60
        )
        elapsed = (time.time() - start) * 1000
        times.append(elapsed)

        if resp.status_code == 200:
            result = resp.json()
            pairs_count = len(result['pairs'])
            print(f"  Run {i+1}: {elapsed:.2f}ms - {pairs_count} pairs")
        else:
            print(f"  Run {i+1}: FAILED - {resp.status_code}")
            return None

    return {
        "best": min(times),
        "average": sum(times) / len(times),
        "worst": max(times),
        "pairs": pairs_count
    }

def benchmark_kotlin(test_data):
    """Benchmark Kotlin authorization service"""
    query = test_data["test_query"]

    print("\n" + "="*70)
    print("KOTLIN SERVICE BENCHMARK")
    print("="*70)

    # Endpoint format: /effectivePermissions/{subjectSRN}/{resourceSRN}
    subject = query["user_srn"]
    resource = query["grid_srn"]
    url = f"{KOTLIN_URL}/effectivePermissions/{subject}/{resource}"

    print(f"Endpoint: {url}")

    # Warmup
    try:
        requests.get(url, timeout=120)
    except:
        pass

    # Run 5 times
    times = []
    result_count = None

    for i in range(5):
        start = time.time()
        try:
            resp = requests.get(url, timeout=120)
            elapsed = (time.time() - start) * 1000
            times.append(elapsed)

            if resp.status_code == 200:
                result = resp.json()
                # Count permissions returned
                result_count = len(result.get("effectivePermissions", []))
                print(f"  Run {i+1}: {elapsed:.2f}ms - {result_count} permissions")
            else:
                print(f"  Run {i+1}: HTTP {resp.status_code} after {elapsed:.2f}ms")
                if i == 0:
                    print(f"  Response: {resp.text[:200]}")
        except Exception as e:
            elapsed = (time.time() - start) * 1000
            times.append(elapsed)
            print(f"  Run {i+1}: FAILED after {elapsed:.2f}ms - {e}")

    if not times:
        return None

    return {
        "best": min(times),
        "average": sum(times) / len(times),
        "worst": max(times),
        "result_count": result_count
    }

def compare_results(test_name, rust_result, kotlin_result):
    """Compare and print results"""
    print("\n" + "="*70)
    print(f"COMPARISON: {test_name}")
    print("="*70)

    if rust_result:
        print(f"\nRust Cache:")
        print(f"  Best:    {rust_result['best']:.2f}ms")
        print(f"  Average: {rust_result['average']:.2f}ms")
        print(f"  Pairs:   {rust_result['pairs']}")

    if kotlin_result:
        print(f"\nKotlin Service:")
        print(f"  Best:    {kotlin_result['best']:.2f}ms")
        print(f"  Average: {kotlin_result['average']:.2f}ms")
        print(f"  Results: {kotlin_result['result_count']}")

    if rust_result and kotlin_result:
        speedup = kotlin_result['average'] / rust_result['average']
        print(f"\n{'='*70}")
        print(f"SPEEDUP: {speedup:.1f}x faster with Rust cache")
        print(f"Time saved: {kotlin_result['average'] - rust_result['average']:.2f}ms per query")
        print(f"{'='*70}")

def main():
    if len(sys.argv) < 2:
        print("Usage: python3 compare_kotlin_rust.py <test_data_file.json>")
        print("Example: python3 compare_kotlin_rust.py ../test_data_small.json")
        sys.exit(1)

    filename = sys.argv[1]

    print("="*70)
    print("KOTLIN vs RUST PERFORMANCE COMPARISON")
    print("="*70)

    # Load test data
    test_data = load_test_file(filename)
    print(f"\nTest: {test_data.get('description', 'Unknown')}")

    # Load to Redis
    if not load_to_redis(test_data):
        print("Failed to load Redis data")
        return

    # Benchmark Rust
    rust_result = benchmark_rust(test_data)

    # Benchmark Kotlin (if data is in DynamoDB)
    kotlin_result = benchmark_kotlin(test_data)

    # Compare
    compare_results(test_data.get('description', 'Test'), rust_result, kotlin_result)

if __name__ == "__main__":
    main()
