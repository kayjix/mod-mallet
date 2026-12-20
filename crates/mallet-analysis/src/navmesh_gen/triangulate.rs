//! The fourth step: triangles over every region.
//!
//! The corners of a region's outline and points inside it are joined into
//! a net of triangles whose edges include the outline's (a constrained
//! Delaunay triangulation, `Tin`); the triangles whose middle lies outside
//! the outline are left out. Points inside keep the heights of slopes and
//! stairs: where a triangle's middle lies far above or below the ground,
//! a point is added there and the net is made again.

use crate::stable::{HashMap, HashSet};

use super::contour::{Corner, Edge};
use super::field::Floors;
use super::raster::Heightfield;
use super::{Seams, Settings};
use crate::tin::Tin;

/// How far, in columns, an inner point keeps from a corner of the
/// outline.
const GAP: f64 = 2.0;

/// How many times the net is made again with points where it lies far
/// above or below the ground.
const REFINE_ROUNDS: usize = 5;

/// How far, in game units, a triangle may lie from the floor of its region at
/// a column and still count as lying on it (the rating of the paths).
const ON_FLOOR: f64 = 40.0;

/// How many degrees steeper than the walkable slope a triangle may not be where
/// it also rises more than a step.
const STEEPER_THAN_WALKED: f64 = 20.0;

/// The most points one region is triangulated through; a region needing
/// more is left out of the paths (it is no place for an experiment).
const MOST_POINTS: usize = 12_000;

/// How many columns beyond an open edge of the paths that stay, on its open
/// side, ground of a region may lie and still be joined to it: a landing a
/// wall's erosion took away leaves a gap of two or three columns between the
/// last floor of a stair and the edge it leads to.
const SEAM_REACH: f64 = 4.5;

/// How many columns around an end of an open edge a region's floor may lie to
/// count as beside it.
const SEAM_FLOORS: i64 = 4;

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

/// What making the triangles of every region came to.
pub(crate) struct Triangulated {
    /// The triangles of every region that got some.
    pub(crate) meshes: Vec<RegionMesh>,
    /// Whether a region in the asked-for cells was left out for having too
    /// many points.
    pub(crate) too_big: bool,
    /// Whether a region in the asked-for cells was left out because no net
    /// could be made through its points.
    pub(crate) failed: bool,
    /// How many edges the nets of the regions in the asked-for cells could
    /// not be made to have: edges of an outline, where the triangles then
    /// do not follow it, and open edges of the paths beside a region, where
    /// they then do not join.
    pub(crate) unkept: usize,
}

/// What went wrong with one region.
#[derive(Default)]
struct Trouble {
    too_big: bool,
    failed: bool,
    unkept: usize,
}

/// The triangles of every region with an outline.
pub(crate) fn triangulate(
    field: &Heightfield,
    floors: &Floors,
    outlines: &[Vec<Vec<Corner>>],
    settings: &Settings,
    seams: Option<&Seams<'_>>,
    wanted: &dyn Fn((i32, i32)) -> bool,
) -> Triangulated {
    let mut meshes = Vec::new();
    let (mut too_big, mut failed, mut unkept) = (false, false, 0usize);
    // The floors of each region, and the ends of open edges beside it.
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); floors.regions.len()];
    for (number, floor) in floors.all.iter().enumerate() {
        if let Some(list) = floors
            .region_of_floor(floor)
            .and_then(|region| members.get_mut(region))
        {
            list.push(number);
        }
    }
    let beside = seams.map(|seams| seam_points_by_region(field, floors, seams, settings));
    for (index, loops) in outlines.iter().enumerate() {
        let Some(region) = floors.regions.get(index) else {
            continue;
        };
        if loops.is_empty() {
            continue;
        }
        let near: &[usize] = beside
            .as_ref()
            .and_then(|beside| beside.get(index))
            .map_or(&[], Vec::as_slice);
        let floors_of = members.get(index).map_or(&[][..], Vec::as_slice);
        let mut trouble = Trouble::default();
        let made = one(
            field,
            floors,
            floors_of,
            index,
            loops,
            settings,
            seams.zip(Some(near)),
            &mut trouble,
        );
        // A region outside the asked-for cells is dropped later anyway.
        if wanted(region.cell) {
            too_big |= trouble.too_big;
            failed |= trouble.failed;
            unkept += trouble.unkept;
        }
        if let Some(mesh) = made {
            meshes.push(RegionMesh {
                cell: region.cell,
                region: index,
                seeded: region.seeded,
                ..mesh
            });
        }
    }
    Triangulated {
        meshes,
        too_big,
        failed,
        unkept,
    }
}

type Xy = [f64; 2];

/// The seams of a region: those of all seams that lie beside it.
type Beside<'a> = (&'a Seams<'a>, &'a [usize]);

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn one(
    field: &Heightfield,
    floors: &Floors,
    members: &[usize],
    region: usize,
    loops: &[Vec<Corner>],
    settings: &Settings,
    seams: Option<Beside<'_>>,
    trouble: &mut Trouble,
) -> Option<RegionMesh> {
    let cell = settings.cell;
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut known: HashMap<(i64, i64), usize> = HashMap::default();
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
    let mut bucket: HashMap<(i64, i64), Vec<Xy>> = HashMap::default();
    let side = (gap * 2.0).max(1.0);
    let bucket_of = |x: f64, y: f64| (whole(x / side), whole(y / side));
    for point in &points {
        bucket
            .entry(bucket_of(point[0], point[1]))
            .or_default()
            .push([point[0], point[1]]);
    }
    let absolute = field.column_origin();
    for floor in members.iter().filter_map(|number| floors.all.get(*number)) {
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
    // The ends of the open edges of the paths beside this region, and
    // those edges: the triangles beside them join the paths.
    let mut seam_pairs: HashSet<(usize, usize)> = HashSet::default();
    let mut seam_edges: Vec<(usize, usize)> = Vec::new();
    if let Some((seams, near)) = seams {
        let mut at: HashMap<usize, usize> = HashMap::default();
        for number in near {
            let Some(point) = seams.points.get(*number) else {
                continue;
            };
            let existing = points.iter().position(|other| {
                (other[0] - point[0]).abs() < 0.75 && (other[1] - point[1]).abs() < 0.75
            });
            let index = existing.unwrap_or_else(|| {
                points.push(*point);
                points.len() - 1
            });
            // The paths that exist say how high the ground is there.
            if let Some(slot) = points.get_mut(index) {
                *slot = *point;
            }
            at.insert(*number, index);
        }
        for (first, second) in seams.segments {
            if let (Some(from), Some(to)) = (at.get(first), at.get(second))
                && from != to
                && let (Some(a), Some(b)) = (points.get(*from), points.get(*to))
            {
                // Only an edge with ground of this region on its open side (the
                // left, as it runs from its first end to its second).
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = dx.hypot(dy).max(1e-9);
                let probe = [
                    f64::midpoint(a[0], b[0]) - dy / length * cell,
                    f64::midpoint(a[1], b[1]) + dx / length * cell,
                ];
                if inside(&polygons, probe) || near_polygon(&polygons, probe, SEAM_REACH * cell) {
                    seam_edges.push((*from, *to));
                    seam_pairs.insert((*from, *to));
                    seam_pairs.insert((*to, *from));
                }
            }
        }
    }
    if points.len() > MOST_POINTS {
        trouble.too_big = true;
        return None;
    }
    if points.len() < 3 {
        return None;
    }
    let mut tin;
    let mut kept: Vec<[usize; 3]>;
    let mut extra: Vec<[f64; 3]> = Vec::new();
    let mut round = 0;
    // Of the net that is used, the last one made.
    let mut unkept;
    loop {
        let mut all = points.clone();
        all.extend(extra.iter().copied());
        if all.len() > MOST_POINTS {
            trouble.too_big = true;
            return None;
        }
        // No net: the region is told as failed, not left out in silence.
        let Some(net) = Tin::new(all) else {
            trouble.failed = true;
            return None;
        };
        tin = net;
        // Outlines of floors over each other cross seen from above, and so
        // can an open edge and an outline: the edge kept first stays, the
        // other is counted.
        unkept = 0;
        for (from, to) in &seam_edges {
            if !tin.keep(*from, *to) {
                unkept += 1;
            }
        }
        for (from, to, _) in &constraints {
            if !tin.keep(*from, *to) {
                unkept += 1;
            }
        }
        tin.even_out();
        kept = tin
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
                if far_too_steep(*a, *b, *c, settings) {
                    return false;
                }
                let middle = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
                let on_region = inside(&polygons, middle);
                let at_seam = !seam_pairs.is_empty()
                    && triangle
                        .iter()
                        .zip(triangle.iter().cycle().skip(1))
                        .any(|(from, to)| seam_pairs.contains(&(*from, *to)));
                if !(on_region || (at_seam && near_polygon(&polygons, middle, 3.0 * cell))) {
                    return false;
                }
                seams.is_none_or(|(seams, _)| {
                    !(seams.covered)([middle[0], middle[1], (a[2] + b[2] + c[2]) / 3.0])
                })
            })
            .collect();
        round += 1;
        if round > REFINE_ROUNDS {
            break;
        }
        let mut wrong = off_the_ground(field, floors, region, &tin.points, &kept, settings);
        // Paths made from nothing keep the stairs; those laid beside paths that
        // exist leave a steep sliver out.
        if seams.is_none() {
            let added = split_steep(
                field, floors, region, &tin, &kept, &polygons, &wrong, settings,
            );
            wrong.extend(added);
        }
        if wrong.is_empty() {
            break;
        }
        extra.extend(wrong);
    }
    if kept.is_empty() {
        return None;
    }
    trouble.unkept = unkept;
    // Only the points the triangles use, renumbered.
    let mut renumber: HashMap<usize, usize> = HashMap::default();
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
    let mut edge_of: HashMap<(usize, usize), usize> = HashMap::default();
    for (number, triangle) in triangles.iter().enumerate() {
        for (a, b) in directed(triangle) {
            edge_of.insert((a, b), number);
        }
    }
    let mut outline: HashMap<(usize, usize), Edge> = HashMap::default();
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
    let _: HashSet<usize> = HashSet::default();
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

/// Points where the triangles `kept` lie farther than [`Settings::height_error`]
/// from the ground of the region: one per triangle, at the worst spot, at
/// the ground's height.
fn off_the_ground(
    field: &Heightfield,
    floors: &Floors,
    region: usize,
    points: &[[f64; 3]],
    kept: &[[usize; 3]],
    settings: &Settings,
) -> Vec<[f64; 3]> {
    let cell = settings.cell;
    let mut found: Vec<[f64; 3]> = Vec::new();
    // No two points closer than about 3 units: the net would have
    // triangles with no area.
    let mut taken: HashSet<(i64, i64)> = points
        .iter()
        .map(|point| (whole(point[0] / 3.0), whole(point[1] / 3.0)))
        .collect();
    for triangle in kept {
        let corners: Vec<[f64; 3]> = triangle
            .iter()
            .filter_map(|corner| points.get(*corner).copied())
            .collect();
        let [a, b, c] = corners.as_slice() else {
            continue;
        };
        let low = [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])];
        let high = [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])];
        // Steps of about two columns, at most 7 each way.
        let steps = [
            (((high[0] - low[0]) / (2.0 * cell)).ceil()).clamp(1.0, 7.0),
            (((high[1] - low[1]) / (2.0 * cell)).ceil()).clamp(1.0, 7.0),
        ];
        let mut worst: Option<(f64, [f64; 3])> = None;
        let total = crate::tin::orient(*a, *b, *c);
        let mut row = 0.0;
        while row <= steps[1] {
            let mut column = 0.0;
            while column <= steps[0] {
                let x = low[0] + (high[0] - low[0]) * (column + 0.5) / (steps[0] + 1.0);
                let y = low[1] + (high[1] - low[1]) * (row + 0.5) / (steps[1] + 1.0);
                column += 1.0;
                let p = [x, y, 0.0];
                let (u, v) = (
                    crate::tin::orient(*b, *c, p) / total,
                    crate::tin::orient(*c, *a, p) / total,
                );
                let w = 1.0 - u - v;
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    continue;
                }
                let here = u * a[2] + v * b[2] + w * c[2];
                let Some(ground) = ground_at(field, floors, region, x, y, here) else {
                    continue;
                };
                let off = (ground - here).abs();
                if off > settings.height_error && worst.is_none_or(|(known, _)| off > known) {
                    worst = Some((off, [x, y, ground]));
                }
            }
            row += 1.0;
        }
        if let Some((_, at)) = worst
            && (-1..=1).all(|dx| {
                (-1..=1)
                    .all(|dy| !taken.contains(&(whole(at[0] / 3.0) + dx, whole(at[1] / 3.0) + dy)))
            })
        {
            taken.insert((whole(at[0] / 3.0), whole(at[1] / 3.0)));
            found.push(at);
        }
    }
    found
}

/// Points inside the steep triangles of `tin` that keep two parts of the net
/// apart: a sliver across a stair or a ramp that joins two levels is far too
/// steep to keep (see [`far_too_steep`]), and where it is all that joins what
/// lies on either side it is cut by a point at the ground there, so that the
/// pieces follow the ground and the stair is not left with a hole. `kept` are
/// the triangles that stay. A sliver beside a wall or a drop, which joins
/// nothing, is left out as before.
#[allow(clippy::too_many_arguments)]
fn split_steep(
    field: &Heightfield,
    floors: &Floors,
    region: usize,
    tin: &Tin,
    kept: &[[usize; 3]],
    polygons: &[Vec<Xy>],
    added: &[[f64; 3]],
    settings: &Settings,
) -> Vec<[f64; 3]> {
    // Every triangle of the outline: those that stay and those too steep.
    let mut all: Vec<([usize; 3], bool)> = kept.iter().map(|triangle| (*triangle, false)).collect();
    let stays: HashSet<[usize; 3]> = kept.iter().copied().collect();
    for triangle in tin.triangles() {
        if stays.contains(&triangle) {
            continue;
        }
        let corners: Vec<[f64; 3]> = triangle
            .iter()
            .filter_map(|corner| tin.points.get(*corner).copied())
            .collect();
        let [a, b, c] = corners.as_slice() else {
            continue;
        };
        let middle = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
        if crate::tin::orient(*a, *b, *c) / 2.0 >= 1.0
            && far_too_steep(*a, *b, *c, settings)
            && inside(polygons, middle)
        {
            all.push((triangle, true));
        }
    }
    if all.iter().all(|(_, steep)| !steep) {
        return Vec::new();
    }
    // The triangles that share an edge are one part: first with the steep
    // ones in, then those that stay alone.
    let mut with: Vec<usize> = (0..all.len()).collect();
    let mut without: Vec<usize> = (0..all.len()).collect();
    let mut edge_of: HashMap<(usize, usize), usize> = HashMap::default();
    for (number, (triangle, steep)) in all.iter().enumerate() {
        for (from, to) in directed(triangle) {
            let key = (from.min(to), from.max(to));
            if let Some(other) = edge_of.insert(key, number) {
                join(&mut with, number, other);
                if !*steep && all.get(other).is_some_and(|(_, other_steep)| !other_steep) {
                    join(&mut without, number, other);
                }
            }
        }
    }
    // A part with the steep ones in that holds two parts that stay.
    let mut inside_part: HashMap<usize, HashSet<usize>> = HashMap::default();
    for (number, (_, steep)) in all.iter().enumerate() {
        if !*steep {
            let (whole_part, small_part) = (root(&mut with, number), root(&mut without, number));
            inside_part
                .entry(whole_part)
                .or_default()
                .insert(small_part);
        }
    }
    let mut taken: HashSet<(i64, i64)> = tin
        .points
        .iter()
        .chain(added)
        .map(|point| (whole(point[0] / 3.0), whole(point[1] / 3.0)))
        .collect();
    let mut found = Vec::new();
    for (number, (triangle, steep)) in all.iter().enumerate() {
        if !*steep {
            continue;
        }
        let part = root(&mut with, number);
        if inside_part.get(&part).is_none_or(|parts| parts.len() < 2) {
            continue;
        }
        let corners: Vec<[f64; 3]> = triangle
            .iter()
            .filter_map(|corner| tin.points.get(*corner).copied())
            .collect();
        let [a, b, c] = corners.as_slice() else {
            continue;
        };
        let middle = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
        let here = (a[2] + b[2] + c[2]) / 3.0;
        let Some(ground) = ground_at(field, floors, region, middle[0], middle[1], here) else {
            continue;
        };
        let key = (whole(middle[0] / 3.0), whole(middle[1] / 3.0));
        if (-1..=1).all(|dx| (-1..=1).all(|dy| !taken.contains(&(key.0 + dx, key.1 + dy)))) {
            taken.insert(key);
            found.push([middle[0], middle[1], ground]);
        }
    }
    found
}

/// The part `at` belongs to, in a forest kept as parents.
fn root(parent: &mut [usize], mut at: usize) -> usize {
    while let Some(&up) = parent.get(at) {
        if up == at {
            break;
        }
        let grand = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(at) {
            *slot = grand;
        }
        at = grand;
    }
    at
}

/// Joins the parts of `a` and `b`.
fn join(parent: &mut [usize], a: usize, b: usize) {
    let (x, y) = (root(parent, a), root(parent, b));
    if let Some(slot) = parent.get_mut(x) {
        *slot = y;
    }
}

/// The height of the ground of `region` at `x`, `y` that lies nearest to
/// `near`, if the region has ground there.
fn ground_at(
    field: &Heightfield,
    floors: &Floors,
    region: usize,
    x: f64,
    y: f64,
    near: f64,
) -> Option<f64> {
    let (column, row) = field.column_at(x, y)?;
    floors
        .column(column, row)
        .iter()
        .filter(|floor| floors.region_of_floor(floor) == Some(region))
        .map(|floor| field.z_of(floor.floor))
        .min_by(|a, b| (a - near).abs().total_cmp(&(b - near).abs()))
}

/// How well the triangles of `meshes` follow the floors of their regions:
/// how many floors lie under a triangle, and how many of the columns a
/// triangle covers have ground of its region at about its height.
pub(crate) fn fidelity(
    field: &Heightfield,
    floors: &Floors,
    meshes: &[RegionMesh],
    settings: &Settings,
) -> super::Stats {
    let cell = settings.cell;
    let mut stats = super::Stats::default();
    let regions: HashSet<usize> = meshes.iter().map(|mesh| mesh.region).collect();
    stats.floors = floors
        .all
        .iter()
        .filter(|floor| {
            floors
                .region_of_floor(floor)
                .is_some_and(|region| regions.contains(&region))
        })
        .count();
    let mut covered: HashSet<(usize, i64, i64, i32)> = HashSet::default();
    for mesh in meshes {
        for triangle in &mesh.triangles {
            let corners: Vec<[f64; 3]> = triangle
                .iter()
                .filter_map(|corner| mesh.vertices.get(*corner).copied())
                .collect();
            let [a, b, c] = corners.as_slice() else {
                continue;
            };
            let total = crate::tin::orient(*a, *b, *c);
            if total.abs() < 1e-9 {
                continue;
            }
            let (first, last) = (
                field.column_at(a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])),
                field.column_at(a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])),
            );
            let (Some(first), Some(last)) = (first, last) else {
                continue;
            };
            for row in first.1..=last.1 {
                for column in first.0..=last.0 {
                    let x = field.origin[0] + (to_f64(column) + 0.5) * cell;
                    let y = field.origin[1] + (to_f64(row) + 0.5) * cell;
                    let p = [x, y, 0.0];
                    let (u, v) = (
                        crate::tin::orient(*b, *c, p) / total,
                        crate::tin::orient(*c, *a, p) / total,
                    );
                    let w = 1.0 - u - v;
                    if u < 0.0 || v < 0.0 || w < 0.0 {
                        continue;
                    }
                    stats.columns += 1;
                    let here = u * a[2] + v * b[2] + w * c[2];
                    let nearest = floors
                        .column(column, row)
                        .iter()
                        .filter(|floor| floors.region_of_floor(floor) == Some(mesh.region))
                        .map(|floor| (floor.floor, (field.z_of(floor.floor) - here).abs()))
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((floor, off)) = nearest
                        && off <= ON_FLOOR
                    {
                        stats.on_floor += 1;
                        covered.insert((mesh.region, column, row, floor));
                    }
                }
            }
        }
    }
    stats.covered = covered.len();
    stats
}

/// Whether `point` lies within `distance` of an edge of the loops.
fn near_polygon(polygons: &[Vec<Xy>], point: Xy, distance: f64) -> bool {
    polygons.iter().any(|polygon| {
        polygon.iter().enumerate().any(|(index, a)| {
            let Some(b) = polygon.get((index + 1) % polygon.len()) else {
                return false;
            };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx * dx + dy * dy;
            let share = if length < 1e-9 {
                0.0
            } else {
                (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
            };
            (point[0] - (a[0] + dx * share)).hypot(point[1] - (a[1] + dy * share)) <= distance
        })
    })
}

/// The ends of open edges that lie beside each region, by region: within
/// [`SEAM_FLOORS`] columns of one of its floors, a step apart in height at
/// most; and of an edge with one end beside a region, the other end too, so
/// that the whole edge is one the region's triangles can lie on.
fn seam_points_by_region(
    field: &Heightfield,
    floors: &Floors,
    seams: &Seams<'_>,
    settings: &Settings,
) -> Vec<Vec<usize>> {
    let mut beside: Vec<Vec<usize>> = vec![Vec::new(); floors.regions.len()];
    let mut assigned: HashSet<(usize, usize)> = HashSet::default();
    let mut regions_of: HashMap<usize, Vec<usize>> = HashMap::default();
    let climb = settings.climb + 8.0;
    for (number, point) in seams.points.iter().enumerate() {
        let Some((column, row)) = field.column_at(point[0], point[1]) else {
            continue;
        };
        let mut regions: HashSet<usize> = HashSet::default();
        for dy in -SEAM_FLOORS..=SEAM_FLOORS {
            for dx in -SEAM_FLOORS..=SEAM_FLOORS {
                for floor in floors.column(column + dx, row + dy) {
                    if (field.z_of(floor.floor) - point[2]).abs() <= climb
                        && let Some(region) = floors.region_of_floor(floor)
                    {
                        regions.insert(region);
                    }
                }
            }
        }
        for region in regions {
            if assigned.insert((region, number))
                && let Some(list) = beside.get_mut(region)
            {
                list.push(number);
                regions_of.entry(number).or_default().push(region);
            }
        }
    }
    for (first, second) in seams.segments {
        for (here, other) in [(first, second), (second, first)] {
            for region in regions_of.get(here).cloned().unwrap_or_default() {
                if assigned.insert((region, *other))
                    && let Some(list) = beside.get_mut(region)
                {
                    list.push(*other);
                }
            }
        }
    }
    beside
}

/// Whether a triangle rises or falls by more than a step and lies far
/// steeper than any ground a character walks: a sliver the net made between
/// the edges of two levels (the foot of a wall and the top of a stair) that
/// would join them where nobody can climb.
fn far_too_steep(a: [f64; 3], b: [f64; 3], c: [f64; 3], settings: &Settings) -> bool {
    let (low, high) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
    if high - low <= settings.climb {
        return false;
    }
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    length < 1e-9
        || (normal[2].abs() / length).acos().to_degrees() > settings.slope + STEEPER_THAN_WALKED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_is_far_too_steep_and_a_long_gentle_rise_is_not() {
        let settings = Settings::skyrim(16.0);
        // Rises 100 units over 10: the sliver between a stair and a wall.
        assert!(far_too_steep(
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 10.0, 100.0],
            &settings
        ));
        // Rises 60 units over 400: a ramp.
        assert!(!far_too_steep(
            [0.0, 0.0, 0.0],
            [400.0, 0.0, 0.0],
            [0.0, 400.0, 60.0],
            &settings
        ));
        // Steep but within a step: kept.
        assert!(!far_too_steep(
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 10.0, 40.0],
            &settings
        ));
    }
}
