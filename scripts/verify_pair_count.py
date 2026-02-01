#!/usr/bin/env python3
"""
Verify that query results match expected pair counts
Guards against data corruption and ensures correctness
"""

import requests
import sys
from collections import Counter

BASE_URL = "http://localhost:5002"
TENANT_ID = "123"
USER_ID = 742
GRID_ID = 9001

# Expected counts for extra-large dataset (CONSTANT - DO NOT CHANGE)
EXPECTED_TOTAL = 52600
EXPECTED_COLLECTIONS = 50000
EXPECTED_WORKSPACES = 2500
EXPECTED_PORTFOLIOS = 100

def verify_pair_count():
    """Verify query returns expected pair count"""
    print("Verifying pair count correctness...")
    print("="*70)

    # Query the service
    resp = requests.post(f"{BASE_URL}/compute-pairs", json={
        'tenant_id': TENANT_ID,
        'subject_type': 'user',
        'subject_id': USER_ID,
        'resource_type': 'grid',
        'resource_id': GRID_ID,
        'format': 'json'
    })

    if resp.status_code != 200:
        print(f"❌ Query failed: HTTP {resp.status_code}")
        return False

    pairs = resp.json()['pairs']
    types = Counter(p['scope_type'] for p in pairs)

    actual_total = len(pairs)
    actual_collections = types.get('collection', 0)
    actual_workspaces = types.get('workspace', 0)
    actual_portfolios = types.get('portfolio', 0)

    print(f"Expected: {EXPECTED_TOTAL:,} pairs ({EXPECTED_COLLECTIONS:,} coll + {EXPECTED_WORKSPACES:,} ws + {EXPECTED_PORTFOLIOS} pf)")
    print(f"Actual:   {actual_total:,} pairs ({actual_collections:,} coll + {actual_workspaces:,} ws + {actual_portfolios} pf)")

    # Check each component
    matches = []
    if actual_total != EXPECTED_TOTAL:
        print(f"\n❌ Total mismatch: {actual_total - EXPECTED_TOTAL:+,}")
        matches.append(False)
    else:
        matches.append(True)

    if actual_collections != EXPECTED_COLLECTIONS:
        print(f"❌ Collections mismatch: {actual_collections - EXPECTED_COLLECTIONS:+,}")
        matches.append(False)
    else:
        matches.append(True)

    if actual_workspaces != EXPECTED_WORKSPACES:
        print(f"❌ Workspaces mismatch: {actual_workspaces - EXPECTED_WORKSPACES:+,}")
        matches.append(False)
    else:
        matches.append(True)

    if actual_portfolios != EXPECTED_PORTFOLIOS:
        print(f"❌ Portfolios mismatch: {actual_portfolios - EXPECTED_PORTFOLIOS:+,}")
        matches.append(False)
    else:
        matches.append(True)

    if all(matches):
        print("\n✅ PASS: Pair count is correct!")
        print("="*70)
        return True
    else:
        print("\n❌ FAIL: Pair count mismatch detected!")
        print("\nPossible causes:")
        print("  - Redis data corrupted (run: make clear-data && make load-large)")
        print("  - Data generation changed (check scripts/load_large_data.py)")
        print("  - Query logic changed (check src/cache/compute_engine.rs)")
        print("="*70)
        return False

if __name__ == "__main__":
    success = verify_pair_count()
    sys.exit(0 if success else 1)
