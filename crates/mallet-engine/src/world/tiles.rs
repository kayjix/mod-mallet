//! Tiles: how the cells of a place are cut up for the workers (ADR 0124).
//!
//! A tile owns `size` x `size` cells and reads one more ring of cells
//! around them (the halo). Detecting only reads, so every tile may run at
//! once. The repairs are not scheduled here: they are made place by place
//! outside the engine (see the book of the paths, *The tile engine*).

use super::snapshot::{Cell, PlaceKey};

/// The edge of a tile in cells when nothing else is asked. Measured as the
/// cheapest per cell (seams of 48 to 160 units, building boxes of one or two
/// cells).
pub const DEFAULT_TILE_SIZE: u32 = 4;

/// The smallest and the largest edge a tile may have.
pub const TILE_SIZES: std::ops::RangeInclusive<u32> = 2..=16;

/// The rings of cells a tile reads around the cells it owns.
pub const HALO: i32 = 1;

/// A tile: which place, and its column and row among the tiles.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct TileId {
    /// Where the tile lies.
    pub place: PlaceKey,
    /// Its column.
    pub x: i32,
    /// Its row.
    pub y: i32,
}

/// An edge length held to what is allowed.
#[must_use]
pub fn clamp_size(size: u32) -> u32 {
    size.clamp(*TILE_SIZES.start(), *TILE_SIZES.end())
}

/// The tile of `place` that owns `cell`. An interior cell is a tile of its
/// own.
#[must_use]
pub fn tile_of(place: &PlaceKey, cell: Cell, size: u32) -> TileId {
    if place.is_interior() {
        return TileId {
            place: place.clone(),
            x: 0,
            y: 0,
        };
    }
    let size = i32::try_from(clamp_size(size)).unwrap_or(4);
    TileId {
        place: place.clone(),
        x: cell.0.div_euclid(size),
        y: cell.1.div_euclid(size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> PlaceKey {
        PlaceKey::World("Tamriel".to_owned())
    }

    #[test]
    fn cells_belong_to_the_tile_that_owns_them() {
        let tile = |cell| tile_of(&world(), cell, 4);
        assert_eq!((tile((0, 0)).x, tile((0, 0)).y), (0, 0));
        assert_eq!((tile((3, 3)).x, tile((3, 3)).y), (0, 0));
        assert_eq!((tile((4, 0)).x, tile((4, 0)).y), (1, 0));
        assert_eq!((tile((-1, -1)).x, tile((-1, -1)).y), (-1, -1));
        assert_eq!((tile((-4, -5)).x, tile((-4, -5)).y), (-1, -2));
        let inside = tile_of(&PlaceKey::Interior("x".to_owned()), (7, 9), 4);
        assert_eq!((inside.x, inside.y), (0, 0));
    }

    #[test]
    fn sizes_are_held_to_what_is_allowed() {
        assert_eq!(clamp_size(0), 2);
        assert_eq!(clamp_size(1000), 16);
        assert_eq!(clamp_size(4), 4);
    }
}
