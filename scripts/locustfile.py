#!/usr/bin/env python3
"""
Locust load test for authz-cache

Usage:
    # Install locust
    pip install locust msgpack

    # Run load test (Web UI)
    locust -f locustfile.py --host=http://localhost:5002

    # Run headless (command line)
    locust -f locustfile.py --host=http://localhost:5002 \
           --users 10 --spawn-rate 2 --run-time 1m --headless

    # Run with specific test
    locust -f locustfile.py --host=http://localhost:5002 \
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
server_times = []
network_times = []
payload_sizes = []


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
    # Reset metrics for new test
    global request_times, pair_counts, server_times, network_times, payload_sizes
    request_times.clear()
    pair_counts.clear()
    server_times.clear()
    network_times.clear()
    payload_sizes.clear()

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

    if server_times and network_times:
        avg_server = sum(server_times) / len(server_times)
        avg_network = sum(network_times) / len(network_times)
        avg_total = sum(request_times) / len(request_times) if request_times else 0
        print(f"\nTiming Breakdown:")
        print(f"  Average server processing: {avg_server:.1f}ms")
        print(f"  Average network/client: {avg_network:.1f}ms")
        print(f"  Average total: {avg_total:.1f}ms")
        print(f"  Server %: {(avg_server/avg_total*100) if avg_total > 0 else 0:.1f}%")
        print(f"  Network %: {(avg_network/avg_total*100) if avg_total > 0 else 0:.1f}%")

    if payload_sizes:
        avg_size = sum(payload_sizes) / len(payload_sizes)
        print(f"\nPayload Size:")
        print(f"  Average: {avg_size/1024/1024:.2f}MB")
        print(f"  Total transferred: {sum(payload_sizes)/1024/1024:.2f}MB")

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

        # Use fixed IDs to match loaded data
        user_id = USER_ID
        grid_id = GRID_ID

        payload = {
            "tenant_id": TENANT_ID,
            "subject_type": "user",
            "subject_id": user_id,
            "resource_type": "grid",
            "resource_id": grid_id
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

                    # Capture timing metrics from headers
                    server_time = float(response.headers.get('x-processing-time-ms', 0))
                    total_time = response.elapsed.total_seconds() * 1000
                    network_time = total_time - server_time
                    payload_size = int(response.headers.get('x-payload-size-bytes', 0))

                    server_times.append(server_time)
                    network_times.append(network_time)
                    request_times.append(total_time)
                    payload_sizes.append(payload_size)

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
            "subject_type": "user",
            "subject_id": USER_ID,
            "resource_type": "grid",
            "resource_id": GRID_ID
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

                    # Capture timing metrics from headers
                    server_time = float(response.headers.get('x-processing-time-ms', 0))
                    total_time = response.elapsed.total_seconds() * 1000
                    network_time = total_time - server_time
                    payload_size = int(response.headers.get('x-payload-size-bytes', 0))

                    server_times.append(server_time)
                    network_times.append(network_time)
                    request_times.append(total_time)
                    payload_sizes.append(payload_size)

                    # Validate response
                    # Medium uses 100 groups → ~11,000 pairs
                    if pair_count < 9000:
                        response.failure(f"Too few pairs: {pair_count:,} (expected ~11,000)")
                    elif pair_count > 13000:
                        response.failure(f"Too many pairs: {pair_count:,} (expected ~11,000)")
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
            "subject_type": "user",
            "subject_id": USER_ID,
            "resource_type": "grid",
            "resource_id": GRID_ID
            # Uses default msgpack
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

                    # Capture timing metrics from headers
                    server_time = float(response.headers.get('x-processing-time-ms', 0))
                    total_time = response.elapsed.total_seconds() * 1000
                    network_time = total_time - server_time
                    payload_size = int(response.headers.get('x-payload-size-bytes', 0))

                    server_times.append(server_time)
                    network_times.append(network_time)
                    request_times.append(total_time)
                    payload_sizes.append(payload_size)

                    # Validate response (flexible range for large and extra-large)
                    # Large: 13,301 pairs, Extra-large: 52,600 pairs
                    if pair_count < 12000:
                        response.failure(f"Too few pairs: {pair_count:,} (expected 13K or 53K)")
                    elif pair_count > 54000:
                        response.failure(f"Too many pairs: {pair_count:,} (expected 13K or 53K)")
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
