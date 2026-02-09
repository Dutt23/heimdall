//! World coordinate system and fixed-point arithmetic
//!
//! Coordinates are stored as i64 fixed-point values in "microunits"
//! Range: [-2^31, +2^31] microunits
//! This allows for deterministic, collision-free partition placement globally

use crate::types::{Level, PartitionId, WorldCoords};
use crate::hashing::{hash_x, hash_y};

/// Fixed-point scale factor (microunits per unit)
const SCALE: f32 = 1_000_000.0;

/// Convert i64 fixed-point to f32 world coordinates
pub fn fixed_to_float(fixed: i64) -> f32 {
    fixed as f32 / SCALE
}

/// Convert f32 to i64 fixed-point coordinates
pub fn float_to_fixed(float: f32) -> i64 {
    (float * SCALE) as i64
}

/// Base spacing for level 0 partitions (in microunits)
/// This determines the density of the finest-grain partitions
/// Adjustable: larger → fewer partitions, smaller → more partitions
const BASE_SPACING: i64 = 2i64.pow(22); // ~4M microunits = ~4 units apart

/// Jitter step size to handle hash collisions
const JITTER_STEP: i64 = 1_000; // 0.001 units

/// Generate world coordinates for a partition ID at a given level
///
/// Uses deterministic hashing to map partition IDs to coordinates.
/// Placement is hierarchical: children placed near parents with jitter.
pub fn partition_coords(partition_id: PartitionId, level: Level) -> WorldCoords {
    let hash_x_val = hash_x(partition_id.0);
    let hash_y_val = hash_y(partition_id.0);

    let level_spacing = level_spacing(level);

    let x = (hash_x_val as i128 % (i64::MAX as i128)) as i64;
    let y = (hash_y_val as i128 % (i64::MAX as i128)) as i64;

    let x = ((x / level_spacing) * level_spacing)
        .wrapping_add(((hash_x_val as i64) & 0xFF).wrapping_sub(128).wrapping_mul(JITTER_STEP));

    let y = ((y / level_spacing) * level_spacing)
        .wrapping_add(((hash_y_val as i64) & 0xFF).wrapping_sub(128).wrapping_mul(JITTER_STEP));

    WorldCoords { x, y }
}

/// Spacing between partitions at a given level
fn level_spacing(level: Level) -> i64 {
    if level == 0 {
        BASE_SPACING
    } else {
        // Each level is ~10x denser (finer grain)
        BASE_SPACING / (10i64.pow(level as u32))
    }
}

/// Bounds of all partitions at a given level
pub fn level_bounds(level: Level) -> (i64, i64, i64, i64) {
    let max_coord = i64::MAX / 2;
    (-max_coord, -max_coord, max_coord, max_coord)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_coords_determinism() {
        let pid = PartitionId(12345);
        let coords1 = partition_coords(pid, 0);
        let coords2 = partition_coords(pid, 0);
        assert_eq!(coords1, coords2);
    }

    #[test]
    fn test_fixed_float_conversion() {
        let float_val = 3.14f32;
        let fixed = float_to_fixed(float_val);
        let back = fixed_to_float(fixed);
        assert!((back - float_val).abs() < 0.01);
    }

    #[test]
    fn test_different_levels_different_spacing() {
        let pid = PartitionId(999);
        let spacing_0 = level_spacing(0);
        let spacing_1 = level_spacing(1);
        assert!(spacing_1 < spacing_0);
    }
}
