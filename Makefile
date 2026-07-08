.PHONY: help build run test clean docker-up docker-down docker-logs fmt lint

help: ## Show this help message
	@echo 'Usage: make [target]'
	@echo ''
	@echo 'Available targets:'
	@awk 'BEGIN {FS = ":.*?## "} /^[a-zA-Z_-]+:.*?## / {printf "  %-15s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: check-schema ## Build the project (compiles schema.yaml → schema_types.rs)
	cargo build

release: check-schema ## Build the project in release mode
	cargo build --release

run: check-schema ## Run the project locally (requires schema.yaml)
	cargo run

check-schema: ## Verify schema.yaml exists (internal target)
	@if [ ! -f schema.yaml ]; then \
		echo ""; \
		echo "❌ ERROR: schema.yaml not found!"; \
		echo ""; \
		echo "📋 To fix this:"; \
		echo "   1. Copy the example schema:"; \
		echo "      cp schema.example.yaml schema.yaml"; \
		echo ""; \
		echo "   2. Customize for your application:"; \
		echo "      vim schema.yaml"; \
		echo ""; \
		echo "   3. Try again:"; \
		echo "      make build"; \
		echo ""; \
		echo "   See SCHEMA.md for detailed documentation."; \
		echo ""; \
		exit 1; \
	fi

test: ## Run tests (uses schema.test.yaml via .cargo/config.toml)
	cargo test

test-sequential: ## Run tests sequentially (avoids Redis test isolation issues)
	cargo test -- --test-threads=1

schema-check: ## Verify schema.yaml is valid and compiles
	@echo "🔍 Checking schema.yaml..."
	@if [ ! -f schema.yaml ]; then \
		echo "❌ schema.yaml not found"; \
		echo "   Run: cp schema.example.yaml schema.yaml"; \
		exit 1; \
	fi
	@echo "✅ schema.yaml exists"
	@echo "🔨 Compiling schema..."
	@if cargo build --quiet 2>&1; then \
		echo "✅ Schema compiles successfully"; \
	else \
		echo "❌ Schema compilation failed - run 'cargo build' to see errors"; \
		exit 1; \
	fi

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
	@python3 scripts/load_small.py 2>&1 | grep -v "Exception\|Traceback\|Error" | grep -E "(Loading|Loaded|✅)" || true

load-medium: ## Load medium dataset (100 groups, 1000 collections)
	@echo "Loading medium dataset..."
	@redis-cli FLUSHALL > /dev/null
	@python3 scripts/load_medium.py 2>&1 | grep -v "Exception\|Traceback\|Error" | grep -E "(Loading|Loaded|✅)" || true

load-large: ## Load large dataset (500 groups, 5000 collections, 13301 pairs)
	@echo "Loading large dataset..."
	@redis-cli FLUSHALL > /dev/null
	@python3 scripts/load_large.py 2>&1 | grep -v "Exception\|Traceback\|Error" | grep -E "(Loading|Loaded|✅)" || true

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
[print(f'Run {i}: {(lambda: (time.time(), requests.post(\"http://localhost:5002/compute-pairs\", json={\"tenant_id\": \"123\", \"subject_type\": \"user\", \"subject_id\": 742, \"resource_type\": \"grid\", \"resource_id\": 9001})))()[1].elapsed.total_seconds() * 1000:.2f}ms - {(lambda r: len(r.json()[\"pairs\"]))(requests.post(\"http://localhost:5002/compute-pairs\", json={\"tenant_id\": \"123\", \"subject_type\": \"user\", \"subject_id\": 742, \"resource_type\": \"grid\", \"resource_id\": 9001})):,} pairs') or time.sleep(0.1) for i in range(1, 6)]"

# Load testing
locust-small: load-small ## Run Locust test on small dataset
	@echo "Running Locust test on small dataset (100 users, 30s)..."
	python3 -m locust -f scripts/locustfile.py --host=http://localhost:5002 SmallScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

locust-medium: load-medium ## Run Locust test on medium dataset
	@echo "Running Locust test on medium dataset (100 users, 30s)..."
	@sleep 2
	python3 -m locust -f scripts/locustfile.py --host=http://localhost:5002 MediumScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

locust-large: load-large ## Run Locust test on large dataset
	@echo "Running Locust test on large dataset (100 users, 30s)..."
	python3 -m locust -f scripts/locustfile.py --host=http://localhost:5002 LargeScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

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
	@curl -s http://localhost:5002/health | jq . || echo "❌ Service not running"
	@echo "\nRunning test query..."
	@python3 -c "\
import requests; \
resp = requests.post('http://localhost:5002/compute-pairs', json={'tenant_id': '123', 'subject_type': 'user', 'subject_id': 742, 'resource_type': 'grid', 'resource_id': 9001}); \
pairs = len(resp.json()['pairs']) if resp.status_code == 200 else 0; \
print(f'✅ Service healthy - returned {pairs:,} pairs') if pairs > 0 else print('❌ Query failed')"

verify-count: ## Verify pair count matches expected for extra-large dataset
	python3 scripts/verify_pair_count.py

# wrk load testing (C-based, 100x faster than Locust)
wrk-small: load-small ## wrk test on small dataset (100 connections)
	@command -v wrk >/dev/null 2>&1 || { echo "❌ wrk not installed. Run: brew install wrk"; exit 1; }
	@echo "Running wrk on small dataset (100 connections, 30s)..."
	@sleep 2
	wrk -t14 -c100 -d30s -s scripts/wrk_test.lua http://localhost:5002

wrk-medium: load-medium ## wrk test on medium dataset (100 connections)
	@command -v wrk >/dev/null 2>&1 || { echo "❌ wrk not installed. Run: brew install wrk"; exit 1; }
	@echo "Running wrk on medium dataset (100 connections, 30s)..."
	@sleep 2
	wrk -t14 -c100 -d30s -s scripts/wrk_test.lua http://localhost:5002

wrk-large: load-large ## wrk test on large dataset (100 connections)
	@command -v wrk >/dev/null 2>&1 || { echo "❌ wrk not installed. Run: brew install wrk"; exit 1; }
	@echo "Running wrk on large dataset (100 connections, 30s)..."
	@sleep 2
	wrk -t14 -c100 -d30s -s scripts/wrk_test.lua http://localhost:5002

wrk-extralarge: ## wrk test on extra-large dataset (200 connections)
	@command -v wrk >/dev/null 2>&1 || { echo "❌ wrk not installed. Run: brew install wrk"; exit 1; }
	@echo "Loading extra-large dataset..."
	@redis-cli FLUSHALL > /dev/null
	@python3 scripts/load_large_data.py 2>&1 | grep -E "(✓|pairs)" || true
	@sleep 2
	@echo "Running wrk on extra-large dataset (200 connections, 30s)..."
	wrk -t14 -c200 -d30s -s scripts/wrk_test.lua http://localhost:5002

wrk-massive: ## STRESS TEST - wrk on MASSIVE dataset (300K+ relationships, 100 connections)
	@command -v wrk >/dev/null 2>&1 || { echo "❌ wrk not installed. Run: brew install wrk"; exit 1; }
	@echo "========================================================================="
	@echo "MASSIVE STRESS TEST - 527K+ expected pairs"
	@echo "========================================================================="
	@echo "\n📊 Capturing baseline metrics..."
	@echo "Before Test:" > /tmp/massive_test_metrics.txt
	@redis-cli INFO memory | grep "used_memory_human:" >> /tmp/massive_test_metrics.txt
	@redis-cli INFO stats | grep "total_commands_processed:" >> /tmp/massive_test_metrics.txt
	@docker stats --no-stream 2f87ebc32945 --format "CPU: {{.CPUPerc}}, Memory: {{.MemUsage}}" 2>/dev/null >> /tmp/massive_test_metrics.txt || true
	@echo "\n🚀 Loading massive dataset (~1 minute)..."
	@python3 scripts/load_massive.py
	@sleep 5
	@echo "\n📊 Post-load metrics:"
	@redis-cli INFO memory | grep -E "used_memory_peak_human" | tee -a /tmp/massive_test_metrics.txt
	@docker stats --no-stream 2f87ebc32945 --format "Memory: {{.MemUsage}}" 2>/dev/null | tee -a /tmp/massive_test_metrics.txt || true
	@echo "\n🔥 Running wrk stress test (100 connections, 60s)..."
	@echo "WARNING: Expect high latency with 527K+ pairs per response!\n"
	wrk -t14 -c100 -d60s -s scripts/wrk_massive.lua http://localhost:5002
	@echo "\n🔍 Verifying correctness..."
	@python3 scripts/verify_massive.py
	@echo "\n📊 Final DragonflyDB Stats:"
	@echo "========================================================================="
	@redis-cli INFO stats | grep -E "total_commands_processed|keyspace_hits|keyspace_misses" | tee -a /tmp/massive_test_metrics.txt
	@echo ""
	@redis-cli INFO commandstats | grep -E "cmdstat_(get|smembers|getbit|setbit|sadd)" | awk -F[:,] '{printf "  %-12s %s calls\n", substr($$1,9), $$2}' | tee -a /tmp/massive_test_metrics.txt
	@echo ""
	@docker stats --no-stream 2f87ebc32945 --format "CPU: {{.CPUPerc}}, Memory: {{.MemUsage}}, Network: {{.NetIO}}" 2>/dev/null | tee -a /tmp/massive_test_metrics.txt || true
	@echo "========================================================================="
	@echo "\n🧹 Cleaning up (flushing Redis)..."
	@redis-cli FLUSHALL > /dev/null
	@echo "✅ Massive stress test complete!"
	@echo "\n📄 Full metrics saved to: /tmp/massive_test_metrics.txt"
	@echo "========================================================================="

verify-massive: ## Verify massive dataset pair count correctness
	python3 scripts/verify_massive.py

# Full rebuild and rerun
rebuild: ## Rebuild WASM + UI app (release mode) - no server
	@echo "🔨 Rebuilding viewport-wasm..."
	@cd packages/viewport-wasm && wasm-pack build --target web --release
	@echo "\n🔨 Rebuilding UI app..."
	@cd packages/ui-app && pnpm run build
	@echo "\n✅ Rebuild complete! UI ready at packages/ui-app/dist"

rebuild-dev: ## Rebuild WASM + start UI dev server (with hot reload)
	@echo "🔨 Building viewport-wasm (dev mode)..."
	@cd packages/viewport-wasm && wasm-pack build --target web
	@echo "\n🚀 Starting UI dev server (http://localhost:3000)..."
	@cd packages/ui-app && pnpm run dev
