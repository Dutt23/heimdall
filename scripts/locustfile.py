#!/usr/bin/env python3
"""
Locust load test for authz-cache

Usage:
    # Install locust
    pip install locust msgpack

    # Run load test (Web UI)
    locust -f locustfile.py --host=http://localhost:5001

    # Run headless (command line)
    locust -f locustfile.py --host=http://localhost:5001 \
           --users 10 --spawn-rate 2 --run-time 1m --headless

    # Run with specific test
    locust -f locustfile.py --host=http://localhost:5001 \
           SmallScaleTest --users 10 --spawn-rate 2
"""

import time
import random
import msgpack
from locust import HttpUser, task, between, events
from locust.runners import MasterRunner

# Test data - matches benchmark.py small scale
TENANT_ID = "123"
USER_ID = 742
GRID_ID = 9001

# For variety, can test multiple users/grids
TEST_USERS = [742, 743, 744, 745, 746]
TEST_GRIDS = [9001, 9002, 9003]

# Track results
request_times = []
pair_counts = []


def parse_response(response):
    """Parse response handling both JSON and MessagePack"""
    if 'msgpack' in response.headers.get('Content-Type', ''):
        data = msgpack.unpackb(response.content, raw=False)
        return len(data[0]) if isinstance(data, list) and len(data) > 0 else 0
    else:
        data = response.json()
        return len(data.get("pairs", []))


@events.test_start.add_listener
def on_test_start(environment, **kwargs):
    """Called when test starts"""
    print("\n" + "="*70)
    print("LOAD TEST STARTING")
    print("="*70)
    print(f"Host: {environment.host}")
    print(f"Users: {environment.runner.target_user_count if hasattr(environment.runner, 'target_user_count') else 'N/A'}")
    print("="*70 + "\n")


@events.test_stop.add_listener
def on_test_stop(environment, **kwargs):
    """Called when test completes - print statistics"""
    print("\n" + "="*70)
    print("LOAD TEST COMPLETED")
    print("="*70)

    stats = environment.stats

    print("\nRequest Statistics:")
    print(f"  Total requests: {stats.total.num_requests}")
    print(f"  Total failures: {stats.total.num_failures}")
    print(f"  Failure rate: {stats.total.fail_ratio * 100:.2f}%")

    if stats.total.num_requests > 0:
        print(f"\nResponse Times:")
        print(f"  Min: {stats.total.min_response_time:.2f}ms")
        print(f"  Max: {stats.total.max_response_time:.2f}ms")
        print(f"  Average: {stats.total.avg_response_time:.2f}ms")
        print(f"  Median: {stats.total.median_response_time:.2f}ms")
        print(f"  P95: {stats.total.get_response_time_percentile(0.95):.2f}ms")
        print(f"  P99: {stats.total.get_response_time_percentile(0.99):.2f}ms")

        print(f"\nThroughput:")
        print(f"  Requests/sec: {stats.total.total_rps:.2f}")
        print(f"  Failures/sec: {stats.total.fail_ratio * stats.total.total_rps:.2f}")

    if pair_counts:
        avg_pairs = sum(pair_counts) / len(pair_counts)
        print(f"\nPair Counts:")
        print(f"  Average pairs returned: {avg_pairs:.0f}")
        print(f"  Min: {min(pair_counts)}")
        print(f"  Max: {max(pair_counts)}")

    print("\n" + "="*70 + "\n")


class SmallScaleTest(HttpUser):
    """
    Small scale load test
    - 10 groups, 100 collections
    - Expected: ~732 pairs in ~20ms
    """

    # Wait between requests (simulates user think time)
    wait_time = between(0.1, 0.5)  # 100-500ms between requests

    @task
    def compute_pairs_small(self):
        """Test compute-pairs endpoint with small data"""

        # Vary user/grid for more realistic load
        user_id = random.choice(TEST_USERS)
        grid_id = random.choice(TEST_GRIDS)

        payload = {
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{user_id}",
            "resource_srn": f"grid:r_{grid_id}"
        }

        with self.client.post(
            "/compute-pairs",
            json=payload,
            catch_response=True,
            name="compute-pairs (small)"
        ) as response:

            if response.status_code == 200:
                try:
                    pair_count = parse_response(response)
                    pair_counts.append(pair_count)

                    # Validate response
                    if pair_count < 100:
                        response.failure(f"Too few pairs: {pair_count} (expected ~542)")
                    elif pair_count > 2000:
                        response.failure(f"Too many pairs: {pair_count} (expected ~542)")
                    else:
                        response.success()

                except Exception as e:
                    response.failure(f"Failed to parse response: {e}")
            else:
                response.failure(f"HTTP {response.status_code}")


class MediumScaleTest(HttpUser):
    """
    Medium scale load test
    - 10 groups, 1000 collections
    - Expected: ~1,437 pairs
    """

    wait_time = between(0.5, 1.0)

    @task
    def compute_pairs_medium(self):
        """Test compute-pairs endpoint with medium data"""

        payload = {
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"grid:r_{GRID_ID}"
        }

        with self.client.post(
            "/compute-pairs",
            json=payload,
            catch_response=True,
            name="compute-pairs (medium)"
        ) as response:

            if response.status_code == 200:
                try:
                    pair_count = parse_response(response)
                    pair_counts.append(pair_count)

                    # Validate response
                    if pair_count < 1000:
                        response.failure(f"Too few pairs: {pair_count:,} (expected ~1,437)")
                    elif pair_count > 5000:
                        response.failure(f"Too many pairs: {pair_count:,} (expected ~1,437)")
                    else:
                        response.success()

                except Exception as e:
                    response.failure(f"Failed to parse response: {e}")
            else:
                response.failure(f"HTTP {response.status_code}")


class LargeScaleTest(HttpUser):
    """
    Large/Extra-large scale load test
    - Handles both 13,301 pairs (large) and 52,600 pairs (extra-large)
    """

    wait_time = between(0.5, 1.0)

    @task
    def compute_pairs_large(self):
        """Test compute-pairs endpoint with large data"""

        payload = {
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{USER_ID}",
            "resource_srn": f"grid:r_{GRID_ID}",
            "format": "json"  # Test JSON format
        }

        with self.client.post(
            "/compute-pairs",
            json=payload,
            catch_response=True,
            name="compute-pairs (large)"
        ) as response:

            if response.status_code == 200:
                try:
                    pair_count = parse_response(response)
                    pair_counts.append(pair_count)

                    # Validate response (flexible range for large and extra-large)
                    if pair_count < 10000:
                        response.failure(f"Too few pairs: {pair_count:,}")
                    elif pair_count > 60000:
                        response.failure(f"Too many pairs: {pair_count:,}")
                    else:
                        response.success()

                except Exception as e:
                    response.failure(f"Failed to parse response: {e}")
            else:
                response.failure(f"HTTP {response.status_code}")


class HealthCheckTest(HttpUser):
    """
    Simple health check load test
    """

    wait_time = between(1, 2)

    @task
    def health_check(self):
        """Test health endpoint"""
        self.client.get("/health", name="health")


# Default test class for 'locust -f locustfile.py'
class DefaultTest(SmallScaleTest):
    """Default to small scale test"""
    pass
