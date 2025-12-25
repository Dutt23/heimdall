#!/usr/bin/env python3
"""
Final Kotlin vs Rust comparison
Clean test bed with predefined scenarios
"""

import requests
import time
import json

RUST_URL = "http://localhost:5001"
KOTLIN_URL = "http://localhost:8080"

# Load test config
with open('../test_data.json', 'r') as f:
    TEST_DATA = json.load(f)

def test_kotlin(test_name):
    """Test Kotlin service"""
    config = TEST_DATA[test_name]
    url = f"{KOTLIN_URL}/effectivePermissions/{config['user_srn']}/{config['grid_srn']}"

    headers = {
        "x-smar-tenant-id": config['tenant_id'],
        "x-smar-actor-id": config['user_srn']
    }

    print(f"\n{test_name.upper()}: {config['description']}")
    print(f"Endpoint: {url}")

    times = []
    for i in range(3):
        start = time.time()
        resp = requests.get(url, headers=headers, timeout=120)
        elapsed = (time.time() - start) * 1000
        times.append(elapsed)

        status = f"OK ({len(resp.json().get('effectivePermissions', []))} perms)" if resp.status_code == 200 else f"HTTP {resp.status_code}"
        print(f"  Kotlin Run {i+1}: {elapsed:7.2f}ms - {status}")

    print(f"  Kotlin Avg: {sum(times)/len(times):7.2f}ms")
    return times

def test_rust(test_name):
    """Test Rust cache"""
    config = TEST_DATA[test_name]

    # Convert to Rust format
    user_srn_rust = config['user_srn'].replace(f"{config['tenant_id']}:user.", "user:u_")
    grid_srn_rust = config['grid_srn'].replace(f"{config['tenant_id']}:grid.", "grid:r_")

    times = []
    for i in range(3):
        start = time.time()
        resp = requests.post(
            f"{RUST_URL}/compute-pairs",
            json={
                "tenant_id": config['tenant_id'],
                "subject_srn": user_srn_rust,
                "resource_srn": grid_srn_rust
            },
            timeout=60
        )
        elapsed = (time.time() - start) * 1000
        times.append(elapsed)

        status = f"OK ({len(resp.json().get('pairs', []))} pairs)" if resp.status_code == 200 else f"HTTP {resp.status_code}"
        print(f"  Rust Run {i+1}:   {elapsed:7.2f}ms - {status}")

    print(f"  Rust Avg:   {sum(times)/len(times):7.2f}ms")
    return times

def main():
    print("="*70)
    print("KOTLIN vs RUST PERFORMANCE COMPARISON")
    print("="*70)

    results = {}

    for test_name in ["small", "medium", "large"]:
        kotlin_times = test_kotlin(test_name)
        rust_times = test_rust(test_name)

        kotlin_avg = sum(kotlin_times) / len(kotlin_times)
        rust_avg = sum(rust_times) / len(rust_times)

        results[test_name] = {
            "kotlin": kotlin_avg,
            "rust": rust_avg,
            "speedup": kotlin_avg / rust_avg if rust_avg > 0 else 0
        }

    # Summary
    print("\n" + "="*70)
    print("SUMMARY")
    print("="*70)
    print(f"\n{'Test':<10} {'Kotlin':<12} {'Rust':<12} {'Speedup':<12}")
    print("-"*70)

    for test_name, res in results.items():
        print(f"{test_name:<10} {res['kotlin']:>8.2f}ms   {res['rust']:>8.2f}ms   {res['speedup']:>8.1f}x")

    print("\n" + "="*70)

if __name__ == "__main__":
    main()
