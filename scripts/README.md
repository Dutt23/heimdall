# Scripts Directory

Utility scripts for testing, benchmarking, and data loading.

## Data Loading Scripts

### `load_large_data.py`
Loads extra-large dataset for performance testing.

**Configuration**:
- 50 groups, 5,000 collections
- User 742 in all 50 groups
- Grid 9001 contains all collections
- **Expected result**: 52,600 pairs (50,000 + 2,500 + 100)

**Usage**:
```bash
python3 scripts/load_large_data.py
# OR
make load-large
```

---

### `benchmark.py`
Runs comprehensive benchmarks across small, medium, and large datasets.

**Datasets**:
- Small: 10 groups, 100 collections → 542 pairs
- Medium: 10 groups, 1,000 collections → 1,437 pairs
- Large: 500 groups, 5,000 collections → 13,301 pairs

**Usage**:
```bash
python3 scripts/benchmark.py
# OR
make benchmark
```

---

## Testing Scripts

### `locustfile.py`
Locust load test definitions for concurrent testing.

**Test Classes**:
- `SmallScaleTest` - 10 groups, 100 collections
- `MediumScaleTest` - 10 groups, 1,000 collections
- `LargeScaleTest` - 500 groups, 5,000 collections

**Usage**:
```bash
# Run specific test
python3 -m locust -f scripts/locustfile.py --host=http://localhost:5001 MediumScaleTest --users 100 --spawn-rate 10 --run-time 30s --headless

# OR use Makefile
make locust-medium
```

---

### `verify_pair_count.py`
Validates that query results match expected pair counts.

**Purpose**: Guards against data corruption and ensures correctness

**Expected Counts** (extra-large dataset):
- Total: 52,600 pairs
- Collections: 50,000
- Workspaces: 2,500
- Portfolios: 100

**Usage**:
```bash
python3 scripts/verify_pair_count.py
# OR
make verify-count
```

**Exit Code**: 0 if correct, 1 if mismatch

---

## Utility Scripts

### `generate_common_data.py`
Generates test data in common format for Kotlin/Rust compatibility.

**Status**: Not actively used (benchmark.py generates data directly)

### `load_test_scale.py`
Asyncio-based load testing with high concurrency.

**Status**: Superseded by Locust tests (more standard)

---

## Quick Reference

| Task | Command |
|------|---------|
| Load small dataset | `make load-small` |
| Load medium dataset | `make load-medium` |
| Load large dataset | `make load-large` |
| Clear Redis | `make clear-data` |
| Run all benchmarks | `make benchmark` |
| Run medium load test | `make locust-medium` |
| Verify correctness | `make verify-count` |
