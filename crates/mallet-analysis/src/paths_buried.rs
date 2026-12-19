//! Triangles of the paths that lie buried under the land, and how they are
//! dissolved ("Mallet your world", milestone 1).
//!
//! A triangle is *buried* where all three corners and its middle lie more
//! than [`BURIED_BY`] game units under the land above. Bethesda's own paths
//! hang in the ground by 16 to 64 units in many places, so that is normal and
//! never flagged. Even then nothing is dissolved where
//!
//! - an object carries the triangle (the paths lie on a rock, a floor, a
//!   bridge: [`crate::walkways::Surface::carries_anywhere`]), a model that
//!   was not read counts by its box, so nothing is cut for a guess,
//! - a door, or something characters walk to, or something that triggers
//!   something, is within [`PROTECT_RADIUS`] ([`DOOR_RADIUS`] for doors and
//!   their neighbours),
//! - it leads on to another mesh, or another mesh leads onto it,
//! - the land was not read there (nothing is judged), or the place lies
//!   inside (interiors have no land).
//!
//! Dissolving is cutting: the triangle keeps its number, nothing leads onto
//! it or away from it ([`crate::reachability::cut`]). Whether characters
//! then still reach everything they did is for the caller to prove on the
//! paths around ([`lost_by_cut`]).

use std::collections::BTreeSet;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::Place;

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::navmesh_audit::{Anchor, Reason, distance_to};
use crate::reachability::{Outcome, reachability};
use crate::walkways::{Carried, Ground, Hidden, Surface};

/// How far under the land, in game units, all of a triangle must lie to be
/// buried.
pub const BURIED_BY: f64 = 64.0;

/// How far, seen from above in game units, a triangle may lie from a door
/// triangle and still be protected with it.
pub const DOOR_RADIUS: f64 = 128.0;

/// How far, seen from above in game units, a triangle may lie from a place
/// characters walk to, or from what triggers something, and still be
/// protected.
pub const PROTECT_RADIUS: f64 = 256.0;

/// How far above or below a place characters walk to, in game units, a
/// triangle may lie and still be protected with it. Paths far under such a
/// place (a mod lowered the meshes thousands of units) serve nothing there;
/// that no place is lost by a cut is proved by the reach check.
pub const PLACE_HEIGHT: f64 = 512.0;

/// How far under the land, in game units, all of a triangle must lie to be
/// buried in a worldspace underground. There the land is no floor to measure
/// the paths against within a few hundred units: the game's own paths of
/// Blackreach hang up to 105 units under it (the calibration, `AUDIT_WORLD=Blackreach`:
/// 4 of 17,329 triangles of the game alone lie more than 64 units under it, and a
/// mod's lab 76 to 203), where Tamriel's hang at most 64 under it. Paths
/// buried by this margin lie thousands of units under (the unofficial patch's
/// meshes at 9,500 and 14,000) and are dead whatever the land is.
pub const UNDERGROUND_BURIED_BY: f64 = 256.0;

/// Whether the mesh lies in a worldspace underground, by the name of the world
/// its place gives (`Blackreach 3,2`): the one of Skyrim whose land is not a
/// floor (the land of its caverns hangs over the paths people walk).
#[must_use]
pub fn is_underground(shape: &NavmeshShape) -> bool {
    shape
        .place_name
        .as_deref()
        .and_then(|place| place.rsplit_once(' '))
        .is_some_and(|(world, _)| {
            UNDERGROUND_WORLDS
                .iter()
                .any(|known| world.eq_ignore_ascii_case(known))
        })
}

/// The worldspaces underground ([`is_underground`]).
const UNDERGROUND_WORLDS: &[&str] = &["Blackreach"];

/// The triangles of one mesh that lie buried, and what becomes of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buried {
    /// The triangles to dissolve, by number.
    pub candidates: Vec<u32>,
    /// How many triangles the mesh has.
    pub triangles: usize,
    /// How many lie buried in all.
    pub buried: usize,
    /// Of those, how many an object carries.
    pub carried: usize,
    /// Of those, how many are protected.
    pub protected: usize,
    /// The protected triangles with why each is left alone, by number: the
    /// strongest reason of those that apply. A refused cut is told, never
    /// dropped.
    pub refused: Vec<(u32, Reason)>,
    /// How many triangles could not be judged: the land under them was
    /// not read.
    pub not_judged: usize,
    /// How many triangles lie under the land by more than [`BURIED_BY`] but
    /// not by the margin of a worldspace underground ([`UNDERGROUND_BURIED_BY`]):
    /// the land is no floor there to that measure, so they are not judged.
    pub uncertain: usize,
    /// Buried triangles that only a link to another mesh keeps (no door, no
    /// place, no anchor, no floor): they are among the protected ones, and
    /// [`parts::dead_parts`] frees those whose far side is cut too.
    pub pending: Vec<u32>,
}

/// What must stay where it is: points on or near the paths that something
/// hangs on, in game units.
#[derive(Debug, Clone, Copy, Default)]
pub struct Protection<'a> {
    /// Where characters walk to (doors, furniture, idle markers, map
    /// markers), activators, spawn points and the like: [`PROTECT_RADIUS`]
    /// around each.
    pub points: &'a [Point],
    /// What stands in the place and is not a destination of the game's
    /// paths: placed activators and trigger boxes, where placed characters
    /// start, markers. Each protects what lies within its radius and reach,
    /// seen in all three directions ([`distance_to`]): a triangle buried
    /// far under an anchor is not hung on it.
    pub anchors: &'a [Anchor],
}

/// The triangles of the mesh at `mesh` among `near.navmeshes` (the version
/// the game uses) that lie buried under the land and may be dissolved.
/// `objects` are those that stand around, `protection` what must stay.
#[allow(clippy::too_many_lines)]
pub fn buried(
    near: &NearHidden,
    mesh: usize,
    objects: &[Hidden<'_>],
    protection: &Protection<'_>,
) -> Buried {
    let Some(shape) = near.navmeshes.get(mesh).filter(|shape| shape.used) else {
        return Buried::default();
    };
    let mut out = Buried {
        triangles: shape.triangles.len(),
        ..Buried::default()
    };
    let Place::Exterior { worldspace } = &shape.place else {
        // Interiors have no land.
        return out;
    };
    let underground = is_underground(shape);
    let ground = Ground::new(near);
    let surfaces: Vec<Surface> = objects.iter().filter_map(Surface::of).collect();
    let door_middles: Vec<Point> = shape
        .doors
        .iter()
        .filter_map(|(number, _)| {
            let corners = shape.triangles.get(usize::try_from(*number).ok()?)?;
            Some(triangle_middle(&mesh_corners(shape, *corners)?))
        })
        .collect();
    let linked_to: BTreeSet<u32> = near
        .navmeshes
        .iter()
        .filter(|other| other.used && other.id != shape.id)
        .flat_map(|other| other.edges.iter().flatten())
        .filter_map(|beyond| match beyond {
            Beyond::Link { navmesh, triangle } if *navmesh == shape.id => Some(*triangle),
            _ => None,
        })
        .collect();
    let door_numbers: BTreeSet<u32> = shape.doors.iter().map(|(number, _)| *number).collect();
    for (number, triangle) in (0u32..).zip(&shape.triangles) {
        let Some(corners) = mesh_corners(shape, *triangle) else {
            continue;
        };
        let middle = triangle_middle(&corners);
        let points = [corners[0], corners[1], corners[2], middle];
        let mut under = Vec::with_capacity(points.len());
        for point in points {
            under.push(
                ground
                    .height(worldspace, point[0], point[1])
                    .map(|land| land - point[2]),
            );
        }
        if under.iter().any(Option::is_none) {
            out.not_judged += 1;
            continue;
        }
        if !under
            .iter()
            .all(|depth| depth.is_some_and(|depth| depth > BURIED_BY))
        {
            continue;
        }
        // Where the land is no floor to measure against, only paths far under
        // it are buried; the others are not judged.
        if underground
            && !under
                .iter()
                .all(|depth| depth.is_some_and(|depth| depth > UNDERGROUND_BURIED_BY))
        {
            out.uncertain += 1;
            continue;
        }
        out.buried += 1;
        if surfaces
            .iter()
            .any(|surface| points.iter().any(|point| surface.carries_anywhere(*point)))
        {
            out.carried += 1;
            continue;
        }
        let edges = shape
            .edges
            .get(usize::try_from(number).unwrap_or(usize::MAX));
        let leads_on = edges.is_some_and(|edges| {
            edges
                .iter()
                .any(|beyond| matches!(beyond, Beyond::Link { .. }))
        });
        // Every reason that applies; the strongest is told.
        let mut why: Vec<Reason> = Vec::new();
        if door_numbers.contains(&number) {
            why.push(Reason::Door);
        }
        if leads_on {
            why.push(Reason::Linked);
        }
        if linked_to.contains(&number) {
            why.push(Reason::LinkedTo);
        }
        if door_middles
            .iter()
            .any(|door| flat(*door, middle) <= DOOR_RADIUS)
        {
            why.push(Reason::NextToDoor);
        }
        if protection.points.iter().any(|point| {
            flat(*point, middle) <= PROTECT_RADIUS && (point[2] - middle[2]).abs() <= PLACE_HEIGHT
        }) {
            why.push(Reason::Place);
        }
        why.extend(
            protection
                .anchors
                .iter()
                .filter(|anchor| distance_to(&corners, anchor_point(anchor)) <= anchor.radius())
                .map(|anchor| Reason::Near(anchor.kind)),
        );
        if let Some(reason) = why.iter().copied().min() {
            out.protected += 1;
            out.refused.push((number, reason));
            if why
                .iter()
                .all(|reason| matches!(reason, Reason::Linked | Reason::LinkedTo))
            {
                out.pending.push(number);
            }
            continue;
        }
        out.candidates.push(number);
    }
    out
}

/// Where an anchor stands.
fn anchor_point(anchor: &Anchor) -> Point {
    anchor.position.map(f64::from)
}

/// The distance between two points seen from above.
fn flat(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The triangles of `numbers` of `shape` in groups that lead onto each other
/// along an edge, each group in order of number, the groups in order of
/// their first triangle.
pub fn groups(shape: &NavmeshShape, numbers: &[u32]) -> Vec<Vec<u32>> {
    let set: BTreeSet<u32> = numbers.iter().copied().collect();
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut out = Vec::new();
    for start in &set {
        if !seen.insert(*start) {
            continue;
        }
        let mut group = vec![*start];
        let mut at = 0;
        while let Some(&number) = group.get(at) {
            at += 1;
            let edges = shape
                .edges
                .get(usize::try_from(number).unwrap_or(usize::MAX));
            for beyond in edges.into_iter().flatten() {
                if let Beyond::Triangle(other) = beyond
                    && set.contains(other)
                    && seen.insert(*other)
                {
                    group.push(*other);
                }
            }
        }
        group.sort_unstable();
        out.push(group);
    }
    out
}

/// The versions the game uses in `used`, with `numbers` of the mesh `id`
/// taken out of the paths: they keep their numbers and nothing leads onto
/// or away from them ([`crate::reachability::cut`]).
pub fn dissolved(used: &[NavmeshShape], id: &RecordId, numbers: &[u32]) -> Vec<NavmeshShape> {
    let Some(mesh) = used.iter().position(|shape| shape.id == *id && shape.used) else {
        return used.to_vec();
    };
    crate::reachability::cut(
        used,
        &[Carried {
            hidden: 0,
            navmesh: mesh,
            triangles: numbers.to_vec(),
        }],
    )
}

/// How many places characters reach with the paths `before` and no longer
/// with `after`: what dissolving would cost, which must be none.
pub fn lost_by_cut(
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    destinations: &[PlacedDestination],
) -> usize {
    let places: BTreeSet<usize> = reachability(before, after, destinations)
        .reaches
        .iter()
        .filter(|reach| matches!(reach.outcome, Outcome::Gone | Outcome::CutOff))
        .map(|reach| reach.destination)
        .collect();
    places.len()
}

/// Which of the `candidates` groups of the mesh `id` may be dissolved
/// together without characters losing a place they reach with `used`: the
/// whole set where that costs nothing, else every group alone that costs
/// nothing. Returns the triangles to dissolve and how many triangles were
/// kept because the paths need them.
pub fn dissolvable(
    used: &[NavmeshShape],
    id: &RecordId,
    candidates: &[u32],
    destinations: &[PlacedDestination],
) -> (Vec<u32>, usize) {
    if candidates.is_empty() {
        return (Vec::new(), 0);
    }
    let all = dissolved(used, id, candidates);
    if lost_by_cut(used, &all, destinations) == 0 {
        return (candidates.to_vec(), 0);
    }
    let Some(shape) = used.iter().find(|shape| shape.id == *id && shape.used) else {
        return (Vec::new(), candidates.len());
    };
    let mut taken: Vec<u32> = Vec::new();
    for group in groups(shape, candidates) {
        let after = dissolved(used, id, &group);
        if lost_by_cut(used, &after, destinations) == 0 {
            taken.extend(group.iter().copied());
        }
    }
    taken.sort_unstable();
    // All the groups taken together may still cost a place.
    if !taken.is_empty() && lost_by_cut(used, &dissolved(used, id, &taken), destinations) > 0 {
        return (Vec::new(), candidates.len());
    }
    let needed = candidates.len().saturating_sub(taken.len());
    (taken, needed)
}

pub mod bare;
pub mod floating;
pub mod parts;

#[cfg(test)]
mod tests;
