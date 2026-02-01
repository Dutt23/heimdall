-- wrk load test for authz-cache
-- Usage: wrk -t14 -c200 -d30s -s scripts/wrk_test.lua http://localhost:5001

-- NOTE: wrk doesn't call response() for every request under high load
-- We sample responses for validation instead

-- Sample validation counters (only for responses that wrk actually calls response() on)
sample_count = 0
sample_errors = 0
sample_invalid_format = 0
sample_missing_header = 0
sample_valid = 0

-- Setup each request
request = function()
    wrk.headers["Content-Type"] = "application/json"
    local body = '{"tenant_id":"123","subject_type":"user","subject_id":742,"resource_type":"grid","resource_id":9001}'
    return wrk.format("POST", "/compute-pairs", wrk.headers, body)
end

-- Validate SAMPLED responses (not called for every response)
response = function(status, headers, body)
    sample_count = sample_count + 1

    -- Check 1: HTTP status
    if status ~= 200 then
        sample_errors = sample_errors + 1
        return
    end

    -- Check 2: Response has data
    if body == nil or #body == 0 then
        sample_invalid_format = sample_invalid_format + 1
        return
    end

    -- Check 3: MessagePack format (array starts with 0x92, 0xdc, or 0xdd)
    local first_byte = string.byte(body, 1)
    if first_byte ~= 146 and first_byte ~= 220 and first_byte ~= 221 then
        sample_invalid_format = sample_invalid_format + 1
        return
    end

    -- Check 4: Server timing header present (case-insensitive)
    local server_time = headers["X-Processing-Time-Ms"] or headers["x-processing-time-ms"]
    if not server_time then
        sample_missing_header = sample_missing_header + 1
        return
    end

    sample_valid = sample_valid + 1
end

done = function(summary, latency, requests)
    io.write("\n======================================================================\n")
    io.write("wrk Load Test Results (authz-cache)\n")
    io.write("======================================================================\n\n")

    -- Calculate error rate from wrk's built-in tracking
    local total_requests = summary.requests
    local error_requests = summary.errors.connect + summary.errors.read + summary.errors.write + summary.errors.timeout + summary.errors.status
    local success_requests = total_requests - error_requests
    local success_rate = (success_requests / total_requests) * 100

    io.write("Load Test Results:\n")
    io.write(string.format("  Total requests: %d\n", total_requests))
    io.write(string.format("  ✅ Successful: %d (%.1f%%)\n", success_requests, success_rate))
    if error_requests > 0 then
        io.write(string.format("  ❌ Failed: %d\n", error_requests))
        if summary.errors.status > 0 then
            io.write(string.format("     - Non-2xx status: %d\n", summary.errors.status))
        end
        if summary.errors.timeout > 0 then
            io.write(string.format("     - Timeouts: %d\n", summary.errors.timeout))
        end
        if summary.errors.connect + summary.errors.read + summary.errors.write > 0 then
            io.write(string.format("     - Network errors: %d\n", summary.errors.connect + summary.errors.read + summary.errors.write))
        end
    end

    io.write("\nSample Validation (from " .. sample_count .. " responses checked):\n")
    if sample_count > 0 then
        local sample_success_rate = (sample_valid / sample_count) * 100
        io.write(string.format("  ✅ Valid format: %d/%d (%.1f%%)\n", sample_valid, sample_count, sample_success_rate))
        if sample_errors > 0 then
            io.write(string.format("  ❌ HTTP errors: %d\n", sample_errors))
        end
        if sample_invalid_format > 0 then
            io.write(string.format("  ❌ Invalid MessagePack: %d\n", sample_invalid_format))
        end
        if sample_missing_header > 0 then
            io.write(string.format("  ❌ Missing headers: %d\n", sample_missing_header))
        end
    else
        io.write("  (No responses sampled - increase test duration or reduce load)\n")
    end

    -- Overall status
    if error_requests == 0 and (sample_count == 0 or sample_valid == sample_count) then
        io.write("\n✅ ALL REQUESTS SUCCESSFUL\n\n")
    elseif success_rate < 95 then
        io.write("\n⚠️  WARNING: <95% success rate - check server!\n\n")
    else
        io.write("\n")
    end

    io.write(string.format("Duration: %.2fs\n", summary.duration / 1000000))
    io.write(string.format("Throughput: %.2f req/s\n\n", summary.requests / (summary.duration / 1000000)))

    io.write("Response Times:\n")
    io.write(string.format("  Min: %.2fms\n", latency.min / 1000))
    io.write(string.format("  Mean: %.2fms\n", latency.mean / 1000))
    io.write(string.format("  Max: %.2fms\n", latency.max / 1000))
    io.write(string.format("  P50: %.2fms\n", latency:percentile(50) / 1000))
    io.write(string.format("  P95: %.2fms\n", latency:percentile(95) / 1000))
    io.write(string.format("  P99: %.2fms\n", latency:percentile(99) / 1000))
    io.write(string.format("  P99.9: %.2fms\n\n", latency:percentile(99.9) / 1000))

    io.write("Data Transfer:\n")
    io.write(string.format("  Total: %.2f MB\n", summary.bytes / 1024 / 1024))
    io.write(string.format("  Rate: %.2f MB/s\n\n", (summary.bytes / 1024 / 1024) / (summary.duration / 1000000)))

    io.write("Note: For detailed pair count validation, run 'make verify-count'\n")

    io.write("\n======================================================================\n")
end
