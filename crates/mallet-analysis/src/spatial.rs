//! A coarse grid over the plane that tells which boxes lie near a spot, so
//! that a question about one triangle or point looks at the few things near
//! it and not at all of them.
//!
//! Used by the navmesh audit's index and by the tests that ask "is this path
//! inside a solid object": their cost no longer grows with the number of
//! objects of a tile.

use std::collections::HashMap;

/// The side of a square of the grid, in game units: a quarter of a cell.
const SIDE: f64 = 1024.0;

/// A box that spans more squares than this along one side is kept in a list
/// that is always looked at: a box that large is rare, and the grid must
/// stay small whatever it is given.
const MOST_SQUARES: i64 = 64;

/// Boxes sorted by the squares of the plane they cover. Built once, never
/// changed by asking, so it can be shared between threads.
#[derive(Debug, Default)]
pub(crate) struct Grid {
    count: usize,
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// The boxes too large for the grid, by number.
    large: Vec<usize>,
}

#[allow(clippy::cast_possible_truncation)]
fn square(value: f64) -> i64 {
    // A number that is not finite becomes 0; the others are bounded by
    // the clamp.
    (value / SIDE).floor().clamp(-1.0e9, 1.0e9) as i64
}

impl Grid {
    /// The grid of boxes given as their least and greatest corner seen from
    /// above (x and y); a box is known by its place in the sequence.
    pub(crate) fn new(boxes: impl IntoIterator<Item = ([f64; 2], [f64; 2])>) -> Self {
        let mut grid = Self::default();
        for (number, (min, max)) in boxes.into_iter().enumerate() {
            grid.count = number + 1;
            let (low, high) = (
                (square(min[0]), square(min[1])),
                (square(max[0]), square(max[1])),
            );
            if high.0 - low.0 >= MOST_SQUARES || high.1 - low.1 >= MOST_SQUARES {
                grid.large.push(number);
                continue;
            }
            for column in low.0..=high.0 {
                for row in low.1..=high.1 {
                    grid.squares.entry((column, row)).or_default().push(number);
                }
            }
        }
        grid
    }

    /// The boxes that may touch the box from `low` to `high`, widened by
    /// `margin`, by number. A box may be named more than once; the answer
    /// is for tests that ask "is there any".
    pub(crate) fn near(&self, low: [f64; 2], high: [f64; 2], margin: f64) -> Vec<usize> {
        let (first, last) = (
            (square(low[0] - margin), square(low[1] - margin)),
            (square(high[0] + margin), square(high[1] + margin)),
        );
        // A question that spans too many squares is answered by all.
        if last.0 - first.0 >= MOST_SQUARES || last.1 - first.1 >= MOST_SQUARES {
            return (0..self.count).collect();
        }
        let mut numbers = self.large.clone();
        for column in first.0..=last.0 {
            for row in first.1..=last.1 {
                numbers.extend(self.squares.get(&(column, row)).into_iter().flatten());
            }
        }
        numbers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_finds_the_boxes_near_it_and_not_the_far_ones() {
        let grid = Grid::new([
            ([0.0, 0.0], [100.0, 100.0]),
            ([50_000.0, 0.0], [50_100.0, 100.0]),
            ([-10.0, -10.0], [200_000.0, 10.0]),
        ]);
        let mut near = grid.near([10.0, 10.0], [20.0, 20.0], 0.0);
        near.sort_unstable();
        near.dedup();
        assert_eq!(near, vec![0, 2]);
        let mut far = grid.near([50_050.0, 50.0], [50_060.0, 60.0], 0.0);
        far.sort_unstable();
        far.dedup();
        assert_eq!(far, vec![1, 2]);
        assert!(grid.near([9e12, 9e12], [9e12, 9e12], 0.0).len() <= 1);
    }

    #[test]
    fn a_wide_question_is_answered_by_all_and_nonsense_does_not_panic() {
        let grid = Grid::new([
            ([0.0, 0.0], [1.0, 1.0]),
            ([f64::NAN, f64::INFINITY], [0.0, 0.0]),
        ]);
        assert_eq!(grid.near([-1e9, -1e9], [1e9, 1e9], 0.0).len(), 2);
        let _ = grid.near(
            [f64::NAN, f64::NAN],
            [f64::INFINITY, f64::NEG_INFINITY],
            f64::NAN,
        );
        assert_eq!(Grid::default().near([0.0; 2], [1.0; 2], 0.0).len(), 0);
    }
}
