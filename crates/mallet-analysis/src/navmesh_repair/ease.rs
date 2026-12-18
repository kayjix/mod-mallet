//! Moving the join out from under an old triangle (package 17).
//!
//! A new triangle that lies over an old one that stays (the generator's seam
//! lays an edge a few units askew to the open edge it joins, so that a corner
//! pokes into the old triangle) cannot be dropped without losing the join it
//! carries, and the old triangle cannot be cut without tearing the old paths.
//! The third way: move the corner of the new triangle out from under the old
//! one. Moving a corner leaves every edge and link as it is, so what the new
//! triangle joined stays joined; only the corners no old triangle uses are
//! moved, and none that lies on a link into another mesh.

use std::collections::BTreeSet;

use mallet_core::facts::navmeshes::{Beyond, NearHidden};

use super::Built;
use super::generate::triangle_of;
use super::overlap::{OldGrid, kept_old};

type Point = [f64; 3];

/// The farthest a corner is moved, in game units: a seam's askew edge, not a
/// different shape of the floor.
const MOVE_LIMIT: f64 = 40.0;

/// The least area a triangle keeps after a corner moves, in square game
/// units: a corner is not moved so far that the triangle becomes a line.
const LEAST_AREA: f64 = 8.0;

/// How far past the edge of the old triangle a corner is put, in game units,
/// tried one after the other.
const OUTWARD: [f64; 3] = [1.0, 2.0, 4.0];

/// The most corners moved for one place.
const MOST_MOVES: usize = 256;

/// Moves corners of new triangles out from under the old triangles that stay
/// until no more can be moved. Returns how many corners were moved.
pub(super) fn ease(near: &NearHidden, built: &mut Built) -> usize {
    let grid = OldGrid::new(near, &kept_old(near, built));
    let mut moved = 0;
    while moved < MOST_MOVES {
        let mut news: Vec<(usize, u32)> = grid.find(built).iter().map(|pair| pair.new).collect();
        news.dedup();
        if !news.iter().any(|key| move_one(built, &grid, *key)) {
            break;
        }
        moved += 1;
    }
    moved
}

/// A corner of a new triangle in a mesh and where it may go.
struct Move {
    vertex: usize,
    to: [i32; 3],
    /// How much of the triangles that use the corner lies over old ones then.
    left: f64,
    away: f64,
}

/// Moves one corner of the new triangle `key` (mesh of `near`, number), where
/// that leaves less of the triangles that use the corner over old ones.
fn move_one(built: &mut Built, grid: &OldGrid, key: (usize, u32)) -> bool {
    let Some(found) = built
        .repair
        .navmeshes
        .iter()
        .position(|mesh| mesh.navmesh == key.0)
    else {
        return false;
    };
    let Some(best) = built
        .repair
        .navmeshes
        .get(found)
        .and_then(|mesh| best_move(mesh, grid, key.1))
    else {
        return false;
    };
    if let Some(slot) = built
        .repair
        .navmeshes
        .get_mut(found)
        .and_then(|mesh| mesh.after.vertices.get_mut(best.vertex))
    {
        *slot = best.to;
        true
    } else {
        false
    }
}

/// The corners of `mesh` that no old triangle uses and that lie on no link
/// into another mesh: the ones that may move.
fn movable(mesh: &super::RepairedNavmesh) -> BTreeSet<usize> {
    let added: BTreeSet<u32> = mesh.added.iter().copied().collect();
    let mut free = BTreeSet::new();
    let mut held = BTreeSet::new();
    for (number, corners) in (0u32..).zip(&mesh.after.triangles) {
        let own = added.contains(&number);
        for (side, corner) in corners.iter().enumerate() {
            let Ok(corner) = usize::try_from(*corner) else {
                continue;
            };
            if !own {
                held.insert(corner);
                continue;
            }
            free.insert(corner);
            // An edge that links into another mesh keeps its ends.
            let linked = usize::try_from(number)
                .ok()
                .and_then(|number| mesh.after.edges.get(number))
                .is_some_and(|edges| {
                    [side, (side + 2) % 3]
                        .iter()
                        .any(|edge| matches!(edges.get(*edge), Some(Beyond::Link { .. })))
                });
            if linked {
                held.insert(corner);
            }
        }
    }
    free.difference(&held).copied().collect()
}

/// The best corner of the new triangle `number` of `mesh` to move, with
/// where to.
fn best_move(mesh: &super::RepairedNavmesh, grid: &OldGrid, number: u32) -> Option<Move> {
    let corners = triangle_of(&mesh.after, number)?;
    let under = grid.under(&corners);
    if under.is_empty() {
        return None;
    }
    let free = movable(mesh);
    let ids = mesh.after.triangles.get(usize::try_from(number).ok()?)?;
    let mut best: Option<Move> = None;
    for id in ids {
        let vertex = usize::try_from(*id).ok()?;
        if !free.contains(&vertex) {
            continue;
        }
        let at = mesh.after.vertices.get(vertex)?;
        // The triangles that use the corner.
        let users: Vec<[u32; 3]> = mesh
            .after
            .triangles
            .iter()
            .filter(|each| each.contains(id))
            .copied()
            .collect();
        let used = |moved: Option<[i32; 3]>| -> Option<Vec<[Point; 3]>> {
            users
                .iter()
                .map(|each| {
                    let mut out = [[0.0; 3]; 3];
                    for (slot, corner) in out.iter_mut().zip(each) {
                        let point = if corner == id {
                            moved.unwrap_or(*at)
                        } else {
                            *mesh.after.vertices.get(usize::try_from(*corner).ok()?)?
                        };
                        *slot = point.map(f64::from);
                    }
                    Some(out)
                })
                .collect()
        };
        let before = used(None)?;
        let was: f64 = before.iter().map(|each| grid.area_over(each)).sum();
        let from = at.map(f64::from);
        for other in &under {
            for to in candidates(other, from) {
                let away = (to[0] - from[0]).hypot(to[1] - from[1]);
                if away > MOVE_LIMIT {
                    continue;
                }
                #[allow(clippy::cast_possible_truncation)]
                let spot = [to[0].round() as i32, to[1].round() as i32, at[2]];
                let Some(after) = used(Some(spot)) else {
                    continue;
                };
                if !keeps_shape(&before, &after) {
                    continue;
                }
                let left: f64 = after.iter().map(|each| grid.area_over(each)).sum();
                if left + 0.5 >= was {
                    continue;
                }
                let better = best
                    .as_ref()
                    .is_none_or(|known| (left, away) < (known.left, known.away));
                if better {
                    best = Some(Move {
                        vertex,
                        to: spot,
                        left,
                        away,
                    });
                }
            }
        }
    }
    best
}

/// The places just outside an edge of the old triangle `other`, nearest to
/// `from`: where a corner there could stand instead.
fn candidates(other: &[Point; 3], from: Point) -> Vec<Point> {
    let middle = [
        (other[0][0] + other[1][0] + other[2][0]) / 3.0,
        (other[0][1] + other[1][1] + other[2][1]) / 3.0,
    ];
    let mut found = Vec::new();
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let (Some(start), Some(end)) = (other.get(a), other.get(b)) else {
            continue;
        };
        let along = [end[0] - start[0], end[1] - start[1]];
        let length = along[0].hypot(along[1]);
        if length < 1.0 {
            continue;
        }
        let along = [along[0] / length, along[1] / length];
        // The nearest point of the edge's line, and the way out of the triangle.
        let reach = (from[0] - start[0]) * along[0] + (from[1] - start[1]) * along[1];
        let foot = [start[0] + along[0] * reach, start[1] + along[1] * reach];
        let mut out = [-along[1], along[0]];
        if (middle[0] - foot[0]) * out[0] + (middle[1] - foot[1]) * out[1] > 0.0 {
            out = [-out[0], -out[1]];
        }
        for outward in OUTWARD {
            found.push([
                foot[0] + out[0] * outward,
                foot[1] + out[1] * outward,
                from[2],
            ]);
        }
    }
    found
}

/// Whether every triangle keeps the way it turns and a size worth walking on
/// when its corner moves.
fn keeps_shape(before: &[[Point; 3]], after: &[[Point; 3]]) -> bool {
    let turn = |corners: &[Point; 3]| {
        let [a, b, c] = *corners;
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    before.iter().zip(after).all(|(was, now)| {
        let (was, now) = (turn(was), turn(now));
        was * now > 0.0 && (now.abs() / 2.0 >= LEAST_AREA || now.abs() >= was.abs() * 0.5)
    })
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::navmeshes::NavmeshShape;
    use mallet_core::facts::objects::Place;

    use super::super::{PathsRepair, RepairedNavmesh};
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

    /// An old triangle (0,0) (100,0) (0,100) and a new one whose first
    /// corner (55,40) lies 5 units under the old one's long edge, the other
    /// two beyond it, using the corners `corners` of the mesh.
    fn poking(corners: [u32; 3]) -> (NearHidden, Built) {
        let old = shape(vec![[0, 0, 0], [100, 0, 0], [0, 100, 0]], vec![[0, 1, 2]]);
        let mut after = shape(
            vec![
                [0, 0, 0],
                [100, 0, 0],
                [0, 100, 0],
                [55, 40, 0],
                [120, 10, 0],
                [70, 80, 0],
            ],
            vec![[0, 1, 2], corners],
        );
        after.edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; 2];
        let built = Built {
            repair: PathsRepair {
                navmeshes: vec![RepairedNavmesh {
                    navmesh: 0,
                    after,
                    removed: BTreeSet::new(),
                    added: vec![1],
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
    fn a_corner_poking_under_an_old_triangle_moves_out() {
        let (near, mut built) = poking([3, 4, 5]);
        assert_eq!(left_over(&near, &built), 1);
        assert_eq!(ease(&near, &mut built), 1);
        assert_eq!(left_over(&near, &built), 0);
        let mesh = &built.repair.navmeshes[0].after;
        // Only the corner that poked in moved, and not far; nothing else did.
        assert_ne!(mesh.vertices[3], [55, 40, 0]);
        let [x, y, _] = mesh.vertices[3];
        assert!(
            ((x - 55).abs() + (y - 40).abs()) <= 12,
            "{:?}",
            mesh.vertices
        );
        assert_eq!(mesh.vertices[4], [120, 10, 0]);
        assert_eq!(mesh.vertices[5], [70, 80, 0]);
        assert_eq!(mesh.vertices[0..3], [[0, 0, 0], [100, 0, 0], [0, 100, 0]]);
        assert_eq!(mesh.triangles.len(), 2);
    }

    #[test]
    fn a_corner_an_old_triangle_uses_stays_where_it_is() {
        // The new triangle's corner 0 is the old one's corner (0, 0): nothing
        // that belongs to the old triangle moves.
        let (near, mut built) = poking([0, 4, 5]);
        let before = built.clone();
        assert_eq!(ease(&near, &mut built), 0);
        assert_eq!(built, before);
    }

    #[test]
    fn a_corner_on_a_link_into_another_mesh_stays() {
        let (near, mut built) = poking([3, 4, 5]);
        built.repair.navmeshes[0].after.edges[1][0] = Beyond::Link {
            navmesh: RecordId::new("Mod.esp", 0x801),
            triangle: 0,
        };
        let before = built.clone();
        assert_eq!(ease(&near, &mut built), 0);
        assert_eq!(built, before);
    }
}
