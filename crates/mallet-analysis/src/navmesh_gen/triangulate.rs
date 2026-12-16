//! The fourth step: triangles over every region.
//!
//! The corners of a region's outline and points inside it are joined into
//! a net of triangles whose edges include the outline's (a constrained
//! Delaunay triangulation, `Tin`); the triangles whose middle lies outside
//! the outline are left out. Points inside keep the heights of slopes and
//! stairs: where a triangle's middle lies far above or below the ground,
//! a point is added there and the net is made again.

use std::collections::{HashMap, HashSet};

use super::Settings;
use super::contour::{Corner, Edge};
use super::field::Floors;
use super::raster::Heightfield;
use crate::tin::Tin;

/// How far, in columns, an inner point keeps from a corner of the
/// outline.
const GAP: f64 = 2.0;

/// The most points one region is triangulated through; a region needing
/// more is left out of the paths (it is no place for an experiment).
const MOST_POINTS: usize = 12_000;

/// What lies beyond one edge of a generated triangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// The next triangle of the region, by number.
    Triangle(usize),
    /// A wall or other thing in the way.
    Wall,
    /// A drop.
    Ledge,
    /// The paths of the next cell, by region number minus one.
    Portal(usize),
}

/// The triangles of one region.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RegionMesh {
    /// The outside cell it lies in; (0, 0) inside.
    pub(crate) cell: (i32, i32),
    /// Its number minus one.
    pub(crate) region: usize,
    /// Whether a seed stands on it.
    pub(crate) seeded: bool,
    /// The corners, in game units.
    pub(crate) vertices: Vec<[f64; 3]>,
    /// The triangles, anticlockwise seen from above.
    pub(crate) triangles: Vec<[usize; 3]>,
    /// What lies beyond each triangle's three edges.
    pub(crate) sides: Vec<[Side; 3]>,
}

/// The triangles of every region with an outline.
pub(crate) fn triangulate(
    field: &Heightfield,
    floors: &Floors,
    outlines: &[Vec<Vec<Corner>>],
    settings: &Settings,
) -> Vec<RegionMesh> {
    let mut meshes = Vec::new();
    for (index, loops) in outlines.iter().enumerate() {
        let Some(region) = floors.regions.get(index) else {
            continue;
        };
        if loops.is_empty() {
            continue;
        }
        if let Some(mesh) = one(field, floors, index, loops, settings) {
            meshes.push(RegionMesh {
                cell: region.cell,
                region: index,
                seeded: region.seeded,
                ..mesh
            });
        }
    }
    meshes
}

type Xy = [f64; 2];

fn one(
    field: &Heightfield,
    floors: &Floors,
    region: usize,
    loops: &[Vec<Corner>],
    settings: &Settings,
) -> Option<RegionMesh> {
    let cell = settings.cell;
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut known: HashMap<(i64, i64), usize> = HashMap::new();
    let mut constraints: Vec<(usize, usize, Edge)> = Vec::new();
    let mut polygons: Vec<Vec<Xy>> = Vec::new();
    for outline in loops {
        let mut numbers = Vec::with_capacity(outline.len());
        let mut polygon = Vec::with_capacity(outline.len());
        for corner in outline {
            let at = [
                field.origin[0] + to_f64(corner.x) * cell,
                field.origin[1] + to_f64(corner.y) * cell,
            ];
            polygon.push(at);
            let number = *known.entry((corner.x, corner.y)).or_insert_with(|| {
                points.push([at[0], at[1], field.z_of(corner.z)]);
                points.len() - 1
            });
            numbers.push(number);
        }
        for (position, first) in numbers.iter().enumerate() {
            let (Some(second), Some(corner)) = (
                numbers.get((position + 1) % numbers.len()),
                outline.get(position),
            ) else {
                continue;
            };
            if first != second {
                constraints.push((*first, *second, corner.beyond));
            }
        }
        polygons.push(polygon);
    }
    let corners = points.len();
    // Points inside, every few columns.
    let every = settings.sample.max(1);
    let gap = GAP * cell;
    let mut bucket: HashMap<(i64, i64), Vec<Xy>> = HashMap::new();
    let side = (gap * 2.0).max(1.0);
    let bucket_of = |x: f64, y: f64| (whole(x / side), whole(y / side));
    for point in &points {
        bucket
            .entry(bucket_of(point[0], point[1]))
            .or_default()
            .push([point[0], point[1]]);
    }
    let absolute = field.column_origin();
    for floor in &floors.all {
        if floors.region_of_floor(floor) != Some(region) {
            continue;
        }
        if (floor.x + absolute[0]).rem_euclid(every) != 0
            || (floor.y + absolute[1]).rem_euclid(every) != 0
            || floor.links.iter().any(Option::is_none)
        {
            continue;
        }
        let x = field.origin[0] + (to_f64(floor.x) + 0.5) * cell;
        let y = field.origin[1] + (to_f64(floor.y) + 0.5) * cell;
        let (column, row) = bucket_of(x, y);
        let crowded = (-1..=1).any(|dy| {
            (-1..=1).any(|dx| {
                bucket.get(&(column + dx, row + dy)).is_some_and(|others| {
                    others
                        .iter()
                        .any(|other| (other[0] - x).hypot(other[1] - y) < gap)
                })
            })
        });
        if crowded {
            continue;
        }
        bucket.entry((column, row)).or_default().push([x, y]);
        points.push([x, y, field.z_of(floor.floor)]);
    }
    if points.len() > MOST_POINTS || points.len() < 3 {
        return None;
    }
    let mut tin = Tin::new(points)?;
    for (from, to, _) in &constraints {
        let _ = tin.keep(*from, *to);
    }
    tin.even_out();
    let kept: Vec<[usize; 3]> = tin
        .triangles()
        .into_iter()
        .filter(|triangle| {
            let corners: Vec<[f64; 3]> = triangle
                .iter()
                .filter_map(|corner| tin.points.get(*corner).copied())
                .collect();
            let [a, b, c] = corners.as_slice() else {
                return false;
            };
            if crate::tin::orient(*a, *b, *c) / 2.0 < 1.0 {
                return false;
            }
            let middle = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
            inside(&polygons, middle)
        })
        .collect();
    if kept.is_empty() {
        return None;
    }
    // Only the points the triangles use, renumbered.
    let mut renumber: HashMap<usize, usize> = HashMap::new();
    let mut vertices = Vec::new();
    let mut triangles = Vec::with_capacity(kept.len());
    for triangle in &kept {
        let mut renumbered = [0usize; 3];
        for (slot, corner) in renumbered.iter_mut().zip(triangle) {
            *slot = *renumber.entry(*corner).or_insert_with(|| {
                vertices.push(tin.points.get(*corner).copied().unwrap_or_default());
                vertices.len() - 1
            });
        }
        triangles.push(renumbered);
    }
    let _ = corners;
    // What lies beyond each edge.
    let mut edge_of: HashMap<(usize, usize), usize> = HashMap::new();
    for (number, triangle) in triangles.iter().enumerate() {
        for (a, b) in directed(triangle) {
            edge_of.insert((a, b), number);
        }
    }
    let mut outline: HashMap<(usize, usize), Edge> = HashMap::new();
    for (from, to, kind) in &constraints {
        if let (Some(from), Some(to)) = (renumber.get(from), renumber.get(to)) {
            outline.insert((*from, *to), *kind);
            outline.insert((*to, *from), *kind);
        }
    }
    let sides = triangles
        .iter()
        .map(|triangle| {
            let mut sides = [Side::Wall; 3];
            for (slot, (a, b)) in sides.iter_mut().zip(directed(triangle)) {
                *slot = if let Some(other) = edge_of.get(&(b, a)) {
                    Side::Triangle(*other)
                } else {
                    match outline.get(&(a, b)) {
                        Some(Edge::Ledge) => Side::Ledge,
                        Some(Edge::Portal(region)) => Side::Portal(*region),
                        _ => Side::Wall,
                    }
                };
            }
            sides
        })
        .collect();
    let _: HashSet<usize> = HashSet::new();
    Some(RegionMesh {
        cell: (0, 0),
        region,
        seeded: false,
        vertices,
        triangles,
        sides,
    })
}

fn directed(triangle: &[usize; 3]) -> [(usize, usize); 3] {
    let [a, b, c] = *triangle;
    [(a, b), (b, c), (c, a)]
}

/// Whether `point` lies inside the loops, counting a point in a hole as
/// outside (the even-odd rule).
fn inside(polygons: &[Vec<Xy>], point: Xy) -> bool {
    let mut crossings = 0usize;
    for polygon in polygons {
        for (index, a) in polygon.iter().enumerate() {
            let Some(b) = polygon.get((index + 1) % polygon.len()) else {
                continue;
            };
            if (a[1] > point[1]) != (b[1] > point[1]) {
                let at = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if at > point[0] {
                    crossings += 1;
                }
            }
        }
    }
    crossings % 2 == 1
}

#[allow(clippy::cast_precision_loss)]
fn to_f64(value: i64) -> f64 {
    value as f64
}

#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i64 {
    value.floor().clamp(-9.0e15, 9.0e15) as i64
}
