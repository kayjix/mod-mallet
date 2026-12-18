//! A set of surfaces sorted into a coarse grid, so that a question about one
//! spot looks at the few surfaces near it and not at all of them.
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

/// Surfaces sorted by the squares of the plane their box covers.
#[derive(Default)]
pub(crate) struct SurfaceIndex {
    surfaces: Vec<Surface>,
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// The surfaces too large for the grid, by their place in
    /// [`Self::surfaces`].
    large: Vec<usize>,
}

#[allow(clippy::cast_possible_truncation)]
fn square(value: f64) -> i64 {
    // A number that is not finite becomes 0; the others are bounded by
    // the clamp.
    (value / SIDE).floor().clamp(-1.0e9, 1.0e9) as i64
}

impl SurfaceIndex {
    /// The index of `surfaces`.
    pub(crate) fn new(surfaces: Vec<Surface>) -> Self {
        let mut index = Self {
            surfaces,
            ..Self::default()
        };
        for (number, surface) in index.surfaces.iter().enumerate() {
            let (min, max) = surface.bounds();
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

    /// Whether there is no surface.
    pub(crate) fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
    }

    /// The surfaces whose box may touch the box from `low` to `high` (x and
    /// y, in game units), widened by `margin`. A surface may be named more
    /// than once; the answer is for tests that ask "is there any".
    pub(crate) fn near(
        &self,
        low: [f64; 2],
        high: [f64; 2],
        margin: f64,
    ) -> impl Iterator<Item = &Surface> {
        let (first, last) = (
            (square(low[0] - margin), square(low[1] - margin)),
            (square(high[0] + margin), square(high[1] + margin)),
        );
        // A question that spans too many squares is answered by all.
        let wide = last.0 - first.0 >= MOST_SQUARES || last.1 - first.1 >= MOST_SQUARES;
        let numbers: Vec<usize> = if wide {
            (0..self.surfaces.len()).collect()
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
            .filter_map(move |number| self.surfaces.get(number))
    }
}
