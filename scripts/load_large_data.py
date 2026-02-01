#!/usr/bin/env python3
"""
Load LARGE test data into Redis (50 groups, 5000 collections, ~25K grants)
"""

import requests
import random

# Configuration
RUST_URL = "http://localhost:5002"
TENANT_ID = "123"
USER_ID = 742
GRID_ID = 9001

def load_large_data():
    """
    Load large test data: 50 groups, 5000 collections

    EXPECTED QUERY RESULT for user:u_742 accessing grid:r_9001:
    - 50,000 collection pairs (5,000 collections × 10 grants each)
    - 2,500 workspace pairs (500 workspaces × 5 grants each)
    - 100 portfolio pairs (10 portfolios × 10 grants each)
    - TOTAL: 52,600 pairs (CONSTANT - do not change)
    """
    print("="*70)
    print("LOADING LARGE TEST DATA")
    print("="*70)
    print("Configuration:")
    print(f"  - 50 groups")
    print(f"  - 5,000 collections")
    print(f"  - ~25,000 grants (10 groups per collection)")
    print(f"  - User {USER_ID} in all 50 groups")
    print(f"  - Grid {GRID_ID} contains all 5,000 collections")
    print(f"\n  EXPECTED QUERY RESULT: 52,600 pairs")
    print(f"    (50,000 collections + 2,500 workspaces + 100 portfolios)")
    print()

    random.seed(42)
    relationships = []

    # User memberships (50 groups)
    for g in range(1, 51):
        relationships.append({
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"group:g_{g}"
        })

    # Grid → collections (5000 collections)
    for i in range(5000):
        coll_id = 100000 + i
        relationships.append({
            "tenant_id": TENANT_ID,
            "subject_srn": f"grid:r_{GRID_ID}",
            "resource_srn": f"collection:c_{coll_id}"
        })

    # Collection grants - 10 groups per collection (deterministic)
    for i in range(5000):
        coll_id = 100000 + i
        for j in range(10):
            g = ((i + j) % 50) + 1  # Rotate through groups 1-50
            relationships.append({
                "tenant_id": TENANT_ID,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"collection:c_{coll_id}"
            })

    # Collections → Workspaces (10:1 ratio = 500 workspaces)
    NUM_WORKSPACES = 500
    for ws_id in range(1, NUM_WORKSPACES + 1):
        for i in range(10):
            coll_id = 100000 + (ws_id - 1) * 10 + i
            if coll_id < 105000:
                relationships.append({
                    "tenant_id": TENANT_ID,
                    "subject_srn": f"collection:c_{coll_id}",
                    "resource_srn": f"workspace:w_{ws_id}"
                })

    # Workspace grants (5 groups per workspace, ~20%)
    for ws_id in range(1, NUM_WORKSPACES + 1):
        granted_groups = [(ws_id * 5 + j) % 50 + 1 for j in range(5)]
        for g in granted_groups:
            relationships.append({
                "tenant_id": TENANT_ID,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"workspace:w_{ws_id}"
            })

    # Workspaces → Portfolios (50:1 ratio = 10 portfolios)
    NUM_PORTFOLIOS = 10
    for pf_id in range(1, NUM_PORTFOLIOS + 1):
        for ws_id in range((pf_id - 1) * 50 + 1, min(pf_id * 50 + 1, NUM_WORKSPACES + 1)):
            relationships.append({
                "tenant_id": TENANT_ID,
                "subject_srn": f"workspace:w_{ws_id}",
                "resource_srn": f"portfolio:p_{pf_id}"
            })

    # Portfolio grants (10 groups per portfolio, 20%)
    for pf_id in range(1, NUM_PORTFOLIOS + 1):
        for j in range(10):
            g = (pf_id * 5 + j) % 50 + 1
            relationships.append({
                "tenant_id": TENANT_ID,
                "subject_srn": f"group:g_{g}",
                "resource_srn": f"portfolio:p_{pf_id}"
            })

    print(f"Total relationships: {len(relationships):,}")
    print(f"Loading in batches of 1000...")
    print()

    # Load in batches
    batch_size = 5000
    total = len(relationships)
    succeeded = 0

    for i in range(0, total, batch_size):
        batch = relationships[i:i + batch_size]
        resp = requests.post(
            f"{RUST_URL}/bitmap/add-batch",
            json={"relationships": batch},
            timeout=30
        )

        if resp.status_code == 200:
            result = resp.json()
            succeeded += result['succeeded']
            print(f"  Batch {i//batch_size + 1}/{(total + batch_size - 1)//batch_size}: "
                  f"{result['succeeded']}/{result['total']} relationships")
        else:
            print(f"  ✗ Batch failed: {resp.status_code}")

    print()
    print(f"✓ Loaded {succeeded:,}/{total:,} relationships")
    print("="*70)
    return succeeded == total

if __name__ == "__main__":
    success = load_large_data()
    exit(0 if success else 1)
