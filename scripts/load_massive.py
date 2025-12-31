#!/usr/bin/env python3
"""
Load MASSIVE dataset for stress testing
- 100 groups
- 10,000 collections (massive fanout!)
- ~300,000+ relationships
- ~250,000+ expected pairs

This is a STRESS TEST - not for regular benchmarking!
"""

import requests
import time

BASE_URL = "http://localhost:5001"
TENANT = "999"  # Different tenant to avoid conflicts

# Massive scale configuration
NUM_GROUPS = 100
NUM_COLLECTIONS = 10_000
NUM_WORKSPACES = 500
NUM_PORTFOLIOS = 50

USER_ID = 999
GRID_ID = 999999

def clear_data():
    """Flush Redis before test"""
    import subprocess
    print("🧹 Flushing Redis...")
    subprocess.run(["redis-cli", "FLUSHALL"], capture_output=True)
    print("✅ Redis flushed\n")

def load_massive_data():
    print("="*70)
    print("LOADING MASSIVE DATASET (300K+ relationships)")
    print("="*70)
    print(f"Configuration:")
    print(f"  User: {USER_ID}")
    print(f"  Grid: {GRID_ID}")
    print(f"  Groups: {NUM_GROUPS}")
    print(f"  Collections: {NUM_COLLECTIONS:,}")
    print(f"  Workspaces: {NUM_WORKSPACES}")
    print(f"  Portfolios: {NUM_PORTFOLIOS}")
    print("="*70 + "\n")

    relationships = []

    # 1. User in all groups (100 relationships)
    print(f"📊 Building user→group memberships ({NUM_GROUPS})...")
    for g in range(1, NUM_GROUPS + 1):
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"group:g_{g}"
        })

    # 2. Grid in collections (10,000 relationships)
    print(f"📊 Building grid→collection memberships ({NUM_COLLECTIONS:,})...")
    for i in range(NUM_COLLECTIONS):
        coll_id = 200_000 + i  # Start at 200K to avoid chunk 0
        relationships.append({
            "tenant_id": TENANT,
            "subject_srn": f"grid:r_{GRID_ID}",
            "resource_srn": f"collection:c_{coll_id}"
        })

    # 3. Group grants on collections - MASSIVE FANOUT!
    # Each group gets grants on 50% of collections (randomized)
    print(f"📊 Building group→collection grants (MASSIVE: ~250K)...")
    import random
    random.seed(42)  # Reproducible

    grant_count = 0
    for g in range(1, NUM_GROUPS + 1):
        # Each group gets 50% of collections (5,000 grants per group)
        num_grants = NUM_COLLECTIONS // 2
        collection_ids = random.sample(range(NUM_COLLECTIONS), num_grants)

        for coll_idx in collection_ids:
            coll_id = 200_000 + coll_idx
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })
            grant_count += 1

    print(f"  ✓ Generated {grant_count:,} group→collection grants")

    # 4. Collections → Workspaces (20 collections per workspace)
    print(f"📊 Building collection→workspace cascade...")
    collections_per_ws = NUM_COLLECTIONS // NUM_WORKSPACES
    for ws_idx in range(NUM_WORKSPACES):
        ws_id = 300_000 + ws_idx
        start_coll = ws_idx * collections_per_ws
        end_coll = start_coll + collections_per_ws

        for coll_idx in range(start_coll, end_coll):
            coll_id = 200_000 + coll_idx
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"collection:c_{coll_id}",
                "resource_srn": f"workspace:w_{ws_id}"
            })

    # 5. Group grants on workspaces (~25K grants)
    print(f"📊 Building group→workspace grants...")
    ws_grant_count = 0
    for g in range(1, NUM_GROUPS + 1):
        # Each group gets grants on 50% of workspaces
        num_ws_grants = NUM_WORKSPACES // 2
        ws_ids = random.sample(range(NUM_WORKSPACES), num_ws_grants)

        for ws_idx in ws_ids:
            ws_id = 300_000 + ws_idx
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"workspace:w_{ws_id}"
            })
            ws_grant_count += 1

    print(f"  ✓ Generated {ws_grant_count:,} group→workspace grants")

    # 6. Workspaces → Portfolios (10 workspaces per portfolio)
    print(f"📊 Building workspace→portfolio cascade...")
    workspaces_per_pf = NUM_WORKSPACES // NUM_PORTFOLIOS
    for pf_idx in range(NUM_PORTFOLIOS):
        pf_id = 400_000 + pf_idx
        start_ws = pf_idx * workspaces_per_pf
        end_ws = start_ws + workspaces_per_pf

        for ws_idx in range(start_ws, end_ws):
            ws_id = 300_000 + ws_idx
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"workspace:w_{ws_id}",
                "resource_srn": f"portfolio:p_{pf_id}"
            })

    # 7. Group grants on portfolios (~2.5K grants)
    print(f"📊 Building group→portfolio grants...")
    pf_grant_count = 0
    for g in range(1, NUM_GROUPS + 1):
        # Each group gets grants on 50% of portfolios
        num_pf_grants = NUM_PORTFOLIOS // 2
        pf_ids = random.sample(range(NUM_PORTFOLIOS), num_pf_grants)

        for pf_idx in pf_ids:
            pf_id = 400_000 + pf_idx
            relationships.append({
                "tenant_id": TENANT,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"portfolio:p_{pf_id}"
            })
            pf_grant_count += 1

    print(f"  ✓ Generated {pf_grant_count:,} group→portfolio grants")

    print(f"\n📦 Total relationships: {len(relationships):,}")

    # Calculate expected pairs
    expected_coll = grant_count  # All group→collection grants become pairs
    expected_ws = ws_grant_count  # All group→workspace grants become pairs
    expected_pf = pf_grant_count  # All group→portfolio grants become pairs
    expected_total = expected_coll + expected_ws + expected_pf

    print(f"📊 Expected query result: {expected_total:,} pairs")
    print(f"   - Collections: {expected_coll:,}")
    print(f"   - Workspaces: {expected_ws:,}")
    print(f"   - Portfolios: {expected_pf:,}")

    # Load data in batches
    print(f"\n🚀 Loading to Redis...")
    BATCH_SIZE = 5000
    start = time.time()
    failed = 0

    for i in range(0, len(relationships), BATCH_SIZE):
        batch = relationships[i:i+BATCH_SIZE]

        if i % (BATCH_SIZE * 10) == 0:
            elapsed = time.time() - start
            rate = i / elapsed if elapsed > 0 else 0
            print(f"  [{i:7d}/{len(relationships):,}] {elapsed:.1f}s ({rate:.0f} rel/s)")

        try:
            resp = requests.post(
                f"{BASE_URL}/bitmap/add-batch",
                json={"relationships": batch},
                timeout=30
            )
            if resp.status_code != 200:
                failed += len(batch)
        except Exception as e:
            failed += len(batch)

    elapsed = time.time() - start
    rate = len(relationships) / elapsed

    print(f"\n✅ Loaded {len(relationships):,} relationships in {elapsed:.2f}s")
    print(f"   Rate: {rate:.0f} rel/s")
    if failed > 0:
        print(f"   ⚠️  Failed: {failed}")

    return expected_total, expected_coll, expected_ws, expected_pf

if __name__ == "__main__":
    clear_data()
    expected_total, expected_coll, expected_ws, expected_pf = load_massive_data()

    print(f"\n" + "="*70)
    print("✅ MASSIVE DATASET LOADED")
    print("="*70)
    print(f"Test query: tenant={TENANT}, user={USER_ID}, grid={GRID_ID}")
    print(f"Expected pairs: {expected_total:,}")
    print("="*70)
