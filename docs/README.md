# Heimdall Documentation

Authorization cache service built with Rust, Redis/DragonflyDB, and bitmap-based storage.

## Architecture

- **[Query Flow Documentation](QUERY_FLOW_DOCUMENTATION.md)** - How authorization queries work
- **[Command Flow](COMMAND_FLOW_DOCUMENTATION.md)** - System command execution flow

## Operations

- **[Testing Status](TESTING_STATUS.md)** - Current test results and verification
- **[Scaling Strategy](SCALING.md)** - When and how to scale the system
- **[Scope Filtering](SCOPE_FILTERING.md)** - Future optimization: filter response types

## Quick Links

### Getting Started
```bash
# Build and run
make build
make run

# Run tests
make test-sequential

# Load test data
make load-small    # Quick test
make load-large    # Production-like
```

### Performance Benchmarks
```bash
# Small dataset (10 groups, 100 collections)
make wrk-small

# Large dataset (500 groups, 5000 collections)
make wrk-large

# Stress test (527K pairs)
make wrk-massive
```

## Testing

- 74 tests passing (run with `make test-sequential`)
- Schema-driven design allows adding new entity types without code changes

## Key Features

1. **Bitmap Storage** - Efficient relationship storage using Redis bitmaps
2. **Request Coalescing** - Moka cache deduplicates concurrent identical queries
3. **Aggregate Filtering** - Redis SINTER optimization for large group memberships
4. **Multi-tenancy** - Tenant isolation at data layer
5. **Schema-driven** - Code generation from `schema.yaml`

## Performance Characteristics

*Benchmarked on Apple M4 Max (14 cores, ARM64) with DragonflyDB*

### wrk-small (~100 pairs)
- Throughput: 67,390 req/s
- Mean latency: 1.91ms
- P95: 5.27ms | P99: 7.78ms
- Success rate: 100%

### wrk-medium (~1K pairs)
- Throughput: 10,746 req/s
- Mean latency: 8.09ms
- P95: 14.73ms | P99: 18.54ms
- Success rate: 100%

### wrk-large (~12.7K pairs)
- Throughput: 6,804 req/s
- Mean latency: 13.25ms
- P95: 23.22ms | P99: 34.93ms
- Success rate: 100%

### wrk-extralarge (~52.6K pairs)
- Throughput: 4,557 req/s
- Mean latency: 34.45ms
- P95: 53.97ms | P99: 64.41ms
- Success rate: 100%

### wrk-massive (527.5K pairs - stress test)
- Throughput: 377 req/s
- Mean latency: 218.33ms
- P95: 323.42ms | P99: 376.30ms
- Success rate: 99.9%
- Note: Not representative of typical workloads

## Scaling Considerations

Single-server capacity observed in benchmarks (with Moka cache):
- ~5,000 req/s for typical queries (12.7K pairs each)
- ~10,000 req/s for medium queries (1K pairs each)
- ~60,000 req/s for small queries (100 pairs each)

See [SCALING.md](SCALING.md) for details on horizontal scaling, Redis clustering, and optimization strategies.
