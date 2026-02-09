//! Tile addressing and bounds calculations
//!
//! Maps between world coordinates and tile grid at different zoom levels

use crate::types::Level;

/// Tile grid cell coordinates
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileCoord {
    pub tx: u32,
    pub ty: u32,
}

impl TileCoord {
    pub fn new(tx: u32, ty: u32) -> Self {
        TileCoord { tx, ty }
    }
}

/// Convert world coordinates to tile coordinates at a given level
///
/// Args:
/// - x, y: world coordinates (i64 fixed-point)
/// - level: tile level (0 = coarse, higher = fine)
///
/// Returns: (tile_x, tile_y)
pub fn world_to_tile(x: i64, y: i64, level: Level) -> TileCoord {
    let tile_size = tile_size_at_level(level);
    let tx = ((x / tile_size) as u32).wrapping_add(1u32 << (31 - level as u32));
    let ty = ((y / tile_size) as u32).wrapping_add(1u32 << (31 - level as u32));
    TileCoord { tx, ty }
}

/// Get bounds of a tile in world coordinates
pub fn tile_bounds(tx: u32, ty: u32, level: Level) -> (i64, i64, i64, i64) {
    let tile_size = tile_size_at_level(level);
    let offset = 1i64 << (31 - level as u32);

    let min_x = ((tx as i64 - offset) * tile_size);
    let max_x = min_x + tile_size;
    let min_y = ((ty as i64 - offset) * tile_size);
    let max_y = min_y + tile_size;

    (min_x, min_y, max_x, max_y)
}

/// Find all tiles covering a rectangular region
pub fn tiles_covering_rect(min_x: i64, max_x: i64, min_y: i64, max_y: i64, level: Level) -> Vec<TileCoord> {
    let mut tiles = Vec::new();

    let min_tile = world_to_tile(min_x, min_y, level);
    let max_tile = world_to_tile(max_x, max_y, level);

    for tx in min_tile.tx..=max_tile.tx {
        for ty in min_tile.ty..=max_tile.ty {
            tiles.push(TileCoord { tx, ty });
        }
    }

    tiles
}

/// Tile size in world microunits at a given level
fn tile_size_at_level(level: Level) -> i64 {
    // Base tile size: ~2M units
    // Each level increases by 10x
    let base = 2_000_000i64;
    base * (10i64.pow(level as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_to_tile_identity() {
        let coord = world_to_tile(0, 0, 0);
        assert_ne!(coord.tx, 0); // Should not be at origin due to offset
    }

    #[test]
    fn test_tile_bounds_consistency() {
        let (min_x, min_y, max_x, max_y) = tile_bounds(100, 100, 0);
        assert!(min_x < max_x);
        assert!(min_y < max_y);
    }
}
