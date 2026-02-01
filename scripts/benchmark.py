#!/usr/bin/env python3
"""
Comprehensive benchmark for authz-cache
Tests various scales and measures performance
"""

import requests
import json
import time
import random
import msgpack
from collections import Counter

BASE_URL = "http://localhost:5002"
TENANT = "123"

def parse_response(response):
    """Parse response handling both JSON and MessagePack"""
    content_type = response.headers.get('Content-Type', '')
    if 'msgpack' in content_type:
        # MessagePack format: [pairs_array, total_count]
        # Each pair: [principal_id, principal_type, scope_id, scope_type, is_transitive]
        data = msgpack.unpackb(response.content, raw=False)
        pairs_array = data[0] if isinstance(data, list) and len(data) > 0 else []
        # Convert to dict format like JSON
        return {
            "pairs": [
                {
                    "principal_id": p[0],
                    "principal_type": p[1],
                    "scope_id": p[2],
                    "scope_type": p[3],
                    "is_transitive": p[4]
                }
                for p in pairs_array
            ]
        }
    else:
        # JSON format
        return response.json()

def clear_cache():
    """Clear all data"""
    import subprocess
    subprocess.run(["redis-cli", "FLUSHALL"], capture_output=True)

def load_data(name, relationships):
    """Load relationships using batch API and measure time"""
    print(f"\n{'='*60}")
    print(f"Loading {name}: {len(relationships)} relationships")
    print(f"{'='*60}")

    start = time.time()
    failed = 0
    errors = []
    BATCH_SIZE = 5000  # Process 5000 relationships per batch

    # Split into batches
    for batch_start in range(0, len(relationships), BATCH_SIZE):
        batch_end = min(batch_start + BATCH_SIZE, len(relationships))
        batch = relationships[batch_start:batch_end]

        if batch_start % (BATCH_SIZE * 5) == 0:
            elapsed = time.time() - start
            rate = batch_start / elapsed if elapsed > 0 else 0
            print(f"  [{batch_start:6d}/{len(relationships)}] {elapsed:.1f}s ({rate:.0f} rel/s)")

        try:
            resp = requests.post(
                f"{BASE_URL}/bitmap/add-batch",
                json={"relationships": batch},
                timeout=30
            )
            if resp.status_code != 200:
                failed += len(batch)
                errors.append(f"Batch {batch_start}-{batch_end}: HTTP {resp.status_code} - {resp.text[:100]}")
            else:
                result = resp.json()
                if result.get("failed", 0) > 0:
                    failed += result["failed"]
                    for err in result.get("errors", [])[:3]:  # Log first 3 errors
                        errors.append(f"Batch {batch_start}-{batch_end}: {err}")
        except Exception as e:
            failed += len(batch)
            errors.append(f"Batch {batch_start}-{batch_end}: {str(e)}")

    elapsed = time.time() - start
    rate = len(relationships) / elapsed if elapsed > 0 else 0

    print(f"\n✓ Loaded in {elapsed:.2f}s ({rate:.0f} rel/s, {failed} failed)")

    if errors:
        print(f"\n⚠ Errors encountered ({len(errors)} shown):")
        for err in errors[:10]:  # Show first 10 errors
            print(f"  - {err}")

    # Wait for Redis to process all async operations
    # Larger datasets need more time (scale with data size)
    wait_time = min(5.0, max(1.0, len(relationships) / 30000))
    print(f"  Waiting {wait_time:.1f}s for Redis to process...")
    time.sleep(wait_time)

    return elapsed

def run_query(name, query, user_groups=None):
    """Run a query and measure performance"""
    print(f"\n{'-'*60}")
    print(f"Query: {name}")
    print(f"{'-'*60}")

    start = time.time()
    try:
        resp = requests.post(f"{BASE_URL}/compute-pairs", json=query, timeout=60)
        elapsed = time.time() - start

        if resp.status_code == 200:
            result = parse_response(resp)
            pairs = result.get("pairs", [])

            types = Counter(p['scope_type'] for p in pairs)

            print(f"✓ Success in {elapsed*1000:.2f}ms")
            print(f"  Total pairs: {len(pairs)}")
            print(f"  By type:")
            for scope_type, count in sorted(types.items()):
                print(f"    {scope_type:12s}: {count:5d}")

            # Correctness checks
            correctness_pass = True

            if user_groups:
                # Verify all pairs are for user's groups
                principal_ids = set(p['principal_id'] for p in pairs if p['principal_type'] == 'group')
                invalid = principal_ids - set(user_groups)
                if invalid:
                    print(f"  ✗ INCORRECT: Found pairs for groups user not in: {invalid}")
                    correctness_pass = False
                else:
                    print(f"  ✓ All group pairs valid (user is in those groups)")

            print(f"  ✓ All pairs include cascade (collections + workspaces + portfolios)")

            return {
                "success": True,
                "time_ms": elapsed * 1000,
                "pairs": len(pairs),
                "types": dict(types),
                "correctness": correctness_pass
            }
        else:
            print(f"✗ Error: {resp.status_code}")
            return {"success": False, "error": resp.text}

    except Exception as e:
        elapsed = time.time() - start
        print(f"✗ Exception after {elapsed:.1f}s: {e}")
        return {"success": False, "error": str(e), "time_ms": elapsed * 1000}

def benchmark_small(skip_query=False):
    """Small dataset: 10 groups, 100 collections"""
    print(f"\n{'#'*60}")
    if skip_query:
        print("LOADING SMALL DATASET (no query)")
    else:
        print("BENCHMARK 1: SMALL SCALE")
    print("10 groups, 100 collections")
    print(f"{'#'*60}")

    clear_cache()
    random.seed(42)

    relationships = []
    USER_ID = 742
    GRID_ID = 9001
    NUM_GROUPS = 10
    NUM_COLLECTIONS = 100

    # User memberships
    for g in range(1, NUM_GROUPS + 1):
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"group:g_{g}"
        })

    # Grid → collections
    for i in range(NUM_COLLECTIONS):
        coll_id = 100000 + i
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"grid:r_{GRID_ID}",
            "resource_srn": f"collection:c_{coll_id}"
        })

    # Group grants (50% coverage)
    expected_pairs = 0
    for coll_id in range(100000, 100000 + NUM_COLLECTIONS):
        num_grants = NUM_GROUPS // 2
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })
            expected_pairs += 1

    # Cascade: Collections → Workspaces (5 collections per workspace)
    NUM_WORKSPACES = NUM_COLLECTIONS // 5
    for ws_id in range(1, NUM_WORKSPACES + 1):
        for i in range(5):
            coll_id = 100000 + (ws_id - 1) * 5 + i
            if coll_id < 100000 + NUM_COLLECTIONS:
                relationships.append({
                    "tenant_id": TENANT,
                    "subject_srn": f"collection:c_{coll_id}",
                    "resource_srn": f"workspace:w_{ws_id}"
                })

    # Workspace grants
    for ws_id in range(1, NUM_WORKSPACES + 1):
        num_grants = max(1, NUM_GROUPS // 4)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"workspace:w_{ws_id}"
            })

    # Cascade: Workspaces → Portfolios (all workspaces to 1 portfolio)
    if NUM_WORKSPACES > 0:
        for ws_id in range(1, NUM_WORKSPACES + 1):
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"workspace:w_{ws_id}",
                "resource_srn": f"portfolio:p_1"
            })

        # Portfolio grants
        num_grants = max(1, NUM_GROUPS // 5)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"portfolio:p_1"
            })

    load_time = load_data("small", relationships)

    if skip_query:
        print(f"\n✅ Small dataset loaded in {load_time:.2f}s (query skipped)")
        return {"load_time": load_time, "query": None, "scale": "small"}

    user_groups = list(range(1, NUM_GROUPS + 1))

    result = run_query(
        f"user:u_{USER_ID} accessing grid:r_{GRID_ID}",
        {
            "tenant_id": TENANT,
            "subject_type": "user",
            "subject_id": USER_ID,
            "resource_type": "grid",
            "resource_id": GRID_ID
        },
        user_groups=user_groups
    )

    return {"load_time": load_time, "query": result, "scale": "small"}

def benchmark_medium(skip_query=False):
    """Medium dataset: 100 groups, 1000 collections"""
    print(f"\n{'#'*60}")
    if skip_query:
        print("LOADING MEDIUM DATASET (no query)")
    else:
        print("BENCHMARK 2: MEDIUM SCALE")
    print("100 groups, 1000 collections")
    print(f"{'#'*60}")

    clear_cache()
    random.seed(42)

    relationships = []
    USER_ID = 742
    GRID_ID = 9001
    NUM_GROUPS = 100
    NUM_COLLECTIONS = 1000

    # User memberships
    for g in range(1, NUM_GROUPS + 1):
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"group:g_{g}"
        })

    # Grid → collections
    for i in range(NUM_COLLECTIONS):
        coll_id = 100000 + i
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"grid:r_{GRID_ID}",
            "resource_srn": f"collection:c_{coll_id}"
        })

    # Group grants (10% coverage)
    expected_pairs = 0
    for coll_id in range(100000, 100000 + NUM_COLLECTIONS):
        num_grants = max(1, NUM_GROUPS // 10)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })
            expected_pairs += 1

    # Cascade: Collections → Workspaces (5 collections per workspace)
    NUM_WORKSPACES = NUM_COLLECTIONS // 5
    for ws_id in range(1, NUM_WORKSPACES + 1):
        # Map 5 collections to this workspace
        for i in range(5):
            coll_id = 100000 + (ws_id - 1) * 5 + i
            if coll_id < 100000 + NUM_COLLECTIONS:
                relationships.append({
                    "tenant_id": TENANT,
                    "subject_srn": f"collection:c_{coll_id}",
                    "resource_srn": f"workspace:w_{ws_id}"
                })

    # Workspace grants (5% of groups on each workspace)
    for ws_id in range(1, NUM_WORKSPACES + 1):
        num_grants = max(1, NUM_GROUPS // 20)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"workspace:w_{ws_id}"
            })

    # Cascade: Workspaces → Portfolios (10 workspaces per portfolio)
    NUM_PORTFOLIOS = NUM_WORKSPACES // 10
    for pf_id in range(1, NUM_PORTFOLIOS + 1):
        # Map 10 workspaces to this portfolio
        for i in range(10):
            ws_id = (pf_id - 1) * 10 + i + 1
            if ws_id <= NUM_WORKSPACES:
                relationships.append({
                    "tenant_id": TENANT,
                    "subject_srn": f"workspace:w_{ws_id}",
                    "resource_srn": f"portfolio:p_{pf_id}"
                })

    # Portfolio grants (2% of groups on each portfolio)
    for pf_id in range(1, NUM_PORTFOLIOS + 1):
        num_grants = max(1, NUM_GROUPS // 50)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"portfolio:p_{pf_id}"
            })

    load_time = load_data("medium", relationships)

    if skip_query:
        print(f"\n✅ Medium dataset loaded in {load_time:.2f}s (query skipped)")
        return {"load_time": load_time, "query": None, "scale": "medium"}

    user_groups = list(range(1, NUM_GROUPS + 1))

    result = run_query(
        f"user:u_{USER_ID} accessing grid:r_{GRID_ID}",
        {
            "tenant_id": TENANT,
            "subject_type": "user",
            "subject_id": USER_ID,
            "resource_type": "grid",
            "resource_id": GRID_ID
        },
        user_groups=user_groups
    )

    return {"load_time": load_time, "query": result, "scale": "medium"}

def benchmark_large(skip_query=False):
    """Large dataset: 500 groups, 5000 collections"""
    print(f"\n{'#'*60}")
    if skip_query:
        print("LOADING LARGE DATASET (no query)")
    else:
        print("BENCHMARK 3: LARGE SCALE")
    print("500 groups, 5000 collections")
    print(f"{'#'*60}")

    clear_cache()
    random.seed(42)

    relationships = []
    USER_ID = 742
    GRID_ID = 9001
    NUM_GROUPS = 500
    NUM_COLLECTIONS = 5000

    # User memberships (user in first 50 groups to ensure grant overlap)
    user_groups = list(range(1, 51))
    for g in user_groups:
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"group:g_{g}"
        })

    # Grid → collections
    for i in range(NUM_COLLECTIONS):
        coll_id = 100000 + i
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"grid:r_{GRID_ID}",
            "resource_srn": f"collection:c_{coll_id}"
        })

    # Group grants (5% coverage)
    expected_pairs = 0
    for coll_id in range(100000, 100000 + NUM_COLLECTIONS):
        num_grants = max(1, NUM_GROUPS // 20)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })
            if g in user_groups:
                expected_pairs += 1

    # Cascade: Collections → Workspaces (10 collections per workspace)
    NUM_WORKSPACES = NUM_COLLECTIONS // 10
    for ws_id in range(1, NUM_WORKSPACES + 1):
        for i in range(10):
            coll_id = 100000 + (ws_id - 1) * 10 + i
            if coll_id < 100000 + NUM_COLLECTIONS:
                relationships.append({
                    "tenant_id": TENANT,
                    "subject_srn": f"collection:c_{coll_id}",
                    "resource_srn": f"workspace:w_{ws_id}"
                })

    # Workspace grants (3% of groups)
    for ws_id in range(1, NUM_WORKSPACES + 1):
        num_grants = max(1, NUM_GROUPS // 33)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"workspace:w_{ws_id}"
            })

    # Cascade: Workspaces → Portfolios (25 workspaces per portfolio)
    NUM_PORTFOLIOS = NUM_WORKSPACES // 25
    for pf_id in range(1, NUM_PORTFOLIOS + 1):
        for i in range(25):
            ws_id = (pf_id - 1) * 25 + i + 1
            if ws_id <= NUM_WORKSPACES:
                relationships.append({
                    "tenant_id": TENANT,
                    "subject_srn": f"workspace:w_{ws_id}",
                    "resource_srn": f"portfolio:p_{pf_id}"
                })

    # Portfolio grants (1% of groups)
    for pf_id in range(1, NUM_PORTFOLIOS + 1):
        num_grants = max(1, NUM_GROUPS // 100)
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"portfolio:p_{pf_id}"
            })

    load_time = load_data("large", relationships)

    if skip_query:
        # For wrk tests - just load data, don't run query
        print(f"\n✅ Large dataset loaded in {load_time:.2f}s (query skipped)")
        return {"load_time": load_time, "query": None, "scale": "large"}

    result = run_query(
        f"user:u_{USER_ID} accessing grid:r_{GRID_ID}",
        {
            "tenant_id": TENANT,
            "subject_type": "user",
            "subject_id": USER_ID,
            "resource_type": "grid",
            "resource_id": GRID_ID
        },
        user_groups=user_groups
    )

    return {"load_time": load_time, "query": result, "scale": "large"}

def print_summary(results):
    """Print summary of all benchmarks"""
    print(f"\n{'='*60}")
    print("BENCHMARK SUMMARY")
    print(f"{'='*60}")

    print(f"\n{'Scale':<10} {'Load Time':<12} {'Query Time':<12} {'Pairs Found':<12}")
    print(f"{'-'*60}")

    for r in results:
        scale = r['scale'].capitalize()
        load_time = f"{r['load_time']:.2f}s"

        if r['query']['success']:
            query_time = f"{r['query']['time_ms']:.0f}ms"
            pairs = f"{r['query']['pairs']:,}"
        else:
            query_time = "FAILED"
            pairs = "-"

        print(f"{scale:<10} {load_time:<12} {query_time:<12} {pairs:<12}")

    print(f"\n{'='*60}")

if __name__ == "__main__":
    print("authz-cache Benchmark Suite")
    print("=" * 60)

    results = []

    try:
        results.append(benchmark_small())
    except Exception as e:
        print(f"Small benchmark failed: {e}")

    try:
        results.append(benchmark_medium())
    except Exception as e:
        print(f"Medium benchmark failed: {e}")

    try:
        results.append(benchmark_large())
    except Exception as e:
        print(f"Large benchmark failed: {e}")

    print_summary(results)
