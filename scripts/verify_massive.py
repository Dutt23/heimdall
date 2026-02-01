#!/usr/bin/env python3
"""
Verify correctness of massive dataset query
"""

import requests
import msgpack
import sys

BASE_URL = "http://localhost:5002"
TENANT = "999"
USER_ID = 999
GRID_ID = 999999

# Expected from load_massive.py
NUM_GROUPS = 100
NUM_COLLECTIONS = 10_000
NUM_WORKSPACES = 500
NUM_PORTFOLIOS = 50

# Calculate expected (50% grant rate)
EXPECTED_COLL = NUM_GROUPS * (NUM_COLLECTIONS // 2)  # 500,000 (100 groups × 5,000 grants each)
EXPECTED_WS = NUM_GROUPS * (NUM_WORKSPACES // 2)     # 25,000 (100 groups × 250 grants each)
EXPECTED_PF = NUM_GROUPS * (NUM_PORTFOLIOS // 2)     # 2,500 (100 groups × 25 grants each)
EXPECTED_TOTAL = EXPECTED_COLL + EXPECTED_WS + EXPECTED_PF  # 527,500

print("Verifying massive dataset correctness...")
print("="*70)

try:
    resp = requests.post(
        f"{BASE_URL}/compute-pairs",
        json={
            "tenant_id": TENANT,
            "subject_type": "user",
            "subject_id": USER_ID,
            "resource_type": "grid",
            "resource_id": GRID_ID
        },
        timeout=300  # 5 minute timeout for massive query
    )

    if resp.status_code != 200:
        print(f"❌ FAILED: HTTP {resp.status_code}")
        sys.exit(1)

    # Parse MessagePack response
    data = msgpack.unpackb(resp.content, raw=False)
    pairs = data[0] if isinstance(data, list) else []

    # Count by type
    coll_count = sum(1 for p in pairs if p[3] == "collection")
    ws_count = sum(1 for p in pairs if p[3] == "workspace")
    pf_count = sum(1 for p in pairs if p[3] == "portfolio")
    actual_total = len(pairs)

    print(f"Expected: {EXPECTED_TOTAL:,} pairs ({EXPECTED_COLL:,} coll + {EXPECTED_WS:,} ws + {EXPECTED_PF:,} pf)")
    print(f"Actual:   {actual_total:,} pairs ({coll_count:,} coll + {ws_count:,} ws + {pf_count:,} pf)")
    print()

    if actual_total == EXPECTED_TOTAL:
        print("✅ PASS: Pair count is correct!")
        print("="*70)
        sys.exit(0)
    else:
        diff = actual_total - EXPECTED_TOTAL
        print(f"❌ FAIL: Off by {diff:+,} pairs")
        print("="*70)
        sys.exit(1)

except requests.exceptions.Timeout:
    print("❌ FAILED: Request timeout (>5 minutes)")
    sys.exit(1)
except Exception as e:
    print(f"❌ FAILED: {e}")
    sys.exit(1)
