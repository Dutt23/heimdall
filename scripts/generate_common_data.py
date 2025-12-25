#!/usr/bin/env python3
"""
Generate complete test data files in common format
Both Kotlin (DynamoDB) and Rust (Redis) can use these
"""

import json

def generate_small():
    """Small: 3 groups, 100 collections, user in 3 groups, ~30 grants"""
    data = {
        "name": "Small",
        "description": "3 groups, 100 collections",
        "tenant_id": "api-test",
        "query": {
            "user_id": "100",
            "user_srn": "api-test:user.100",
            "grid_id": "500",
            "grid_srn": "api-test:grid.500"
        },
        "resource_hierarchy": [],
        "permission_set_assignments": [],
        "containers": []
    }

    # User, Groups, Grid (with all required fields)
    data["resource_hierarchy"].append({
        "resourceSrn": "user.100",
        "tenantId": "api-test",
        "resourceId": "100",
        "srnNamespace": "user",
        "deletedStatus": "active",
        "deletedStatusResourceSrnKey": "active#user.100",
        "resourceLastEventProcessedTimestamp": "2025-12-24T00:00:00.000Z",
        "resourceUri": "smar://user/100"
    })
    for g in [1, 2, 3]:
        data["resource_hierarchy"].append({
            "resourceSrn": f"group.{g}",
            "tenantId": "api-test",
            "resourceId": str(g),
            "srnNamespace": "group",
            "deletedStatus": "active",
            "deletedStatusResourceSrnKey": f"active#group.{g}",
            "resourceLastEventProcessedTimestamp": "2025-12-24T00:00:00.000Z",
            "resourceUri": f"smar://group/{g}"
        })
    data["resource_hierarchy"].append({
        "resourceSrn": "grid.500",
        "tenantId": "api-test",
        "resourceId": "500",
        "srnNamespace": "grid",
        "deletedStatus": "active",
        "deletedStatusResourceSrnKey": "active#grid.500",
        "resourceLastEventProcessedTimestamp": "2025-12-24T00:00:00.000Z",
        "resourceUri": "smar://sheet/500",
        "fileId": "500",
        "paymentProfileId": "500001",
        "parentId": "1"
    })

    # User memberships
    for g in [1, 2, 3]:
        data["permission_set_assignments"].append({
            "ResourceSRN": f"api-test:group.{g}",
            "SubjectSRN+PermissionSetID": f"api-test:user.100+member",
            "SubjectSRN": "api-test:user.100",
            "PermissionSetID": "member"
        })

    # Collections
    for i in range(100):
        coll_id = 10000 + i
        data["resource_hierarchy"].append({
            "resourceSrn": f"collection.{coll_id}",
            "tenantId": "api-test",
            "resourceId": str(coll_id),
            "srnNamespace": "collection",
            "deletedStatus": "active",
            "deletedStatusResourceSrnKey": f"active#collection.{coll_id}",
            "resourceUri": f"smar://collection/{coll_id}",
            "fileId": str(coll_id)
        })
        data["containers"].append({
            "containerID": coll_id,
            "tenantID": "api-test",
            "containerType": 5,
            "displayObjectID": coll_id,
            "dataTimestamp": 1,
            "deleteStatus": 0,
            "workspaceID": 1
        })

    # Grid container
    data["containers"].append({
        "containerID": 500,
        "tenantID": "api-test",
        "containerType": 2,
        "displayObjectID": 500,
        "dataTimestamp": 1,
        "deleteStatus": 0,
        "workspaceID": 1,
        "paymentProfileID": 500001
    })

    # Collection grants - every 10th collection, all 3 groups
    for i in range(0, 100, 10):
        coll_id = 10000 + i
        for g in [1, 2, 3]:
            data["permission_set_assignments"].append({
                "ResourceSRN": f"api-test:collection.{coll_id}",
                "SubjectSRN+PermissionSetID": f"api-test:group.{g}+admin",
                "SubjectSRN": f"api-test:group.{g}",
                "PermissionSetID": "admin"
            })

    print(f"Small: {len(data['resource_hierarchy'])} resources, {len(data['permission_set_assignments'])} PSAs, {len(data['containers'])} containers")
    return data

def generate_medium():
    """Medium: 10 groups, 1000 collections, user in 10 groups, ~1000 grants"""
    data = {
        "name": "Medium",
        "description": "10 groups, 1000 collections",
        "tenant_id": "api-test",
        "query": {
            "user_id": "200",
            "user_srn": "api-test:user.200",
            "grid_id": "1000",
            "grid_srn": "api-test:grid.1000"
        },
        "resource_hierarchy": [],
        "permission_set_assignments": [],
        "containers": []
    }

    # User, Groups, Grid
    data["resource_hierarchy"].append({"resourceSrn": "user.200", "tenantId": "api-test", "resourceId": "200", "srnNamespace": "user", "deletedStatus": "active"})
    for g in range(1, 11):
        data["resource_hierarchy"].append({"resourceSrn": f"group.{g}", "tenantId": "api-test", "resourceId": str(g), "srnNamespace": "group", "deletedStatus": "active"})
    data["resource_hierarchy"].append({"resourceSrn": "grid.1000", "tenantId": "api-test", "resourceId": "1000", "srnNamespace": "grid", "deletedStatus": "active"})

    # User memberships
    for g in range(1, 11):
        data["permission_set_assignments"].append({
            "ResourceSRN": f"api-test:group.{g}",
            "SubjectSRN+PermissionSetID": f"api-test:user.200+member",
            "SubjectSRN": "api-test:user.200",
            "PermissionSetID": "member"
        })

    # Collections
    for i in range(1000):
        coll_id = 20000 + i
        data["resource_hierarchy"].append({"resourceSrn": f"collection.{coll_id}", "tenantId": "api-test", "resourceId": str(coll_id), "srnNamespace": "collection", "deletedStatus": "active"})
        data["containers"].append({"containerID": coll_id, "tenantID": "api-test", "containerType": 5, "displayObjectID": coll_id, "dataTimestamp": 1, "deleteStatus": 0})

    # Grid container
    data["containers"].append({"containerID": 1000, "tenantID": "api-test", "containerType": 2, "displayObjectID": 1000, "dataTimestamp": 1, "deleteStatus": 0})

    # Collection grants - every collection, 1 group has grant
    for i in range(1000):
        coll_id = 20000 + i
        g = (i % 10) + 1  # Rotate through groups 1-10
        data["permission_set_assignments"].append({
            "ResourceSRN": f"api-test:collection.{coll_id}",
            "SubjectSRN+PermissionSetID": f"api-test:group.{g}+admin",
            "SubjectSRN": f"api-test:group.{g}",
            "PermissionSetID": "admin"
        })

    print(f"Medium: {len(data['resource_hierarchy'])} resources, {len(data['permission_set_assignments'])} PSAs, {len(data['containers'])} containers")
    return data

def generate_large():
    """Large: 50 groups, 5000 collections, user in 50 groups, ~25000 grants"""
    data = {
        "name": "Large",
        "description": "50 groups, 5000 collections",
        "tenant_id": "api-test",
        "query": {
            "user_id": "300",
            "user_srn": "api-test:user.300",
            "grid_id": "2000",
            "grid_srn": "api-test:grid.2000"
        },
        "resource_hierarchy": [],
        "permission_set_assignments": [],
        "containers": []
    }

    # User, Groups, Grid
    data["resource_hierarchy"].append({"resourceSrn": "user.300", "tenantId": "api-test", "resourceId": "300", "srnNamespace": "user", "deletedStatus": "active"})
    for g in range(1, 51):
        data["resource_hierarchy"].append({"resourceSrn": f"group.{g}", "tenantId": "api-test", "resourceId": str(g), "srnNamespace": "group", "deletedStatus": "active"})
    data["resource_hierarchy"].append({"resourceSrn": "grid.2000", "tenantId": "api-test", "resourceId": "2000", "srnNamespace": "grid", "deletedStatus": "active"})

    # User memberships
    for g in range(1, 51):
        data["permission_set_assignments"].append({
            "ResourceSRN": f"api-test:group.{g}",
            "SubjectSRN+PermissionSetID": f"api-test:user.300+member",
            "SubjectSRN": "api-test:user.300",
            "PermissionSetID": "member"
        })

    # Collections
    for i in range(5000):
        coll_id = 30000 + i
        data["resource_hierarchy"].append({"resourceSrn": f"collection.{coll_id}", "tenantId": "api-test", "resourceId": str(coll_id), "srnNamespace": "collection", "deletedStatus": "active"})
        data["containers"].append({"containerID": coll_id, "tenantID": "api-test", "containerType": 5, "displayObjectID": coll_id, "dataTimestamp": 1, "deleteStatus": 0})

    # Grid container
    data["containers"].append({"containerID": 2000, "tenantID": "api-test", "containerType": 2, "displayObjectID": 2000, "dataTimestamp": 1, "deleteStatus": 0})

    # Collection grants - every collection, ~10 groups have grants (20%)
    for i in range(5000):
        coll_id = 30000 + i
        # Groups that have grants on this collection (deterministic)
        for j in range(10):
            g = ((i + j) % 50) + 1
            data["permission_set_assignments"].append({
                "ResourceSRN": f"api-test:collection.{coll_id}",
                "SubjectSRN+PermissionSetID": f"api-test:group.{g}+admin",
                "SubjectSRN": f"api-test:group.{g}",
                "PermissionSetID": "admin"
            })

    print(f"Large: {len(data['resource_hierarchy'])} resources, {len(data['permission_set_assignments'])} PSAs, {len(data['containers'])} containers")
    return data

if __name__ == "__main__":
    print("Generating common format test data...")
    print("="*70)

    small = generate_small()
    with open("data/test_small.json", "w") as f:
        json.dump(small, f, indent=2)
    print(f"✓ Saved data/test_small.json")

    medium = generate_medium()
    with open("data/test_medium.json", "w") as f:
        json.dump(medium, f, indent=2)
    print(f"✓ Saved data/test_medium.json")

    large = generate_large()
    with open("data/test_large.json", "w") as f:
        json.dump(large, f, indent=2)
    print(f"✓ Saved data/test_large.json")

    print("\n✓ All test data files generated")
