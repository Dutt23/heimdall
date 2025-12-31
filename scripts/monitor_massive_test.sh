#!/bin/bash
# Monitor system resources during massive test

OUTPUT_FILE="/tmp/massive_test_metrics.log"
> "$OUTPUT_FILE"  # Clear file

echo "Starting resource monitoring..." > "$OUTPUT_FILE"
echo "Timestamp,CPU%,Memory_MB,Ops_Per_Sec,Keyspace_Hits,Network_In_GB,Network_Out_GB" >> "$OUTPUT_FILE"

# Monitor for 90 seconds (covers load + test)
for i in {1..90}; do
    TIMESTAMP=$(date +%s)

    # Get stats from redis-cli
    CPU=$(redis-cli INFO cpu | grep "used_cpu_sys:" | awk -F: '{print $2}')
    MEMORY=$(redis-cli INFO memory | grep "used_memory:" | awk -F: '{print $2}' | head -1)
    OPS=$(redis-cli INFO stats | grep "instantaneous_ops_per_sec:" | awk -F: '{print $2}')
    HITS=$(redis-cli INFO stats | grep "keyspace_hits:" | awk -F: '{print $2}')

    # Get network I/O from docker
    DOCKER_STATS=$(docker stats --no-stream --format "{{.NetIO}}" 2f87ebc32945 2>/dev/null | awk '{print $1,$3}')
    NET_IN=$(echo $DOCKER_STATS | awk '{print $1}')
    NET_OUT=$(echo $DOCKER_STATS | awk '{print $2}')

    MEMORY_MB=$((MEMORY / 1024 / 1024))

    echo "$TIMESTAMP,$CPU,$MEMORY_MB,$OPS,$HITS,$NET_IN,$NET_OUT" >> "$OUTPUT_FILE"

    # Print progress every 10 seconds
    if [ $((i % 10)) -eq 0 ]; then
        echo "[$i/90] Memory: ${MEMORY_MB}MB, Ops/sec: $OPS"
    fi

    sleep 1
done

echo "✅ Monitoring complete. Results in $OUTPUT_FILE"
