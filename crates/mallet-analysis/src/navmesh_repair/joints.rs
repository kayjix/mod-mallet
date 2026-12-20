//! Corner-only joints between new paths and the paths around them.
//!
//! Characters step from one triangle of the paths to the next over a shared
//! edge, never over a shared corner (ADR 0052; [`crate::reachability`] only
//! follows the edges a mesh names). Two stretches of paths that meet at one
//! corner and at no edge are therefore two separate places, though they look
//! joined on the map. Laying paths anew leaves such joints now and then: a
//! new fan of triangles whose last edge ends at the corner of an old one.
//!
//! This pass finds them in one mesh: a corner where the triangles around it
//! fall into more than one fan, no edge path leading from one fan to the
//! other around the corner. Where the floor between two fans is walkable
//! (not steeper than the paths are laid, nothing solid stands in it, and no
//! other triangle lies over it) one triangle is laid in the gap, over the
//! open edge of one fan and the open edge of the other, so that they share
//! edges. Where it is not, they stay apart and are counted.
//!
//! Only joints with at least one new triangle are looked at: the paths the
//! game made itself are left as they are.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};
use mallet_core::facts::objects::Place;

use super::build::Built;
use super::limits::{LEAST_FILL_DOUBLED, MIN_UPWARD};
use super::upward;
use crate::contact::Point;
use crate::forest::{join, root};
use crate::tin::orient;
use crate::walkways::Surface;

/// The widest gap, in game units, that one triangle closes between two
/// fans: the far side of the new triangle. About seven metres. This is wider
/// than the slits closed between roads (160): the triangle always has the
/// shared corner as its third point and only fills the wedge between paths
/// that already touch there, and a solid, a steep floor or another triangle
/// in it refuses it.
const SPAN: f64 = 512.0;

/// Two triangles whose heights are further apart than this, in game units,
/// do not lie over each other: a floor and a bridge, or two storeys.
const LEVEL: f64 = 128.0;

/// Triangles that only touch, seen from above, by less than this, in game
/// units, do not overlap.
const TOUCHING: f64 = 1e-3;

/// How many triangles are laid at one corner at most.
const MOST_PER_CORNER: usize = 8;

/// What the joint repair found and did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Joints {
    /// Corners where new paths and the paths around them, or two stretches
    /// of new paths, met only at the corner.
    pub found: u32,
    /// The triangles laid in the gaps to join them.
    pub triangles: u32,
    /// Corners that stay joined at the corner only. The counts below tell
    /// why, each corner in one of them, by the narrowest gap at it.
    pub left: u32,
    /// Of those left, how many because the floor between is too steep.
    pub steep: u32,
    /// Of those left, how many because something solid stands in the gap.
    pub solid: u32,
    /// Of those left, how many because the gap is wider than a triangle
    /// closes, or still open after as many triangles as are laid at one
    /// corner.
    pub wide: u32,
    /// Of those left, how many because another triangle lies over the gap,
    /// or the triangle laid in it lay over paths that stay and was taken
    /// out again.
    pub covered: u32,
    /// Of those left, how many because the triangle in the gap would be a
    /// splinter or turn the other way than the paths it joins.
    pub misshapen: u32,
    /// Of those left, how many because a triangle beside the gap cannot be
    /// read.
    pub unread: u32,
    /// Of those left, how many because no open edge of one fan faces an
    /// open edge of another: there is nothing to lay a triangle on.
    pub closed_in: u32,
}

/// Why the triangle of a gap is not laid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    /// The gap is wider than a triangle closes.
    Wide,
    /// The triangle would be a splinter.
    Thin,
    /// The triangle would turn the other way than a triangle it joins.
    Turned,
    /// A triangle it joins cannot be read.
    Unread,
    /// The floor in the gap is too steep.
    Steep,
    /// Something solid stands in the gap.
    Solid,
    /// Another triangle lies over the gap.
    Covered,
}

impl Joints {
    /// What both counts together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            found: self.found.saturating_add(other.found),
            triangles: self.triangles.saturating_add(other.triangles),
            left: self.left.saturating_add(other.left),
            steep: self.steep.saturating_add(other.steep),
            solid: self.solid.saturating_add(other.solid),
            wide: self.wide.saturating_add(other.wide),
            covered: self.covered.saturating_add(other.covered),
            misshapen: self.misshapen.saturating_add(other.misshapen),
            unread: self.unread.saturating_add(other.unread),
            closed_in: self.closed_in.saturating_add(other.closed_in),
        }
    }

    /// Counts one corner left for `why`; for no gap at all where `None`.
    fn leave(&mut self, why: Option<Refusal>) {
        self.left = self.left.saturating_add(1);
        let count = match why {
            Some(Refusal::Steep) => &mut self.steep,
            Some(Refusal::Solid) => &mut self.solid,
            Some(Refusal::Wide) => &mut self.wide,
            Some(Refusal::Covered) => &mut self.covered,
            Some(Refusal::Thin | Refusal::Turned) => &mut self.misshapen,
            Some(Refusal::Unread) => &mut self.unread,
            None => &mut self.closed_in,
        };
        *count = count.saturating_add(1);
    }

    /// Counts `corners` more as left because the triangle laid at each lay
    /// over paths that stay and was taken out again.
    pub(super) fn leave_covered(&mut self, corners: u32) {
        self.left = self.left.saturating_add(corners);
        self.covered = self.covered.saturating_add(corners);
    }
}

/// A corner of the mesh, by its place.
type Corner = [i32; 3];

/// A triangle of the mesh and which of its corners lies at the corner in
/// question.
type Pin = (u32, usize);

/// What a mesh got by the repair, for the caller to write down.
#[derive(Debug, Default)]
pub(crate) struct Laid {
    /// Each new triangle: its number, and the two triangles it joins.
    pub triangles: Vec<(u32, u32, u32)>,
    /// What was found and done.
    pub joints: Joints,
}

/// The function that says whether a solid stands on a triangle of paths.
pub(crate) type Blocked<'a> = &'a dyn Fn([Point; 3]) -> bool;

/// The test of `surfaces`: whether one of them stands in the way on a
/// triangle with these corners, as for a triangle of the paths that is cut
/// for it (see [`super::stood_in`]).
pub(crate) fn blocked_by(surfaces: &[Surface]) -> impl Fn([Point; 3]) -> bool + '_ {
    move |corners| {
        let middle = super::centroid(&corners);
        surfaces
            .iter()
            .filter(|surface| !surface.carries_anywhere(middle))
            .any(|surface| surface.blocks_any(corners) || surface.crosses(corners))
    }
}

/// Joins the corner-only joints in the meshes of `built`, new ones and the
/// game's meshes it changes, and counts them in `built.joints`.
pub(super) fn join_built(built: &mut Built, blocked: Blocked<'_>) {
    let started = std::time::Instant::now();
    let mut total = Joints::default();
    for mesh in &mut built.repair.navmeshes {
        // Inside a house the game's own paths are kept as they are: a
        // triangle more there only lowers the score against them.
        if matches!(mesh.after.place, Place::Interior { .. }) {
            continue;
        }
        let fresh: BTreeSet<u32> = mesh.added.iter().chain(&mesh.moved).copied().collect();
        if fresh.is_empty() {
            continue;
        }
        let laid = join_shape(&mut mesh.after, &mesh.removed, Some(&fresh), blocked);
        for (number, first, second) in &laid.triangles {
            mesh.added.push(*number);
            if mesh.water.contains(first) || mesh.water.contains(second) {
                mesh.water.insert(*number);
            }
        }
        total = total.plus(laid.joints);
    }
    for created in &mut built.created {
        if matches!(created.shape.place, Place::Interior { .. }) {
            continue;
        }
        let laid = join_shape(&mut created.shape, &BTreeSet::new(), None, blocked);
        for (number, first, second) in &laid.triangles {
            if created.water.contains(first) || created.water.contains(second) {
                created.water.insert(*number);
            }
        }
        total = total.plus(laid.joints);
    }
    built.joints = built.joints.plus(total);
    let spent = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    built.timings.joints = built.timings.joints.saturating_add(spent);
    built.timings.total = built.timings.total.saturating_add(spent);
}

/// Joins the corner-only joints of `shape` that involve a triangle of
/// `fresh` (any, if `None`), leaving the triangles of `removed` out of it.
/// New triangles are appended to the mesh, after the others.
pub(crate) fn join_shape(
    shape: &mut NavmeshShape,
    removed: &BTreeSet<u32>,
    fresh: Option<&BTreeSet<u32>>,
    blocked: Blocked<'_>,
) -> Laid {
    let mut laid = Laid::default();
    if shape.edges.len() != shape.triangles.len() {
        return laid;
    }
    let mut pins = incident(shape, removed);
    let mut made: BTreeSet<u32> = BTreeSet::new();
    let keys: Vec<Corner> = pins.keys().copied().collect();
    for key in keys {
        let mut found = false;
        for _ in 0..MOST_PER_CORNER {
            let list = pins.get(&key).cloned().unwrap_or_default();
            if list.len() < 2 {
                break;
            }
            let fans = fans(shape, &list);
            let is_new =
                |number: u32| made.contains(&number) || fresh.is_none_or(|f| f.contains(&number));
            if fans.len() < 2 || !fans.iter().flatten().any(|(number, _)| is_new(*number)) {
                break;
            }
            if !found {
                found = true;
                laid.joints.found = laid.joints.found.saturating_add(1);
            }
            let Some(gap) = best(shape, &pins, &fans, &is_new, blocked) else {
                break;
            };
            let Some(number) = lay(shape, &mut pins, &gap) else {
                break;
            };
            made.insert(number);
            laid.triangles.push((number, gap.first.0, gap.second.0));
            laid.joints.triangles = laid.joints.triangles.saturating_add(1);
        }
        if found {
            let list = pins.get(&key).cloned().unwrap_or_default();
            let fans = fans(shape, &list);
            let is_new =
                |number: u32| made.contains(&number) || fresh.is_none_or(|f| f.contains(&number));
            if fans.len() >= 2 && fans.iter().flatten().any(|(number, _)| is_new(*number)) {
                laid.joints
                    .leave(why_left(shape, &pins, &fans, &is_new, blocked));
            }
        }
    }
    laid
}

/// How many corners of `shape` are met only at the corner by a triangle of
/// `fresh` (any, if `None`), leaving the triangles of `removed` out of it:
/// what [`join_shape`] would count as found.
#[must_use]
pub fn count_joints(
    shape: &NavmeshShape,
    removed: &BTreeSet<u32>,
    fresh: Option<&BTreeSet<u32>>,
) -> u32 {
    let pins = incident(shape, removed);
    let mut count = 0u32;
    for list in pins.values() {
        if list.len() < 2 {
            continue;
        }
        let fans = fans(shape, list);
        if fans.len() >= 2
            && fans
                .iter()
                .flatten()
                .any(|(number, _)| fresh.is_none_or(|f| f.contains(number)))
        {
            count = count.saturating_add(1);
        }
    }
    count
}

/// The corner `corner` (0 to 2) of triangle `number`: its number in the
/// mesh and where it lies.
fn at(shape: &NavmeshShape, number: u32, corner: usize) -> Option<(u32, Corner)> {
    let list = shape.triangles.get(usize::try_from(number).ok()?)?;
    let index = *list.get(corner % 3)?;
    let vertex = *shape.vertices.get(usize::try_from(index).ok()?)?;
    Some((index, vertex))
}

fn point(corner: Corner) -> Point {
    corner.map(f64::from)
}

fn corners(shape: &NavmeshShape, number: u32) -> Option<[Point; 3]> {
    Some([
        point(at(shape, number, 0)?.1),
        point(at(shape, number, 1)?.1),
        point(at(shape, number, 2)?.1),
    ])
}

fn edge(shape: &NavmeshShape, number: u32, edge: usize) -> Option<&Beyond> {
    shape.edges.get(usize::try_from(number).ok()?)?.get(edge)
}

/// The triangles that are part of the paths, by each place one of their
/// corners lies at.
fn incident(shape: &NavmeshShape, removed: &BTreeSet<u32>) -> BTreeMap<Corner, Vec<Pin>> {
    let mut map: BTreeMap<Corner, Vec<Pin>> = BTreeMap::new();
    for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
        if removed.contains(&number) {
            continue;
        }
        let places: Vec<Corner> = (0..3)
            .filter_map(|corner| at(shape, number, corner).map(|(_, place)| place))
            .collect();
        let [first, second, third] = places[..] else {
            continue;
        };
        if first == second || second == third || first == third {
            continue;
        }
        for (corner, place) in places.into_iter().enumerate() {
            map.entry(place).or_default().push((number, corner));
        }
    }
    map
}

/// The fans of triangles around one corner: triangles that share an edge
/// that ends there, or are joined by an edge, or both lead on to the same
/// neighbouring mesh. A triangle whose edge leads to another mesh counts
/// as joined to every other that leads to it: the way around is not known.
fn fans(shape: &NavmeshShape, pins: &[Pin]) -> Vec<Vec<Pin>> {
    let mut parent: Vec<usize> = (0..pins.len()).collect();
    let others = |(number, corner): Pin| -> [Option<Corner>; 2] {
        [
            at(shape, number, corner + 1).map(|(_, place)| place),
            at(shape, number, corner + 2).map(|(_, place)| place),
        ]
    };
    let mut neighbours: HashMap<&mallet_core::facts::RecordId, usize> = HashMap::new();
    for (i, pin) in pins.iter().enumerate() {
        for (j, other) in pins.iter().enumerate().skip(i + 1) {
            let (mine, theirs) = (others(*pin), others(*other));
            let shared = mine
                .iter()
                .flatten()
                .any(|place| theirs.iter().flatten().any(|each| each == place));
            let named = [pin.1, (pin.1 + 2) % 3].iter().any(|edge_of| {
                matches!(edge(shape, pin.0, *edge_of), Some(Beyond::Triangle(to)) if *to == other.0)
            }) || [other.1, (other.1 + 2) % 3].iter().any(|edge_of| {
                matches!(edge(shape, other.0, *edge_of), Some(Beyond::Triangle(to)) if *to == pin.0)
            });
            if shared || named {
                join(&mut parent, i, j);
            }
        }
        for edge_of in [pin.1, (pin.1 + 2) % 3] {
            if let Some(Beyond::Link { navmesh, .. }) = edge(shape, pin.0, edge_of) {
                match neighbours.get(navmesh) {
                    Some(first) => join(&mut parent, i, *first),
                    None => {
                        neighbours.insert(navmesh, i);
                    }
                }
            }
        }
    }
    let mut groups: Vec<(usize, Vec<Pin>)> = Vec::new();
    for (i, pin) in pins.iter().enumerate() {
        let own = root(&mut parent, i);
        match groups.iter_mut().find(|(each, _)| *each == own) {
            Some((_, members)) => members.push(*pin),
            None => groups.push((own, vec![*pin])),
        }
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

/// A gap between two fans that one triangle can close: it lies on the open
/// edge `first` of one fan, from the corner to `a`, and on the open edge
/// `second` of the other, from `b` to the corner.
#[derive(Debug, Clone, Copy)]
struct Gap {
    /// The triangle of the first fan, and its edge.
    first: (u32, usize),
    /// The triangle of the second fan, and its edge.
    second: (u32, usize),
    /// The corner's number in the mesh and where it lies.
    corner: (u32, Corner),
    a: (u32, Corner),
    b: (u32, Corner),
    /// How far apart `a` and `b` lie.
    span: f64,
}

/// Every gap between two of `fans` that a triangle could close, as far as
/// the edges go, where one of the two fans is new.
fn gaps(shape: &NavmeshShape, fans: &[Vec<Pin>], is_new: &dyn Fn(u32) -> bool) -> Vec<Gap> {
    let mut found = Vec::new();
    for (i, from) in fans.iter().enumerate() {
        for (j, to) in fans.iter().enumerate() {
            if i == j
                || !(from.iter().any(|(number, _)| is_new(*number))
                    || to.iter().any(|(number, _)| is_new(*number)))
            {
                continue;
            }
            for &(t, k) in from {
                if !matches!(edge(shape, t, k), Some(Beyond::Nothing)) {
                    continue;
                }
                let (Some(here), Some(a)) = (at(shape, t, k), at(shape, t, k + 1)) else {
                    continue;
                };
                for &(u, l) in to {
                    let back = (l + 2) % 3;
                    if !matches!(edge(shape, u, back), Some(Beyond::Nothing)) {
                        continue;
                    }
                    let Some(b) = at(shape, u, back) else {
                        continue;
                    };
                    found.push(Gap {
                        first: (t, k),
                        second: (u, back),
                        corner: here,
                        a,
                        b,
                        span: (f64::from(a.1[0] - b.1[0])).hypot(f64::from(a.1[1] - b.1[1])),
                    });
                }
            }
        }
    }
    found
}

/// The narrowest gap between two of `fans` that one triangle closes.
fn best(
    shape: &NavmeshShape,
    pins: &BTreeMap<Corner, Vec<Pin>>,
    fans: &[Vec<Pin>],
    is_new: &dyn Fn(u32) -> bool,
    blocked: Blocked<'_>,
) -> Option<Gap> {
    let mut best: Option<Gap> = None;
    for gap in gaps(shape, fans, is_new) {
        if best.is_some_and(|known| known.span <= gap.span) {
            continue;
        }
        if closes(shape, pins, &gap, blocked) {
            best = Some(gap);
        }
    }
    best
}

/// Why a corner stays open: the refusal of the narrowest gap between two of
/// `fans`; `None` where there is no gap, no open edge of one fan facing an
/// open edge of another. Where the narrowest gap could be closed and the
/// corner is still open (as many triangles were laid at it as are laid at
/// one corner, [`MOST_PER_CORNER`]), it counts as too wide: the triangles
/// laid did not close it.
fn why_left(
    shape: &NavmeshShape,
    pins: &BTreeMap<Corner, Vec<Pin>>,
    fans: &[Vec<Pin>],
    is_new: &dyn Fn(u32) -> bool,
    blocked: Blocked<'_>,
) -> Option<Refusal> {
    let narrowest = gaps(shape, fans, is_new)
        .into_iter()
        .min_by(|a, b| a.span.total_cmp(&b.span))?;
    Some(refusal(shape, pins, &narrowest, blocked).unwrap_or(Refusal::Wide))
}

/// Why the triangle of `gap` may not be laid, if it may not: it must turn
/// the way the others do, not be too small or too wide, be no steeper than
/// paths are laid, nothing solid may stand on it and no other triangle may
/// lie over it.
fn refusal(
    shape: &NavmeshShape,
    pins: &BTreeMap<Corner, Vec<Pin>>,
    gap: &Gap,
    blocked: Blocked<'_>,
) -> Option<Refusal> {
    if gap.span > SPAN {
        return Some(Refusal::Wide);
    }
    let new = [point(gap.a.1), point(gap.corner.1), point(gap.b.1)];
    let turn = orient(new[0], new[1], new[2]);
    if turn.abs() < LEAST_FILL_DOUBLED {
        return Some(Refusal::Thin);
    }
    for (number, _) in [gap.first, gap.second] {
        let Some(own) = corners(shape, number) else {
            return Some(Refusal::Unread);
        };
        if orient(own[0], own[1], own[2]) * turn <= 0.0 {
            return Some(Refusal::Turned);
        }
    }
    if upward(new) < MIN_UPWARD {
        return Some(Refusal::Steep);
    }
    if blocked(new) {
        return Some(Refusal::Solid);
    }
    let (low, high) = footprint(&new);
    pins.values()
        .flatten()
        .filter(|(_, corner)| *corner == 0)
        .filter_map(|(number, _)| corners(shape, *number))
        .filter(|other| {
            let (other_low, other_high) = footprint(other);
            other_low[0] < high[0]
                && low[0] < other_high[0]
                && other_low[1] < high[1]
                && low[1] < other_high[1]
        })
        .any(|other| lies_over(&new, &other))
        .then_some(Refusal::Covered)
}

/// The lowest and highest east and north of a triangle.
pub(super) fn footprint(triangle: &[Point; 3]) -> ([f64; 2], [f64; 2]) {
    triangle
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(low, high), corner| {
            (
                [low[0].min(corner[0]), low[1].min(corner[1])],
                [high[0].max(corner[0]), high[1].max(corner[1])],
            )
        })
}

/// Whether the triangle of `gap` may be laid.
fn closes(
    shape: &NavmeshShape,
    pins: &BTreeMap<Corner, Vec<Pin>>,
    gap: &Gap,
    blocked: Blocked<'_>,
) -> bool {
    refusal(shape, pins, gap, blocked).is_none()
}

/// Whether two triangles overlap seen from above, at heights less than
/// [`LEVEL`] apart; touching along an edge or at a corner is no overlap.
pub(super) fn lies_over(a: &[Point; 3], b: &[Point; 3]) -> bool {
    let heights = |triangle: &[Point; 3]| {
        triangle
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), corner| {
                (low.min(corner[2]), high.max(corner[2]))
            })
    };
    let ((low_a, high_a), (low_b, high_b)) = (heights(a), heights(b));
    if low_a > high_b + LEVEL || low_b > high_a + LEVEL {
        return false;
    }
    let project = |triangle: &[Point; 3], axis: [f64; 2]| {
        triangle
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), corner| {
                let along = corner[0] * axis[0] + corner[1] * axis[1];
                (low.min(along), high.max(along))
            })
    };
    for triangle in [a, b] {
        let [first, second, third] = *triangle;
        for (from, to) in [(first, second), (second, third), (third, first)] {
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let length = dx.hypot(dy);
            if length < 1e-9 {
                continue;
            }
            let axis = [-dy / length, dx / length];
            let ((min_a, max_a), (min_b, max_b)) = (project(a, axis), project(b, axis));
            if max_a <= min_b + TOUCHING || max_b <= min_a + TOUCHING {
                return false;
            }
        }
    }
    true
}

/// Lays the triangle of `gap`: over the corner, `a` and `b`, joined to the
/// two fans and to a triangle that has the edge from `a` to `b` open the
/// other way. Returns its number.
fn lay(shape: &mut NavmeshShape, pins: &mut BTreeMap<Corner, Vec<Pin>>, gap: &Gap) -> Option<u32> {
    let number = u32::try_from(shape.triangles.len()).ok()?;
    // An open edge from a to b the other way: join it.
    let mut third = Beyond::Nothing;
    let mut partner: Option<(u32, usize)> = None;
    for (other, corner) in pins.get(&gap.a.1).into_iter().flatten() {
        if at(shape, *other, corner + 1).map(|(_, place)| place) == Some(gap.b.1)
            && matches!(edge(shape, *other, *corner), Some(Beyond::Nothing))
        {
            partner = Some((*other, *corner));
            third = Beyond::Triangle(*other);
            break;
        }
    }
    shape.triangles.push([gap.a.0, gap.corner.0, gap.b.0]);
    shape.edges.push([
        Beyond::Triangle(gap.first.0),
        Beyond::Triangle(gap.second.0),
        third,
    ]);
    for (other, side) in [gap.first, gap.second] {
        if let Some(beyond) = shape
            .edges
            .get_mut(usize::try_from(other).ok()?)
            .and_then(|edges| edges.get_mut(side))
        {
            *beyond = Beyond::Triangle(number);
        }
    }
    if let Some((other, side)) = partner
        && let Some(beyond) = shape
            .edges
            .get_mut(usize::try_from(other).ok()?)
            .and_then(|edges| edges.get_mut(side))
    {
        *beyond = Beyond::Triangle(number);
    }
    for (corner, place) in [gap.a.1, gap.corner.1, gap.b.1].into_iter().enumerate() {
        pins.entry(place).or_default().push((number, corner));
    }
    Some(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mallet_core::facts::RecordId;
    use mallet_core::facts::objects::Place;

    fn id() -> RecordId {
        RecordId::new("Skyrim.esm", 0x100)
    }

    /// Triangles on a flat floor, joined where they share an edge.
    fn mesh(vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
        let mut edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        for (index, triangle) in triangles.iter().enumerate() {
            for side in 0..3 {
                let (a, b) = (triangle[side], triangle[(side + 1) % 3]);
                if let Some(other) = triangles
                    .iter()
                    .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
                {
                    edges[index][side] = Beyond::Triangle(u32::try_from(other).unwrap());
                }
            }
        }
        NavmeshShape {
            id: id(),
            plugin: "Test.esp".to_owned(),
            used: true,
            place: Place::Exterior { worldspace: id() },
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    /// Two triangles that meet at the corner (0,0) only: one to the
    /// north-east, one to the south-west, an empty wedge on either side.
    fn corner_only() -> NavmeshShape {
        mesh(
            vec![
                [0, 0, 0],
                [200, 0, 0],
                [0, 200, 0],
                [-200, 0, 0],
                [0, -200, 0],
            ],
            vec![[0, 1, 2], [0, 3, 4]],
        )
    }

    fn nothing(_: [Point; 3]) -> bool {
        false
    }

    #[test]
    fn two_triangles_that_meet_at_a_corner_are_found_and_joined() {
        let mut shape = corner_only();
        assert_eq!(count_joints(&shape, &BTreeSet::new(), None), 1);
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        assert_eq!(laid.joints.found, 1);
        assert_eq!(laid.joints.triangles, 1);
        assert_eq!(laid.joints.left, 0);
        assert_eq!(shape.triangles.len(), 3);
        // The new triangle shares an edge with each.
        let new = shape.edges.get(2).unwrap();
        assert!(new.contains(&Beyond::Triangle(0)));
        assert!(new.contains(&Beyond::Triangle(1)));
        assert_eq!(count_joints(&shape, &BTreeSet::new(), None), 0);
    }

    #[test]
    fn a_solid_in_the_gap_keeps_the_fans_apart_and_counts_them() {
        let mut shape = corner_only();
        let solid = |_: [Point; 3]| true;
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &solid);
        assert_eq!(laid.joints.found, 1);
        assert_eq!(laid.joints.triangles, 0);
        assert_eq!(laid.joints.left, 1);
        assert_eq!(laid.joints.solid, 1);
        assert_eq!((laid.joints.steep, laid.joints.wide), (0, 0));
        assert_eq!(shape.triangles.len(), 2);
    }

    #[test]
    fn a_gap_too_steep_is_left() {
        let mut shape = corner_only();
        // The far corners of the south-west triangle lie 600 units up.
        shape.vertices[3] = [-200, 0, 600];
        shape.vertices[4] = [0, -200, 600];
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        assert_eq!(laid.joints.triangles, 0);
        assert_eq!(laid.joints.left, 1);
        assert_eq!(laid.joints.steep, 1);
        assert_eq!((laid.joints.solid, laid.joints.wide), (0, 0));
    }

    #[test]
    fn a_gap_wider_than_a_triangle_closes_is_left() {
        let mut shape = mesh(
            vec![
                [0, 0, 0],
                [2000, 0, 0],
                [0, 2000, 0],
                [-2000, 0, 0],
                [0, -2000, 0],
            ],
            vec![[0, 1, 2], [0, 3, 4]],
        );
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        assert_eq!(laid.joints.triangles, 0);
        assert_eq!(laid.joints.left, 1);
        assert_eq!(laid.joints.wide, 1);
        assert_eq!((laid.joints.steep, laid.joints.solid), (0, 0));
    }

    #[test]
    fn triangles_already_joined_by_an_edge_around_the_corner_are_no_joint() {
        // A fan of two triangles around the corner (0,0).
        let shape = mesh(
            vec![[0, 0, 0], [200, 0, 0], [0, 200, 0], [-200, 0, 0]],
            vec![[0, 1, 2], [0, 2, 3]],
        );
        assert_eq!(count_joints(&shape, &BTreeSet::new(), None), 0);
    }

    #[test]
    fn only_joints_with_a_new_triangle_are_touched() {
        let mut shape = corner_only();
        let fresh: BTreeSet<u32> = BTreeSet::new();
        let laid = join_shape(&mut shape, &BTreeSet::new(), Some(&fresh), &nothing);
        assert_eq!(laid.joints.found, 0);
        assert_eq!(shape.triangles.len(), 2);
        let fresh: BTreeSet<u32> = [1].into_iter().collect();
        let laid = join_shape(&mut shape, &BTreeSet::new(), Some(&fresh), &nothing);
        assert_eq!(laid.joints.triangles, 1);
    }

    #[test]
    fn a_cut_triangle_is_no_part_of_the_paths() {
        let mut shape = corner_only();
        let removed: BTreeSet<u32> = [1].into_iter().collect();
        let laid = join_shape(&mut shape, &removed, None, &nothing);
        assert_eq!(laid.joints.found, 0);
        assert_eq!(shape.triangles.len(), 2);
    }

    #[test]
    fn a_triangle_over_another_is_not_laid() {
        // A third triangle lies in the north-west wedge, from the same
        // height: the wedge is taken.
        let mut shape = mesh(
            vec![
                [0, 0, 0],
                [200, 0, 0],
                [0, 200, 0],
                [-200, 0, 0],
                [0, -200, 0],
                [-300, 300, 0],
                [-300, 400, 0],
                [-200, 400, 0],
            ],
            vec![[0, 1, 2], [0, 3, 4], [5, 6, 7]],
        );
        // Only the wedge between the two fans on the west side is free of
        // the third triangle's footprint when it lies on the east side; here
        // the new triangle may lie on either side, and must not lie over
        // another.
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        for number in 0..shape.triangles.len() {
            for other in (number + 1)..shape.triangles.len() {
                let a = corners(&shape, u32::try_from(number).unwrap()).unwrap();
                let b = corners(&shape, u32::try_from(other).unwrap()).unwrap();
                assert!(!lies_over(&a, &b), "{number} and {other} overlap");
            }
        }
        assert!(laid.joints.found >= 1);
    }

    #[test]
    fn a_corner_left_because_paths_lie_over_the_gap_is_counted_for_that() {
        // A triangle lies in each of the two wedges between the fans.
        let mut shape = mesh(
            vec![
                [0, 0, 0],
                [200, 0, 0],
                [0, 200, 0],
                [-200, 0, 0],
                [0, -200, 0],
                [-100, 20, 0],
                [-20, 100, 0],
                [-100, 100, 0],
                [100, -20, 0],
                [20, -100, 0],
                [100, -100, 0],
            ],
            vec![[0, 1, 2], [0, 3, 4], [5, 6, 7], [8, 9, 10]],
        );
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        assert_eq!((laid.joints.found, laid.joints.triangles), (1, 0));
        assert_eq!(
            laid.joints,
            Joints {
                found: 1,
                left: 1,
                covered: 1,
                ..Joints::default()
            }
        );
    }

    #[test]
    fn a_corner_with_no_open_edge_to_lay_a_triangle_on_is_counted_for_that() {
        // The edges at the corner lead to triangles elsewhere in the mesh.
        let mut shape = corner_only();
        shape.vertices.extend([
            [900, 900, 0],
            [1000, 900, 0],
            [900, 1000, 0],
            [1900, 900, 0],
            [2000, 900, 0],
            [1900, 1000, 0],
        ]);
        shape.triangles.extend([[5, 6, 7], [8, 9, 10]]);
        shape.edges = vec![
            [Beyond::Triangle(2), Beyond::Nothing, Beyond::Triangle(2)],
            [Beyond::Triangle(3), Beyond::Nothing, Beyond::Triangle(3)],
            [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing],
            [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing],
        ];
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        assert_eq!(
            laid.joints,
            Joints {
                found: 1,
                left: 1,
                closed_in: 1,
                ..Joints::default()
            }
        );
        assert_eq!(shape.triangles.len(), 4);
    }

    #[test]
    fn a_joint_taken_out_again_for_what_lies_over_it_is_left_as_covered() {
        let mut joints = Joints {
            found: 3,
            triangles: 2,
            left: 1,
            steep: 1,
            ..Joints::default()
        };
        joints.leave_covered(2);
        assert_eq!((joints.left, joints.steep, joints.covered), (3, 1, 2));
    }

    fn built_over(shape: NavmeshShape, added: Vec<u32>, water: &[u32]) -> Built {
        let mut built = Built::default();
        built.repair.navmeshes.push(super::super::RepairedNavmesh {
            navmesh: 0,
            after: shape,
            removed: BTreeSet::new(),
            added,
            water: water.iter().copied().collect(),
            moved: BTreeSet::new(),
            blocked: BTreeSet::new(),
        });
        built
    }

    #[test]
    fn the_pass_over_a_built_repair_joins_and_counts() {
        let mut built = built_over(corner_only(), vec![1], &[]);
        join_built(&mut built, &nothing);
        assert_eq!(built.joints.found, 1);
        assert_eq!(built.joints.triangles, 1);
        let mesh = &built.repair.navmeshes[0];
        assert_eq!(mesh.added, vec![1, 2]);
        assert_eq!(mesh.after.triangles.len(), 3);
    }

    #[test]
    fn a_joint_triangle_beside_water_is_water() {
        let mut built = built_over(corner_only(), vec![1], &[0]);
        join_built(&mut built, &nothing);
        assert!(built.repair.navmeshes[0].water.contains(&2));
    }

    #[test]
    fn nothing_new_nothing_joined() {
        let mut built = built_over(corner_only(), Vec::new(), &[]);
        join_built(&mut built, &nothing);
        assert_eq!(built.joints, Joints::default());
        assert_eq!(built.repair.navmeshes[0].after.triangles.len(), 2);
    }

    #[test]
    fn interiors_are_left_as_they_are() {
        let mut shape = corner_only();
        shape.place = Place::Interior { cell: id() };
        let mut built = built_over(shape, vec![1], &[]);
        join_built(&mut built, &nothing);
        assert_eq!(built.joints, Joints::default());
        assert_eq!(built.repair.navmeshes[0].after.triangles.len(), 2);
    }

    #[test]
    fn a_triangle_that_lies_far_off_does_not_cover_the_gap() {
        let mut shape = corner_only();
        shape
            .vertices
            .extend([[5000, 5000, 0], [5200, 5000, 0], [5000, 5200, 0]]);
        shape.triangles.push([5, 6, 7]);
        shape
            .edges
            .push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
        let laid = join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        assert_eq!(laid.joints.triangles, 1);
    }

    #[test]
    fn edges_stay_pairwise_consistent() {
        let mut shape = corner_only();
        join_shape(&mut shape, &BTreeSet::new(), None, &nothing);
        for (number, edges) in shape.edges.iter().enumerate() {
            for beyond in edges {
                if let Beyond::Triangle(other) = beyond {
                    let back = shape.edges.get(*other as usize).unwrap();
                    assert!(back.contains(&Beyond::Triangle(u32::try_from(number).unwrap())));
                }
            }
        }
    }
}

#[cfg(test)]
mod never_panics {
    use proptest::prelude::*;

    use super::*;
    use mallet_core::facts::RecordId;
    use mallet_core::facts::objects::Place;

    proptest! {
        #[test]
        fn on_any_soup_of_triangles(
            vertices in prop::collection::vec([-600i32..600, -600i32..600, -200i32..200], 0..12),
            triangles in prop::collection::vec([0u32..14, 0u32..14, 0u32..14], 0..10),
            edges in prop::collection::vec([0u32..12, 0u32..12, 0u32..12], 0..10),
            cut in prop::collection::btree_set(0u32..12, 0..4),
            all in any::<bool>(),
        ) {
            let id = RecordId::new("Skyrim.esm", 1);
            let edges = edges
                .into_iter()
                .map(|[a, b, c]| [Beyond::Triangle(a), Beyond::Nothing, Beyond::Triangle(c.min(b))])
                .collect();
            let mut shape = NavmeshShape {
                id: id.clone(),
                plugin: "Test.esp".to_owned(),
                used: true,
                place: Place::Exterior { worldspace: id },
                place_name: None,
                vertices,
                triangles,
                edges,
                doors: Vec::new(),
            };
            let fresh: BTreeSet<u32> = (0..6).collect();
            let blocked = |_: [Point; 3]| false;
            let before = shape.triangles.len();
            let _ = count_joints(&shape, &cut, (!all).then_some(&fresh));
            let laid = join_shape(&mut shape, &cut, (!all).then_some(&fresh), &blocked);
            prop_assert_eq!(shape.triangles.len(), before + laid.triangles.len());
            prop_assert!(laid.joints.left <= laid.joints.found);
            // Every corner left is counted for one reason.
            let joints = laid.joints;
            prop_assert_eq!(
                joints.steep
                    + joints.solid
                    + joints.wide
                    + joints.covered
                    + joints.misshapen
                    + joints.unread
                    + joints.closed_in,
                joints.left
            );
        }
    }
}
