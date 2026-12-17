//! What a moved group takes along: furniture, idle markers, X markers and
//! placed characters that stand on it (package 16), by the rule of
//! [`crate::carry`].

use std::collections::BTreeSet;

use mallet_core::ObjectRef;

use super::shapes::{apply, plus, scaled};
use super::{Body, Scene, key_of};
use crate::carry::{REACH, Surfaces, Triangle};

/// Something placed that has no solid shape of its own and goes with what
/// it stands on: furniture, an idle marker, an X marker, a character.
#[derive(Debug, Clone)]
pub struct Carryable {
    /// The reference.
    pub id: ObjectRef,
    /// Where it stands, in game units: its foot point.
    pub position: [f64; 3],
    /// Turned about the upright axis, in radians.
    pub heading: f64,
    /// The objects it is linked to.
    pub links: Vec<ObjectRef>,
}

/// How far beside the moved group's box a foot may lie and still be
/// asked about, in game units.
const BESIDE: f64 = 16.0;

/// The surfaces of the scene's object `at` as placed in the world: the
/// collision where the model has one, else what is drawn.
fn world_triangles(scene: &Scene<'_>, bodies: &[Body], at: usize) -> Vec<Triangle> {
    let (Some(object), Some(body)) = (scene.objects.get(at), bodies.get(at)) else {
        return Vec::new();
    };
    let Some(mesh) = object.mesh else {
        return Vec::new();
    };
    let (points, triangles) = super::surface(mesh, mesh.collision.is_some());
    let place = |point: [i32; 3]| {
        plus(
            body.position,
            apply(&body.rotation, scaled(super::to_f64(point), body.scale)),
        )
    };
    triangles
        .iter()
        .filter_map(|corners| {
            let [a, b, c] = *corners;
            let corner = |index: u32| points.get(usize::try_from(index).ok()?).copied();
            Some([place(corner(a)?), place(corner(b)?), place(corner(c)?)])
        })
        .collect()
}

/// The numbers of the scene's carryables that stand on the group `members`
/// (indices into the objects), among those near it.
pub(super) fn carried_by(scene: &Scene<'_>, bodies: &[Body], members: &[usize]) -> Vec<usize> {
    let (low, high) = super::bounds_of(bodies, members);
    let moved: BTreeSet<usize> = members.iter().copied().collect();
    let moved_ids: BTreeSet<(String, u32)> = members
        .iter()
        .filter_map(|&at| scene.objects.get(at))
        .map(|object| key_of(&object.id))
        .collect();
    // The candidates: a foot over the group's box, not higher than the
    // group's highest point plus what a foot may stand above a surface.
    let near: Vec<usize> = scene
        .carryables
        .iter()
        .enumerate()
        .filter(|(_, thing)| {
            let [x, y, z] = thing.position;
            x >= low[0] - BESIDE
                && x <= high[0] + BESIDE
                && y >= low[1] - BESIDE
                && y <= high[1] + BESIDE
                && z >= low[2] - REACH
                && z <= high[2] + REACH
        })
        .map(|(at, _)| at)
        .collect();
    if near.is_empty() {
        return Vec::new();
    }
    // What can lie under those feet: every solid object whose box reaches
    // over a candidate.
    let mut surfaces = Surfaces::new();
    for (at, body) in bodies.iter().enumerate() {
        let reaches = near
            .iter()
            .filter_map(|&n| scene.carryables.get(n))
            .any(|thing| {
                let [x, y, z] = thing.position;
                x >= body.low[0] - BESIDE
                    && x <= body.high[0] + BESIDE
                    && y >= body.low[1] - BESIDE
                    && y <= body.high[1] + BESIDE
                    && z >= body.low[2] - REACH
                    && z <= body.high[2] + REACH
            });
        if reaches {
            surfaces.add(world_triangles(scene, bodies, at), moved.contains(&at));
        }
    }
    near.into_iter()
        .filter(|&n| {
            let Some(thing) = scene.carryables.get(n) else {
                return false;
            };
            let [x, y, z] = thing.position;
            // A part of the group moves as the group does.
            if moved_ids.contains(&key_of(&thing.id)) {
                return false;
            }
            let linked = thing
                .links
                .iter()
                .any(|link| moved_ids.contains(&key_of(link)));
            surfaces.carries([x, y, z], scene.ground.height(x, y), linked)
        })
        .collect()
}
