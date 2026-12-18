//! Holes in the paths that are meant to be there (concept v2, section 4).
//!
//! Where a rock pile, a campfire, a tree or a piece of furniture with
//! collision stands, the paths have a hole that follows its footprint. A
//! repair that fills gaps must never fill that: in doubt, a hole is
//! intentional. This tells whether a stretch of ground a repair would cover
//! is such a hole.
//!
//! A hole is intentional when at least [`INTENTIONAL_SHARE`] of its ground
//! lies within [`OBSTACLE_REACH`] of something solid, or when it lies in a
//! wood: at least [`WOOD_SHARE`] of the ground within [`WOOD_RADIUS`] of its
//! middle is covered by solid things (the generator's rule for woods). That
//! the game itself has the hole in its official version, and roads, are
//! decided by the caller; roads are the exception the concept names.

use mallet_core::facts::objects::Place;

use crate::contact::Point;
use crate::walkways::{Hidden, RAISED, Surface};

use super::index::SurfaceIndex;
use super::surface_of_unread_solid;

/// How far from the surface of a solid thing a spot still counts as taken
/// by it, in game units: the paths keep away from what stops characters by
/// their own width and a margin (24 plus 32).
pub const OBSTACLE_REACH: f64 = 56.0;

/// The share of a hole that must lie near something solid for the hole to
/// count as intentional.
pub const INTENTIONAL_SHARE: f64 = 0.80;

/// The radius around the middle of a hole in which solid things are
/// counted to tell a wood, in game units.
pub const WOOD_RADIUS: f64 = 96.0;

/// The share of the ground around a hole that solid things must cover for
/// it to lie in a wood.
pub const WOOD_SHARE: f64 = 0.10;

/// How far apart the points are at which a hole is looked at, in game
/// units.
const SAMPLE: f64 = 24.0;

/// The most points tried on one triangle of a hole.
const MOST_POINTS: f64 = 1024.0;

/// Why a hole is left alone, or that it is a gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hole {
    /// Solid things stand in it: nothing to cover.
    Obstacle,
    /// It lies in a wood.
    Wood,
    /// Nothing explains it: a real gap.
    Gap,
}

impl Hole {
    /// Whether the hole is meant to be there.
    #[must_use]
    pub fn is_intentional(self) -> bool {
        self != Self::Gap
    }
}

/// The things that stand in the way of characters in one place: what holes
/// in the paths follow.
#[derive(Default)]
pub struct Obstacles {
    index: SurfaceIndex,
}

impl Obstacles {
    /// The obstacles among `objects` in `place`: those with collision, and
    /// the boxes of solid objects whose model was not read (in doubt a hole
    /// is intentional). Objects as low as a rug stand in nobody's way.
    #[must_use]
    pub fn of(objects: &[Hidden<'_>], place: &Place) -> Self {
        let surfaces = objects
            .iter()
            .filter(|hidden| &hidden.object.place == place)
            .filter_map(|hidden| {
                let surface = match hidden.mesh {
                    Some(_) => Surface::of_collision(hidden)?,
                    None => surface_of_unread_solid(hidden)?,
                };
                let (low, high) = surface.bounds();
                (high[2] - low[2] >= RAISED).then_some(surface)
            })
            .collect();
        Self {
            index: SurfaceIndex::new(surfaces),
        }
    }

    /// Whether the hole whose ground `region` would cover is intentional.
    /// A hole without any ground to cover has nothing to fill, so it is
    /// not a gap.
    #[must_use]
    pub fn judge(&self, region: &[[Point; 3]]) -> Hole {
        let points = sample(region);
        let Some(middle) = middle_of(&points) else {
            return Hole::Obstacle;
        };
        if self.index.is_empty() {
            return Hole::Gap;
        }
        let near = points
            .iter()
            .filter(|point| self.is_near(point[0], point[1], OBSTACLE_REACH))
            .count();
        if share(near, points.len()) >= INTENTIONAL_SHARE {
            return Hole::Obstacle;
        }
        if self.wood_around(middle) {
            Hole::Wood
        } else {
            Hole::Gap
        }
    }

    /// Whether something solid lies over or within `margin` of `x`, `y`.
    fn is_near(&self, x: f64, y: f64, margin: f64) -> bool {
        self.index
            .near([x, y], [x, y], margin)
            .any(|surface| surface.covers(x, y, margin))
    }

    /// Whether solid things cover [`WOOD_SHARE`] of the ground within
    /// [`WOOD_RADIUS`] of `middle`.
    fn wood_around(&self, middle: [f64; 2]) -> bool {
        let steps = 6u8;
        let mut tried = 0usize;
        let mut covered = 0usize;
        for column in 0..=steps {
            for row in 0..=steps {
                let offset =
                    |step: u8| (f64::from(step) / f64::from(steps) * 2.0 - 1.0) * WOOD_RADIUS;
                let (dx, dy) = (offset(column), offset(row));
                if dx.hypot(dy) > WOOD_RADIUS {
                    continue;
                }
                tried += 1;
                if self.is_near(middle[0] + dx, middle[1] + dy, 0.0) {
                    covered += 1;
                }
            }
        }
        share(covered, tried) >= WOOD_SHARE
    }
}

/// `part` of `whole` as a share; 0 of nothing.
#[allow(clippy::cast_precision_loss)]
fn share(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

/// The middle of the points, seen from above.
#[allow(clippy::cast_precision_loss)]
fn middle_of(points: &[[f64; 2]]) -> Option<[f64; 2]> {
    if points.is_empty() {
        return None;
    }
    let count = points.len() as f64;
    Some([
        points.iter().map(|p| p[0]).sum::<f64>() / count,
        points.iter().map(|p| p[1]).sum::<f64>() / count,
    ])
}

/// Points spread over the triangles, [`SAMPLE`] apart, seen from above;
/// at least the middle of each triangle that has any area.
fn sample(region: &[[Point; 3]]) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for corners in region {
        let [a, b, c] = *corners;
        let area2 = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if !area2.is_finite() || area2.abs() < 1e-6 {
            continue;
        }
        let side = [(a, b), (b, c), (c, a)]
            .iter()
            .map(|(from, to)| (to[0] - from[0]).hypot(to[1] - from[1]))
            .fold(0.0, f64::max);
        // A triangle is sampled on a lattice of barycentric steps.
        let steps = (side / SAMPLE).ceil().clamp(1.0, MOST_POINTS.sqrt());
        let steps_whole = steps_to_whole(steps);
        for along in 0..=steps_whole {
            for across in 0..=(steps_whole - along) {
                let (u, v) = (f64::from(along) / steps, f64::from(across) / steps);
                let w = 1.0 - u - v;
                points.push([
                    u * a[0] + v * b[0] + w * c[0],
                    u * a[1] + v * b[1] + w * c[1],
                ]);
            }
        }
        points.push([(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]);
    }
    points
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn steps_to_whole(steps: f64) -> u32 {
    // Between 1 and 32.
    steps as u32
}
