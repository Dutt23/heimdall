/// Lua scripts for server-side cache operations

/// Get all set bit positions in a bitmap chunk
/// Returns global IDs (chunk * CHUNK_SIZE + offset)
pub const GET_SET_BITS_SCRIPT: &str = r#"
local key = KEYS[1]
local chunk = tonumber(ARGV[1])
local chunk_size = tonumber(ARGV[2])
local result = {}

for offset = 0, chunk_size - 1 do
    local bit = redis.call('GETBIT', key, offset)
    if bit == 1 then
        local global_id = chunk * chunk_size + offset
        table.insert(result, global_id)
    end
end

return result
"#;
