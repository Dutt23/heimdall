#!/usr/bin/env python3
"""
Export Rust benchmark data to DynamoDB format
Uses THE SAME data generation logic from benchmark.py
"""

import json
import random

def generate_small_for_dynamodb():
    """EXACT same as benchmark_small() but output DynamoDB format"""
    random.seed(42)

    USER_ID = 742
    GRID_ID = 9001
    NUM_GROUPS = 10
    NUM_COLLECTIONS = 100

    rh = []
    psa = []
    containers = []

    # User
    rh.append({"resourceSrn": f"user.{USER_ID}", "tenantId": "123", "resourceId": str(USER_ID), "srnNamespace": "user", "deletedStatus": "active", "resourceUri": f"smar://user/{USER_ID}"})

    # Groups
    for g in range(1, NUM_GROUPS + 1):
        rh.append({"resourceSrn": f"group.{g}", "tenantId": "123", "resourceId": str(g), "srnNamespace": "group", "deletedStatus": "active", "resourceUri": f"smar://group/{g}"})
        # User membership
        psa.append({"ResourceSRN": f"123:group.{g}", "SubjectSRN": f"123:user.{USER_ID}", "SubjectSRN+PermissionSetID": f"123:user.{USER_ID}+member", "PermissionSetID": "member"})

    # Grid
    rh.append({"resourceSrn": f"grid.{GRID_ID}", "tenantId": "123", "resourceId": str(GRID_ID), "srnNamespace": "grid", "deletedStatus": "active", "resourceUri": f"smar://sheet/{GRID_ID}", "fileId": str(GRID_ID)})
    containers.append({"containerID": GRID_ID, "tenantID": "123", "containerType": 2, "displayObjectID": GRID_ID, "dataTimestamp": 1, "deleteStatus": 0})

    # Collections
    for i in range(NUM_COLLECTIONS):
        coll_id = 100000 + i
        rh.append({"resourceSrn": f"collection.{coll_id}", "tenantId": "123", "resourceId": str(coll_id), "srnNamespace": "collection", "deletedStatus": "active", "resourceUri": f"smar://collection/{coll_id}", "fileId": str(coll_id)})
        containers.append({"containerID": coll_id, "tenantID": "123", "containerType": 5, "displayObjectID": coll_id, "dataTimestamp": 1, "deleteStatus": 0})

        # Grid contains collection
        # NOTE: In Container table, grid is parent? Or separate grid→collection PSA? Check original

    # Collection grants (50% coverage like benchmark)
    for coll_id in range(100000, 100000 + NUM_COLLECTIONS):
        num_grants = NUM_GROUPS // 2
        granted_groups = random.sample(range(1, NUM_GROUPS + 1), num_grants)
        for g in granted_groups:
            psa.append({
                "ResourceSRN": f"123:collection.{coll_id}",
                "SubjectSRN": f"123:group.{g}",
                "SubjectSRN+PermissionSetID": f"123:group.{g}+admin",
                "PermissionSetID": "admin"
            })

    return {"resource_hierarchy": rh, "permission_set_assignments": psa, "containers": containers, "query": {"user_id": str(USER_ID), "grid_id": str(GRID_ID)}}

if __name__ == "__main__":
    small = generate_small_for_dynamodb()
    print(f"SMALL: {len(small['resource_hierarchy'])} RH, {len(small['permission_set_assignments'])} PSA")

    with open('data/bench_small.json', 'w') as f:
        json.dump(small, f, indent=2)
    print("✓ Saved data/bench_small.json")
