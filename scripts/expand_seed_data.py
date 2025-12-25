#!/usr/bin/env python3
"""
Expand working seed data to create small/medium/large test sets
Uses exact format from original seed data
"""

import json
import copy

BASE = "/Users/sdutt/Documents/work/smartsheet/authorization-service/data/seedData/"

# Load templates from WORKING seed data
with open(f'{BASE}ResourceHierarchyTableSeedData.json') as f:
    rh_data = json.load(f)
with open(f'{BASE}permissionSetAssignmentTableSeedData.json') as f:
    psa_data = json.load(f)
with open(f'{BASE}containerTableSeedData.json') as f:
    cont_data = json.load(f)

def create_small():
    """Small: Use ORIGINAL seed data as-is"""
    return {
        "resource_hierarchy": rh_data,
        "permission_set_assignments": psa_data,
        "containers": cont_data,
        "query": {"user_id": "581199", "user_srn": "api-test:user.581199", "grid_id": "673988", "grid_srn": "api-test:grid.673988"}
    }

def create_medium():
    """Medium: Copy and expand to ~1000 collections"""
    # TODO: Expand the working data
    return create_small()

def create_large():
    """Large: Copy and expand to ~5000 collections"""
    # TODO: Expand the working data
    return create_small()

if __name__ == "__main__":
    print("Using WORKING seed data format...")

    small = create_small()
    print(f"Small: {len(small['resource_hierarchy'])} RH, {len(small['permission_set_assignments'])} PSA, {len(small['containers'])} containers")

    with open('data/working_test_small.json', 'w') as f:
        json.dump(small, f, indent=2)
    print("✓ Saved data/working_test_small.json")
