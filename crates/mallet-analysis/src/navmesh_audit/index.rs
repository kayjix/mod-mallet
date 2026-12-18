//! The surfaces of the objects around a tile, sorted into a coarse grid, so
//! that a question about one spot looks at the few surfaces near it and not
//! at all of them.
//!
//! The test for a path inside a solid object used to walk every object of the
//! tile for every triangle; with a grid the cost no longer grows with the
//! size of the tile.

use std::collections::HashMap;

use crate::walkways::Surface;

/// The side of a square of the grid, in game units: a quarter of a cell.
const SIDE: f64 = 1024.0;

/// A surface that spans more squares than this along one side is kept in a
/// list that is always looked at: a surface that large is rare, and the
/// grid must stay small whatever it is given.
const MOST_SQUARES: i64 = 64;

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
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// The entries too large for the grid, by their place in
    /// [`Self::entries`].
    large: Vec<usize>,
}

#[allow(clippy::cast_possible_truncation)]
fn square(value: f64) -> i64 {
    // A number that is not finite becomes 0; the others are bounded by
    // the clamp.
    (value / SIDE).floor().clamp(-1.0e9, 1.0e9) as i64
}

impl SurfaceIndex {
    /// The index of `entries`.
    pub(crate) fn new(entries: Vec<Entry>) -> Self {
        let mut index = Self {
            entries,
            ..Self::default()
        };
        for (number, entry) in index.entries.iter().enumerate() {
            let (min, max) = entry.surface.bounds();
            let (low, high) = (
                (square(min[0]), square(min[1])),
                (square(max[0]), square(max[1])),
            );
            if high.0 - low.0 >= MOST_SQUARES || high.1 - low.1 >= MOST_SQUARES {
                index.large.push(number);
                continue;
            }
            for column in low.0..=high.0 {
                for row in low.1..=high.1 {
                    index.squares.entry((column, row)).or_default().push(number);
                }
            }
        }
        index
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
        let (first, last) = (
            (square(low[0] - margin), square(low[1] - margin)),
            (square(high[0] + margin), square(high[1] + margin)),
        );
        // A question that spans too many squares is answered by all.
        let wide = last.0 - first.0 >= MOST_SQUARES || last.1 - first.1 >= MOST_SQUARES;
        let numbers: Vec<usize> = if wide {
            (0..self.entries.len()).collect()
        } else {
            let mut numbers = self.large.clone();
            for column in first.0..=last.0 {
                for row in first.1..=last.1 {
                    numbers.extend(self.squares.get(&(column, row)).into_iter().flatten());
                }
            }
            numbers
        };
        numbers
            .into_iter()
            .filter_map(move |number| self.entries.get(number))
    }
}
