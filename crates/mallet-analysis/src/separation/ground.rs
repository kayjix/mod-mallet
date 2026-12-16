//! The land and the water of the cells around the objects, for telling
//! what a group of objects stands on and where it may be set down.

use std::collections::HashMap;

/// Side of a cell, in game units.
const CELL: f64 = 4096.0;

/// Points per side of a cell's land.
const POINTS: usize = 33;

/// Distance between two points of the land, in game units.
const SPACING: f64 = CELL / 32.0;

/// The land of one outside cell.
#[derive(Debug, Clone, PartialEq)]
pub struct LandCell {
    /// The cell's column.
    pub x: i32,
    /// The cell's row.
    pub y: i32,
    /// The heights of 33 rows of 33 points, the southern row first, each
    /// from west to east; neighbouring cells share their edge.
    pub heights: Vec<f32>,
    /// The height of the water over the cell, where it has water.
    pub water: Option<f32>,
}

/// The land and the water of the cells read.
#[derive(Debug, Clone, Default)]
pub struct Ground {
    cells: HashMap<(i32, i32), LandCell>,
}

impl Ground {
    /// The ground of `cells`.
    #[must_use]
    pub fn new(cells: Vec<LandCell>) -> Self {
        Self {
            cells: cells
                .into_iter()
                .filter(|cell| cell.heights.len() >= POINTS * POINTS)
                .map(|cell| ((cell.x, cell.y), cell))
                .collect(),
        }
    }

    /// Whether any land is known.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    fn cell_at(&self, x: f64, y: f64) -> Option<&LandCell> {
        let column = whole((x / CELL).floor())?;
        let row = whole((y / CELL).floor())?;
        self.cells.get(&(column, row))
    }

    /// The height of the land at a point, between the four points around
    /// it; `None` where the land is not known.
    #[must_use]
    pub fn height(&self, x: f64, y: f64) -> Option<f64> {
        let cell = self.cell_at(x, y)?;
        let column = whole((x / CELL).floor())?;
        let row = whole((y / CELL).floor())?;
        let at_x = ((x - f64::from(column) * CELL) / SPACING).clamp(0.0, 32.0);
        let at_y = ((y - f64::from(row) * CELL) / SPACING).clamp(0.0, 32.0);
        let (left, bottom) = (at_x.floor(), at_y.floor());
        let (along, up) = (at_x - left, at_y - bottom);
        let sample = |dx: f64, dy: f64| -> Option<f64> {
            let column = usize::try_from(whole((left + dx).min(32.0))?).ok()?;
            let row = usize::try_from(whole((bottom + dy).min(32.0))?).ok()?;
            cell.heights
                .get(row * POINTS + column)
                .map(|height| f64::from(*height))
        };
        let south = sample(0.0, 0.0)? * (1.0 - along) + sample(1.0, 0.0)? * along;
        let north = sample(0.0, 1.0)? * (1.0 - along) + sample(1.0, 1.0)? * along;
        Some(south * (1.0 - up) + north * up)
    }

    /// The height of the water's surface over a point, where the cell has
    /// water.
    #[must_use]
    pub fn water(&self, x: f64, y: f64) -> Option<f64> {
        self.cell_at(x, y)?.water.map(f64::from)
    }
}

/// A cell number from a coordinate already rounded down.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> Option<i32> {
    // Bounded before converting.
    (value.abs() < 1.0e6).then_some(value as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell sloping up to the east by one unit per point.
    fn slope(x: i32, y: i32, water: Option<f32>) -> LandCell {
        let heights = (0..POINTS * POINTS)
            .map(|at| {
                #[allow(clippy::cast_precision_loss)]
                {
                    (at % POINTS) as f32
                }
            })
            .collect();
        LandCell {
            x,
            y,
            heights,
            water,
        }
    }

    #[test]
    fn the_height_is_read_between_points_and_unknown_outside_the_cells() {
        let ground = Ground::new(vec![slope(0, 0, Some(-5.0))]);
        assert_eq!(ground.height(0.0, 0.0), Some(0.0));
        let middle = ground.height(64.0, 500.0).unwrap_or_default();
        assert!((middle - 0.5).abs() < 1e-9);
        assert_eq!(ground.height(5000.0, 0.0), None);
        assert_eq!(ground.height(-1.0, 0.0), None);
        assert_eq!(ground.water(10.0, 10.0), Some(-5.0));
        assert_eq!(ground.water(5000.0, 10.0), None);
    }

    #[test]
    fn a_cell_without_all_its_points_is_left_out() {
        let mut cell = slope(0, 0, None);
        cell.heights.truncate(10);
        assert!(Ground::new(vec![cell]).is_empty());
    }
}
