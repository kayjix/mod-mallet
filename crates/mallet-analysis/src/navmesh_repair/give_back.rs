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
/// before it, or whose base object or collision the patch swapped where they
/// stand. Objects the patch hides are not in the world after it, and
/// those it moves are no longer at their old place, which so frees what lay
/// under it.
pub(super) struct Changed {
    surfaces: Vec<Surface>,
}

impl Changed {
    /// The solids of `after` in `place` that have no twin among `before`.
    pub(super) fn of(after: &[Hidden<'_>], before: &[Hidden<'_>], place: &Place) -> Self {
        // The same solid: the same object, standing the same, and the same
        // shape. A patch that swaps the base object of something where it
        // stands brings another collision, which is to be tested like one
        // it moved there.
        let same = |a: &Hidden<'_>, b: &Hidden<'_>| {
            a.object.id == b.object.id
                && a.object.base == b.object.base
                && a.object.position == b.object.position
                && a.object.rotation == b.object.rotation
                && a.object.scale == b.object.scale
                && same_shape(a, b)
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

/// Whether two objects have the same solid shape: the same collision (the
/// model people see where it has none, as [`Surface::of_collision`] reads
/// it) and the same box.
fn same_shape(a: &Hidden<'_>, b: &Hidden<'_>) -> bool {
    let same_mesh = match (a.mesh, b.mesh) {
        (None, None) => true,
        (Some(first), Some(second)) => {
            std::ptr::eq(first, second) || first.collision == second.collision
        }
        _ => false,
    };
    same_mesh && a.bounds == b.bounds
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

#[cfg(test)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::models::{CollisionMesh, ModelMesh};
    use mallet_core::facts::objects::{Bounds, PlacedObject};

    use super::*;

    fn outside() -> Place {
        Place::Exterior {
            worldspace: RecordId::new("Skyrim.esm", 0x3C),
        }
    }

    fn crate_at(base: u32) -> PlacedObject {
        PlacedObject {
            id: RecordId::new("Yard.esp", 0x800),
            plugin: "Yard.esp".to_owned(),
            base: RecordId::new("Yard.esp", base),
            place: outside(),
            position: [512, 512, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        }
    }

    /// A model whose collision is a block `side` wide and 100 high.
    fn block(side: i32) -> ModelMesh {
        let points = vec![
            [0, 0, 0],
            [side, 0, 0],
            [side, side, 0],
            [0, side, 0],
            [0, 0, 100],
            [side, 0, 100],
            [side, side, 100],
            [0, side, 100],
        ];
        let triangles = vec![
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        ModelMesh {
            points: Vec::new(),
            triangles: Vec::new(),
            collision: Some(CollisionMesh { points, triangles }),
        }
    }

    fn hidden<'a>(
        object: &'a PlacedObject,
        mesh: Option<&'a ModelMesh>,
        bounds: Option<&'a Bounds>,
    ) -> Hidden<'a> {
        Hidden {
            object,
            mesh,
            bounds,
            kind: None,
        }
    }

    #[test]
    fn what_stands_as_it_stood_with_the_same_shape_is_not_changed() {
        let object = crate_at(0x801);
        // Two readings of the same model, as two scans give them.
        let (first, second) = (block(64), block(64));
        let changed = Changed::of(
            &[hidden(&object, Some(&second), None)],
            &[hidden(&object, Some(&first), None)],
            &outside(),
        );
        assert!(changed.surfaces.is_empty());
    }

    #[test]
    fn a_base_object_swapped_where_it_stands_is_changed() {
        let (before, after) = (crate_at(0x801), crate_at(0x802));
        let model = block(64);
        let changed = Changed::of(
            &[hidden(&after, Some(&model), None)],
            &[hidden(&before, Some(&model), None)],
            &outside(),
        );
        assert_eq!(changed.surfaces.len(), 1);
    }

    #[test]
    fn another_collision_where_the_object_stands_is_changed_and_is_tested() {
        let object = crate_at(0x801);
        let (small, large) = (block(64), block(400));
        let changed = Changed::of(
            &[hidden(&object, Some(&large), None)],
            &[hidden(&object, Some(&small), None)],
            &outside(),
        );
        assert_eq!(changed.surfaces.len(), 1);
        // A triangle beside the small block, inside the large one.
        let corners = [
            [712.0, 612.0, 0.0],
            [812.0, 612.0, 0.0],
            [762.0, 712.0, 0.0],
        ];
        assert!(changed.blocks(corners));
    }

    #[test]
    fn another_box_where_no_model_was_read_is_changed() {
        let object = crate_at(0x801);
        let small = Bounds {
            min: [0, 0, 0],
            max: [64, 64, 100],
        };
        let large = Bounds {
            min: [0, 0, 0],
            max: [400, 400, 100],
        };
        let same = Changed::of(
            &[hidden(&object, None, Some(&small))],
            &[hidden(&object, None, Some(&small))],
            &outside(),
        );
        assert!(same.surfaces.is_empty());
        let grown = Changed::of(
            &[hidden(&object, None, Some(&large))],
            &[hidden(&object, None, Some(&small))],
            &outside(),
        );
        assert_eq!(grown.surfaces.len(), 1);
    }
}
