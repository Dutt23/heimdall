# Scripts Directory

Active scripts for testing, benchmarking, and data loading.

---

## Core Scripts

### `benchmark.py`
Comprehensive benchmarks across small, medium, and large datasets.

**Datasets**:
- Small: 10 groups, 100 collections → 542 pairs
- Medium: 100 groups, 1,000 collections → ~11,000 pairs
- Large: 500 groups, 5,000 collections → 13,301 pairs

**Usage**: `make benchmark` or `python3 scripts/benchmark.py`

---

### `load_large_data.py`
Loads extra-large dataset (52,600 pairs) for stress testing.

**Configuration**:
- 50 groups, 5,000 collections
- Expected: 52,600 pairs (50,000 collections + 2,500 workspaces + 100 portfolios)

**Usage**: `make load-large` or `python3 scripts/load_large_data.py`

---

### `locustfile.py`
Locust load test definitions for concurrent testing.

**Test Classes**:
- `SmallScaleTest` - 542 pairs
- `MediumScaleTest` - ~11,000 pairs
- `LargeScaleTest` - 13,301 or 52,600 pairs (depends on loaded data)

**Usage**: `make locust-medium` or see Makefile for all options

---

### `verify_pair_count.py`
Validates query results match expected counts (guards against data corruption).

**Expected** (extra-large): 52,600 pairs (50,000 + 2,500 + 100)

**Usage**: `make verify-count`

---

### `comprehensive_benchmark.py`
Complete test suite: All datasets × Multiple concurrency levels (10, 50, 100, 500 users).

**Usage**: `python3 scripts/comprehensive_benchmark.py`

---

## Quick Reference

| Task | Command |
|------|---------|
| Load small/medium/large | `make load-small` / `load-medium` / `load-large` |
| Clear Redis | `make clear-data` |
| Run benchmarks | `make benchmark` |
| Run load tests | `make locust-small` / `locust-medium` / `locust-large` |
| Verify correctness | `make verify-count` |
| Full test suite | `make test-suite` |
