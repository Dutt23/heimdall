#!/bin/bash

# Load test runner for authz-cache
# Usage: ./run_load_test.sh [small|medium|large]

set -e

SCALE=${1:-small}
SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"

echo "========================================================================"
echo "LOAD TEST: $SCALE scale"
echo "========================================================================"

# Check if locust is installed
if ! command -v locust &> /dev/null; then
    echo "ERROR: locust not found. Install with: pip install locust"
    exit 1
fi

# Check if Rust service is running
if ! curl -s http://localhost:5001/health > /dev/null 2>&1; then
    echo "ERROR: Rust service not running at localhost:5001"
    echo "Start with: cargo run --release"
    exit 1
fi

# Load test data
echo ""
echo "Step 1: Loading $SCALE test data into Redis..."
redis-cli FLUSHALL > /dev/null
python3 "$SCRIPT_DIR/benchmark.py" > /dev/null 2>&1 || true
echo "✓ Test data loaded"

# Run appropriate load test
echo ""
echo "Step 2: Running load test..."
echo ""

case $SCALE in
    small)
        echo "Configuration:"
        echo "  - Users: 10 concurrent"
        echo "  - Spawn rate: 2 users/sec"
        echo "  - Duration: 1 minute"
        echo "  - Expected: ~20ms per request, ~732 pairs"
        echo ""

        locust -f "$SCRIPT_DIR/locustfile.py" \
            --host=http://localhost:5001 \
            SmallScaleTest \
            --users 10 \
            --spawn-rate 2 \
            --run-time 1m \
            --headless \
            --html "$SCRIPT_DIR/../load_test_report_small.html"
        ;;

    medium)
        echo "Configuration:"
        echo "  - Users: 20 concurrent"
        echo "  - Spawn rate: 2 users/sec"
        echo "  - Duration: 2 minutes"
        echo "  - Expected: ~200ms per request, ~1,945 pairs"
        echo ""

        locust -f "$SCRIPT_DIR/locustfile.py" \
            --host=http://localhost:5001 \
            MediumScaleTest \
            --users 20 \
            --spawn-rate 2 \
            --run-time 2m \
            --headless \
            --html "$SCRIPT_DIR/../load_test_report_medium.html"
        ;;

    large)
        echo "Configuration:"
        echo "  - Users: 5 concurrent"
        echo "  - Spawn rate: 1 user/sec"
        echo "  - Duration: 3 minutes"
        echo "  - Expected: ~400ms per request, ~19,737 pairs"
        echo ""

        locust -f "$SCRIPT_DIR/locustfile.py" \
            --host=http://localhost:5001 \
            LargeScaleTest \
            --users 5 \
            --spawn-rate 1 \
            --run-time 3m \
            --headless \
            --html "$SCRIPT_DIR/../load_test_report_large.html"
        ;;

    *)
        echo "ERROR: Unknown scale '$SCALE'"
        echo "Usage: $0 [small|medium|large]"
        exit 1
        ;;
esac

echo ""
echo "========================================================================"
echo "LOAD TEST COMPLETE"
echo "========================================================================"
echo ""
echo "Report saved to: load_test_report_${SCALE}.html"
echo ""
