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
