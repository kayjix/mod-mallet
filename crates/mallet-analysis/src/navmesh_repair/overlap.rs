//! Old triangles given back that lie under new ones (package 17).
//!
//! The relay gives back cut triangles, the generator lays new ones around
//! them. Where a given-back triangle and a new one lie over each other
//! (seen from above, within a step in height), the written mesh would have
//! two walkable triangles on top of each other. This finds those pairs and
//! takes the new triangles out of the meshes of a repair, as a repair of its
//! own kind never writes them.

use std::collections::{BTreeMap, BTreeSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::Place;

use super::build::{CLIMB, plane_at};
use super::generate::triangle_of;
use super::{Built, pockets};
use crate::geometry::mesh_vertex;
use crate::reachability::{SNAP, SpotState, reach_spots};

type Point = [f64; 3];

/// The least area, in square game units, two triangles must share seen from
/// above to count as lying over each other: triangles that only meet along an
/// edge, or that a corner's rounding makes touch, do not.
const LEAST_SHARED: f64 = 4.0;

/// A given-back triangle and a new one that lie over each other: the old one
/// by mesh (its place in [`NearHidden::navmeshes`]) and number, the new one
/// likewise (a repaired mesh, so the same place).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Stacked {
    pub(super) restored: (usize, u32),
    pub(super) new: (usize, u32),
}

/// Whether two triangles lie over each other seen from above, sharing at
/// least [`LEAST_SHARED`] square units, and at the shared part's middle no
/// more than a step apart in height.
pub(super) fn lie_over_each_other(a: &[Point; 3], b: &[Point; 3]) -> bool {
    let (low_a, high_a) = bounds(a);
    let (low_b, high_b) = bounds(b);
    if high_a[0] < low_b[0] || high_b[0] < low_a[0] || high_a[1] < low_b[1] || high_b[1] < low_a[1]
    {
        return false;
    }
    let clipped = clip(&anticlockwise(a), &anticlockwise(b));
    if clipped.len() < 3 {
        return false;
    }
    let area = shoelace(&clipped).abs() / 2.0;
    if area < LEAST_SHARED {
        return false;
    }
    let count = f64::from(u32::try_from(clipped.len()).unwrap_or(u32::MAX));
    let middle = [
        clipped.iter().map(|point| point[0]).sum::<f64>() / count,
        clipped.iter().map(|point| point[1]).sum::<f64>() / count,
    ];
    match (
        plane_at(a, middle[0], middle[1]),
        plane_at(b, middle[0], middle[1]),
    ) {
        (Some(first), Some(second)) => (first - second).abs() <= CLIMB,
        _ => false,
    }
}

fn bounds(corners: &[Point; 3]) -> ([f64; 2], [f64; 2]) {
    corners
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(low, high), corner| {
            (
                [low[0].min(corner[0]), low[1].min(corner[1])],
                [high[0].max(corner[0]), high[1].max(corner[1])],
            )
        })
}

fn shoelace(polygon: &[[f64; 2]]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum()
}

fn anticlockwise(corners: &[Point; 3]) -> Vec<[f64; 2]> {
    let flat: Vec<[f64; 2]> = corners
        .iter()
        .map(|corner| [corner[0], corner[1]])
        .collect();
    if shoelace(&flat) < 0.0 {
        flat.into_iter().rev().collect()
    } else {
        flat
    }
}

/// `subject` cut to the inside of the anticlockwise convex `window`.
fn clip(subject: &[[f64; 2]], window: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut polygon = subject.to_vec();
    for (from, to) in window.iter().zip(window.iter().cycle().skip(1)) {
        if polygon.is_empty() {
            break;
        }
        let side = |point: [f64; 2]| {
            (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
        };
        let mut next = Vec::with_capacity(polygon.len() + 2);
        for (current, following) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let (a, b) = (side(*current), side(*following));
            if a >= 0.0 {
                next.push(*current);
            }
            if (a >= 0.0) != (b >= 0.0) {
                let share = a / (a - b);
                next.push([
                    current[0] + (following[0] - current[0]) * share,
                    current[1] + (following[1] - current[1]) * share,
                ]);
            }
        }
        polygon = next;
    }
    polygon
}

/// How many new triangles laid into the repaired meshes lie over a triangle
/// of the paths that stays (a measure for probes: the new triangles that
/// stand on old ones).
pub fn new_over_kept(near: &NearHidden, built: &Built) -> usize {
    let mut old: Vec<[Point; 3]> = Vec::new();
    for mesh in &built.repair.navmeshes {
        let Some(shape) = near.navmeshes.get(mesh.navmesh) else {
            continue;
        };
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if !mesh.removed.contains(&number)
                && let Some(corners) = triangle_of(shape, number)
            {
                old.push(corners);
            }
        }
    }
    let mut count = 0;
    for mesh in &built.repair.navmeshes {
        for number in &mesh.added {
            if let Some(corners) = triangle_of(&mesh.after, *number)
                && old.iter().any(|other| lie_over_each_other(&corners, other))
            {
                count += 1;
            }
        }
    }
    count
}
/// Every given-back triangle of `restored` (mesh of `near`, number) that
/// lies over a new triangle laid into a repaired mesh.
pub(super) fn find(
    near: &NearHidden,
    built: &Built,
    restored: &BTreeSet<(usize, u32)>,
) -> Vec<Stacked> {
    let mut old: Vec<((usize, u32), [Point; 3])> = Vec::new();
    for (index, number) in restored {
        let removed = built
            .repair
            .navmeshes
            .iter()
            .any(|mesh| mesh.navmesh == *index && mesh.removed.contains(number));
        if removed {
            continue;
        }
        if let Some(corners) = near
            .navmeshes
            .get(*index)
            .and_then(|shape| triangle_of(shape, *number))
        {
            old.push(((*index, *number), corners));
        }
    }
    let mut found = Vec::new();
    for mesh in &built.repair.navmeshes {
        for number in &mesh.added {
            let Some(corners) = triangle_of(&mesh.after, *number) else {
                continue;
            };
            for (key, other) in &old {
                if lie_over_each_other(&corners, other) {
                    found.push(Stacked {
                        restored: *key,
                        new: (mesh.navmesh, *number),
                    });
                }
            }
        }
    }
    found.sort_unstable();
    found
}

/// Takes the new triangles `drop` (mesh of `near`, number) out of the
/// repaired meshes: the numbers of the new triangles behind them move up,
/// and every edge that led onto a dropped one leads nowhere. The corners they
/// used stay in the mesh. A door entered on a dropped triangle goes to its
/// heir in `heirs` (a triangle of the old paths that lies there), else it is
/// lost.
#[allow(clippy::too_many_lines)]
pub(super) fn drop_new(
    built: &mut Built,
    drop: &BTreeSet<(usize, u32)>,
    heirs: &BTreeMap<(usize, u32), (usize, u32)>,
) {
    if drop.is_empty() {
        return;
    }
    // By mesh id: how the numbers of that mesh move.
    let mut moves: BTreeMap<RecordId, Moves> = BTreeMap::new();
    for mesh in &built.repair.navmeshes {
        let gone: BTreeSet<u32> = drop
            .iter()
            .filter(|(index, number)| *index == mesh.navmesh && mesh.added.contains(number))
            .map(|(_, number)| *number)
            .collect();
        if !gone.is_empty() {
            moves.insert(mesh.after.id.clone(), Moves { gone });
        }
    }
    if moves.is_empty() {
        return;
    }
    let mut lost = Vec::new();
    for mesh in &mut built.repair.navmeshes {
        let own = moves.get(&mesh.after.id);
        for edges in &mut mesh.after.edges {
            for edge in edges {
                *edge = match edge {
                    Beyond::Triangle(number) => match own {
                        Some(own) => own
                            .beyond(*number)
                            .map_or(Beyond::Nothing, Beyond::Triangle),
                        None => Beyond::Triangle(*number),
                    },
                    Beyond::Link { navmesh, triangle } => match moves.get(navmesh) {
                        Some(other) => {
                            other
                                .beyond(*triangle)
                                .map_or(Beyond::Nothing, |t| Beyond::Link {
                                    navmesh: navmesh.clone(),
                                    triangle: t,
                                })
                        }
                        None => Beyond::Link {
                            navmesh: navmesh.clone(),
                            triangle: *triangle,
                        },
                    },
                    Beyond::Nothing => Beyond::Nothing,
                };
            }
        }
        let Some(own) = own else { continue };
        let mut number = 0u32;
        mesh.after.triangles.retain(|_| {
            let keep = !own.gone.contains(&number);
            number += 1;
            keep
        });
        let mut number = 0u32;
        mesh.after.edges.retain(|_| {
            let keep = !own.gone.contains(&number);
            number += 1;
            keep
        });
        let navmesh = mesh.navmesh;
        mesh.after.doors.retain(|(triangle, door)| {
            if own.gone.contains(triangle) {
                lost.push(((navmesh, *triangle), door.clone()));
                return false;
            }
            true
        });
        for (triangle, _) in &mut mesh.after.doors {
            *triangle = own.shifted(*triangle);
        }
        mesh.added = mesh
            .added
            .iter()
            .filter(|number| !own.gone.contains(number))
            .map(|number| own.shifted(*number))
            .collect();
        mesh.water = mesh
            .water
            .iter()
            .filter(|number| !own.gone.contains(number))
            .map(|number| own.shifted(*number))
            .collect();
        mesh.moved = mesh
            .moved
            .iter()
            .filter(|number| !own.gone.contains(number))
            .map(|number| own.shifted(*number))
            .collect();
    }
    // Meshes made new for cells without paths link into the repaired ones.
    for created in &mut built.created {
        for edges in &mut created.shape.edges {
            for edge in edges {
                if let Beyond::Link { navmesh, triangle } = edge
                    && let Some(other) = moves.get(navmesh)
                {
                    *edge = other
                        .beyond(*triangle)
                        .map_or(Beyond::Nothing, |t| Beyond::Link {
                            navmesh: navmesh.clone(),
                            triangle: t,
                        });
                }
            }
        }
    }
    for (at, door) in lost {
        let heir = heirs.get(&at).and_then(|heir| {
            built
                .repair
                .navmeshes
                .iter_mut()
                .find(|mesh| mesh.navmesh == heir.0)
                .map(|mesh| (mesh, heir.1))
        });
        if let Some((mesh, number)) = heir {
            if !mesh.after.doors.contains(&(number, door.clone())) {
                mesh.after.doors.push((number, door));
            }
        } else if !built.repair.lost_doors.contains(&door) {
            built.repair.lost_doors.push(door);
        }
    }
}

/// Cuts the given-back triangles `cut` (mesh of `near`, number) out of the
/// paths again: nothing leads onto them or away from them, and a door
/// entered on one is lost.
pub(super) fn cut_again(built: &mut Built, cut: &BTreeSet<(usize, u32)>) {
    let mut ids: BTreeMap<RecordId, BTreeSet<u32>> = BTreeMap::new();
    let mut lost = Vec::new();
    for mesh in &mut built.repair.navmeshes {
        let own: BTreeSet<u32> = cut
            .iter()
            .filter(|(index, _)| *index == mesh.navmesh)
            .map(|(_, number)| *number)
            .collect();
        if own.is_empty() {
            continue;
        }
        mesh.removed.extend(own.iter().copied());
        mesh.blocked.extend(own.iter().copied());
        mesh.after.doors.retain(|(triangle, door)| {
            if own.contains(triangle) {
                lost.push(door.clone());
                return false;
            }
            true
        });
        ids.insert(mesh.after.id.clone(), own);
    }
    let leads_onto = |own: Option<&BTreeSet<u32>>, edge: &Beyond| match edge {
        Beyond::Nothing => false,
        Beyond::Triangle(number) => own.is_some_and(|own| own.contains(number)),
        Beyond::Link { navmesh, triangle } => ids
            .get(navmesh)
            .is_some_and(|other| other.contains(triangle)),
    };
    for mesh in &mut built.repair.navmeshes {
        let own = ids.get(&mesh.after.id);
        for (number, edges) in (0u32..).zip(mesh.after.edges.iter_mut()) {
            let cut_here = own.is_some_and(|own| own.contains(&number));
            for edge in edges {
                if cut_here || leads_onto(own, edge) {
                    *edge = Beyond::Nothing;
                }
            }
        }
    }
    for created in &mut built.created {
        for edges in &mut created.shape.edges {
            for edge in edges {
                if leads_onto(None, edge) {
                    *edge = Beyond::Nothing;
                }
            }
        }
    }
    for door in lost {
        if !built.repair.lost_doors.contains(&door) {
            built.repair.lost_doors.push(door);
        }
    }
}

/// How far, seen from above, two ends of open edges may lie apart and still
/// be one corner.
const SAME_CORNER: f64 = 10.0;

/// How far apart in height two such ends may lie.
const SAME_HEIGHT: f64 = CLIMB;

/// The square of [`SAME_CORNER`] units a coordinate lies in.
#[allow(clippy::cast_possible_truncation)]
fn corner_key(value: f64) -> i64 {
    (value / SAME_CORNER).floor().clamp(-1.0e12, 1.0e12) as i64
}

/// An open edge of a triangle of a repaired mesh.
struct OpenEdge {
    mesh: usize,
    triangle: u32,
    edge: usize,
    from: Point,
    to: Point,
    /// Whether the triangle is a new one or a given-back one.
    subject: bool,
}

/// Joins the open edges of a new or given-back triangle to an open edge of
/// another triangle of a repaired mesh that runs the other way over the same
/// two corners (within [`SAME_CORNER`] seen from above and [`SAME_HEIGHT`] in
/// height): where two paths meet along an edge, characters walk across it.
/// Returns how many edges were joined.
#[allow(clippy::too_many_lines)]
pub(super) fn stitch(
    near: &NearHidden,
    built: &mut Built,
    restored: &BTreeSet<(usize, u32)>,
) -> usize {
    let mut open: Vec<OpenEdge> = Vec::new();
    for (position, mesh) in built.repair.navmeshes.iter().enumerate() {
        let old = near
            .navmeshes
            .get(mesh.navmesh)
            .map_or(0, |shape| u32::try_from(shape.triangles.len()).unwrap_or(0));
        for (number, edges) in (0u32..).zip(&mesh.after.edges) {
            if mesh.removed.contains(&number) {
                continue;
            }
            let subject = number >= old || restored.contains(&(mesh.navmesh, number));
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond != Beyond::Nothing {
                    continue;
                }
                let Some(corners) = mesh
                    .after
                    .triangles
                    .get(usize::try_from(number).unwrap_or(usize::MAX))
                else {
                    continue;
                };
                let (Some(from), Some(to)) = (
                    corners.get(edge).and_then(|v| mesh_vertex(&mesh.after, *v)),
                    corners
                        .get((edge + 1) % 3)
                        .and_then(|v| mesh_vertex(&mesh.after, *v)),
                ) else {
                    continue;
                };
                open.push(OpenEdge {
                    mesh: position,
                    triangle: number,
                    edge,
                    from,
                    to,
                    subject,
                });
            }
        }
    }
    let key = |at: Point| (corner_key(at[0]), corner_key(at[1]));
    let mut by_start: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (index, edge) in open.iter().enumerate() {
        by_start.entry(key(edge.from)).or_default().push(index);
    }
    let close = |a: Point, b: Point| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME_CORNER && (a[2] - b[2]).abs() <= SAME_HEIGHT
    };
    let mut joins: Vec<(usize, usize)> = Vec::new();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    for (index, edge) in open.iter().enumerate() {
        if taken.contains(&index) {
            continue;
        }
        // The other edge starts where this one ends and ends where it starts.
        let (kx, ky) = key(edge.to);
        let mut found: Option<(f64, usize)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for other in by_start.get(&(kx + dx, ky + dy)).into_iter().flatten() {
                    let Some(candidate) = open.get(*other) else {
                        continue;
                    };
                    if *other == index
                        || taken.contains(other)
                        || !(edge.subject || candidate.subject)
                        || (candidate.mesh == edge.mesh && candidate.triangle == edge.triangle)
                        || !close(candidate.from, edge.to)
                        || !close(candidate.to, edge.from)
                    {
                        continue;
                    }
                    // The edge whose ends lie nearest to this one's.
                    let apart = (candidate.from[0] - edge.to[0])
                        .hypot(candidate.from[1] - edge.to[1])
                        + (candidate.to[0] - edge.from[0]).hypot(candidate.to[1] - edge.from[1]);
                    if found.is_none_or(|(known, _)| apart < known) {
                        found = Some((apart, *other));
                    }
                }
            }
        }
        if let Some((_, other)) = found {
            taken.insert(index);
            taken.insert(other);
            joins.push((index, other));
        }
    }
    let ids: Vec<RecordId> = built
        .repair
        .navmeshes
        .iter()
        .map(|mesh| mesh.after.id.clone())
        .collect();
    let mut count = 0;
    for (first, second) in joins {
        let (Some(a), Some(b)) = (open.get(first), open.get(second)) else {
            continue;
        };
        for (from, to) in [(a, b), (b, a)] {
            let link = if from.mesh == to.mesh {
                Beyond::Triangle(to.triangle)
            } else if let Some(id) = ids.get(to.mesh) {
                Beyond::Link {
                    navmesh: id.clone(),
                    triangle: to.triangle,
                }
            } else {
                continue;
            };
            if let Some(slot) = built
                .repair
                .navmeshes
                .get_mut(from.mesh)
                .and_then(|mesh| {
                    mesh.after
                        .edges
                        .get_mut(usize::try_from(from.triangle).unwrap_or(usize::MAX))
                })
                .and_then(|edges| edges.get_mut(from.edge))
            {
                *slot = link;
            }
        }
        count += 1;
    }
    count
}

/// The places (doors, markers, furniture) near a region and the paths of the
/// place before the repair, to see which of them the repair keeps reaching.
pub(super) struct Spots<'a> {
    destinations: Vec<PlacedDestination>,
    positions: Vec<[f64; 3]>,
    reached_before: Vec<bool>,
    near: &'a NearHidden,
    place: &'a Place,
}

impl<'a> Spots<'a> {
    /// The destinations of `destinations` that stand in `place` within
    /// `reach` units of the box `region`, and which of them the paths of
    /// `near` reach today.
    pub(super) fn new(
        near: &'a NearHidden,
        place: &'a Place,
        region: ([f64; 2], [f64; 2]),
        destinations: &[PlacedDestination],
    ) -> Self {
        let reach = SNAP + 64.0;
        let destinations: Vec<PlacedDestination> = destinations
            .iter()
            .filter(|destination| {
                let [x, y, _] = destination.position.map(f64::from);
                &destination.place == place
                    && x >= region.0[0] - reach
                    && x <= region.1[0] + reach
                    && y >= region.0[1] - reach
                    && y <= region.1[1] + reach
            })
            .cloned()
            .collect();
        let spots: Vec<[f64; 3]> = destinations
            .iter()
            .map(|destination| destination.position.map(f64::from))
            .collect();
        let before: Vec<NavmeshShape> = near
            .navmeshes
            .iter()
            .filter(|shape| shape.used && &shape.place == place)
            .cloned()
            .collect();
        let reached_before = reached(&before, &destinations, &spots);
        Self {
            destinations,
            positions: spots,
            reached_before,
            near,
            place,
        }
    }

    /// How many of the places the paths reach today `built` no longer
    /// reaches.
    fn lost(&self, built: &Built) -> usize {
        if self.destinations.is_empty() {
            return 0;
        }
        let mut after: Vec<NavmeshShape> = Vec::new();
        for (index, shape) in self.near.navmeshes.iter().enumerate() {
            if !shape.used || &shape.place != self.place {
                continue;
            }
            let repaired = built
                .repair
                .navmeshes
                .iter()
                .find(|mesh| mesh.navmesh == index);
            after.push(repaired.map_or_else(|| shape.clone(), |mesh| mesh.after.clone()));
        }
        after.extend(
            built
                .created
                .iter()
                .filter(|mesh| &mesh.shape.place == self.place)
                .map(|mesh| mesh.shape.clone()),
        );
        let now = reached(&after, &self.destinations, &self.positions);
        self.reached_before
            .iter()
            .zip(&now)
            .filter(|(before, now)| **before && !**now)
            .count()
    }
}

fn reached(
    shapes: &[NavmeshShape],
    destinations: &[PlacedDestination],
    spots: &[[f64; 3]],
) -> Vec<bool> {
    reach_spots(shapes, destinations, spots)
        .iter()
        .map(|spot| spot.state == SpotState::Reached)
        .collect()
}

/// What a repair costs for the comparison of two ways to resolve an overlap:
/// the triangles of the old paths torn away from the part they belong to,
/// and, far heavier, the doors and the places lost.
fn cost(near: &NearHidden, built: &Built, spots: &Spots<'_>) -> usize {
    pockets::torn_away(near, built)
        + 1000 * built.repair.lost_doors.len()
        + 1000 * spots.lost(built)
}

/// Gets rid of the given-back triangles `restored` that lie under new
/// ones, group by group (a group is the pairs that share a triangle): the
/// new triangles are dropped, or the given-back ones cut again, whichever
/// keeps the paths together better (the new ones on a tie: the old paths
/// are what the game has); where neither keeps them as well as they were
/// the overlap stays, the join matters more. Returns how many given-back
/// triangles were cut again.
pub(super) fn settle(
    near: &NearHidden,
    built: &mut Built,
    restored: &BTreeSet<(usize, u32)>,
    spots: &Spots<'_>,
) -> usize {
    let mut cut = 0;
    let mut base = cost(near, built, spots);
    // The given-back triangles already looked at: their numbers do not move
    // when new triangles are dropped, the new ones' do.
    let mut seen: BTreeSet<(usize, u32)> = BTreeSet::new();
    loop {
        let stacked = find(near, built, restored);
        let heirs: BTreeMap<(usize, u32), (usize, u32)> = stacked
            .iter()
            .map(|pair| (pair.new, pair.restored))
            .collect();
        let Some(cluster) = clusters(&stacked)
            .into_iter()
            .find(|cluster| cluster.iter().any(|pair| !seen.contains(&pair.restored)))
        else {
            break;
        };
        let new: BTreeSet<(usize, u32)> = cluster.iter().map(|pair| pair.new).collect();
        let old: BTreeSet<(usize, u32)> = cluster.iter().map(|pair| pair.restored).collect();
        seen.extend(old.iter().copied());
        let mut dropped = built.clone();
        drop_new(&mut dropped, &new, &heirs);
        stitch(near, &mut dropped, restored);
        let mut recut = built.clone();
        cut_again(&mut recut, &old);
        let (by_drop, by_cut) = (cost(near, &dropped, spots), cost(near, &recut, spots));
        if by_drop <= by_cut && by_drop <= base {
            *built = dropped;
            base = by_drop;
        } else if by_cut <= base {
            *built = recut;
            base = by_cut;
            cut += old.len();
        }
    }
    cut
}

/// The pairs of `stacked` grouped by what hangs together: pairs that share a
/// given-back or a new triangle are one group.
pub(super) fn clusters(stacked: &[Stacked]) -> Vec<Vec<Stacked>> {
    let mut group_of: BTreeMap<(bool, (usize, u32)), usize> = BTreeMap::new();
    let mut groups: Vec<Vec<Stacked>> = Vec::new();
    let mut merged_into: Vec<usize> = Vec::new();
    let root = |merged_into: &[usize], mut at: usize| {
        while let Some(up) = merged_into.get(at).copied() {
            if up == at {
                break;
            }
            at = up;
        }
        at
    };
    for pair in stacked {
        let keys = [(false, pair.restored), (true, pair.new)];
        let mut target: Option<usize> = None;
        for key in keys {
            let Some(found) = group_of.get(&key).copied() else {
                continue;
            };
            let found = root(&merged_into, found);
            match target {
                None => target = Some(found),
                Some(first) if first != found => {
                    let moved = groups.get_mut(found).map_or_else(Vec::new, std::mem::take);
                    if let Some(group) = groups.get_mut(first) {
                        group.extend(moved);
                    }
                    if let Some(slot) = merged_into.get_mut(found) {
                        *slot = first;
                    }
                }
                Some(_) => {}
            }
        }
        let target = target.unwrap_or_else(|| {
            groups.push(Vec::new());
            merged_into.push(groups.len() - 1);
            groups.len() - 1
        });
        if let Some(group) = groups.get_mut(target) {
            group.push(*pair);
        }
        for key in keys {
            group_of.insert(key, target);
        }
    }
    groups
        .into_iter()
        .filter(|group| !group.is_empty())
        .collect()
}
/// How the numbers of one mesh move when some of its triangles are dropped.
struct Moves {
    gone: BTreeSet<u32>,
}

impl Moves {
    /// The number a triangle has after the drop, `None` for a dropped one.
    fn beyond(&self, number: u32) -> Option<u32> {
        (!self.gone.contains(&number)).then(|| self.shifted(number))
    }

    /// The number of a triangle that stays.
    fn shifted(&self, number: u32) -> u32 {
        let before = self.gone.range(..number).count();
        number.saturating_sub(u32::try_from(before).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::navmeshes::NavmeshShape;

    use super::super::{PathsRepair, RepairedNavmesh};
    use super::*;

    fn flat(corners: [[f64; 2]; 3], height: f64) -> [Point; 3] {
        corners.map(|[x, y]| [x, y, height])
    }

    #[test]
    fn triangles_over_each_other_at_one_height_are_found() {
        let a = flat([[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]], 0.0);
        let b = flat([[10.0, 10.0], [110.0, 10.0], [10.0, 110.0]], 20.0);
        assert!(lie_over_each_other(&a, &b));
        // Wound the other way round makes no difference.
        let c = [b[0], b[2], b[1]];
        assert!(lie_over_each_other(&a, &c));
    }

    #[test]
    fn triangles_a_floor_apart_or_only_touching_are_not() {
        let a = flat([[0.0, 0.0], [100.0, 0.0], [0.0, 100.0]], 0.0);
        let floor_above = flat([[10.0, 10.0], [110.0, 10.0], [10.0, 110.0]], 300.0);
        assert!(!lie_over_each_other(&a, &floor_above));
        // The other half of the square: they share the diagonal only.
        let beside = flat([[100.0, 0.0], [100.0, 100.0], [0.0, 100.0]], 0.0);
        assert!(!lie_over_each_other(&a, &beside));
        let away = flat([[200.0, 0.0], [300.0, 0.0], [200.0, 100.0]], 0.0);
        assert!(!lie_over_each_other(&a, &away));
    }

    /// A strip of squares east, two triangles each, in one mesh whose first
    /// `old` triangles are the game's and the rest new; every neighbour is
    /// linked both ways.
    fn strip_mesh(squares: u32, old: u32) -> Built {
        use mallet_core::facts::objects::Place;

        let mut vertices = Vec::new();
        for column in 0..=squares {
            let x = i32::try_from(column).unwrap_or(0) * 100;
            vertices.push([x, 0, 0]);
            vertices.push([x, 100, 0]);
        }
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        for square in 0..squares {
            let (a, b, c, d) = (square * 2, square * 2 + 1, square * 2 + 2, square * 2 + 3);
            triangles.push([a, c, d]);
            triangles.push([a, d, b]);
        }
        let count = triangles.len();
        let mut edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; count];
        for number in 0..count {
            if let Some(slot) = edges.get_mut(number).and_then(|each| each.get_mut(0)) {
                *slot = number
                    .checked_sub(1)
                    .and_then(|before| u32::try_from(before).ok())
                    .map_or(Beyond::Nothing, Beyond::Triangle);
            }
            if let Some(slot) = edges.get_mut(number).and_then(|each| each.get_mut(1)) {
                *slot = u32::try_from(number + 1)
                    .ok()
                    .filter(|next| (*next as usize) < count)
                    .map_or(Beyond::Nothing, Beyond::Triangle);
            }
        }
        let after = NavmeshShape {
            id: RecordId::new("Mod.esp", 0x800),
            plugin: "Mod.esp".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("Skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: vec![(old, RecordId::new("Mod.esp", 0x900))],
        };
        let total = u32::try_from(count).unwrap_or(0);
        Built {
            repair: PathsRepair {
                navmeshes: vec![RepairedNavmesh {
                    navmesh: 0,
                    after,
                    removed: BTreeSet::new(),
                    added: (old..total).collect(),
                    water: [old + 1, total - 1].into_iter().collect(),
                    moved: BTreeSet::new(),
                    blocked: BTreeSet::new(),
                }],
                ..PathsRepair::default()
            },
            ..Built::default()
        }
    }

    #[test]
    fn dropping_a_new_triangle_renumbers_the_ones_behind_it() {
        // Eight triangles: 0 to 3 old, 4 to 7 new; drop 5.
        let mut built = strip_mesh(4, 4);
        drop_new(&mut built, &BTreeSet::from([(0, 5)]), &BTreeMap::new());
        let Some(mesh) = built.repair.navmeshes.first() else {
            panic!("no mesh");
        };
        assert_eq!(mesh.after.triangles.len(), 7);
        assert_eq!(mesh.after.edges.len(), 7);
        assert_eq!(mesh.added, vec![4, 5, 6]);
        // 4 led on to 5 (gone): nowhere now; 6 (was 6) led back to 5 and on
        // to 7: it is 5 now, with nothing behind and 6 ahead.
        assert_eq!(mesh.after.edges[4][1], Beyond::Nothing);
        assert_eq!(mesh.after.edges[5][0], Beyond::Nothing);
        assert_eq!(mesh.after.edges[5][1], Beyond::Triangle(6));
        assert_eq!(mesh.after.edges[6][0], Beyond::Triangle(5));
        // The water flags follow their triangles: 5 was one, 7 is 6 now.
        assert_eq!(mesh.water, BTreeSet::from([6]));
        // The old ones are not touched.
        assert_eq!(mesh.after.edges[3][1], Beyond::Triangle(4));
        assert_eq!(mesh.after.doors.len(), 1);
    }

    #[test]
    fn an_old_triangle_is_never_dropped_as_a_new_one() {
        let mut built = strip_mesh(4, 4);
        let before = built.clone();
        drop_new(
            &mut built,
            &BTreeSet::from([(0, 2), (3, 6)]),
            &BTreeMap::new(),
        );
        assert_eq!(built, before);
    }

    #[test]
    fn pairs_that_share_a_triangle_are_one_cluster() {
        let pair = |restored: u32, new: u32| Stacked {
            restored: (0, restored),
            new: (0, new),
        };
        let groups = clusters(&[pair(1, 10), pair(2, 10), pair(3, 11), pair(1, 12)]);
        assert_eq!(groups.len(), 2, "{groups:?}");
        let sizes: BTreeSet<usize> = groups.iter().map(Vec::len).collect();
        assert_eq!(sizes, BTreeSet::from([1, 3]));
    }

    /// A chain of four triangles over two squares, as the game has it, and
    /// the repair of it that lays one new triangle (number 4) exactly over
    /// the second one, 5 units higher. `bridge` says whether the new one
    /// joins the first and third triangle (and the second, given back, leads
    /// nowhere), as a new triangle that carries the join does.
    fn chain_with_a_new_triangle_over_the_second(bridge: bool) -> (NearHidden, Built) {
        let old = strip_mesh(2, 4).repair.navmeshes.remove(0).after;
        let mut after = old.clone();
        after
            .vertices
            .extend([[0, 0, 5], [100, 100, 5], [0, 100, 5]]);
        after.triangles.push([6, 7, 8]);
        let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        if bridge {
            edges[0] = Beyond::Triangle(0);
            edges[1] = Beyond::Triangle(2);
            after.edges[0][1] = Beyond::Triangle(4);
            after.edges[2][0] = Beyond::Triangle(4);
            after.edges[1] = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        }
        after.edges.push(edges);
        let built = Built {
            repair: PathsRepair {
                navmeshes: vec![RepairedNavmesh {
                    navmesh: 0,
                    after,
                    removed: BTreeSet::new(),
                    added: vec![4],
                    water: BTreeSet::new(),
                    moved: BTreeSet::new(),
                    blocked: BTreeSet::new(),
                }],
                ..PathsRepair::default()
            },
            ..Built::default()
        };
        let near = NearHidden {
            navmeshes: vec![old],
            ground: Vec::new(),
        };
        (near, built)
    }

    fn no_spots(near: &NearHidden) -> Spots<'_> {
        let place = &near.navmeshes[0].place;
        Spots::new(near, place, ([0.0, 0.0], [200.0, 100.0]), &[])
    }

    #[test]
    fn a_new_triangle_over_a_given_back_one_is_dropped() {
        let (near, mut built) = chain_with_a_new_triangle_over_the_second(false);
        let restored = BTreeSet::from([(0, 1)]);
        assert_eq!(find(&near, &built, &restored).len(), 1);
        let cut = settle(&near, &mut built, &restored, &no_spots(&near));
        assert_eq!(cut, 0);
        let mesh = &built.repair.navmeshes[0];
        assert!(mesh.added.is_empty(), "the new triangle is dropped");
        assert_eq!(mesh.after.triangles.len(), 4);
        assert_eq!(find(&near, &built, &restored).len(), 0);
    }

    #[test]
    fn where_the_new_triangle_carries_the_join_the_given_back_one_is_cut_again() {
        let (near, mut built) = chain_with_a_new_triangle_over_the_second(true);
        let restored = BTreeSet::from([(0, 1)]);
        let cut = settle(&near, &mut built, &restored, &no_spots(&near));
        assert_eq!(cut, 1);
        let mesh = &built.repair.navmeshes[0];
        assert_eq!(mesh.added, vec![4], "the new triangle stays");
        assert!(mesh.removed.contains(&1), "the given-back one is cut");
        assert_eq!(find(&near, &built, &restored).len(), 0);
    }

    #[test]
    fn open_edges_that_meet_are_joined() {
        let (near, mut built) = chain_with_a_new_triangle_over_the_second(false);
        // Cut the link between the first two old triangles on both sides: the
        // old ones meet along an edge again, and the stitch finds it.

        built.repair.navmeshes[0].after.edges[0][1] = Beyond::Nothing;
        built.repair.navmeshes[0].after.edges[1][0] = Beyond::Nothing;
        let restored = BTreeSet::from([(0, 0), (0, 1)]);
        assert!(stitch(&near, &mut built, &restored) >= 1);
        // Every link the stitch made is answered on the other side.
        let after = &built.repair.navmeshes[0].after.edges;
        for (number, edges) in after.iter().enumerate() {
            for edge in edges {
                if let Beyond::Triangle(other) = edge {
                    let back = Beyond::Triangle(u32::try_from(number).unwrap());
                    assert!(
                        after[*other as usize].contains(&back),
                        "{number} -> {other}"
                    );
                }
            }
        }
    }

    #[test]
    fn two_edges_a_few_units_apart_are_joined_but_not_a_gap_a_character_cannot_step() {
        let after = strip_mesh(1, 0).repair.navmeshes.remove(0).after;
        let near = NearHidden {
            navmeshes: vec![NavmeshShape {
                vertices: Vec::new(),
                triangles: Vec::new(),
                edges: Vec::new(),
                doors: Vec::new(),
                ..after.clone()
            }],
            ground: Vec::new(),
        };
        let mesh_with = |gap: [i32; 3]| {
            let mut shape = after.clone();
            // Triangle 0 ends on the edge from (100, 0) to (100, 100); triangle
            // 1 starts there and ends `gap` away from (100, 0): the edges run
            // the other way round over the same two corners, nearly.
            shape.vertices = vec![
                [0, 0, 0],
                [100, 0, 0],
                [100, 100, 0],
                [100 + gap[0], gap[1], gap[2]],
                [200, 50, 0],
            ];
            shape.triangles = vec![[0, 1, 2], [2, 3, 4]];
            shape.edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; 2];
            shape.doors.clear();
            Built {
                repair: PathsRepair {
                    navmeshes: vec![RepairedNavmesh {
                        navmesh: 0,
                        after: shape,
                        removed: BTreeSet::new(),
                        added: vec![0, 1],
                        water: BTreeSet::new(),
                        moved: BTreeSet::new(),
                        blocked: BTreeSet::new(),
                    }],
                    ..PathsRepair::default()
                },
                ..Built::default()
            }
        };

        // 8 units sideways and 24 up: a step.
        let mut near_gap = mesh_with([8, 0, 24]);
        assert_eq!(stitch(&near, &mut near_gap, &BTreeSet::new()), 1);
        let edges = &near_gap.repair.navmeshes[0].after.edges;
        assert_eq!(edges[0][1], Beyond::Triangle(1));
        assert_eq!(edges[1][0], Beyond::Triangle(0));
        // 30 units up: no step.
        let mut far_gap = mesh_with([8, 0, 90]);
        assert_eq!(stitch(&near, &mut far_gap, &BTreeSet::new()), 0);
    }
}
