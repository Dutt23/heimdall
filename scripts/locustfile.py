#!/usr/bin/env python3
"""
Locust load test for authz-cache

Usage:
    # Install locust
    pip install locust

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
                    data = response.json()
                    pairs = data.get("pairs", [])
                    pair_count = len(pairs)

                    # Track pair counts
                    pair_counts.append(pair_count)

                    # Validate response
                    if pair_count < 100:
                        response.failure(f"Too few pairs: {pair_count} (expected ~732)")
                    elif pair_count > 2000:
                        response.failure(f"Too many pairs: {pair_count} (expected ~732)")
                    else:
                        response.success()

                except Exception as e:
                    response.failure(f"Failed to parse response: {e}")
            else:
                response.failure(f"HTTP {response.status_code}")


class MediumScaleTest(HttpUser):
    """
    Medium scale load test
    - 100 groups, 1000 collections
    - Expected: ~1,945 pairs in ~200ms
    """

    wait_time = between(0.5, 1.0)  # 500-1000ms between requests

    @task
    def compute_pairs_medium(self):
        """Test compute-pairs endpoint with medium data"""

        # Note: Requires medium test data loaded in Redis
        user_id = 742  # Medium test uses user 742
        grid_id = 9001

        payload = {
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{user_id}",
            "resource_srn": f"grid:r_{grid_id}"
        }

        with self.client.post(
            "/compute-pairs",
            json=payload,
            catch_response=True,
            name="compute-pairs (medium)"
        ) as response:

            if response.status_code == 200:
                try:
                    data = response.json()
                    pairs = data.get("pairs", [])
                    pair_count = len(pairs)

                    pair_counts.append(pair_count)

                    # Validate response
                    if pair_count < 500:
                        response.failure(f"Too few pairs: {pair_count} (expected ~1,945)")
                    elif pair_count > 5000:
                        response.failure(f"Too many pairs: {pair_count} (expected ~1,945)")
                    else:
                        response.success()

                except Exception as e:
                    response.failure(f"Failed to parse response: {e}")
            else:
                response.failure(f"HTTP {response.status_code}")


class LargeScaleTest(HttpUser):
    """
    Large scale load test
    - 50 groups, 5000 collections
    - Expected: ~19,737 pairs in ~400ms
    """

    wait_time = between(1.0, 2.0)  # 1-2s between requests

    @task
    def compute_pairs_large(self):
        """Test compute-pairs endpoint with large data"""

        # Note: Requires large test data loaded in Redis
        user_id = 742
        grid_id = 9001

        payload = {
            "tenant_id": TENANT_ID,
            "subject_srn": f"user:u_{user_id}",
            "resource_srn": f"grid:r_{grid_id}"
        }

        with self.client.post(
            "/compute-pairs",
            json=payload,
            catch_response=True,
            name="compute-pairs (large)"
        ) as response:

            if response.status_code == 200:
                try:
                    data = response.json()
                    pairs = data.get("pairs", [])
                    pair_count = len(pairs)

                    pair_counts.append(pair_count)

                    # Validate response
                    if pair_count < 10000:
                        response.failure(f"Too few pairs: {pair_count} (expected ~19,737)")
                    elif pair_count > 30000:
                        response.failure(f"Too many pairs: {pair_count} (expected ~19,737)")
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
