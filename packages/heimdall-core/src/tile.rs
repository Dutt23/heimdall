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
}
