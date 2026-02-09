//! Heimdall Core - Partition math, coordinates, and tile addressing
//!
//! This library provides the foundational algorithms for the tile-based exploration plane:
//! - World coordinate system (i64 fixed-point)
//! - Partition ID generation and placement
//! - Tile addressing and bounds calculations

pub mod coords;
pub mod hashing;
pub mod partition;
pub mod tile;
pub mod types;

pub use coords::*;
pub use partition::*;
pub use tile::*;
pub use types::*;
