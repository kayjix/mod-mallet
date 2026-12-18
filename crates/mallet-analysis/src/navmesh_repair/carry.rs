//! Carrying the paths on moved objects along with them (ADR 0096).
//!
//! The triangles that lie on a moved object (a deck, a bridge, stairs, a
//! platform: those [`crate::walkways::carried`] finds on it where it
//! stood) keep their numbers and are moved and turned as the object is.
//! A corner they share with the paths around stays shared where the move
//! shifts it by no more than [`TOUCH`]; farther, the carried triangles get
//! a corner of their own, and the edge between them and the paths around
//! leads nowhere on both sides until it is joined again: to an edge the
//! carried triangles now touch, or by new triangles laid on the ground
//! between (see `Work::lay_place`).

use std::collections::{BTreeMap, BTreeSet};

use crate::stable::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};
use mallet_core::facts::objects::Place;

use super::generate::triangle_of;
use super::{CarriedAlong, DoorFollowed, Moved, Work, midpoint, whole_point};
use crate::contact::Point;
use crate::geometry::mesh_vertex as vertex;
use crate::walkways::{Carried, Surface};

/// How far a corner of the paths may be shifted and still meet the edge
/// beside it, in game units (about 23 cm): characters step across such a
/// gap, and the game's own meshes are not closer than this at their
/// links.
pub const TOUCH: f64 = 16.0;

/// How far from the point in front of a moved door a triangle may lie and
/// still take its entry, in game units (about 1.4 m).
const DOOR_REACH: f64 = 96.0;

/// How far above or below a point a triangle may lie to be the one under
/// it, in game units.
const UNDER: f64 = 64.0;

/// How far around where a moved object stood new paths may be laid, in
/// game units: the game's meshes keep about this far from what stands.
pub(super) const FREED: f64 = 128.0;

/// How far beyond an edge the move opened new paths may be laid, besides
/// how far the move shifts it.
const GAP_MARGIN: f64 = 64.0;

/// A triangle, by its mesh's place among those read and its number.
type Key = (usize, u32);

/// The paths the moved objects carry, as worked out.
#[derive(Default)]
pub(super) struct Carry {
    /// By mesh, the triangles on moved objects, each with the move it goes
    /// with.
    pub(super) on: BTreeMap<usize, BTreeMap<u32, usize>>,
    /// The edges of carried triangles that met the paths around.
    seams: Vec<Seam>,
    /// Where the edges the move opened lie, on both sides, by place: what
    /// new paths may join.
    pub(super) opened: Vec<(Place, Point, Point)>,
    /// The edges the move opened, on both sides, by mesh, triangle and
    /// edge: those new paths may join.
    pub(super) opened_edges: HashSet<(usize, u32, usize)>,
    /// The triangles of the paths around taken out because a moved object
    /// now stands on them, as they were: new paths are laid there around
    /// the objects.
    pub(super) carved: Vec<(Place, [Point; 3])>,
    /// How far the move shifts the edges it opened, at most.
    pub(super) gap: f64,
    /// The door entries moved with their doors.
    pub(super) doors_followed: Vec<DoorFollowed>,
    /// The moved doors whose entries stay.
    pub(super) doors_left: Vec<RecordId>,
}

/// An edge of a carried triangle that met the paths around before.
struct Seam {
    moved: usize,
    navmesh: usize,
    triangle: u32,
    edge: usize,
    /// Whether it still meets them: the move shifts it too little to open
    /// a gap.
    kept: bool,
}

impl Carry {
    /// The triangles of the meshes the game uses that lie on the `moved`
    /// objects, by `carried`; a triangle taken out already is not carried,
    /// and one on two moved objects goes with the first.
    pub(super) fn new(work: &Work<'_>, moved: &[Moved<'_>], carried: &[Carried]) -> Self {
        let mut on: BTreeMap<usize, BTreeMap<u32, usize>> = BTreeMap::new();
        for carried in carried {
            let used = work
                .near
                .navmeshes
                .get(carried.navmesh)
                .is_some_and(|shape| shape.used);
            if !used || carried.hidden >= moved.len() {
                continue;
            }
            for triangle in &carried.triangles {
                if work.is_removed(carried.navmesh, *triangle) {
                    continue;
                }
                on.entry(carried.navmesh)
                    .or_default()
                    .entry(*triangle)
                    .or_insert(carried.hidden);
            }
        }
        Self {
            on,
            ..Self::default()
        }
    }

    /// The move a triangle goes with, if it lies on a moved object.
    pub(super) fn mover(&self, (navmesh, triangle): Key) -> Option<usize> {
        self.on.get(&navmesh)?.get(&triangle).copied()
    }
}

impl Work<'_> {
    /// Takes out the triangles of the paths around that the moved objects
    /// now stand on, where `stands` are their surfaces after the move.
    pub(super) fn block(
        &mut self,
        carry: &mut Carry,
        moved: &[Moved<'_>],
        stands: &[Option<Surface>],
    ) {
        for (each, surface) in moved.iter().zip(stands) {
            let Some(surface) = surface else {
                continue;
            };
            let place = &each.object.object.place;
            for index in self.used_in(place) {
                let Some(shape) = self.near.navmeshes.get(index) else {
                    continue;
                };
                let mut taken = Vec::new();
                for (number, corners) in (0u32..).zip(&shape.triangles) {
                    if self.is_removed(index, number) || carry.mover((index, number)).is_some() {
                        continue;
                    }
                    let (Some(a), Some(b), Some(c)) = (
                        vertex(shape, corners[0]),
                        vertex(shape, corners[1]),
                        vertex(shape, corners[2]),
                    ) else {
                        continue;
                    };
                    if surface.blocks_any([a, b, c]) {
                        taken.push(number);
                        carry.carved.push((place.clone(), [a, b, c]));
                    }
                }
                if !taken.is_empty() {
                    self.removed
                        .entry(index)
                        .or_default()
                        .extend(taken.iter().copied());
                    self.blocked.entry(index).or_default().extend(taken);
                }
            }
        }
        // The edges that led onto what is taken out may be joined by new
        // paths laid around the moved objects.
        let mut used: Vec<usize> = self.used.values().copied().collect();
        used.sort_unstable();
        for index in used {
            let Some(shape) = self.near.navmeshes.get(index) else {
                continue;
            };
            for (number, edges) in (0u32..).zip(&shape.edges) {
                for (edge, beyond) in edges.iter().enumerate() {
                    if let Some(other) = self.beyond_key(index, beyond)
                        && self
                            .blocked
                            .get(&other.0)
                            .is_some_and(|taken| taken.contains(&other.1))
                        && !self.is_removed(index, number)
                    {
                        carry.opened_edges.insert((index, number, edge));
                    }
                }
            }
        }
    }

    /// Moves the carried triangles with their objects and opens or keeps
    /// the edges where they met the paths around; joins carried edges to
    /// edges they now touch; and moves the entries of moved doors.
    pub(super) fn carry(&mut self, carry: &mut Carry, moved: &[Moved<'_>]) {
        let meshes: Vec<usize> = carry.on.keys().copied().collect();
        for index in &meshes {
            self.move_corners(carry, moved, *index);
        }
        self.open_seams(carry);
        self.join_touching(carry);
        self.follow_doors(carry, moved);
    }

    /// Moves the corners of the carried triangles of the mesh `index`. A
    /// corner every triangle that uses it takes to the same point (within
    /// [`TOUCH`]) is moved there; where triangles take it to different
    /// points, those of the paths around keep it, and the others get a
    /// corner of their own for each point.
    fn move_corners(&mut self, carry: &Carry, moved: &[Moved<'_>], index: usize) {
        let Some(on) = carry.on.get(&index) else {
            return;
        };
        let Some(shape) = self.shape(index) else {
            return;
        };
        // Who uses each corner, and where each takes it.
        let mut users: BTreeMap<u32, Vec<(u32, Option<usize>)>> = BTreeMap::new();
        for (number, corners) in (0u32..).zip(&shape.triangles) {
            if self.is_removed(index, number) {
                continue;
            }
            let goes_with = on.get(&number).copied();
            for corner in corners {
                users.entry(*corner).or_default().push((number, goes_with));
            }
        }
        let carried_corners: BTreeMap<u32, Vec<(u32, Option<usize>)>> = users
            .into_iter()
            .filter(|(_, users)| users.iter().any(|(_, mover)| mover.is_some()))
            .collect();
        let seams = self.seam_directions(carry, index);
        let mut renumber: HashMap<(u32, u32), u32> = HashMap::default();
        let mut placed: Vec<(u32, [i32; 3])> = Vec::new();
        let mut added: Vec<[i32; 3]> = Vec::new();
        let first_new = u32::try_from(shape.vertices.len()).unwrap_or(u32::MAX);
        for (corner, users) in &carried_corners {
            let Some(at) = vertex(shape, *corner) else {
                continue;
            };
            // Each destination, with the triangles that take the corner
            // there; the paths around leave it where it is.
            let mut groups: Vec<(Point, Vec<u32>, bool)> = Vec::new();
            for (number, mover) in users {
                let (to, stays) = match mover.and_then(|mover| moved.get(mover)) {
                    Some(each) => {
                        let to = each.carry(at);
                        if stays_put(seams.get(corner).map_or(&[][..], Vec::as_slice), at, to) {
                            (at, true)
                        } else {
                            (to, false)
                        }
                    }
                    None => (at, true),
                };
                match groups
                    .iter_mut()
                    .find(|(point, _, _)| distance(*point, to) <= TOUCH)
                {
                    Some(group) => {
                        group.1.push(*number);
                        group.2 |= stays;
                    }
                    None => groups.push((to, vec![*number], stays)),
                }
            }
            let any_stays = groups.iter().any(|(_, _, stays)| *stays);
            for (position, (to, numbers, stays)) in groups.iter().enumerate() {
                let keep_number = if any_stays { *stays } else { position == 0 };
                if keep_number {
                    if !stays {
                        placed.push((*corner, whole_point(*to)));
                    }
                    continue;
                }
                let number = first_new.saturating_add(u32::try_from(added.len()).unwrap_or(0));
                added.push(whole_point(*to));
                for triangle in numbers {
                    renumber.insert((*triangle, *corner), number);
                }
            }
        }
        let Some(shape) = self.edit(index) else {
            return;
        };
        for (corner, to) in placed {
            if let Some(slot) = usize::try_from(corner)
                .ok()
                .and_then(|corner| shape.vertices.get_mut(corner))
            {
                *slot = to;
            }
        }
        shape.vertices.extend(added);
        for (number, corners) in (0u32..).zip(shape.triangles.iter_mut()) {
            for corner in corners.iter_mut() {
                if let Some(new) = renumber.get(&(number, *corner)) {
                    *corner = *new;
                }
            }
        }
    }

    /// For each corner of carried triangles in the mesh `index` where they
    /// meet the paths around (or another move's triangles), the directions
    /// of the edges there.
    fn seam_directions(&self, carry: &Carry, index: usize) -> HashMap<u32, Vec<Point>> {
        let mut found: HashMap<u32, Vec<Point>> = HashMap::default();
        let (Some(shape), Some(on)) = (self.shape(index), carry.on.get(&index)) else {
            return found;
        };
        for (number, mover) in on {
            let Some((corners, edges)) = usize::try_from(*number)
                .ok()
                .and_then(|at| Some((shape.triangles.get(at)?, shape.edges.get(at)?)))
            else {
                continue;
            };
            for (edge, beyond) in edges.iter().enumerate() {
                let Some(other) = self.beyond_key(index, beyond) else {
                    continue;
                };
                if carry.mover(other) == Some(*mover) {
                    continue;
                }
                let (Some(&a), Some(&b)) = (corners.get(edge), corners.get((edge + 1) % 3)) else {
                    continue;
                };
                let (Some(from), Some(to)) = (vertex(shape, a), vertex(shape, b)) else {
                    continue;
                };
                let direction = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
                found.entry(a).or_default().push(direction);
                found.entry(b).or_default().push(direction);
            }
        }
        found
    }

    /// Finds the edges between carried triangles and the paths around (or
    /// triangles carried by another move); keeps those whose two sides
    /// still meet and makes the others lead nowhere, on both sides.
    fn open_seams(&mut self, carry: &mut Carry) {
        let mut cut: Vec<(Key, usize)> = Vec::new();
        let meshes: Vec<usize> = carry.on.keys().copied().collect();
        for index in meshes {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            let Some(on) = carry.on.get(&index).cloned() else {
                continue;
            };
            for (number, mover) in on {
                let Some(edges) = usize::try_from(number)
                    .ok()
                    .and_then(|at| shape.edges.get(at))
                else {
                    continue;
                };
                for (edge, beyond) in edges.iter().enumerate() {
                    let Some(other) = self.beyond_key(index, beyond) else {
                        continue;
                    };
                    if carry.mover(other) == Some(mover) {
                        continue;
                    }
                    let kept = self.edges_meet((index, number), edge, other);
                    carry.seams.push(Seam {
                        moved: mover,
                        navmesh: index,
                        triangle: number,
                        edge,
                        kept,
                    });
                    if kept {
                        continue;
                    }
                    cut.push(((index, number), edge));
                    carry.opened_edges.insert((index, number, edge));
                    let here = self.edge_points((index, number), edge);
                    let mut there = None;
                    if let Some(back) = self.edge_onto(other, (index, number)) {
                        cut.push((other, back));
                        carry.opened_edges.insert((other.0, other.1, back));
                        there = self.edge_points(other, back);
                    }
                    // Both sides: the paths around where they were, the
                    // carried ones where they are now.
                    for (key, points) in [(other.0, there), (index, here)] {
                        if let (Some(place), Some((from, to))) = (self.place_of(key), points) {
                            carry.opened.push((place, from, to));
                        }
                    }
                    if let (Some((a, b)), Some((c, d))) = (here, there) {
                        carry.gap = carry
                            .gap
                            .max(distance(midpoint(a, b), midpoint(c, d)))
                            .max(distance(a, d).min(distance(a, c)));
                    }
                }
            }
        }
        cut.extend(self.one_way_onto(carry));
        for ((index, number), edge) in cut {
            if let Some(slot) = self
                .edit(index)
                .and_then(|shape| shape.edges.get_mut(usize::try_from(number).ok()?))
                .and_then(|edges| edges.get_mut(edge))
            {
                *slot = Beyond::Nothing;
            }
        }
    }

    /// The edges of the paths around that lead onto carried triangles
    /// without being led back to: links the game does not follow either
    /// way, which would lead onto where the triangles no longer are.
    fn one_way_onto(&self, carry: &Carry) -> Vec<(Key, usize)> {
        let mut cut = Vec::new();
        let carried: HashSet<(RecordId, u32)> = carry
            .on
            .iter()
            .flat_map(|(index, on)| {
                let id = self
                    .near
                    .navmeshes
                    .get(*index)
                    .map(|shape| shape.id.clone());
                on.keys()
                    .filter_map(move |number| Some((id.clone()?, *number)))
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut used: Vec<usize> = self.used.values().copied().collect();
        used.sort_unstable();
        for index in used {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            for (number, edges) in (0u32..).zip(&shape.edges) {
                if carry.mover((index, number)).is_some() {
                    continue;
                }
                for (edge, beyond) in edges.iter().enumerate() {
                    if let Beyond::Link { navmesh, triangle } = beyond
                        && carried.contains(&(navmesh.clone(), *triangle))
                        && let Some(other) = self.beyond_key(index, beyond)
                        && self.edge_onto(other, (index, number)).is_none()
                    {
                        cut.push(((index, number), edge));
                    }
                }
            }
        }
        cut
    }

    /// Joins the open edges of carried triangles to open edges of the
    /// paths around that they now touch: the same two corners, the other
    /// way round, within [`TOUCH`].
    fn join_touching(&mut self, carry: &Carry) {
        let mut carried_edges: Vec<(Key, usize, Point, Point)> = Vec::new();
        for (index, on) in &carry.on {
            for number in on.keys() {
                for edge in 0..3 {
                    if self.leads_nowhere((*index, *number), edge)
                        && let Some((from, to)) = self.edge_points((*index, *number), edge)
                    {
                        carried_edges.push(((*index, *number), edge, from, to));
                    }
                }
            }
        }
        if carried_edges.is_empty() {
            return;
        }
        let (low, high) = carried_edges.iter().fold(
            ([f64::MAX; 3], [f64::MIN; 3]),
            |(low, high), (_, _, a, b)| {
                (lowest(lowest(low, *a), *b), highest(highest(high, *a), *b))
            },
        );
        let within = |point: Point| {
            point[0] >= low[0] - TOUCH
                && point[1] >= low[1] - TOUCH
                && point[2] >= low[2] - TOUCH
                && point[0] <= high[0] + TOUCH
                && point[1] <= high[1] + TOUCH
                && point[2] <= high[2] + TOUCH
        };
        // The open edges of the paths around, in the same places.
        let places: HashSet<Place> = carry
            .on
            .keys()
            .filter_map(|index| self.place_of(*index))
            .collect();
        let mut around: Vec<(Key, usize, Point, Point)> = Vec::new();
        let mut used: Vec<usize> = self.used.values().copied().collect();
        used.sort_unstable();
        for index in used {
            if !self
                .place_of(index)
                .is_some_and(|place| places.contains(&place))
            {
                continue;
            }
            let count = self.shape(index).map_or(0, |shape| shape.triangles.len());
            for number in (0u32..).take(count) {
                if self.is_removed(index, number) || carry.mover((index, number)).is_some() {
                    continue;
                }
                for edge in 0..3 {
                    if self.leads_nowhere((index, number), edge)
                        && let Some((from, to)) = self.edge_points((index, number), edge)
                        && (within(from) || within(to))
                    {
                        around.push(((index, number), edge, from, to));
                    }
                }
            }
        }
        let mut taken: HashSet<(Key, usize)> = HashSet::default();
        for (key, edge, from, to) in carried_edges {
            let partner = around.iter().find(|(other, other_edge, a, b)| {
                !taken.contains(&(*other, *other_edge))
                    && distance(from, *b) <= TOUCH
                    && distance(to, *a) <= TOUCH
            });
            let Some(&(other, other_edge, _, _)) = partner else {
                continue;
            };
            taken.insert((other, other_edge));
            self.join(key, edge, other, other_edge);
        }
    }

    /// Makes two open edges lead onto each other. In one mesh, the carried
    /// triangle `a` takes the corners of `b` there, so that they share
    /// them.
    fn join(&mut self, a: Key, a_edge: usize, b: Key, b_edge: usize) {
        let (Some(onto_b), Some(onto_a)) = (self.beyond_of(a.0, b), self.beyond_of(b.0, a)) else {
            return;
        };
        if a.0 == b.0 {
            let corners = |work: &Self, key: Key, edge: usize| -> Option<(u32, u32)> {
                let shape = work.shape(key.0)?;
                let triangle = shape.triangles.get(usize::try_from(key.1).ok()?)?;
                Some((*triangle.get(edge)?, *triangle.get((edge + 1) % 3)?))
            };
            if let (Some((a_from, a_to)), Some((b_from, b_to))) =
                (corners(self, a, a_edge), corners(self, b, b_edge))
                && let Some(triangle) = self
                    .edit(a.0)
                    .and_then(|shape| shape.triangles.get_mut(usize::try_from(a.1).ok()?))
            {
                for corner in triangle.iter_mut() {
                    if *corner == a_from {
                        *corner = b_to;
                    } else if *corner == a_to {
                        *corner = b_from;
                    }
                }
            }
        }
        for (key, edge, beyond) in [(a, a_edge, onto_b), (b, b_edge, onto_a)] {
            if let Some(slot) = self
                .edit(key.0)
                .and_then(|shape| shape.edges.get_mut(usize::try_from(key.1).ok()?))
                .and_then(|edges| edges.get_mut(edge))
            {
                *slot = beyond;
            }
        }
    }

    /// Moves the entries of moved doors that do not lie on carried
    /// triangles to the triangle in front of where the door now stands:
    /// the one under the middle of its old triangle, moved as the door.
    fn follow_doors(&mut self, carry: &mut Carry, moved: &[Moved<'_>]) {
        let doors: HashMap<&RecordId, usize> = moved
            .iter()
            .enumerate()
            .map(|(index, each)| (&each.object.object.id, index))
            .collect();
        let mut used: Vec<usize> = self.used.values().copied().collect();
        used.sort_unstable();
        let mut entries: Vec<(Key, RecordId, usize)> = Vec::new();
        for index in &used {
            let Some(shape) = self.shape(*index) else {
                continue;
            };
            for (triangle, door) in &shape.doors {
                if let Some(mover) = doors.get(door)
                    && carry.mover((*index, *triangle)).is_none()
                    && !self.is_removed(*index, *triangle)
                {
                    entries.push(((*index, *triangle), door.clone(), *mover));
                }
            }
        }
        for (from, door, mover) in entries {
            let Some(each) = moved.get(mover) else {
                continue;
            };
            let Some(middle) = self.middle((from.0, from.1)) else {
                continue;
            };
            let target = each.carry(middle);
            let place = &each.object.object.place;
            match self.triangle_at(place, target) {
                Some(to) if to == from => {}
                Some(to) => {
                    let Some(shape) = self.edit(from.0) else {
                        continue;
                    };
                    if let Some(position) = shape
                        .doors
                        .iter()
                        .position(|(triangle, known)| *triangle == from.1 && *known == door)
                    {
                        shape.doors.remove(position);
                    }
                    if let Some(shape) = self.edit(to.0) {
                        shape.doors.push((to.1, door.clone()));
                    }
                    carry.doors_followed.push(DoorFollowed { door, from, to });
                }
                None => {
                    if !carry.doors_left.contains(&door) {
                        carry.doors_left.push(door);
                    }
                }
            }
        }
    }

    /// The triangle of the paths the game uses in `place` under `point`
    /// (within [`UNDER`] in height), or else the one whose middle lies
    /// nearest within [`DOOR_REACH`], that leads somewhere.
    fn triangle_at(&self, place: &Place, point: Point) -> Option<Key> {
        let mut nearest: Option<(Key, f64)> = None;
        for index in self.used_in(place) {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            for (number, corners) in (0u32..).zip(&shape.triangles) {
                if self.is_removed(index, number)
                    || (0..3).all(|edge| self.leads_nowhere((index, number), edge))
                {
                    continue;
                }
                let (Some(a), Some(b), Some(c)) = (
                    vertex(shape, corners[0]),
                    vertex(shape, corners[1]),
                    vertex(shape, corners[2]),
                ) else {
                    continue;
                };
                if let Some(height) = super::height_in(a, b, c, point)
                    && inside(a, b, c, point)
                    && (height - point[2]).abs() <= UNDER
                {
                    return Some((index, number));
                }
                let middle = super::centroid(&[a, b, c]);
                let away = distance(middle, point);
                if away <= DOOR_REACH && nearest.is_none_or(|(_, best)| away < best) {
                    nearest = Some(((index, number), away));
                }
            }
        }
        nearest.map(|(key, _)| key)
    }

    /// What each moved object carries along, once the paths are laid.
    pub(super) fn carried_along(&self, carry: &Carry) -> Vec<CarriedAlong> {
        let mut along: BTreeMap<usize, CarriedAlong> = BTreeMap::new();
        for on in carry.on.values() {
            for mover in on.values() {
                let entry = along.entry(*mover).or_insert_with(|| CarriedAlong {
                    moved: *mover,
                    ..CarriedAlong::default()
                });
                entry.triangles += 1;
            }
        }
        for seam in &carry.seams {
            let Some(entry) = along.get_mut(&seam.moved) else {
                continue;
            };
            entry.seams += 1;
            if seam.kept {
                entry.kept += 1;
            } else if self.leads_nowhere((seam.navmesh, seam.triangle), seam.edge) {
                entry.open += 1;
            } else {
                entry.rejoined += 1;
            }
        }
        along.into_values().collect()
    }

    // Small helpers over the meshes as they are now.

    fn place_of(&self, index: usize) -> Option<Place> {
        self.near
            .navmeshes
            .get(index)
            .map(|shape| shape.place.clone())
    }

    /// The triangle an edge leads onto, among the meshes the game uses.
    fn beyond_key(&self, index: usize, beyond: &Beyond) -> Option<Key> {
        match beyond {
            Beyond::Nothing => None,
            Beyond::Triangle(other) => Some((index, *other)),
            Beyond::Link { navmesh, triangle } => Some((*self.used.get(navmesh)?, *triangle)),
        }
    }

    /// How a triangle of the mesh `from` leads onto `to`.
    fn beyond_of(&self, from: usize, to: Key) -> Option<Beyond> {
        if from == to.0 {
            Some(Beyond::Triangle(to.1))
        } else {
            Some(Beyond::Link {
                navmesh: self.near.navmeshes.get(to.0)?.id.clone(),
                triangle: to.1,
            })
        }
    }

    /// Which edge of `key` leads onto `onto`, if one does.
    fn edge_onto(&self, key: Key, onto: Key) -> Option<usize> {
        let shape = self.shape(key.0)?;
        let edges = shape.edges.get(usize::try_from(key.1).ok()?)?;
        edges
            .iter()
            .position(|beyond| self.beyond_key(key.0, beyond) == Some(onto))
    }

    fn leads_nowhere(&self, key: Key, edge: usize) -> bool {
        self.shape(key.0)
            .and_then(|shape| shape.edges.get(usize::try_from(key.1).ok()?))
            .and_then(|edges| edges.get(edge))
            .is_none_or(|beyond| *beyond == Beyond::Nothing)
    }

    /// The two ends of an edge of a triangle, from its corner to the next.
    fn edge_points(&self, key: Key, edge: usize) -> Option<(Point, Point)> {
        let shape = self.shape(key.0)?;
        let triangle = shape.triangles.get(usize::try_from(key.1).ok()?)?;
        Some((
            vertex(shape, *triangle.get(edge)?)?,
            vertex(shape, *triangle.get((edge + 1) % 3)?)?,
        ))
    }

    fn middle(&self, key: Key) -> Option<Point> {
        let shape = self.shape(key.0)?;
        middle_of(shape, shape.triangles.get(usize::try_from(key.1).ok()?)?)
    }

    /// Whether the edge `edge` of `a` and the edge of `b` that leads back
    /// still meet: their ends lie within [`TOUCH`] of each other.
    fn edges_meet(&self, a: Key, edge: usize, b: Key) -> bool {
        let Some((from, to)) = self.edge_points(a, edge) else {
            return false;
        };
        let Some(back) = self.edge_onto(b, a) else {
            return false;
        };
        let Some((other_from, other_to)) = self.edge_points(b, back) else {
            return false;
        };
        (distance(from, other_to) <= TOUCH && distance(to, other_from) <= TOUCH)
            || (distance(from, other_from) <= TOUCH && distance(to, other_to) <= TOUCH)
    }
}

/// Whether a point lies within the open edges the move made, or where a
/// moved object stood, so that new paths may be laid there.
pub(super) fn freed(carry: &Carry, stood: &[&Surface], place: &Place, point: Point) -> bool {
    stood
        .iter()
        .any(|surface| surface.covers(point[0], point[1], FREED))
        || in_carved(carry, place, point)
        || carry.opened.iter().any(|(at, from, to)| {
            at == place && segment_distance(*from, *to, point) <= carry.gap + GAP_MARGIN
        })
}

fn middle_of(shape: &NavmeshShape, corners: &[u32; 3]) -> Option<Point> {
    Some(super::centroid(&[
        vertex(shape, corners[0])?,
        vertex(shape, corners[1])?,
        vertex(shape, corners[2])?,
    ]))
}

fn inside(a: Point, b: Point, c: Point, point: Point) -> bool {
    let sides = [
        crate::tin::orient(a, b, point),
        crate::tin::orient(b, c, point),
        crate::tin::orient(c, a, point),
    ];
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

fn distance(a: Point, b: Point) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// How far `point` lies from the segment from `from` to `to`, seen from
/// above.
fn segment_distance(from: Point, to: Point, point: Point) -> f64 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx * dx + dy * dy;
    let along = if length < super::EPSILON {
        0.0
    } else {
        (((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / length).clamp(0.0, 1.0)
    };
    (point[0] - from[0] - along * dx).hypot(point[1] - from[1] - along * dy)
}

/// The least of two points, axis by axis.
fn lowest(a: Point, b: Point) -> Point {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])]
}

/// The greatest of two points, axis by axis.
fn highest(a: Point, b: Point) -> Point {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
}

/// How far a corner where carried triangles meet the paths around may
/// slide along that edge and stay where it is, in game units (about a
/// metre): the carried triangle beside it leans a little instead, and
/// the edge still meets the paths around.
pub const SLIDE: f64 = 72.0;

/// Whether a corner of carried triangles at `at`, which the move takes to
/// `to`, stays where it is: it lies on edges where the carried triangles
/// meet the paths around (`seams`, their directions), and moves by no more
/// than [`TOUCH`] or slides along all of them by no more than [`SLIDE`].
fn stays_put(seams: &[Point], at: Point, to: Point) -> bool {
    let shift = [to[0] - at[0], to[1] - at[1], to[2] - at[2]];
    let length = distance(at, to);
    if seams.is_empty() {
        return false;
    }
    if length <= TOUCH {
        return true;
    }
    length <= SLIDE
        && shift[2].abs() <= TOUCH
        && seams.iter().all(|direction| {
            let along = direction[0].hypot(direction[1]);
            along > super::EPSILON
                && (shift[0] * direction[1] - shift[1] * direction[0]).abs() / along <= TOUCH
        })
}

/// Points every `step` game units inside the triangles taken out in
/// `place` because a moved object now stands on them, on the plane of
/// each: where new paths may be laid around the object.
pub(super) fn carved_points(carry: &Carry, place: &Place, step: f64) -> Vec<Point> {
    let mut found = Vec::new();
    for (at, [a, b, c]) in &carry.carved {
        if at != place {
            continue;
        }
        let (min, max) = (
            [a, b, c].iter().fold([f64::MAX; 2], |low, corner| {
                [low[0].min(corner[0]), low[1].min(corner[1])]
            }),
            [a, b, c].iter().fold([f64::MIN; 2], |high, corner| {
                [high[0].max(corner[0]), high[1].max(corner[1])]
            }),
        );
        let mut x = (min[0] / step).ceil() * step;
        while x <= max[0] {
            let mut y = (min[1] / step).ceil() * step;
            while y <= max[1] {
                let point = [x, y, 0.0];
                if inside(*a, *b, *c, point)
                    && let Some(height) = super::height_in(*a, *b, *c, point)
                {
                    found.push([x, y, height]);
                }
                y += step;
            }
            x += step;
        }
    }
    found
}

/// Whether a point lies, seen from above, on a triangle taken out in
/// `place` because a moved object now stands on it.
pub(super) fn in_carved(carry: &Carry, place: &Place, point: Point) -> bool {
    carry
        .carved
        .iter()
        .any(|(at, [a, b, c])| at == place && inside(*a, *b, *c, point))
}

/// The corners of the swimming triangles of `near` that `carried` moves away
/// with a moved object (they keep their numbers, so a repair does not list
/// them as taken out): where they stood, what is laid is water too.
pub(super) fn swimming_moved(
    near: &NearHidden,
    carried: &[Carried],
    swimming: &[BTreeSet<u32>],
) -> Vec<[Point; 3]> {
    let mut swum = Vec::new();
    for each in carried {
        let (Some(before), Some(water)) =
            (near.navmeshes.get(each.navmesh), swimming.get(each.navmesh))
        else {
            continue;
        };
        for number in each
            .triangles
            .iter()
            .filter(|number| water.contains(number))
        {
            if let Some(corners) = triangle_of(before, *number) {
                swum.push(corners);
            }
        }
    }
    swum
}
