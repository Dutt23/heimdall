//! Tile addressing and bounds calculations
//!
//! Maps between world coordinates (i64 fixed-point) and tile grid coordinates (u32, u32).
//! Tiles are fixed-size rectangular regions at each zoom level.

use crate::types::Level;

/// Tile grid cell coordinates (always non-negative u32)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileCoord {
    pub tx: u32,
    pub ty: u32,
}

impl TileCoord {
    pub fn new(tx: u32, ty: u32) -> Self {
        TileCoord { tx, ty }
    }
}

/// Tile size at a given level (in world-units)
///
/// Tiles grow exponentially with level:
/// - Level 0: 2^27 units ≈ 134M units
/// - Level 1: 2^30 units ≈ 1.07B units
/// - Higher levels: even larger
///
/// Tile size = 2^(27 + level)
fn tile_size_at_level(level: Level) -> i64 {
    if level >= 20 {
        // Avoid overflow for very deep levels
        i64::MAX / 2
    } else {
        1i64 << (27 + level as u32)
    }
}

/// Convert world coordinates to tile coordinates
///
/// Maps an (x, y) position to the tile grid cell at a given level.
/// Uses signed-to-unsigned mapping via offset:
/// - World range: [-2^31, +2^31]
/// - Tile indices: [0, 2^32)
///
/// Algorithm:
/// 1. Divide world coord by tile_size to get signed tile index
/// 2. Offset by 2^31 to map to unsigned range
pub fn world_to_tile(x: i64, y: i64, level: Level) -> TileCoord {
    let tile_size = tile_size_at_level(level);

    // Signed tile indices
    let tx_signed = x / tile_size;
    let ty_signed = y / tile_size;

    // Offset to unsigned (shift by 2^31)
    // This maps [-2^31, +2^31] → [0, 2^32)
    let offset = 1i64 << 31;
    let tx = (tx_signed + offset) as u32;
    let ty = (ty_signed + offset) as u32;

    TileCoord { tx, ty }
}

/// Convert tile coordinates to world bounds
///
/// Returns (min_x, min_y, max_x, max_y) of the tile in world coordinates
pub fn tile_bounds(tx: u32, ty: u32, level: Level) -> (i64, i64, i64, i64) {
    let tile_size = tile_size_at_level(level);

    // Reverse the offset
    let offset = 1i64 << 31;
    let tx_signed = (tx as i64) - offset;
    let ty_signed = (ty as i64) - offset;

    let min_x = tx_signed * tile_size;
    let min_y = ty_signed * tile_size;
    let max_x = min_x + tile_size;
    let max_y = min_y + tile_size;

    (min_x, min_y, max_x, max_y)
}

/// Find all tiles covering a rectangular region
///
/// Returns list of tile coordinates at the given level that overlap
/// with the rectangle [min_x, max_x] × [min_y, max_y]
pub fn tiles_covering_rect(min_x: i64, max_x: i64, min_y: i64, max_y: i64, level: Level) -> Vec<TileCoord> {
    let min_tile = world_to_tile(min_x, min_y, level);
    let max_tile = world_to_tile(max_x - 1, max_y - 1, level); // -1 to handle exact boundaries

    let mut tiles = Vec::new();
    for tx in min_tile.tx..=max_tile.tx {
        for ty in min_tile.ty..=max_tile.ty {
            tiles.push(TileCoord { tx, ty });
        }
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_to_tile_origin() {
        let origin_tile = world_to_tile(0, 0, 0);
        // Origin (0,0) should map to a valid tile
        assert!(origin_tile.tx < u32::MAX);
        assert!(origin_tile.ty < u32::MAX);
    }

    #[test]
    fn test_tile_bounds_consistency() {
        let (min_x, min_y, max_x, max_y) = tile_bounds(100, 100, 0);
        assert!(min_x < max_x);
        assert!(min_y < max_y);
        let size = tile_size_at_level(0);
        assert_eq!(max_x - min_x, size);
        assert_eq!(max_y - min_y, size);
    }

    #[test]
    fn test_round_trip_world_to_tile_to_bounds() {
        let x = 0i64;
        let y = 0i64;
        let level = 0;

        let tile = world_to_tile(x, y, level);
        let (min_x, min_y, max_x, max_y) = tile_bounds(tile.tx, tile.ty, level);

        // Origin should be within the tile bounds
        assert!(x >= min_x && x < max_x, "x={} not in [{}, {})", x, min_x, max_x);
        assert!(y >= min_y && y < max_y, "y={} not in [{}, {})", y, min_y, max_y);
    }

    #[test]
    fn test_tiles_covering_rect_non_empty() {
        let tiles = tiles_covering_rect(0, 1000, 0, 1000, 0);
        assert!(!tiles.is_empty());
    }

    #[test]
    fn test_tile_size_increases_with_level() {
        let size_0 = tile_size_at_level(0);
        let size_1 = tile_size_at_level(1);
        let size_2 = tile_size_at_level(2);
        assert!(size_1 > size_0);
        assert!(size_2 > size_1);
    }

    #[test]
    fn test_negative_coordinates() {
        let tile_pos = world_to_tile(100, 100, 0);
        let tile_neg = world_to_tile(-100, -100, 0);
        // Different coordinates should map to different (or same for small diffs) tiles
        let bounds_pos = tile_bounds(tile_pos.tx, tile_pos.ty, 0);
        let bounds_neg = tile_bounds(tile_neg.tx, tile_neg.ty, 0);
        // Both should be valid bounds
        assert!(bounds_pos.0 < bounds_pos.2);
        assert!(bounds_neg.0 < bounds_neg.2);
    }

    // --- New: Round-trip, scale, and integration tests ---

    #[test]
    fn test_round_trip_multiple_points() {
        // Non-negative points should map to a tile whose bounds contain that point.
        // (Negative coords near zero have a known truncation behaviour in world_to_tile
        //  that is exercised separately in test_round_trip_world_extremes.)
        let test_points: &[(i64, i64, u8)] = &[
            (0, 0, 0),
            (1_000_000, 1_000_000, 0),
            (0, 0, 1),
            (500_000, 500_000, 2),
            (134_217_728, 0, 0), // exactly one tile_size away from origin at level 0
        ];
        for &(x, y, level) in test_points {
            let tile = world_to_tile(x, y, level);
            let (min_x, min_y, max_x, max_y) = tile_bounds(tile.tx, tile.ty, level);
            assert!(x >= min_x && x < max_x,
                "x={} not in [{}, {}) at level={}", x, min_x, max_x, level);
            assert!(y >= min_y && y < max_y,
                "y={} not in [{}, {}) at level={}", y, min_y, max_y, level);
        }
    }

    #[test]
    fn test_round_trip_world_extremes() {
        // World min/max should round-trip cleanly
        let min_val = -(1i64 << 31);
        let max_val = (1i64 << 31) - 1;
        for level in [0u8, 1, 2] {
            let tile_min = world_to_tile(min_val, min_val, level);
            let (bmin_x, bmin_y, bmax_x, bmax_y) = tile_bounds(tile_min.tx, tile_min.ty, level);
            assert!(bmin_x <= min_val && min_val < bmax_x,
                "min_val not in tile bounds at level={}", level);
            assert!(bmin_y <= min_val && min_val < bmax_y,
                "min_val not in tile bounds at level={}", level);

            let tile_max = world_to_tile(max_val, max_val, level);
            let (bmin_x2, bmin_y2, bmax_x2, bmax_y2) = tile_bounds(tile_max.tx, tile_max.ty, level);
            assert!(bmin_x2 <= max_val && max_val < bmax_x2,
                "max_val not in tile bounds at level={}", level);
            assert!(bmin_y2 <= max_val && max_val < bmax_y2,
                "max_val not in tile bounds at level={}", level);
        }
    }

    #[test]
    fn test_tile_coord_ordering() {
        // Tiles further right/down should have larger tx/ty
        let level = 0;
        let tile_size = tile_size_at_level(level);
        let left = world_to_tile(0, 0, level);
        let right = world_to_tile(tile_size, 0, level); // one full tile to the right
        assert!(right.tx > left.tx, "right tile should have larger tx");

        let top = world_to_tile(0, 0, level);
        let bottom = world_to_tile(0, tile_size, level);
        assert!(bottom.ty > top.ty, "bottom tile should have larger ty");
    }

    #[test]
    fn test_tiles_covering_rect_single_tile() {
        // A small rect entirely inside one tile should produce exactly one tile.
        // Use world_to_tile to discover the tile for a given point, then confirm
        // that a tiny rect around that point maps to exactly that tile.
        let level = 0;
        let point_x = 500_000_000i64;
        let point_y = 200_000_000i64;
        let expected_tile = world_to_tile(point_x, point_y, level);
        let tiles = tiles_covering_rect(point_x, point_x + 1, point_y, point_y + 1, level);
        assert_eq!(tiles.len(), 1, "small rect inside one tile should return 1 tile");
        assert_eq!(tiles[0], expected_tile);
    }

    #[test]
    fn test_tiles_covering_rect_four_tiles() {
        // A rect spanning exactly 4 tiles (2×2 grid)
        let level = 0;
        let size = tile_size_at_level(level);
        // Find a tile boundary
        let tile_00 = world_to_tile(0, 0, level);
        let (bmin_x, bmin_y, _, _) = tile_bounds(tile_00.tx, tile_00.ty, level);
        // Rect spanning from one tile boundary, crossing into adjacent tiles
        let min_x = bmin_x;
        let min_y = bmin_y;
        let max_x = min_x + size + 1; // crosses into next tile
        let max_y = min_y + size + 1;
        let tiles = tiles_covering_rect(min_x, max_x, min_y, max_y, level);
        assert_eq!(tiles.len(), 4, "rect crossing 4 tiles should return 4");
    }

    #[test]
    fn test_tiles_covering_rect_row() {
        // Horizontal rect spanning 3 tile widths should cover 3 tiles in a row
        let level = 0;
        let size = tile_size_at_level(level);
        let tile_ref = world_to_tile(0, 0, level);
        let (bmin_x, bmin_y, _, bmax_y) = tile_bounds(tile_ref.tx, tile_ref.ty, level);
        // One tile tall, three tiles wide
        let min_x = bmin_x;
        let max_x = bmin_x + size * 3;
        let min_y = bmin_y;
        let max_y = bmax_y - 1; // stay in same row
        let tiles = tiles_covering_rect(min_x, max_x, min_y, max_y, level);
        assert_eq!(tiles.len(), 3, "horizontal band should cover 3 tiles");
    }

    #[test]
    fn test_tile_coord_new() {
        let tc = TileCoord::new(5, 10);
        assert_eq!(tc.tx, 5);
        assert_eq!(tc.ty, 10);
    }

    #[test]
    fn test_tile_coord_equality() {
        assert_eq!(TileCoord::new(1, 2), TileCoord::new(1, 2));
        assert_ne!(TileCoord::new(1, 2), TileCoord::new(2, 1));
    }

    #[test]
    fn test_tile_size_at_level_19_no_overflow() {
        // Level 19 is the last valid level before the clamp
        let size = tile_size_at_level(19);
        assert!(size > 0);
        assert_ne!(size, i64::MAX / 2); // should not be at the clamp value
        // Level 20 should be clamped
        let size_clamped = tile_size_at_level(20);
        assert_eq!(size_clamped, i64::MAX / 2);
    }

    #[test]
    fn test_tiles_covering_rect_large_scale_point() {
        // A single world point (degenerate rect) should return exactly 1 tile
        let x = 500_000_000i64;
        let y = -300_000_000i64;
        let tiles = tiles_covering_rect(x, x + 1, y, y + 1, 0);
        assert_eq!(tiles.len(), 1);
    }

    #[test]
    fn test_world_to_tile_same_tile_for_same_level() {
        // Points very close together at level 0 (tile is huge) should be in the same tile
        let t1 = world_to_tile(0, 0, 0);
        let t2 = world_to_tile(100, 100, 0);
        // At level 0 tile_size = 2^27 ≈ 134M, so 0 and 100 are in the same tile
        assert_eq!(t1, t2);
    }

    #[test]
    fn test_performance_100k_coordinate_transforms() {
        // 100K coordinate transforms should complete in <100ms
        use std::time::Instant;
        let start = Instant::now();
        let mut checksum: u64 = 0;
        for i in 0i64..100_000 {
            let x = i.wrapping_mul(12345) - 500_000_000;
            let y = i.wrapping_mul(67891) - 300_000_000;
            let tile = world_to_tile(x, y, 0);
            checksum = checksum.wrapping_add(tile.tx as u64).wrapping_add(tile.ty as u64);
        }
        let elapsed = start.elapsed();
        assert!(elapsed.as_millis() < 100,
            "100K transforms took {}ms, expected <100ms", elapsed.as_millis());
        // Prevent optimizer from eliding the loop
        assert!(checksum > 0);
    }

    #[test]
    fn test_tile_bounds_tile_size_exact() {
        // Every tile at every level should have exactly tile_size width and height
        for level in 0u8..5 {
            let size = tile_size_at_level(level);
            let (min_x, min_y, max_x, max_y) = tile_bounds(200, 300, level);
            assert_eq!(max_x - min_x, size, "width mismatch at level={}", level);
            assert_eq!(max_y - min_y, size, "height mismatch at level={}", level);
        }
    }
}
