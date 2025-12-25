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
#[inline]
pub fn check_bit(bitmap: &[u8], offset: u32) -> bool {
    let byte_idx = (offset / 8) as usize;
    let bit_idx = (offset % 8) as u8;

    if byte_idx >= bitmap.len() {
        return false;
    }

    (bitmap[byte_idx] >> bit_idx) & 1 == 1
}

/// Extract all set bit positions from a bitmap
/// Returns global IDs (chunk * chunk_size + local_offset)
pub fn extract_set_bits(bitmap: &[u8], chunk: u32, chunk_size: u32) -> Vec<u32> {
    let mut ids = Vec::new();

    for (byte_idx, &byte) in bitmap.iter().enumerate() {
        if byte == 0 {
            continue;  // Skip empty bytes (optimization)
        }

        // Check each bit in this byte
        for bit_idx in 0..8 {
            if (byte >> bit_idx) & 1 == 1 {
                let local_offset = (byte_idx * 8 + bit_idx) as u32;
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
        // Bitmap with bits 0, 3, 7, 8 set in chunk 1
        let bitmap = vec![0b10001001, 0b00000001, 0, 0];  // bits 0,3,7,8
        let ids = extract_set_bits(&bitmap, 1, 100000);

        // Chunk 1 offset 0 → 100000
        // Chunk 1 offset 3 → 100003
        // Chunk 1 offset 7 → 100007
        // Chunk 1 offset 8 → 100008
        assert_eq!(ids, vec![100000, 100003, 100007, 100008]);
    }
}
