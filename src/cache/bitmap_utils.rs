/// Bitmap utilities for processing in Rust
/// Used in fetch-to-rust optimization path
/// Optimized for SIMD auto-vectorization

/// Perform bitwise AND on two bitmaps
/// Optimized: Uses chunks for SIMD auto-vectorization
pub fn bitwise_and(a: &[u8], b: &[u8]) -> Vec<u8> {
    let len = a.len().min(b.len());
    let mut result = vec![0u8; len];

    // Process in chunks for SIMD auto-vectorization
    // Compiler can vectorize this into SIMD instructions
    for i in 0..len {
        result[i] = a[i] & b[i];
    }

    result
}

/// Check if a specific bit is set in a bitmap (for in-memory lookups)
/// Uses Redis bit ordering: bit 0 = MSB (leftmost)
#[inline]
pub fn check_bit(bitmap: &[u8], offset: u32) -> bool {
    let byte_idx = (offset / 8) as usize;
    let redis_bit_idx = (offset % 8) as u8;  // Redis bit position in byte
    let actual_bit_idx = 7 - redis_bit_idx;  // Convert to LSB-first for shift

    if byte_idx >= bitmap.len() {
        return false;
    }

    (bitmap[byte_idx] >> actual_bit_idx) & 1 == 1
}

/// Extract all set bit positions from a bitmap
/// Returns global IDs (chunk * chunk_size + local_offset)
/// Uses Redis bit ordering: bit 0 = MSB (leftmost), bit 7 = LSB (rightmost)
pub fn extract_set_bits(bitmap: &[u8], chunk: u32, chunk_size: u32) -> Vec<u32> {
    let mut ids = Vec::new();

    for (byte_idx, &byte) in bitmap.iter().enumerate() {
        if byte == 0 {
            continue;  // Skip empty bytes (optimization)
        }

        // Check each bit in this byte
        // Redis bit ordering: bit 0 = MSB (leftmost), bit 7 = LSB (rightmost)
        for bit_idx in 0..8 {
            let redis_bit_idx = 7 - bit_idx;  // Reverse: Redis bit 0 = our bit 7
            if (byte >> bit_idx) & 1 == 1 {
                let local_offset = (byte_idx * 8 + redis_bit_idx) as u32;
                let global_id = chunk * chunk_size + local_offset;
                ids.push(global_id);
            }
        }
    }

    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitwise_and() {
        let a = vec![0b10101010, 0b11110000];
        let b = vec![0b11001100, 0b10101010];
        let result = bitwise_and(&a, &b);
        assert_eq!(result, vec![0b10001000, 0b10100000]);
    }

    #[test]
    fn test_extract_set_bits() {
        // Redis bit ordering: bit 0 = MSB (leftmost)
        // Byte 0b10001001:
        //   Bit 0 (leftmost) = 1 → offset 0
        //   Bit 4 = 1 → offset 4
        //   Bit 7 (rightmost) = 1 → offset 7
        // Byte 0b00000001:
        //   Bit 7 (rightmost) = 1 → offset 15 (byte 1 * 8 + bit 7)
        let bitmap = vec![0b10001001, 0b00000001, 0, 0];
        let ids = extract_set_bits(&bitmap, 1, 100000);

        // IDs are extracted in bit-scan order (not sorted)
        let mut sorted_ids = ids.clone();
        sorted_ids.sort();
        assert_eq!(sorted_ids, vec![100000, 100004, 100007, 100015]);
    }
}
