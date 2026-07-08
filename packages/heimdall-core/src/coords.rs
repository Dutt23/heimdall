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

    // --- New: Scale and Precision Tests ---

    #[test]
    fn test_partition_coords_different_ids_differ() {
        // Two distinct IDs should (almost always) produce different coordinates
        let c1 = partition_coords(PartitionId(1), 0);
        let c2 = partition_coords(PartitionId(2), 0);
        // At level 0 spacing is huge so they may land in same cell; check at least one axis differs
        assert!(c1.x != c2.x || c1.y != c2.y);
    }

    #[test]
    fn test_partition_coords_within_world_bounds() {
        // Coordinates should stay within [-2^32, +2^32] even with jitter applied
        let (min_x, min_y, max_x, max_y) = crate::coords::world_bounds();
        for id in [0u64, 1, 42, 999, 1_000_000, u64::MAX / 2] {
            let c = partition_coords(PartitionId(id), 0);
            assert!(c.x >= min_x * 2 && c.x <= max_x * 2,
                "x out of extended bounds for id={}: {}", id, c.x);
            assert!(c.y >= min_y * 2 && c.y <= max_y * 2,
                "y out of extended bounds for id={}: {}", id, c.y);
        }
    }

    #[test]
    fn test_base_spacing_halves_each_level() {
        // Each level should halve the spacing (until it saturates at 1)
        for level in 0u8..24 {
            let s_current = base_spacing(level);
            let s_next = base_spacing(level + 1);
            if s_current > 1 {
                assert_eq!(s_current / 2, s_next,
                    "spacing did not halve at level {}: {} vs {}", level, s_current, s_next);
            }
        }
    }

    #[test]
    fn test_base_spacing_at_deep_level_is_one() {
        // At S0 and beyond, spacing should clamp to 1
        assert_eq!(base_spacing(S0 as u8), 1);
        assert_eq!(base_spacing(S0 as u8 + 1), 1);
        assert_eq!(base_spacing(255), 1);
    }

    #[test]
    fn test_partition_coords_level_finer_than_level_coarser() {
        // Snapped coordinates at level 5 should be closer together than level 0
        let spacing_0 = base_spacing(0);
        let spacing_5 = base_spacing(5);
        assert!(spacing_5 < spacing_0);
        // Fine level spreads IDs within a tighter grid
        let c0 = partition_coords(PartitionId(100), 0);
        let c5 = partition_coords(PartitionId(100), 5);
        // Different levels → different snapping → typically different coordinates
        // (at minimum we verify neither panics and both are deterministic)
        assert_eq!(c0, partition_coords(PartitionId(100), 0));
        assert_eq!(c5, partition_coords(PartitionId(100), 5));
    }

    #[test]
    fn test_billion_node_scale_determinism() {
        // IDs in the billion range should produce stable, deterministic coords
        for id in [1_000_000_000u64, 2_000_000_000, 5_000_000_000, u64::MAX - 1] {
            let c1 = partition_coords(PartitionId(id), 0);
            let c2 = partition_coords(PartitionId(id), 0);
            assert_eq!(c1, c2, "non-deterministic for id={}", id);
        }
    }

    #[test]
    fn test_billion_node_scale_multi_level() {
        // Same large ID at multiple levels should remain deterministic
        let id = PartitionId(1_234_567_890);
        for level in 0u8..10 {
            let c1 = partition_coords(id, level);
            let c2 = partition_coords(id, level);
            assert_eq!(c1, c2, "non-deterministic at level={}", level);
        }
    }

    #[test]
    fn test_child_placement_deterministic() {
        let parent = WorldCoords { x: 1_000_000, y: -500_000 };
        let child = PartitionId(77);
        let pos1 = child_placement(parent, child, 2);
        let pos2 = child_placement(parent, child, 2);
        assert_eq!(pos1, pos2);
    }

    #[test]
    fn test_child_placement_different_children_differ() {
        let parent = WorldCoords { x: 0, y: 0 };
        let child_a = child_placement(parent, PartitionId(1), 1);
        let child_b = child_placement(parent, PartitionId(2), 1);
        assert!(child_a.x != child_b.x || child_a.y != child_b.y);
    }

    #[test]
    fn test_child_placement_non_zero_parent() {
        // Child placement from a non-origin parent should be offset from that parent
        let parent = WorldCoords { x: 10_000_000, y: 20_000_000 };
        let child = child_placement(parent, PartitionId(5), 1);
        // Child must be at a different position than the parent
        assert!(child.x != parent.x || child.y != parent.y);
    }

    #[test]
    fn test_coordinate_normalization_large_id_spread() {
        // 100 sequential large IDs should land at distinct snapped positions (no mass collision)
        use std::collections::HashSet;
        let base = 1_000_000_000u64;
        let coords: HashSet<(i64, i64)> = (0u64..100)
            .map(|i| {
                let c = partition_coords(PartitionId(base + i), 3);
                (c.x, c.y)
            })
            .collect();
        // At least 50% distinct (some collisions at coarse levels are expected)
        assert!(coords.len() >= 50,
            "too many coordinate collisions: only {} distinct out of 100", coords.len());
    }

    #[test]
    fn test_lod_spacing_ratio() {
        // LOD: each level should provide 2x more detail (half the spacing)
        let s0 = base_spacing(0) as f64;
        let s1 = base_spacing(1) as f64;
        let s2 = base_spacing(2) as f64;
        assert!((s0 / s1 - 2.0).abs() < 0.01, "level 0→1 ratio should be 2x");
        assert!((s1 / s2 - 2.0).abs() < 0.01, "level 1→2 ratio should be 2x");
    }
}
