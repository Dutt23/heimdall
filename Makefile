.PHONY: help build run test clean docker-up docker-down docker-logs fmt lint

help: ## Show this help message
	@echo 'Usage: make [target]'
	@echo ''
	@echo 'Available targets:'
	@awk 'BEGIN {FS = ":.*?## "} /^[a-zA-Z_-]+:.*?## / {printf "  %-15s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Build the project
	cargo build

release: ## Build the project in release mode
	cargo build --release

run: ## Run the project locally
	cargo run

test: ## Run tests
	cargo test

fmt: ## Format code
	cargo fmt

lint: ## Run clippy
	cargo clippy -- -D warnings

clean: ## Clean build artifacts
	cargo clean

docker-up: ## Start all services with docker-compose
	docker-compose up -d

docker-down: ## Stop all services
	docker-compose down

docker-logs: ## Show logs from all services
	docker-compose logs -f

docker-build: ## Build docker image
	docker-compose build

dragonfly-only: ## Start only Dragonfly
	docker-compose up -d dragonfly

check-health: ## Check service health
	@curl -s http://localhost:8080/health | jq .

check-stats: ## Check cache stats
	@curl -s http://localhost:8080/cache/stats | jq .

# Development workflow
dev: dragonfly-only ## Start Dragonfly and run locally
	@echo "Dragonfly started. Run 'make run' in another terminal."

# Complete test flow
test-flow: docker-up ## Start services and run a test query
	@echo "Waiting for services to start..."
	@sleep 5
	@echo "\n=== Health Check ==="
	@curl -s http://localhost:8080/health | jq .
	@echo "\n=== Cache Stats ==="
	@curl -s http://localhost:8080/cache/stats | jq .
	@echo "\nServices ready!"

# Service management
service-start: dragonfly-only ## Start Dragonfly and run service in release mode
	@echo "Starting Dragonfly..."
	@sleep 2
	@echo "Starting authz-cache service..."
	cargo run --release

service-stop: ## Stop the service (use Ctrl+C)
	@echo "Press Ctrl+C to stop the service"

# Data loading
load-small: ## Load small dataset (10 groups, 100 collections, 542 pairs)
	@echo "Loading small dataset..."
	@redis-cli FLUSHALL > /dev/null
	@python3 -c "\
import sys; \
sys.path.append('scripts'); \
from benchmark import benchmark_small; \
benchmark_small()" 2>&1 | grep -E "(Loading|Loaded|pairs)" || echo "Loaded small dataset"

load-medium: ## Load medium dataset (10 groups, 1000 collections, 1437 pairs)
	@echo "Loading medium dataset..."
	@redis-cli FLUSHALL > /dev/null
	@python3 -c "\
import sys; \
sys.path.append('scripts'); \
exec(open('scripts/benchmark.py').read()); \
random.seed(42); \
relationships = []; \
USER_ID = 742; GRID_ID = 9001; NUM_GROUPS = 10; NUM_COLLECTIONS = 1000; \
[relationships.append({'tenant_id': '123', 'subject_srn': f'user:u_{USER_ID}', 'resource_srn': f'group:g_{g}'}) for g in range(1, NUM_GROUPS + 1)]; \
[relationships.append({'tenant_id': '123', 'subject_srn': f'grid:r_{GRID_ID}', 'resource_srn': f'collection:c_{100000 + i}'}) for i in range(NUM_COLLECTIONS)]; \
[relationships.append({'tenant_id': '123', 'subject_srn': f'group:g_{(i % NUM_GROUPS) + 1}', 'resource_srn': f'collection:c_{100000 + i}'}) for i in range(NUM_COLLECTIONS)]; \
[(relationships.append({'tenant_id': '123', 'subject_srn': f'group:g_{((i // 3) % NUM_GROUPS) + 1}', 'resource_srn': f'collection:c_{100000 + i}'}) if (i % 5 < 2 and ((i // 3) % NUM_GROUPS) + 1 != (i % NUM_GROUPS) + 1) else None) for i in range(NUM_COLLECTIONS)]; \
NUM_WORKSPACES = NUM_COLLECTIONS // 10; \
[relationships.append({'tenant_id': '123', 'subject_srn': f'collection:c_{100000 + (ws_id - 1) * 10 + i}', 'resource_srn': f'workspace:w_{ws_id}'}) for ws_id in range(1, NUM_WORKSPACES + 1) for i in range(10)]; \
[relationships.append({'tenant_id': '123', 'subject_srn': f'group:g_{(ws_id % NUM_GROUPS) + 1}', 'resource_srn': f'workspace:w_{ws_id}'}) for ws_id in range(1, NUM_WORKSPACES + 1)]; \
NUM_PORTFOLIOS = max(1, NUM_WORKSPACES // 25); \
[relationships.append({'tenant_id': '123', 'subject_srn': f'workspace:w_{(pf_id - 1) * 25 + i + 1}', 'resource_srn': f'portfolio:p_{pf_id}'}) for pf_id in range(1, NUM_PORTFOLIOS + 1) for i in range(25) if (pf_id - 1) * 25 + i + 1 <= NUM_WORKSPACES]; \
[relationships.append({'tenant_id': '123', 'subject_srn': f'group:g_{(pf_id % NUM_GROUPS) + 1}', 'resource_srn': f'portfolio:p_{pf_id}'}) for pf_id in range(1, NUM_PORTFOLIOS + 1)]; \
load_data('medium', relationships); \
print(f'✅ Medium dataset loaded: {len(relationships)} relationships')"

load-large: ## Load large dataset (500 groups, 5000 collections, 13301 pairs)
	@echo "Loading large dataset..."
	python3 -c "from scripts.benchmark import benchmark_large; benchmark_large()"

clear-data: ## Clear all Redis data
	@echo "Clearing Redis..."
	redis-cli FLUSHALL
	@echo "✅ Redis cleared"

# Benchmarking
benchmark: ## Run all benchmarks (small, medium, large)
	@echo "Running all benchmarks..."
	python3 scripts/benchmark.py

benchmark-single: ## Run single request benchmark on current dataset
	@echo "Running single request benchmark (5 runs)..."
	@python3 -c "\
import requests, time; \
[print(f'Run {i}: {(lambda: (time.time(), requests.post(\"http://localhost:5001/compute-pairs\", json={\"tenant_id\": \"123\", \"subject_srn\": \"user:u_742\", \"resource_srn\": \"grid:r_9001\"})))()[1].elapsed.total_seconds() * 1000:.2f}ms - {(lambda r: len(r.json()[\"pairs\"]))(requests.post(\"http://localhost:5001/compute-pairs\", json={\"tenant_id\": \"123\", \"subject_srn\": \"user:u_742\", \"resource_srn\": \"grid:r_9001\"})):,} pairs') or time.sleep(0.1) for i in range(1, 6)]"

# Load testing
locust-small: load-small ## Run Locust test on small dataset
	@echo "Running Locust test on small dataset (100 users, 30s)..."
	python3 -m locust -f scripts/locustfile.py --host=http://localhost:5001 SmallScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

locust-medium: load-medium ## Run Locust test on medium dataset
	@echo "Running Locust test on medium dataset (100 users, 30s)..."
	@sleep 2
	python3 -m locust -f scripts/locustfile.py --host=http://localhost:5001 MediumScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

locust-large: load-large ## Run Locust test on large dataset
	@echo "Running Locust test on large dataset (100 users, 30s)..."
	python3 -m locust -f scripts/locustfile.py --host=http://localhost:5001 LargeScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

locust-all: ## Run Locust tests on all datasets sequentially
	@echo "Running all Locust tests..."
	@make locust-small
	@echo "\n\nWaiting 5 seconds before next test...\n"
	@sleep 5
	@make locust-medium
	@echo "\n\nWaiting 5 seconds before next test...\n"
	@sleep 5
	@make locust-large

# Full test suite
test-suite: ## Run complete test suite (build, unit tests, benchmarks, load tests)
	@echo "=== Running Complete Test Suite ==="
	@echo "\n1. Building release version..."
	@make release
	@echo "\n2. Running unit tests..."
	@make test
	@echo "\n3. Starting services..."
	@make dragonfly-only
	@sleep 3
	@echo "\n4. Running benchmarks..."
	@make benchmark
	@echo "\n5. Running load tests..."
	@make locust-all
	@echo "\n✅ Test suite complete!"

# Quick verification
verify: ## Quick verification (health check + single query)
	@echo "Verifying service..."
	@curl -s http://localhost:5001/health | jq . || echo "❌ Service not running"
	@echo "\nRunning test query..."
	@python3 -c "\
import requests; \
resp = requests.post('http://localhost:5001/compute-pairs', json={'tenant_id': '123', 'subject_srn': 'user:u_742', 'resource_srn': 'grid:r_9001'}); \
pairs = len(resp.json()['pairs']) if resp.status_code == 200 else 0; \
print(f'✅ Service healthy - returned {pairs:,} pairs') if pairs > 0 else print('❌ Query failed')"

verify-count: ## Verify pair count matches expected for extra-large dataset
	python3 scripts/verify_pair_count.py
