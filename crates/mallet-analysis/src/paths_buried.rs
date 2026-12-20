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
//! - it lies within [`SERVES_WITHIN`] under dry ground characters can walk on
//!   that has no other paths: the game leads characters over that ground by
//!   these paths, and a cut would leave it without any ([`bare::Cover`]),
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

/// How far under the land, in game units, paths still lead whoever walks on
/// the ground above them. The game's own paths of Blackreach 3,2 run 76 to 203
/// units under the game's own land along a road half covered with earth, and
/// characters walk the earth above by them; cutting them left that ground
/// without paths. Paths a mod raised a mountain over serve nothing (Tamriel 44,-14: more than
/// 512 units, most of them 930 to 2,630). Between the two nothing was
/// measured, so the margin is wide: the height a place protects within
/// ([`PLACE_HEIGHT`]).
pub const SERVES_WITHIN: f64 = 512.0;

/// The share of the land's relief that is taken off the depth of a path under
/// it, as the audit does ([`crate::navmesh_audit::Rules::relief_share`]): the
/// game draws the land in triangles and this blends four points, and at the
/// foot of a steep slope a path that lies in the open reads as far under the
/// land.
pub const RELIEF_SHARE: f64 = 0.5;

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
    /// How many triangles lie under the land and are not judged all the same:
    /// held back because what stands near them could not all be read
    /// ([`Self::held_back`]).
    pub uncertain: usize,
    /// Buried triangles that only a link to another mesh keeps (no door, no
    /// place, no anchor, no floor): they are among the protected ones, and
    /// [`parts::dead_parts`] frees those whose far side is cut too.
    pub pending: Vec<u32>,
    /// Buried triangles that no object carries and that lie under dry ground
    /// characters can walk on with no other paths ([`Reason::GroundAbove`]),
    /// whatever else protects them: the ground the thorough style lays anew.
    pub serving: Vec<u32>,
}

impl Buried {
    /// This finding with nothing left to cut: for a mesh where what stands
    /// near the buried triangles could not all be read, so which of them an
    /// object carries is not known. The triangles that would have been cut
    /// count as not judged ([`Self::uncertain`]), and no link frees one
    /// ([`Self::pending`]): nothing is cut for a guess.
    #[must_use]
    pub fn held_back(mut self) -> Self {
        let held = self.candidates.len();
        self.uncertain = self.uncertain.saturating_add(held);
        self.buried = self.buried.saturating_sub(held);
        self.candidates.clear();
        self.pending.clear();
        self
    }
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
    let ground = Ground::new(near);
    let mut cover: Option<bare::Cover> = None;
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
            // How far under the land, less what the slope of the land explains.
            under.push(
                ground
                    .height_and_relief(worldspace, point[0], point[1])
                    .map(|(land, relief)| land - point[2] - relief * RELIEF_SHARE),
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
        // Paths not far under ground that has no others lead whoever walks
        // there.
        let least = under.iter().flatten().copied().fold(f64::MAX, f64::min);
        if least <= SERVES_WITHIN
            && cover
                .get_or_insert_with(|| bare::Cover::new(near))
                .bare(&ground, worldspace, middle)
                .is_some()
        {
            why.push(Reason::GroundAbove);
            out.serving.push(number);
        }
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
/// or away from them ([`crate::reachability::cut`]). `None` where the mesh
/// is not among `used`: nothing was cut then, and paths that look as they
/// did before are no proof that a cut costs nothing.
#[must_use]
pub fn dissolved(
    used: &[NavmeshShape],
    id: &RecordId,
    numbers: &[u32],
) -> Option<Vec<NavmeshShape>> {
    let mesh = used
        .iter()
        .position(|shape| shape.id == *id && shape.used)?;
    Some(crate::reachability::cut(
        used,
        &[Carried {
            hidden: 0,
            navmesh: mesh,
            triangles: numbers.to_vec(),
        }],
    ))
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

/// What [`dissolvable`] says of the triangles of one mesh that were to be
/// dissolved. Every one of them is in exactly one of the three.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dissolvable {
    /// The triangles to dissolve: characters lose no place by it.
    pub taken: Vec<u32>,
    /// How many are kept because the paths need them: characters would lose
    /// a place they reach today.
    pub needed: usize,
    /// How many are kept because nothing could be proved: the mesh is not
    /// among the paths that were read, so no cut could be tried. That is not
    /// the same as being needed, and is told apart.
    pub unproved: usize,
}

/// Which of the `candidates` groups of the mesh `id` may be dissolved
/// together without characters losing a place they reach with `used`: the
/// whole set where that costs nothing, else every group alone that costs
/// nothing. Where the mesh is not among `used` nothing is dissolved and
/// every candidate counts as not proved ([`Dissolvable::unproved`]), never
/// as needed.
pub fn dissolvable(
    used: &[NavmeshShape],
    id: &RecordId,
    candidates: &[u32],
    destinations: &[PlacedDestination],
) -> Dissolvable {
    if candidates.is_empty() {
        return Dissolvable::default();
    }
    // What a cut of `numbers` costs; `None` where it cannot be made.
    let cost = |numbers: &[u32]| {
        dissolved(used, id, numbers).map(|after| lost_by_cut(used, &after, destinations))
    };
    let unproved = Dissolvable {
        unproved: candidates.len(),
        ..Dissolvable::default()
    };
    let nothing = Dissolvable {
        needed: candidates.len(),
        ..Dissolvable::default()
    };
    let Some(shape) = used.iter().find(|shape| shape.id == *id && shape.used) else {
        return unproved;
    };
    match cost(candidates) {
        Some(0) => {
            return Dissolvable {
                taken: candidates.to_vec(),
                ..Dissolvable::default()
            };
        }
        Some(_) => {}
        None => return unproved,
    }
    let mut taken: Vec<u32> = Vec::new();
    for group in groups(shape, candidates) {
        if cost(&group) == Some(0) {
            taken.extend(group.iter().copied());
        }
    }
    taken.sort_unstable();
    // All the groups taken together may still cost a place.
    if !taken.is_empty() && cost(&taken) != Some(0) {
        return nothing;
    }
    let needed = candidates.len().saturating_sub(taken.len());
    Dissolvable {
        taken,
        needed,
        unproved: 0,
    }
}

pub mod bare;
pub mod floating;
pub mod parts;

#[cfg(test)]
mod tests;
