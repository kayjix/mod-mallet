//! Cutting a new triangle along the outline of an old one (package 17).
//!
//! Where a new triangle lies over an old one and neither dropping the new
//! one nor cutting the old one again spares the join, nor can a corner be
//! moved out from under it, the new triangle is cut along the line of the
//! old one's edge: what lies on the far side of the line, away from the old
//! triangle, stays (one triangle or two), what lies on the old triangle's
//! side goes. The cut side then lies on the old triangle's edge, and the two
//! are joined there where the old edge leads nowhere. Every other edge of
//! the new triangle keeps what it led to, so that what it joined stays
//! joined.

use std::collections::BTreeSet;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NearHidden};

use super::generate::triangle_of;
use super::overlap::{Costs, OldGrid, Spots, kept_old};
use super::{Built, RepairedNavmesh};

type Point = [f64; 3];

/// What must stay of a new triangle, as a share of its area: a cut that
/// leaves less is no cut but a drop, which the rule tried first.
const LEAST_SHARE: f64 = 0.5;

/// The least area, in square game units, of each triangle a cut leaves.
const LEAST_AREA: f64 = 8.0;

/// How far past the old edge's ends, in game units, the cut side may reach
/// and still be joined to that edge.
const END_SLACK: f64 = 8.0;

/// How far beyond the old triangle's edge, in game units, the cut is made: the
/// corners the cut makes are rounded to whole units, which must not push them
/// back under the old triangle (along a long edge a unit is many square units).
const CUT_MARGIN: f64 = 1.5;

/// The most cuts made for one place.
const MOST_CUTS: usize = 64;

/// A corner of what stays of a new triangle: where it lies, the corner of
/// the mesh it is where it is one, and which edge of the new triangle the
/// side that starts at it lies on (`None`: the cut side).
#[derive(Debug, Clone, Copy)]
struct Corner {
    at: Point,
    vertex: Option<u32>,
    side: Option<usize>,
}

/// Cuts the new triangles that still lie over old ones along the old ones'
/// edges, where that costs the paths nothing. Returns how many were cut.
pub(super) fn trim(near: &NearHidden, built: &mut Built, spots: &Spots<'_>) -> usize {
    let costs = Costs::new(near, spots);
    let grid = OldGrid::new(near, &kept_old(near, built));
    let mut base = costs.partial(built) + costs.places(built);
    let mut tried: BTreeSet<((usize, u32), (usize, u32))> = BTreeSet::new();
    let mut done = 0;
    while done < MOST_CUTS {
        let found = grid
            .find(built)
            .into_iter()
            .find(|pair| !tried.contains(&(pair.restored, pair.new)));
        let Some(pair) = found else { break };
        tried.insert((pair.restored, pair.new));
        let Some(old) = near
            .navmeshes
            .get(pair.restored.0)
            .and_then(|shape| triangle_of(shape, pair.restored.1))
        else {
            continue;
        };
        for candidate in candidates(built, pair.restored, &old, pair.new) {
            let quick = costs.partial(&candidate);
            if quick > base {
                continue;
            }
            let cost = quick + costs.places(&candidate);
            if cost <= base {
                *built = candidate;
                base = cost;
                done += 1;
                break;
            }
        }
    }
    done
}

/// The versions of `built` with the new triangle `new` cut along an edge of
/// the old triangle `old` (mesh and number `at`), the one that keeps most of
/// the new triangle first.
fn candidates(built: &Built, at: (usize, u32), old: &[Point; 3], new: (usize, u32)) -> Vec<Built> {
    let Some(position) = built
        .repair
        .navmeshes
        .iter()
        .position(|mesh| mesh.navmesh == new.0)
    else {
        return Vec::new();
    };
    let Some(mesh) = built.repair.navmeshes.get(position) else {
        return Vec::new();
    };
    if !mesh.added.contains(&new.1) {
        return Vec::new();
    }
    let Some(corners) = triangle_of(&mesh.after, new.1) else {
        return Vec::new();
    };
    let whole = flat_area(&corners);
    let middle = [
        (old[0][0] + old[1][0] + old[2][0]) / 3.0,
        (old[0][1] + old[1][1] + old[2][1]) / 3.0,
    ];
    let mut options: Vec<(f64, usize, Vec<Corner>)> = Vec::new();
    for edge in 0..3 {
        let (Some(start), Some(end)) = (old.get(edge), old.get((edge + 1) % 3)) else {
            continue;
        };
        let Some(kept) = keep_outside(mesh, new.1, &corners, start, end, middle) else {
            continue;
        };
        let area = polygon_area(&kept);
        if area >= whole * LEAST_SHARE && area >= LEAST_AREA {
            options.push((area, edge, kept));
        }
    }
    options.sort_by(|a, b| b.0.total_cmp(&a.0));
    options
        .into_iter()
        .filter_map(|(_, edge, kept)| {
            let mut cut = built.clone();
            apply(&mut cut, position, new.1, &kept, at, edge, old).then_some(cut)
        })
        .collect()
}

/// What stays of the triangle `corners` (number `number` of `mesh`) beyond
/// the line through `start` and `end`, on the side away from `middle`; `None`
/// where the line does not cut it or nothing stays.
fn keep_outside(
    mesh: &RepairedNavmesh,
    number: u32,
    corners: &[Point; 3],
    start: &Point,
    end: &Point,
    middle: [f64; 2],
) -> Option<Vec<Corner>> {
    let ids = mesh.after.triangles.get(usize::try_from(number).ok()?)?;
    let along = [end[0] - start[0], end[1] - start[1]];
    let length = along[0].hypot(along[1]);
    if length < 1.0 {
        return None;
    }
    // The distance from the line, positive on the side away from the old
    // triangle.
    let away = |point: &Point| {
        let side = (along[0] * (point[1] - start[1]) - along[1] * (point[0] - start[0])) / length;
        let inner =
            (along[0] * (middle[1] - start[1]) - along[1] * (middle[0] - start[0])) / length;
        (if inner > 0.0 { -side } else { side }) - CUT_MARGIN
    };
    let mut kept: Vec<Corner> = Vec::new();
    for edge in 0..3 {
        let (a, b) = (corners.get(edge)?, corners.get((edge + 1) % 3)?);
        let (da, db) = (away(a), away(b));
        if da >= 0.0 {
            kept.push(Corner {
                at: *a,
                vertex: ids.get(edge).copied(),
                side: Some(edge),
            });
        }
        if (da >= 0.0) != (db >= 0.0) {
            let share = da / (da - db);
            let at = [
                a[0] + (b[0] - a[0]) * share,
                a[1] + (b[1] - a[1]) * share,
                a[2] + (b[2] - a[2]) * share,
            ];
            // Where the triangle leaves the kept side the side that follows
            // is the cut; where it enters, the rest of the old edge.
            kept.push(Corner {
                at,
                vertex: None,
                side: if da >= 0.0 { None } else { Some(edge) },
            });
        }
    }
    (kept.len() >= 3 && kept.len() <= 4 && kept.iter().any(|corner| corner.side.is_none()))
        .then_some(kept)
}

fn flat_area(corners: &[Point; 3]) -> f64 {
    let [a, b, c] = *corners;
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
}

fn polygon_area(corners: &[Corner]) -> f64 {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(a, b)| a.at[0] * b.at[1] - b.at[0] * a.at[1])
        .sum::<f64>()
        .abs()
        / 2.0
}

/// What a link to a triangle looks like from `from_mesh`.
fn link_to(from: &RecordId, to: &RecordId, number: u32) -> Beyond {
    if from == to {
        Beyond::Triangle(number)
    } else {
        Beyond::Link {
            navmesh: to.clone(),
            triangle: number,
        }
    }
}

/// Where the edge `link` of a triangle of the mesh `own` leads: the mesh and
/// the triangle.
fn target(own: &RecordId, link: &Beyond) -> Option<(RecordId, u32)> {
    match link {
        Beyond::Nothing => None,
        Beyond::Triangle(number) => Some((own.clone(), *number)),
        Beyond::Link { navmesh, triangle } => Some((navmesh.clone(), *triangle)),
    }
}

/// In the triangle `triangle` of the mesh `mesh`, makes the edges that led to
/// `from` (a triangle of the mesh `from_mesh`) lead to `to` instead.
fn repoint(
    built: &mut Built,
    (mesh, triangle): (&RecordId, u32),
    (from_mesh, from): (&RecordId, u32),
    to: Option<(&RecordId, u32)>,
) {
    let edges = built
        .repair
        .navmeshes
        .iter_mut()
        .find(|each| &each.after.id == mesh)
        .map(|each| &mut each.after.edges)
        .or_else(|| {
            built
                .created
                .iter_mut()
                .find(|each| &each.shape.id == mesh)
                .map(|each| &mut each.shape.edges)
        })
        .and_then(|edges| edges.get_mut(usize::try_from(triangle).unwrap_or(usize::MAX)));
    let Some(edges) = edges else { return };
    let was = link_to(mesh, from_mesh, from);
    for edge in edges {
        if *edge == was {
            *edge = to.map_or(Beyond::Nothing, |(id, number)| link_to(mesh, id, number));
        }
    }
}

/// Writes the polygon `kept` into `mesh` in place of the new triangle
/// `number`: one triangle, or two with the diagonal between them (the second
/// at the end of the mesh), each side leading where the edge it lies on led
/// (`links` are the three edges of the old new triangle). Returns the
/// triangle and edge each side of the polygon became, `None` where a triangle
/// would not be worth walking on or turn as the old one did.
fn lay(
    mesh: &mut RepairedNavmesh,
    number: u32,
    kept: &[Corner],
    links: &[Beyond; 3],
) -> Option<Vec<(u32, usize)>> {
    let slot = usize::try_from(number).ok()?;
    // The corners of the polygon as corners of the mesh.
    let mut vertices: Vec<u32> = Vec::new();
    for corner in kept {
        if let Some(vertex) = corner.vertex {
            vertices.push(vertex);
            continue;
        }
        #[allow(clippy::cast_possible_truncation)]
        let point = [
            corner.at[0].round() as i32,
            corner.at[1].round() as i32,
            corner.at[2].round() as i32,
        ];
        mesh.after.vertices.push(point);
        vertices.push(u32::try_from(mesh.after.vertices.len() - 1).ok()?);
    }
    let extra = u32::try_from(mesh.after.triangles.len()).ok()?;
    let (v0, v1, v2) = (*vertices.first()?, *vertices.get(1)?, *vertices.get(2)?);
    let mut triangles = vec![(number, [v0, v1, v2])];
    let mut places: Vec<(u32, usize)> = vec![(number, 0), (number, 1)];
    if let Some(v3) = vertices.get(3) {
        triangles.push((extra, [v0, v2, *v3]));
        places.extend([(extra, 1), (extra, 2)]);
    } else {
        places.push((number, 2));
    }
    // Every triangle must be worth walking on and turn as the old one did.
    let turn = |ids: &[u32; 3]| {
        let at = |index: u32| {
            usize::try_from(index)
                .ok()
                .and_then(|index| mesh.after.vertices.get(index))
                .copied()
        };
        let [first, second, third] = *ids;
        let (a, b, c) = (at(first)?, at(second)?, at(third)?);
        Some(
            f64::from(b[0] - a[0]) * f64::from(c[1] - a[1])
                - f64::from(b[1] - a[1]) * f64::from(c[0] - a[0]),
        )
    };
    let first = mesh.after.triangles.get(slot).and_then(&turn)?;
    for (_, ids) in &triangles {
        let each = turn(ids)?;
        if each * first <= 0.0 || each.abs() / 2.0 < LEAST_AREA {
            return None;
        }
    }
    let mut leads: Vec<(u32, usize, Beyond)> = Vec::new();
    for (corner, place) in kept.iter().zip(&places) {
        let link = corner
            .side
            .and_then(|original| links.get(original))
            .cloned()
            .unwrap_or(Beyond::Nothing);
        leads.push((place.0, place.1, link));
    }
    if triangles.len() == 2 {
        leads.push((number, 2, Beyond::Triangle(extra)));
        leads.push((extra, 0, Beyond::Triangle(number)));
    }
    for (each, ids) in &triangles {
        let index = usize::try_from(*each).ok()?;
        let open = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        if *each == number {
            *mesh.after.triangles.get_mut(index)? = *ids;
            *mesh.after.edges.get_mut(index)? = open;
        } else {
            mesh.after.triangles.push(*ids);
            mesh.after.edges.push(open);
            mesh.added.push(*each);
            if mesh.water.contains(&number) {
                mesh.water.insert(*each);
            }
        }
    }
    for (each, edge_at, link) in leads {
        let edges = mesh.after.edges.get_mut(usize::try_from(each).ok()?)?;
        *edges.get_mut(edge_at)? = link;
    }
    Some(places)
}

/// Replaces the new triangle `number` of the repaired mesh at `position` by
/// the polygon `kept`, joins the cut side to the edge `edge` of the old
/// triangle `old` (mesh and number `at`) where that leads nowhere. `false`
/// where the polygon cannot be made into triangles worth walking on.
fn apply(
    built: &mut Built,
    position: usize,
    number: u32,
    kept: &[Corner],
    at: (usize, u32),
    edge: usize,
    old: &[Point; 3],
) -> bool {
    let Some(mesh) = built.repair.navmeshes.get_mut(position) else {
        return false;
    };
    let id = mesh.after.id.clone();
    let Some(links) = usize::try_from(number)
        .ok()
        .and_then(|slot| mesh.after.edges.get(slot))
        .cloned()
    else {
        return false;
    };
    let Some(places) = lay(mesh, number, kept, &links) else {
        return false;
    };
    // What led onto the old triangle now leads onto the triangle that holds
    // the side, or nowhere where the side is gone.
    for (original, link) in links.iter().enumerate() {
        let Some((mesh_id, triangle)) = target(&id, link) else {
            continue;
        };
        let owner = kept
            .iter()
            .zip(&places)
            .find(|(corner, _)| corner.side == Some(original))
            .map(|(_, place)| place.0);
        // Only edges that led onto the old number change.
        if owner != Some(number) {
            let to = owner.map(|owner| (&id, owner));
            repoint(built, (&mesh_id, triangle), (&id, number), to);
        }
    }
    // The cut side, from its corner to the next, and the triangle edge it is.
    let cut_at = kept
        .iter()
        .zip(&places)
        .enumerate()
        .find_map(|(index, (corner, place))| {
            let next = kept.get((index + 1) % kept.len())?;
            corner
                .side
                .is_none()
                .then_some((corner.at, next.at, *place))
        });
    join_cut_side(built, &id, at, edge, old, cut_at);
    true
}

/// The edge `edge` of the triangle `triangle` of the repaired mesh `mesh`.
fn edge_slot<'a>(
    built: &'a mut Built,
    mesh: &RecordId,
    triangle: u32,
    edge: usize,
) -> Option<&'a mut Beyond> {
    built
        .repair
        .navmeshes
        .iter_mut()
        .find(|each| &each.after.id == mesh)
        .and_then(|each| {
            each.after
                .edges
                .get_mut(usize::try_from(triangle).unwrap_or(usize::MAX))
        })
        .and_then(|edges| edges.get_mut(edge))
}

/// Joins the cut side (from `a` to `b`, the edge `place` of the new triangle)
/// to the edge `edge` of the old triangle `at`, where the side lies within
/// that edge and the edge leads nowhere.
fn join_cut_side(
    built: &mut Built,
    id: &RecordId,
    at: (usize, u32),
    edge: usize,
    old: &[Point; 3],
    cut: Option<(Point, Point, (u32, usize))>,
) {
    let Some((a, b, place)) = cut else { return };
    let (Some(start), Some(end)) = (old.get(edge), old.get((edge + 1) % 3)) else {
        return;
    };
    let along = [end[0] - start[0], end[1] - start[1]];
    let length = along[0].hypot(along[1]);
    if length < 1.0 {
        return;
    }
    let reach = |point: &Point| {
        ((point[0] - start[0]) * along[0] + (point[1] - start[1]) * along[1]) / length
    };
    let within = |point: &Point| (-END_SLACK..=length + END_SLACK).contains(&reach(point));
    if !within(&a) || !within(&b) {
        return;
    }
    let Some(old_mesh) = built
        .repair
        .navmeshes
        .iter()
        .find(|mesh| mesh.navmesh == at.0)
    else {
        return;
    };
    let old_id = old_mesh.after.id.clone();
    let free = old_mesh
        .after
        .edges
        .get(usize::try_from(at.1).unwrap_or(usize::MAX))
        .and_then(|edges| edges.get(edge))
        .is_some_and(|beyond| *beyond == Beyond::Nothing);
    if !free {
        return;
    }
    if let Some(edge_slot) = edge_slot(built, id, place.0, place.1) {
        *edge_slot = link_to(id, &old_id, at.1);
    }
    if let Some(edge_slot) = edge_slot(built, &old_id, at.1, edge) {
        *edge_slot = link_to(&old_id, id, place.0);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use mallet_core::facts::navmeshes::NavmeshShape;
    use mallet_core::facts::objects::Place;

    use super::super::PathsRepair;
    use super::*;

    fn shape(vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
        let edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        NavmeshShape {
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
            doors: Vec::new(),
        }
    }

    /// An old triangle (0,0) (200,0) (0,200) whose long edge is open, two
    /// old triangles elsewhere that the new triangle (80,60)
    /// (240,100) (100,260) joins on its second and third edge (to triangle 2
    /// and 3), with its first corner lying inside the old triangle.
    fn over_the_edge() -> (NearHidden, Built) {
        let old = shape(
            vec![
                [0, 0, 0],
                [200, 0, 0],
                [0, 200, 0],
                [1000, 0, 0],
                [1100, 0, 0],
                [1050, 100, 0],
            ],
            vec![[0, 1, 2], [3, 4, 5], [4, 5, 3]],
        );
        let mut after = old.clone();
        after
            .vertices
            .extend([[80, 60, 0], [240, 100, 0], [100, 260, 0]]);
        after.triangles.push([6, 7, 8]);
        after.edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; 4];
        // The new triangle leads on to triangle 1 over its edge 1 and to
        // triangle 2 over its edge 2; they lead back.
        after.edges[3] = [Beyond::Nothing, Beyond::Triangle(1), Beyond::Triangle(2)];
        after.edges[1][2] = Beyond::Triangle(3);
        after.edges[2][0] = Beyond::Triangle(3);
        let built = Built {
            repair: PathsRepair {
                navmeshes: vec![RepairedNavmesh {
                    navmesh: 0,
                    after,
                    removed: BTreeSet::new(),
                    added: vec![3],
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

    fn left_over(near: &NearHidden, built: &Built) -> usize {
        OldGrid::new(near, &kept_old(near, built)).find(built).len()
    }

    #[test]
    fn a_new_triangle_is_cut_along_the_old_ones_edge_and_keeps_its_joins() {
        let (near, built) = over_the_edge();
        assert_eq!(left_over(&near, &built), 1);
        let old = triangle_of(&near.navmeshes[0], 0).unwrap();
        let versions = candidates(&built, (0, 0), &old, (0, 3));
        assert_ne!(versions.len(), 0);
        for cut in &versions {
            assert_eq!(left_over(&near, cut), 0);
            let mesh = &cut.repair.navmeshes[0];
            // What the new triangle led to it still leads to, and back.
            let after = &mesh.after.edges;
            let leads = |from: usize, to: u32| {
                after
                    .get(from)
                    .is_some_and(|edges| edges.contains(&Beyond::Triangle(to)))
            };
            let new_ones: Vec<usize> = mesh.added.iter().map(|n| *n as usize).collect();
            assert!(new_ones.iter().any(|from| leads(*from, 1)));
            assert!(new_ones.iter().any(|from| leads(*from, 2)));
            assert!(after[1].iter().any(
                |edge| matches!(edge, Beyond::Triangle(n) if new_ones.contains(&(*n as usize)))
            ));
            // Every link is answered on the other side.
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
    }

    #[test]
    fn the_cut_side_is_joined_to_the_open_edge_of_the_old_triangle() {
        let (near, built) = over_the_edge();
        let old = triangle_of(&near.navmeshes[0], 0).unwrap();
        let versions = candidates(&built, (0, 0), &old, (0, 3));
        let joined = versions.iter().any(|cut| {
            cut.repair.navmeshes[0].after.edges[0]
                .iter()
                .any(|edge| matches!(edge, Beyond::Triangle(n) if *n >= 3))
        });
        assert!(
            joined,
            "the old edge leads onto a piece of the new triangle"
        );
    }

    #[test]
    fn the_rule_cuts_what_nothing_else_spares_and_leaves_no_overlap() {
        let (near, mut built) = over_the_edge();
        let place = near.navmeshes[0].place.clone();
        let spots = Spots::new(&near, &place, ([0.0, 0.0], [300.0, 300.0]), &[]);
        assert_eq!(trim(&near, &mut built, &spots), 1);
        assert_eq!(left_over(&near, &built), 0);
        assert_eq!(built.repair.navmeshes[0].added.len(), 2);
    }

    #[test]
    fn a_triangle_that_the_cut_would_leave_little_of_is_not_cut() {
        let (near, mut built) = over_the_edge();
        // Push the new triangle so far under the old one that a sliver stays.
        let mesh = &mut built.repair.navmeshes[0].after;
        mesh.vertices[6] = [20, 20, 0];
        mesh.vertices[7] = [60, 40, 0];
        mesh.vertices[8] = [150, 100, 0];
        let old = triangle_of(&near.navmeshes[0], 0).unwrap();
        assert_eq!(candidates(&built, (0, 0), &old, (0, 3)).len(), 0);
    }
}
