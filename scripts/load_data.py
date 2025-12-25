#!/usr/bin/env python3
"""
Load common format data to both DynamoDB (Kotlin) and Redis (Rust)
"""

import json
import sys
import boto3
import requests
import subprocess

RUST_URL = "http://localhost:5001"
DYNAMO_ENDPOINT = "http://localhost:4566"
REGION = "us-west-2"

def load_to_dynamodb(data):
    """Load to LocalStack DynamoDB"""
    print(f"\nLoading to DynamoDB (LocalStack)...")

    dynamodb = boto3.resource('dynamodb', endpoint_url=DYNAMO_ENDPOINT, region_name=REGION,
                              aws_access_key_id='test', aws_secret_access_key='test')

    # ResourceHierarchy
    rh_table = dynamodb.Table('ResourceHierarchy')
    for item in data['resource_hierarchy']:
        rh_table.put_item(Item=item)
    print(f"  ✓ Loaded {len(data['resource_hierarchy'])} ResourceHierarchy")

    # PermissionSetAssignment
    psa_table = dynamodb.Table('PermissionSetAssignment')
    for item in data['permission_set_assignments']:
        psa_table.put_item(Item=item)
    print(f"  ✓ Loaded {len(data['permission_set_assignments'])} PermissionSetAssignment")

    # Container
    container_table = dynamodb.Table('Container')
    for item in data['containers']:
        container_table.put_item(Item=item)
    print(f"  ✓ Loaded {len(data['containers'])} Container")

def load_to_redis(data):
    """Load to Redis cache"""
    print(f"\nLoading to Redis cache...")

    # Convert to cache format
    cache_rels = []

    # User memberships (from PSA where ResourceSRN is group)
    for psa in data['permission_set_assignments']:
        resource = psa['ResourceSRN'].replace('api-test:', '')
        subject = psa['SubjectSRN'].replace('api-test:', '')

        res_parts = resource.split('.')
        subj_parts = subject.split('.')

        # Convert: user.100 -> user:u_100, group.1 -> group:g_1, etc
        subj_type = subj_parts[0]
        subj_id = subj_parts[1]
        res_type = res_parts[0]
        res_id = res_parts[1]

        subj_fmt = f"{subj_type}:u_{subj_id}" if subj_type == "user" else f"{subj_type}:g_{subj_id}"

        if res_type == "group":
            res_fmt = f"{res_type}:g_{res_id}"
        elif res_type == "collection":
            res_fmt = f"{res_type}:c_{res_id}"
        elif res_type == "grid":
            res_fmt = f"{res_type}:r_{res_id}"
        else:
            res_fmt = f"{res_type}:r_{res_id}"

        cache_rels.append({
            "tenant_id": data['tenant_id'],
            "subject_srn": subj_fmt,
            "resource_srn": res_fmt
        })

    # Grid → collections (from containers where parentContainerID exists)
    # For now, add all collections to the grid
    grid_id = data['query']['grid_id']
    for cont in data['containers']:
        if cont['containerType'] == 5:  # collection
            coll_id = cont['containerID']
            cache_rels.append({
                "tenant_id": data['tenant_id'],
                "subject_srn": f"grid:r_{grid_id}",
                "resource_srn": f"collection:c_{coll_id}"
            })

    # Load via batch API
    resp = requests.post(f"{RUST_URL}/bitmap/add-batch", json={"relationships": cache_rels}, timeout=60)

    if resp.status_code == 200:
        result = resp.json()
        print(f"  ✓ Loaded {result['succeeded']}/{result['total']} to Redis")
    else:
        print(f"  ✗ Failed: {resp.status_code}")

def main():
    if len(sys.argv) < 2:
        print("Usage: python3 load_data.py <data_file.json>")
        print("Example: python3 load_data.py data/test_small.json")
        sys.exit(1)

    filename = sys.argv[1]

    print("="*70)
    print("LOADING TEST DATA TO BOTH SYSTEMS")
    print("="*70)

    with open(filename) as f:
        data = json.load(f)

    print(f"\nTest: {data['name']} - {data['description']}")
    print(f"Query: {data['query']['user_srn']} on {data['query']['grid_srn']}")

    # Clear both systems
    print("\nClearing old data...")
    subprocess.run(["redis-cli", "FLUSHALL"], capture_output=True)
    print("  ✓ Redis cleared")

    # Load to both
    load_to_dynamodb(data)
    load_to_redis(data)

    print(f"\n{'='*70}")
    print("✓ Data loaded to both DynamoDB and Redis")
    print("Ready to benchmark!")
    print(f"{'='*70}")

if __name__ == "__main__":
    main()
