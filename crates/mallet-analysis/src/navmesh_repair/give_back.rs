//! Which cut triangles the relay may give back (package 17).
//!
//! A triangle of the paths that was cut because it lies in the region, and
//! that nothing new was laid over, is given back unless the patch itself
//! makes it unsafe to walk: a solid the patch moves to stand in its way. What
//! stood in its way before the patch (a cliff, a wall, the land) is no
//! reason: the old triangle was walked in the game as it was.

use mallet_core::facts::objects::Place;

use crate::contact::Point;
use crate::walkways::{Hidden, Surface};

/// How far, in game units, along an edge one sample lies from the next.
const EDGE_STEP: f64 = 48.0;

/// How far above the foot, in game units, a character's body is sampled.
const BODY: f64 = 64.0;

/// The solids that the patch brings into the world of a place: the objects
/// after the patch that stand elsewhere (or turned, or at another size) than
/// before it. Objects the patch hides are not in the world after it, and
/// those it moves are no longer at their old place, which so frees what lay
/// under it.
pub(super) struct Changed {
    surfaces: Vec<Surface>,
}

impl Changed {
    /// The solids of `after` in `place` that have no twin among `before`.
    pub(super) fn of(after: &[Hidden<'_>], before: &[Hidden<'_>], place: &Place) -> Self {
        let same = |a: &Hidden<'_>, b: &Hidden<'_>| {
            a.object.id == b.object.id
                && a.object.position == b.object.position
                && a.object.rotation == b.object.rotation
                && a.object.scale == b.object.scale
        };
        let surfaces = after
            .iter()
            .filter(|object| &object.object.place == place)
            .filter(|object| !before.iter().any(|old| same(old, object)))
            .filter_map(Surface::of_collision)
            .collect();
        Self { surfaces }
    }

    /// Whether a changed solid carries `point`: paths laid on what the
    /// patch brings (the deck of a pier it moved).
    pub(super) fn carries(&self, point: Point) -> bool {
        self.surfaces
            .iter()
            .any(|surface| surface.carries_anywhere(point))
    }

    /// Whether a changed solid stands in the way of a character on the
    /// triangle with `corners`: at its foot and at its body, over its middle
    /// and along its edges, or through it as a thin wall does.
    pub(super) fn blocks(&self, corners: [Point; 3]) -> bool {
        self.surfaces.iter().any(|surface| {
            surface.blocks_any(corners)
                || surface.crosses(corners)
                || samples(corners).into_iter().any(|point| {
                    surface.blocks([point[0], point[1], point[2] + BODY]) || surface.encloses(point)
                })
        })
    }
}

/// The points of a triangle that are tried: the middle, the corners and the
/// points along the edges every [`EDGE_STEP`] units, each drawn a tenth
/// towards the middle (an object that only touches an edge does not stand
/// on the triangle).
fn samples(corners: [Point; 3]) -> Vec<Point> {
    let middle = [0, 1, 2].map(|axis| {
        corners
            .iter()
            .map(|corner| corner.get(axis).copied().unwrap_or_default())
            .sum::<f64>()
            / 3.0
    });
    let mut points = vec![middle];
    let [first, second, third] = corners;
    for (from, to) in [(first, second), (second, third), (third, first)] {
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = ((length / EDGE_STEP).ceil() as u32).clamp(1, 64);
        for along in 0..steps {
            let share = f64::from(along) / f64::from(steps);
            let on = [0, 1, 2].map(|axis| {
                let (a, b) = (
                    from.get(axis).copied().unwrap_or_default(),
                    to.get(axis).copied().unwrap_or_default(),
                );
                a + (b - a) * share
            });
            points.push([0, 1, 2].map(|axis| {
                let centre = middle.get(axis).copied().unwrap_or_default();
                let at = on.get(axis).copied().unwrap_or_default();
                centre + (at - centre) * 0.9
            }));
        }
    }
    points
}
