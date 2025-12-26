#!/bin/bash
# Network monitoring script for macOS
# Run this DURING a load test to capture network statistics

echo "Network Monitoring Script"
echo "========================="
echo ""
echo "Usage: ./monitor_network.sh <duration_seconds>"
echo ""

DURATION=${1:-30}
OUTPUT_FILE="/tmp/network_monitor_$(date +%s).txt"

echo "Monitoring for ${DURATION} seconds..."
echo "Output: ${OUTPUT_FILE}"
echo ""

# Find authz-cache process
PID=$(ps aux | grep "[a]uthz-cache" | awk '{print $2}')
if [ -z "$PID" ]; then
    echo "Error: authz-cache process not running"
    exit 1
fi

echo "Monitoring PID: ${PID}"
echo ""

{
    echo "=== Network Monitoring Started: $(date) ==="
    echo ""

    # 1. TCP buffer settings
    echo "1. TCP Buffer Configuration:"
    sysctl net.inet.tcp.sendspace net.inet.tcp.recvspace
    echo ""

    # 2. Current connections
    echo "2. Active Connections to :5001:"
    netstat -an | grep "\.5001.*ESTABLISHED" | wc -l | xargs echo "   Count:"
    echo ""

    # 3. Process info
    echo "3. Process Stats:"
    ps -p $PID -o %cpu,%mem,vsz,rss,time
    echo ""

    # Sample network stats every 2 seconds
    echo "4. Periodic Samples (every 2s):"
    echo "   Time | Connections | CPU% | Mem%"
    echo "   -----|-------------|------|-----"

    for i in $(seq 1 $((DURATION / 2))); do
        TIMESTAMP=$(date +%H:%M:%S)
        CONNS=$(netstat -an | grep "\.5001.*ESTABLISHED" | wc -l | tr -d ' ')
        CPU=$(ps -p $PID -o %cpu= | tr -d ' ')
        MEM=$(ps -p $PID -o %mem= | tr -d ' ')

        echo "   $TIMESTAMP | $CONNS           | $CPU | $MEM"
        sleep 2
    done

    echo ""
    echo "5. TCP Statistics (overall):"
    netstat -s -p tcp | grep -E "(packet sent|retrans|drop)" | head -10

    echo ""
    echo "=== Monitoring Complete: $(date) ==="

} | tee "${OUTPUT_FILE}"

echo ""
echo "Results saved to: ${OUTPUT_FILE}"
