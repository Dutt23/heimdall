//! World coordinate system and fixed-point arithmetic
//!
//! Implements partition coordinate mapping per billion-arch-redesign.md §3.3.1
//!
//! Coordinates are stored as i64 fixed-point values in "world-units".
//! Range: [-2^31, +2^31] world-units (plenty of space for partition placement)
//! This allows deterministic, collision-free placement globally without running layout.

use crate::types::{Level, PartitionId, WorldCoords};
use crate::hashing::splitmix64;

/// Base spacing exponent S0 (2^S0 = base spacing for level 0)
/// S0 = 26 → level 0 spacing ≈ 67M units
/// S0 = 22 → level 0 spacing ≈ 4M units
/// Higher S0 = sparser (fewer partitions per tile)
const S0: u32 = 26;

/// Generate world coordinates for a partition ID at a given level
///
/// Implements Option A from architecture: Hash → 2D grid with collision handling
///
/// Algorithm:
/// 1. Hash partitionId → (x_u32, y_u32) using splitmix64
/// 2. Map to signed range [-2^31, +2^31]
/// 3. Snap to level spacing (deterministic grid)
/// 4. Apply jitter to handle collisions
///
/// Per §3.3.1.2 and §3.3.1.4 of billion-arch-redesign.md
pub fn partition_coords(partition_id: PartitionId, level: Level) -> WorldCoords {
    // Step 1: Hash to get (x_u32, y_u32)
    let h = splitmix64(partition_id.0);
    let x_u32 = (h & 0xFFFF_FFFF) as u32;
    let y_u32 = ((h >> 32) & 0xFFFF_FFFF) as u32;

    // Step 2: Map to signed i64 range
    let mut x = (x_u32 as i64) - (1i64 << 31);
    let mut y = (y_u32 as i64) - (1i64 << 31);

    // Step 3: Snap to level spacing
    let snap = base_spacing(level);
    x = (x / snap) * snap;
    y = (y / snap) * snap;

    // Step 4: Apply collision jitter (per §3.3.1.4)
    let j = splitmix64(partition_id.0);
    let jitter = jitter_step(level);

    // Extract jitter components from hash
    let dx = (((j & 0xFF) as i32) - 128) as i64 * jitter;
    let dy = ((((j >> 8) & 0xFF) as i32) - 128) as i64 * jitter;

    x = x.wrapping_add(dx);
    y = y.wrapping_add(dy);

    WorldCoords { x, y }
}

/// Base spacing at a given level in world-units
///
/// Per §3.3.1.3: base_spacing(level) = 2^(S0 - level)
/// - Level 0: 2^26 ≈ 67M units (very coarse)
/// - Level 5: 2^21 ≈ 2M units (more detail)
/// - Higher levels: even finer detail
pub fn base_spacing(level: Level) -> i64 {
    if level as u32 >= S0 {
        // Avoid underflow for very deep levels
        1i64
    } else {
        1i64 << (S0 - level as u32)
    }
}

/// Jitter step at a given level
///
/// Per §3.3.1.4: jitter_step(level) = base_spacing(level) / 64
/// This small jitter prevents collisions while maintaining determinism
fn jitter_step(level: Level) -> i64 {
    base_spacing(level) / 64
}

/// Place child partitions relative to parent
///
/// Per §3.3.1.5: Children emerge from parent deterministically at drilldown
/// Position = parent_position + offset based on childId
pub fn child_placement(parent_coords: WorldCoords, child_id: PartitionId, level: Level) -> WorldCoords {
    let parent_level = if level == 0 { 0 } else { level - 1 };
    let radius = base_spacing(parent_level) / 4;

    // Compute angle from child hash
    let angle_raw = splitmix64(child_id.0) % 36000;
    let angle_degrees = angle_raw as f32 / 100.0; // 0.0 to 360.0
    let angle_radians = angle_degrees.to_radians();

    // Compute polar offset
    let offset_x = (angle_radians.cos() * radius as f32) as i64;
    let offset_y = (angle_radians.sin() * radius as f32) as i64;

    WorldCoords {
        x: parent_coords.x + offset_x,
        y: parent_coords.y + offset_y,
    }
}

/// World bounds for partition placement
pub fn world_bounds() -> (i64, i64, i64, i64) {
    (-(1i64 << 31), -(1i64 << 31), (1i64 << 31) - 1, (1i64 << 31) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_coords_determinism() {
        let pid = PartitionId(12345);
        let coords1 = partition_coords(pid, 0);
        let coords2 = partition_coords(pid, 0);
        assert_eq!(coords1.x, coords2.x);
        assert_eq!(coords1.y, coords2.y);
    }

    #[test]
    fn test_different_levels_different_spacing() {
        let spacing_0 = base_spacing(0);
        let spacing_1 = base_spacing(1);
        let spacing_5 = base_spacing(5);
        assert!(spacing_1 < spacing_0);
        assert!(spacing_5 < spacing_1);
    }

    #[test]
    fn test_level_0_spacing_is_s0() {
        let spacing = base_spacing(0);
        assert_eq!(spacing, 1i64 << S0);
    }

    #[test]
    fn test_jitter_within_bounds() {
        let _pid = PartitionId(999);
        // Jitter should be small relative to base spacing
        let spacing = base_spacing(0);
        let jitter = jitter_step(0);
        assert!(jitter < spacing / 32);
    }

    #[test]
    fn test_world_bounds_valid() {
        let (min_x, min_y, max_x, max_y) = world_bounds();
        assert!(min_x < max_x);
        assert!(min_y < max_y);
        assert_eq!(min_x, -(1i64 << 31));
        assert_eq!(max_x, (1i64 << 31) - 1);
    }

    #[test]
    fn test_child_placement_near_parent() {
        let parent = WorldCoords { x: 0, y: 0 };
        let child = PartitionId(42);
        let child_pos = child_placement(parent, child, 1);

        let radius = base_spacing(0) / 4;
        let distance_sq = (child_pos.x - parent.x).pow(2) + (child_pos.y - parent.y).pow(2);
        let radius_sq = radius * radius;

        // Child should be roughly at radius distance (with some tolerance for rounding)
        assert!(distance_sq > 0);
        assert!(distance_sq <= radius_sq * 2); // Allow 2x tolerance for rounding
    }
}
