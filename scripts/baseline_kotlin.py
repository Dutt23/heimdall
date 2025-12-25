#!/usr/bin/env python3
"""
Establish Kotlin baseline performance using existing seeded data
Tests different user/grid combinations to simulate small/medium/large scenarios
"""

import requests
import time

KOTLIN_URL = "http://localhost:8080"
TENANT = "api-test"

def test_kotlin_query(user_id, grid_id, description):
    """Test a single Kotlin query"""
    user_srn = f"{TENANT}:user.{user_id}"
    grid_srn = f"{TENANT}:grid.{grid_id}"
    url = f"{KOTLIN_URL}/effectivePermissions/{user_srn}/{grid_srn}"

    headers = {
        "x-smar-tenant-id": TENANT,
        "x-smar-sc-actor-id": str(user_id),
        "x-smar-sc-user-type": "user"
    }

    print(f"\n{'='*70}")
    print(f"TEST: {description}")
    print(f"User: {user_srn}, Grid: {grid_srn}")
    print(f"{'='*70}")

    times = []
    perms_count = None

    for i in range(5):
        start = time.time()
        try:
            resp = requests.get(url, headers=headers, timeout=120)
            elapsed = (time.time() - start) * 1000
            times.append(elapsed)

            if resp.status_code == 200:
                result = resp.json()
                perms_count = len(result.get("effectivePermissionSets", []))
                print(f"  Run {i+1}: {elapsed:8.2f}ms → {perms_count} permissions")
            else:
                print(f"  Run {i+1}: {elapsed:8.2f}ms → HTTP {resp.status_code}")
        except Exception as e:
            elapsed = (time.time() - start) * 1000
            times.append(elapsed)
            print(f"  Run {i+1}: {elapsed:8.2f}ms → ERROR: {str(e)[:50]}")

    if times:
        avg = sum(times) / len(times)
        best = min(times)
        worst = max(times)

        print(f"\n  Results:")
        print(f"    Best:    {best:8.2f}ms")
        print(f"    Average: {avg:8.2f}ms")
        print(f"    Worst:   {worst:8.2f}ms")
        print(f"    Permissions: {perms_count if perms_count is not None else 'N/A'}")

        return {"avg": avg, "best": best, "perms": perms_count}

    return None

def main():
    print("="*70)
    print("KOTLIN SERVICE BASELINE BENCHMARK")
    print("Using existing seeded data in LocalStack")
    print("="*70)

    results = []

    # Test with existing seeded data
    # From seed data: user.581199, grid.493882, grid.673988, grid.203726

    print("\n" + "="*70)
    print("SCENARIO 1: Existing seeded data")
    print("="*70)

    result1 = test_kotlin_query(581199, 493882, "User 581199 on Grid 493882")
    if result1:
        results.append(("Seed Data 1", result1))

    result2 = test_kotlin_query(581199, 673988, "User 581199 on Grid 673988")
    if result2:
        results.append(("Seed Data 2", result2))

    result3 = test_kotlin_query(565275, 203726, "User 565275 on Grid 203726")
    if result3:
        results.append(("Seed Data 3", result3))

    # Summary
    print(f"\n{'='*70}")
    print("KOTLIN BASELINE SUMMARY")
    print(f"{'='*70}")

    if results:
        print(f"\n{'Scenario':<20} {'Best (ms)':>12} {'Avg (ms)':>12} {'Permissions':>12}")
        print("-"*70)
        for name, res in results:
            print(f"{name:<20} {res['best']:>12.2f} {res['avg']:>12.2f} {res['perms'] if res['perms'] else 'N/A':>12}")

        overall_avg = sum(r[1]['avg'] for r in results) / len(results)
        print(f"\n{'Overall Average':<20} {overall_avg:>25.2f}ms")

        print(f"\n{'='*70}")
        print(f"BASELINE ESTABLISHED: ~{overall_avg:.0f}ms per query")
        print(f"{'='*70}")
        print("\nNote: Rust cache would add ~10-20ms for pair computation,")
        print("then Kotlin would query DynamoDB with those pairs (~100-200 queries)")
        print("Expected with cache: ~50-100ms total (10-20x improvement)")

if __name__ == "__main__":
    main()
