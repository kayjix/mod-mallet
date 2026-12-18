//! The surfaces of the objects around a tile, sorted into a coarse grid, so
//! that a question about one spot looks at the few surfaces near it and not
//! at all of them.
//!
//! The test for a path inside a solid object used to walk every object of the
//! tile for every triangle; with a grid the cost no longer grows with the
//! size of the tile.

use crate::spatial::Grid;
use crate::walkways::Surface;

/// The surface of one object and what it is to the audit.
// Four yes-or-no facts about one surface, each independent of the others.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Entry {
    pub(crate) surface: Surface,
    /// Whether the surface can carry a path: a read model's.
    pub(crate) floor: bool,
    /// Whether the surface is the collision of a read model: it closes a
    /// solid a path must not lie inside.
    pub(crate) solid: bool,
    /// Whether the surface is only the box of a solid object whose model was
    /// not read: where it stands, nothing is judged.
    pub(crate) unread: bool,
    /// Whether the object stands in the way of characters and so makes holes
    /// in the paths: it has collision, or is an unread solid box, and is
    /// higher than a rug.
    pub(crate) obstacle: bool,
}

/// Surfaces sorted by the squares of the plane their box covers.
#[derive(Default)]
pub(crate) struct SurfaceIndex {
    entries: Vec<Entry>,
    grid: Grid,
}

impl SurfaceIndex {
    /// The index of `entries`.
    pub(crate) fn new(entries: Vec<Entry>) -> Self {
        let grid = Grid::new(entries.iter().map(|entry| {
            let (min, max) = entry.surface.bounds();
            ([min[0], min[1]], [max[0], max[1]])
        }));
        Self { entries, grid }
    }

    /// Whether any entry is an obstacle.
    pub(crate) fn has_obstacles(&self) -> bool {
        self.entries.iter().any(|entry| entry.obstacle)
    }

    /// The entries whose box may touch the box from `low` to `high` (x and
    /// y, in game units), widened by `margin`. An entry may be named more
    /// than once; the answer is for tests that ask "is there any".
    pub(crate) fn near(
        &self,
        low: [f64; 2],
        high: [f64; 2],
        margin: f64,
    ) -> impl Iterator<Item = &Entry> {
        self.grid
            .near(low, high, margin)
            .into_iter()
            .filter_map(move |number| self.entries.get(number))
    }
}
