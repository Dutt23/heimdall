-- wrk test for MASSIVE dataset (300K+ relationships)
-- Uses tenant 999, user 999, grid 999999

sample_count = 0
sample_errors = 0
sample_invalid_format = 0
sample_missing_header = 0
sample_valid = 0

request = function()
    wrk.headers["Content-Type"] = "application/json"
    local body = '{"tenant_id":"999","subject_type":"user","subject_id":999,"resource_type":"grid","resource_id":999999}'
    return wrk.format("POST", "/compute-pairs", wrk.headers, body)
end

response = function(status, headers, body)
    sample_count = sample_count + 1

    if status ~= 200 then
        sample_errors = sample_errors + 1
        return
    end

    if body == nil or #body == 0 then
        sample_invalid_format = sample_invalid_format + 1
        return
    end

    local first_byte = string.byte(body, 1)
    if first_byte ~= 146 and first_byte ~= 220 and first_byte ~= 221 then
        sample_invalid_format = sample_invalid_format + 1
        return
    end

    local server_time = headers["X-Processing-Time-Ms"] or headers["x-processing-time-ms"]
    if not server_time then
        sample_missing_header = sample_missing_header + 1
        return
    end

    sample_valid = sample_valid + 1
end

done = function(summary, latency, requests)
    io.write("\n======================================================================\n")
    io.write("wrk MASSIVE STRESS TEST Results (300K+ relationships)\n")
    io.write("======================================================================\n\n")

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
        io.write("  (No responses sampled)\n")
    end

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
    io.write(string.format("  Total: %.2f GB\n", summary.bytes / 1024 / 1024 / 1024))
    io.write(string.format("  Rate: %.2f GB/s\n\n", (summary.bytes / 1024 / 1024 / 1024) / (summary.duration / 1000000)))

    io.write("Note: Verify pair count with 'make verify-massive'\n")

    io.write("\n======================================================================\n")
end
