#!/usr/bin/env python3
"""
Comprehensive benchmark: All datasets × Multiple concurrency levels
"""

import subprocess
import time

def run_locust_test(dataset_name, test_class, users, spawn_rate, duration):
    """Run a single locust test and parse results"""
    print(f"\n{'='*70}")
    print(f"Dataset: {dataset_name} | Users: {users} | Spawn: {spawn_rate}/s | Duration: {duration}s")
    print(f"{'='*70}")

    cmd = [
        "python3", "-m", "locust",
        "-f", "scripts/locustfile.py",
        "--host", "http://localhost:5001",
        test_class,
        "--users", str(users),
        "--spawn-rate", str(spawn_rate),
        "--run-time", f"{duration}s",
        "--headless"
    ]

    result = subprocess.run(cmd, capture_output=True, text=True)

    # Parse key metrics
    lines = result.stdout.split('\n')
    metrics = {}
    for line in lines:
        if 'Total requests:' in line:
            metrics['requests'] = line.split(':')[1].strip()
        elif 'Total failures:' in line:
            metrics['failures'] = line.split(':')[1].strip()
        elif 'Failure rate:' in line:
            metrics['failure_rate'] = line.split(':')[1].strip()
        elif 'Median:' in line and 'Response Times' in '\n'.join(lines[max(0, lines.index(line)-5):lines.index(line)]):
            metrics['median'] = line.split(':')[1].strip().split()[0]
        elif 'P95:' in line:
            metrics['p95'] = line.split(':')[1].strip().split()[0]
        elif 'P99:' in line:
            metrics['p99'] = line.split(':')[1].strip().split()[0]
        elif 'Requests/sec:' in line:
            metrics['throughput'] = line.split(':')[1].strip()
        elif 'Average pairs returned:' in line:
            metrics['pairs'] = line.split(':')[1].strip()
        elif 'Average server processing:' in line:
            metrics['server_time'] = line.split(':')[1].strip()
        elif 'Average network/client:' in line:
            metrics['network_time'] = line.split(':')[1].strip()
        elif 'Server %:' in line:
            metrics['server_pct'] = line.split(':')[1].strip()
        elif 'Network %:' in line:
            metrics['network_pct'] = line.split(':')[1].strip()
        elif 'Average:' in line and 'Payload Size' in '\n'.join(lines[max(0, lines.index(line)-3):lines.index(line)]):
            metrics['payload_size'] = line.split(':')[1].strip()

    return metrics

def main():
    print("\n" + "="*70)
    print("COMPREHENSIVE BENCHMARK SUITE")
    print("Response caching enabled, MessagePack format")
    print("="*70)

    # Test configurations: (dataset, test_class, load_command, users_list)
    tests = [
        ("Small (542 pairs)", "SmallScaleTest", "make load-small", [10, 50, 100, 500]),
        ("Medium (1,437 pairs)", "MediumScaleTest", "make load-medium", [10, 50, 100, 500]),
        ("Large (13,301 pairs)", "LargeScaleTest", "make load-large", [10, 50, 100, 500]),
    ]

    # Extra-large separately (fewer concurrency levels due to size)
    extra_large = ("Extra-large (52,600 pairs)", "LargeScaleTest", "python3 scripts/load_large_data.py", [10, 50, 100, 200])
    tests.append(extra_large)

    all_results = []

    for dataset_name, test_class, load_cmd, users_list in tests:
        print(f"\n\n{'#'*70}")
        print(f"DATASET: {dataset_name}")
        print(f"{'#'*70}")

        # Load data
        print(f"\nLoading dataset: {load_cmd}")
        subprocess.run(load_cmd, shell=True, capture_output=True)
        time.sleep(2)

        dataset_results = []
        for users in users_list:
            spawn_rate = max(10, users // 10)  # Spawn 10% per second
            duration = 30

            metrics = run_locust_test(dataset_name, test_class, users, spawn_rate, duration)

            result = {
                'dataset': dataset_name,
                'users': users,
                **metrics
            }
            dataset_results.append(result)

            # Print immediate results
            if metrics:
                print(f"  Users: {users:4d} | Median: {metrics.get('median', 'N/A'):>8s} | "
                      f"P95: {metrics.get('p95', 'N/A'):>8s} | "
                      f"Throughput: {metrics.get('throughput', 'N/A'):>8s} req/s")
                if 'server_time' in metrics and 'network_time' in metrics:
                    print(f"              Server: {metrics['server_time']:>8s} | "
                          f"Network: {metrics['network_time']:>8s} | "
                          f"Payload: {metrics.get('payload_size', 'N/A'):>8s}")
                if 'failure_rate' in metrics:
                    print(f"              Failures: {metrics['failure_rate']}")

            time.sleep(2)  # Cool down between tests

        all_results.extend(dataset_results)

    # Print summary table
    print("\n\n" + "="*70)
    print("FINAL RESULTS SUMMARY")
    print("="*70)
    print(f"\n{'Dataset':<25} {'Users':>6} {'Median':>10} {'P95':>10} {'Server':>10} {'Network':>10} {'Net%':>6}")
    print("-"*70)

    for r in all_results:
        server_time = r.get('server_time', 'N/A')
        network_time = r.get('network_time', 'N/A')
        network_pct = r.get('network_pct', 'N/A')

        print(f"{r['dataset']:<25} {r['users']:>6} "
              f"{r.get('median', 'N/A'):>10} {r.get('p95', 'N/A'):>10} "
              f"{server_time:>10} {network_time:>10} {network_pct:>6}")

    print("="*70)

    # Print bottleneck analysis
    print("\nBOTTLENECK ANALYSIS")
    print("-"*70)
    for r in all_results:
        if 'server_pct' in r and 'network_pct' in r:
            try:
                net_pct = float(r['network_pct'].rstrip('%'))
                bottleneck = "Network/Client" if net_pct > 50 else "Server"
                print(f"{r['dataset']:<25} @ {r['users']:>3} users: {bottleneck:>15} ({r['network_pct']:>6} network)")
            except:
                pass
    print("="*70)

if __name__ == "__main__":
    main()
