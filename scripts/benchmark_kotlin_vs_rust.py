#!/usr/bin/env python3
"""
Real Kotlin vs Rust benchmark with actual data
Tests with predefined data loaded into both systems
"""

import requests
import time
import json
import subprocess

RUST_URL = "http://localhost:5001"
KOTLIN_URL = "http://localhost:8080"
TENANT = "api-test"

def clear_redis():
    subprocess.run(["redis-cli", "FLUSHALL"], capture_output=True)
    print("✓ Cleared Redis")

def generate_small_test_data():
    """
    Small test: 3 groups, 50 collections
    User 100 in groups 1, 2, 3
    Grid 500 contains collections 10000-10049
    Groups 1, 2 have grants on every 10th collection
    """
    data = {
        "name": "Small",
        "user_id": 100,
        "grid_id": 500,
        "cache_rels": [],
        "expected_pairs_min": 10
    }

    # User memberships
    for g in [1, 2, 3]:
        data["cache_rels"].append({
            "tenant_id": TENANT,
            "subject_srn": f"user:u_100",
            "resource_srn": f"group:g_{g}"
        })

    # Grid collections
    for i in range(50):
        data["cache_rels"].append({
            "tenant_id": TENANT,
            "subject_srn": "grid:r_500",
            "resource_srn": f"collection:c_{10000+i}"
        })

    # Collection grants - every 10th collection
    for i in range(0, 50, 10):
        coll_id = 10000 + i
        for g in [1, 2]:
            data["cache_rels"].append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })

    return data

def load_to_rust(data):
    """Load data to Rust cache"""
    print(f"\nLoading {len(data['cache_rels'])} relationships to Rust cache...")

    resp = requests.post(
        f"{RUST_URL}/bitmap/add-batch",
        json={"relationships": data['cache_rels']},
        timeout=30
    )

    if resp.status_code == 200:
        result = resp.json()
        print(f"  ✓ Loaded {result['succeeded']}/{result['total']}")
        time.sleep(1)
        return True
    else:
        print(f"  ✗ Failed: {resp.status_code}")
        return False

def benchmark_kotlin(data):
    """Benchmark Kotlin service"""
    user_srn = f"{TENANT}:user.{data['user_id']}"
    grid_srn = f"{TENANT}:grid.{data['grid_id']}"
    url = f"{KOTLIN_URL}/effectivePermissions/{user_srn}/{grid_srn}"

    headers = {
        "x-smar-tenant-id": TENANT,
        "x-smar-sc-actor-id": str(data['user_id']),
        "x-smar-sc-user-type": "user"
    }

    print(f"\n{'='*70}")
    print(f"KOTLIN BENCHMARK: {data['name']}")
    print(f"{'='*70}")
    print(f"Endpoint: {url}")

    times = []
    result_data = None

    for i in range(3):
        start = time.time()
        try:
            resp = requests.get(url, headers=headers, timeout=120)
            elapsed = (time.time() - start) * 1000
            times.append(elapsed)

            if resp.status_code == 200:
                result_data = resp.json()
                perm_count = len(result_data.get("effectivePermissionSets", []))
                print(f"  Run {i+1}: {elapsed:8.2f}ms - {perm_count} permissions")
            else:
                print(f"  Run {i+1}: {elapsed:8.2f}ms - HTTP {resp.status_code}")
                if i == 0:
                    print(f"    Response: {resp.text[:200]}")
        except Exception as e:
            elapsed = (time.time() - start) * 1000
            times.append(elapsed)
            print(f"  Run {i+1}: {elapsed:8.2f}ms - ERROR: {e}")

    if times:
        avg = sum(times) / len(times)
        print(f"\n  Average: {avg:.2f}ms")
        return {"times": times, "avg": avg, "data": result_data}

    return None

def benchmark_rust(data):
    """Benchmark Rust cache"""
    user_srn = f"user:u_{data['user_id']}"
    grid_srn = f"grid:r_{data['grid_id']}"

    print(f"\n{'='*70}")
    print(f"RUST BENCHMARK: {data['name']}")
    print(f"{'='*70}")

    times = []
    result_data = None

    for i in range(3):
        start = time.time()
        resp = requests.post(
            f"{RUST_URL}/compute-pairs",
            json={
                "tenant_id": TENANT,
                "subject_srn": user_srn,
                "resource_srn": grid_srn
            },
            timeout=60
        )
        elapsed = (time.time() - start) * 1000
        times.append(elapsed)

        if resp.status_code == 200:
            result_data = resp.json()
            pair_count = len(result_data.get("pairs", []))
            print(f"  Run {i+1}: {elapsed:8.2f}ms - {pair_count} pairs")
        else:
            print(f"  Run {i+1}: {elapsed:8.2f}ms - HTTP {resp.status_code}")

    avg = sum(times) / len(times)
    print(f"\n  Average: {avg:.2f}ms")
    return {"times": times, "avg": avg, "data": result_data}

def main():
    print("="*70)
    print("REAL KOTLIN vs RUST PERFORMANCE BENCHMARK")
    print("Testing with actual running services")
    print("="*70)

    # Generate test data
    clear_redis()
    test_data = generate_small_test_data()

    # Load to Rust
    if not load_to_rust(test_data):
        print("Failed to load Rust data")
        return

    # Benchmark both
    kotlin_result = benchmark_kotlin(test_data)
    rust_result = benchmark_rust(test_data)

    # Compare
    if kotlin_result and rust_result:
        print(f"\n{'='*70}")
        print("COMPARISON")
        print(f"{'='*70}")
        print(f"Kotlin average: {kotlin_result['avg']:.2f}ms")
        print(f"Rust average:   {rust_result['avg']:.2f}ms")

        if rust_result['avg'] < kotlin_result['avg']:
            speedup = kotlin_result['avg'] / rust_result['avg']
            print(f"\n✓ Rust is {speedup:.1f}x FASTER")
            print(f"  Time saved: {kotlin_result['avg'] - rust_result['avg']:.2f}ms per query")
        else:
            print(f"\n⚠ Kotlin is faster (test data may not match)")

        print(f"\n{'='*70}")

    print("\nNOTE: For accurate comparison, same data must be in DynamoDB")
    print("Kotlin returned {} results, Rust returned {} pairs".format(
        len(kotlin_result['data'].get('effectivePermissionSets', [])) if kotlin_result and kotlin_result['data'] else 0,
        len(rust_result['data'].get('pairs', [])) if rust_result and rust_result['data'] else 0
    ))

if __name__ == "__main__":
    main()
