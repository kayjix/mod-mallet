//! What a moved group takes along because it stands on it (the harbour
//! rule, package 16).
//!
//! A furniture, an idle marker, a spawn marker or a placed character comes
//! with a group of objects that is moved when its foot point lies within
//! [`REACH`] game units above an level surface of one of the moved
//! models, and no closer surface of something that stays (or the land)
//! lies between the foot and that surface. A marker to lean on beside a
//! wall therefore stays, a chair on a deck comes. Where nothing at all
//! lies under the foot, a link to a moved object decides.
//!
//! Pure geometry: the callers bring the triangles of the models as they
//! stand in the world. The window has the same rule in `carry.ts`; the two
//! keep the same numbers.

use std::collections::HashMap;

/// How far above a surface a foot point may be and still stand on it, in
/// game units (about 45 cm).
pub const REACH: f64 = 32.0;

/// How far a foot may sink below the surface it stands on, in game units.
pub const SINK: f64 = 8.0;

/// A surface counts as level from this share of its normal pointing up
/// (a slope of up to 60 degrees).
const UP: f64 = 0.5;

/// Two surfaces closer than this are one, and the moved one wins.
const SAME: f64 = 1.0;

/// Side of the squares triangles are sorted into, in game units.
const SQUARE: f64 = 128.0;

/// A triangle in the world.
pub type Triangle = [[f64; 3]; 3];

/// What a foot point stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// A surface of a model that is moved.
    Moved,
    /// A surface of something that stays, or the land.
    Stays,
    /// Nothing within reach below it.
    Nothing,
}

/// The level surfaces around a moved group, to ask what a point
/// stands on.
#[derive(Debug, Default)]
pub struct Surfaces {
    triangles: Vec<(Triangle, bool)>,
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// Triangles spanning more than [`MOST_SQUARES`] each way: asked for
    /// every foot point, so that a big floor or deck still carries.
    wide: Vec<usize>,
}

/// How many squares a triangle may span each way and still be sorted into
/// them; a wider one would fill the table and is kept in a list of its own.
const MOST_SQUARES: i64 = 64;

#[allow(clippy::cast_possible_truncation)]
fn square_of(value: f64) -> i64 {
    // Bounded before converting.
    (value / SQUARE).floor().clamp(-1.0e9, 1.0e9) as i64
}

impl Surfaces {
    /// An empty set of surfaces.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the triangles of one model as placed in the world; `moved` says
    /// whether the model goes with the group. Surfaces too steep to stand
    /// on are left out.
    pub fn add(&mut self, triangles: impl IntoIterator<Item = Triangle>, moved: bool) {
        for triangle in triangles {
            if !faces_up(&triangle) {
                continue;
            }
            let at = self.triangles.len();
            self.triangles.push((triangle, moved));
            let xs = triangle.map(|corner| corner[0]);
            let ys = triangle.map(|corner| corner[1]);
            let low = (
                square_of(xs.into_iter().fold(f64::MAX, f64::min)),
                square_of(ys.into_iter().fold(f64::MAX, f64::min)),
            );
            let high = (
                square_of(xs.into_iter().fold(f64::MIN, f64::max)),
                square_of(ys.into_iter().fold(f64::MIN, f64::max)),
            );
            // A very wide triangle must not fill the table, and must not
            // be forgotten either.
            if (high.0 - low.0) > MOST_SQUARES || (high.1 - low.1) > MOST_SQUARES {
                self.wide.push(at);
                continue;
            }
            for x in low.0..=high.0 {
                for y in low.1..=high.1 {
                    self.squares.entry((x, y)).or_default().push(at);
                }
            }
        }
    }

    /// What a foot point stands on: the highest surface, the land at
    /// `land` included, that lies at most [`REACH`] below it and at most
    /// [`SINK`] above it.
    #[must_use]
    pub fn support(&self, foot: [f64; 3], land: Option<f64>) -> Support {
        let [x, y, z] = foot;
        let mut best: Option<(f64, bool)> = None;
        let mut offer = |height: f64, moved: bool| {
            if height < z - REACH || height > z + SINK {
                return;
            }
            best = match best {
                None => Some((height, moved)),
                Some((top, was_moved)) => {
                    if (height - top).abs() <= SAME {
                        Some((top.max(height), was_moved || moved))
                    } else if height > top {
                        Some((height, moved))
                    } else {
                        Some((top, was_moved))
                    }
                }
            };
        };
        if let Some(land) = land {
            offer(land, false);
        }
        let near = self.squares.get(&(square_of(x), square_of(y)));
        for &at in near.into_iter().flatten().chain(&self.wide) {
            if let Some((triangle, moved)) = self.triangles.get(at)
                && let Some(height) = height_at(triangle, x, y)
            {
                offer(height, *moved);
            }
        }
        match best {
            Some((_, true)) => Support::Moved,
            Some((_, false)) => Support::Stays,
            None => Support::Nothing,
        }
    }

    /// Whether a thing with its foot at `foot` comes along: it stands on a
    /// moved surface, or stands on nothing and is linked to a moved object.
    #[must_use]
    pub fn carries(&self, foot: [f64; 3], land: Option<f64>, linked_to_moved: bool) -> bool {
        match self.support(foot, land) {
            Support::Moved => true,
            Support::Stays => false,
            Support::Nothing => linked_to_moved,
        }
    }
}

/// Whether a triangle is level enough to stand on: at least [`UP`] of its
/// normal points up or down. Meshes of the game do not agree which way a
/// triangle winds, so the side it faces is not asked.
#[allow(clippy::many_single_char_names)]
fn faces_up(triangle: &Triangle) -> bool {
    let [a, b, c] = *triangle;
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    length > 1e-9 && normal[2].abs() / length >= UP
}

/// The height of a triangle's plane over the point `(x, y)`, where the
/// point lies inside it seen from above (a little tolerance at the edges).
#[allow(clippy::many_single_char_names)]
fn height_at(triangle: &Triangle, x: f64, y: f64) -> Option<f64> {
    let [a, b, c] = *triangle;
    let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if det.abs() < 1e-9 {
        return None;
    }
    let l1 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
    let l2 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
    let l3 = 1.0 - l1 - l2;
    let edge = -0.01;
    (l1 >= edge && l2 >= edge && l3 >= edge).then(|| l1 * a[2] + l2 * b[2] + l3 * c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A level square from `(x0, y0)` to `(x1, y1)` at height `z`, as two
    /// triangles facing up.
    fn slab(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Vec<Triangle> {
        vec![
            [[x0, y0, z], [x1, y0, z], [x1, y1, z]],
            [[x0, y0, z], [x1, y1, z], [x0, y1, z]],
        ]
    }

    #[test]
    fn a_chair_on_the_moved_deck_comes_along() {
        let mut surfaces = Surfaces::new();
        surfaces.add(slab(0.0, 0.0, 400.0, 200.0, 100.0), true);
        assert!(surfaces.carries([200.0, 100.0, 100.0], None, false));
        assert!(surfaces.carries([200.0, 100.0, 130.0], None, false));
        // A little sunk into the planks still stands on them.
        assert!(surfaces.carries([200.0, 100.0, 95.0], None, false));
    }

    #[test]
    fn what_floats_far_above_or_lies_beside_stays() {
        let mut surfaces = Surfaces::new();
        surfaces.add(slab(0.0, 0.0, 400.0, 200.0, 100.0), true);
        assert!(!surfaces.carries([200.0, 100.0, 200.0], None, false));
        assert!(!surfaces.carries([500.0, 100.0, 100.0], None, false));
        // Under the deck is not on it.
        assert!(!surfaces.carries([200.0, 100.0, 50.0], None, false));
    }

    #[test]
    fn a_closer_surface_that_stays_wins() {
        let mut surfaces = Surfaces::new();
        // The deck of the boat, and a pier plank lying a little higher
        // over its end, which stays.
        surfaces.add(slab(0.0, 0.0, 400.0, 200.0, 100.0), true);
        surfaces.add(slab(300.0, 0.0, 600.0, 200.0, 112.0), false);
        assert!(surfaces.carries([100.0, 100.0, 112.0], None, false));
        assert!(!surfaces.carries([350.0, 100.0, 112.0], None, false));
        assert!(!surfaces.carries([550.0, 100.0, 112.0], None, false));
    }

    #[test]
    fn land_between_the_foot_and_the_moved_surface_keeps_it() {
        let mut surfaces = Surfaces::new();
        surfaces.add(slab(0.0, 0.0, 400.0, 200.0, 90.0), true);
        // The land at 100 lies above the moved surface and under the foot.
        assert!(!surfaces.carries([200.0, 100.0, 110.0], Some(100.0), false));
        // Land far below does not matter.
        assert!(surfaces.carries([200.0, 100.0, 110.0], Some(-500.0), false));
    }

    #[test]
    fn a_lean_marker_beside_a_wall_stays() {
        let mut surfaces = Surfaces::new();
        // A wall's top at 300 over a thin strip, a marker on the ground
        // beside it: the wall is moved, the ground is land.
        surfaces.add(slab(0.0, 0.0, 400.0, 20.0, 300.0), true);
        assert!(!surfaces.carries([200.0, 60.0, 0.0], Some(0.0), false));
    }

    #[test]
    fn a_deck_of_two_very_wide_triangles_still_carries() {
        // 20,000 units across: more squares than a triangle is sorted
        // into, so it is kept in the list every foot point asks.
        let mut surfaces = Surfaces::new();
        surfaces.add(slab(0.0, 0.0, 20_000.0, 20_000.0, 100.0), true);
        assert_eq!(surfaces.wide.len(), 2);
        assert!(surfaces.carries([15_000.0, 3_000.0, 110.0], None, false));
        assert!(surfaces.carries([3_000.0, 15_000.0, 110.0], None, false));
        // Beside it nothing carries, and a wide surface that stays keeps.
        assert!(!surfaces.carries([25_000.0, 3_000.0, 110.0], None, false));
        surfaces.add(slab(0.0, 0.0, 20_000.0, 20_000.0, 105.0), false);
        assert!(!surfaces.carries([15_000.0, 3_000.0, 110.0], None, false));
    }

    #[test]
    fn steep_surfaces_do_not_carry() {
        let mut surfaces = Surfaces::new();
        let wall = vec![[[0.0, 0.0, 0.0], [400.0, 0.0, 0.0], [400.0, 0.0, 300.0]]];
        surfaces.add(wall, true);
        assert!(!surfaces.carries([200.0, 0.0, 10.0], None, false));
    }

    #[test]
    fn a_link_decides_only_where_nothing_lies_below() {
        let mut surfaces = Surfaces::new();
        surfaces.add(slab(0.0, 0.0, 100.0, 100.0, 0.0), false);
        assert!(!surfaces.carries([50.0, 50.0, 10.0], None, true));
        assert!(surfaces.carries([900.0, 900.0, 10.0], None, true));
        assert!(!surfaces.carries([900.0, 900.0, 10.0], None, false));
    }

    #[test]
    fn a_tilted_deck_is_followed_in_height() {
        let mut surfaces = Surfaces::new();
        // Rising from 0 at x = 0 to 100 at x = 400.
        surfaces.add(
            vec![
                [[0.0, 0.0, 0.0], [400.0, 0.0, 100.0], [400.0, 200.0, 100.0]],
                [[0.0, 0.0, 0.0], [400.0, 200.0, 100.0], [0.0, 200.0, 0.0]],
            ],
            true,
        );
        assert!(surfaces.carries([200.0, 100.0, 55.0], None, false));
        assert!(!surfaces.carries([200.0, 100.0, 120.0], None, false));
    }

    proptest::proptest! {
        #[test]
        fn it_never_panics_on_any_numbers(
            corners in proptest::collection::vec(-1.0e12f64..1.0e12, 9),
            foot in proptest::collection::vec(-1.0e12f64..1.0e12, 3),
        ) {
            let triangle = [
                [corners[0], corners[1], corners[2]],
                [corners[3], corners[4], corners[5]],
                [corners[6], corners[7], corners[8]],
            ];
            let mut surfaces = Surfaces::new();
            surfaces.add(vec![triangle], true);
            let _ = surfaces.carries([foot[0], foot[1], foot[2]], Some(0.0), true);
        }
    }
}
