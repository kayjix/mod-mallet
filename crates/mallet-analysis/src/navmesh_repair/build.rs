//! Paths built where a mod placed objects without laying any (ADR 0118).
//!
//! A mod that places a house, a wall or a platform without changing the
//! navigation mesh under it leaves the game's paths running through its
//! walls, and its floors without paths. Building paths there works in the
//! way of the Creation Kit's own generator (and of Recast, which it
//! resembles), much simplified:
//!
//! 1. **Cut.** Every triangle of the paths the game uses that one of the
//!    mod's objects stands in (`Surface::blocks_any`) or that a steep part
//!    of one runs through at a character's height (`Surface::crosses`) is
//!    taken out, as under a hidden object: it keeps its number and leads
//!    nowhere.
//! 2. **A heightfield.** The ground around the objects is cut into columns
//!    [`COLUMN`] units wide. In each, the heights a character could stand
//!    at are the land (outside), the parts of every model there that face
//!    up no steeper than [`WALKABLE`], and the triangles taken out. A
//!    height counts where nothing hangs lower than a character's height
//!    above it ([`HEADROOM`]) and no steep part reaches into that space
//!    within [`RADIUS`] of the column: the character's own width.
//! 3. **Areas.** Neighbouring columns join where their heights differ by
//!    no more than [`CLIMB`]: a step, a ramp, a stair. Each area is laid on
//!    its own, so that a deck over the ground is not mixed with the ground
//!    below it.
//! 4. **Triangles.** Through points on the area's border every 32 units (every column) and
//!    inside every 128, and the corners of the open edges of the paths
//!    around, a triangulation that keeps those edges (`Tin`). A triangle is
//!    kept where every point of it lies on its area (or right beside an
//!    open edge it joins), it is no steeper than characters walk, does not
//!    lie on paths that are there, and no steep part of an object runs
//!    through it. Only groups of triangles that join the paths around are
//!    laid: what nobody reaches needs no paths.
//! 5. **Stitching** is the repair's (ADR 0058): new triangles go into the
//!    mesh of the cell they lie in, join the open edges with links on both
//!    sides, and are water where they lie under it.
//!
//! What it does not do: read the collision the Creation Kit lays its paths
//! from (models people see are read, ADR 0114's limit), cover, ledges and
//! jumps, the navigation info map, or new meshes where a cell has none.

use std::collections::{HashMap, HashSet, VecDeque};

use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};
use mallet_core::facts::objects::Place;

use super::{
    Laid, MIN_AREA, MIN_UPWARD, OpenEdge, PathsRepair, Work, carry, centroid, corners_of,
    directed_edges, joined_groups, midpoint, on_a_path, upward, whole,
};
use crate::contact::Point;
use crate::geometry::mesh_vertex as vertex;
use crate::tin::Tin;
use crate::walkways::{Ground, HEADROOM, Hidden, RAISED, Surface};

/// The side of a column of the heightfield, in game units.
pub(crate) const COLUMN: f64 = 32.0;

/// The least share of a model part's slope that points up for characters
/// to walk on it: about 45 degrees.
pub(crate) const WALKABLE: f64 = 0.7;

/// The most two neighbouring columns may differ in height and still join:
/// a step or a stair, in game units.
pub(crate) const CLIMB: f64 = 40.0;

/// How far from a wall the paths keep, in game units: about half a
/// character's width.
pub(crate) const RADIUS: f64 = 24.0;

/// How far around the objects, seen from above, paths are laid anew.
pub(crate) const AROUND: f64 = 192.0;

/// The most columns one build may look at: a square about 13,000 units (3
/// cells) on a side.
pub(crate) const MOST_COLUMNS: usize = 160_000;

/// How many columns, about 512 units, beyond the paths around and what is
/// taken out new paths reach: onto a deck or the floor of a building, not
/// up a mountain.
pub(crate) const GROW: u32 = 16;

/// Points on the border of an area every so many columns.
const BORDER_EVERY: i64 = 1;

/// Points inside an area every so many columns.
const INNER_EVERY: i64 = 4;

/// How close to another point, seen from above, a point of an area may lie.
const SPACING: f64 = 24.0;

/// Heights in one column closer than this are one height.
const SAME_HEIGHT: f64 = 8.0;

/// A part of a model more than this below the land is underground: the
/// foot of a house, a rock's buried side.
const UNDERGROUND: f64 = 16.0;

/// How far from the middle of a column, along each axis, a point still
/// counts as on it: a little beyond its edge, so that a triangle along the
/// border of an area is not left out for a point just outside.
const NEAR_COLUMN: f64 = 0.75 * COLUMN;

/// How far beside an open edge it joins, seen from above, a new triangle
/// may reach beyond its area.
const BESIDE_EDGE: f64 = COLUMN;

/// What building paths makes of the meshes in one place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Built {
    /// The meshes as they change: triangles taken out and laid, as for a
    /// repair over hidden objects.
    pub repair: PathsRepair,
    /// How many columns of the heightfield characters could stand in.
    pub columns: usize,
    /// Whether the place was too large to look at ([`MOST_COLUMNS`]):
    /// nothing was changed.
    pub too_large: bool,
    /// The meshes made new, for cells that had none (ADR 0119); the
    /// meshes of the game that they link to change by those links in
    /// [`Self::repair`].
    pub created: Vec<super::generate::CreatedMesh>,
    /// How well the new meshes follow the ground they were made for.
    pub quality: Option<super::generate::GeneratedQuality>,
    /// How many of the triangles taken out lay inside a building (a
    /// foundation, a wall) of the world the paths are laid over.
    pub inside_buildings: u32,
}

/// Builds paths for the `new` objects of a mod in one place, which it
/// placed without paths: takes out the triangles of the paths the game
/// uses that they stand in, and lays new ones around them and on what
/// characters can walk on of them, joined to the paths around. `around`
/// are the other objects there: what characters walk on, and what new
/// triangles must not run through. Objects in another place than the
/// first of `new` are left out.
pub fn build(near: &NearHidden, new: &[Hidden<'_>], around: &[Hidden<'_>]) -> Built {
    let Some(place) = new.first().map(|object| &object.object.place) else {
        return Built::default();
    };
    let here = |object: &&Hidden<'_>| &object.object.place == place;
    let new: Vec<Surface> = new.iter().filter(here).filter_map(Surface::of).collect();
    let around: Vec<Surface> = around.iter().filter(here).filter_map(Surface::of).collect();
    let mut work = Work::new(near);
    let mut carved: Vec<[Point; 3]> = Vec::new();
    for index in work.used_in(place) {
        let Some(shape) = near.navmeshes.get(index) else {
            continue;
        };
        let taken = stood_in(shape, &new);
        for number in &taken {
            if let Some(corners) = triangle_corners(shape, *number) {
                carved.push(corners);
            }
        }
        if !taken.is_empty() {
            work.removed
                .entry(index)
                .or_default()
                .extend(taken.iter().copied());
            work.blocked.entry(index).or_default().extend(taken);
        }
    }
    work.cut();

    let ground = Ground::new(near);
    let world = match place {
        Place::Exterior { worldspace } => Some(worldspace),
        Place::Interior { .. } => None,
    };
    let land = |x: f64, y: f64| world.and_then(|world| ground.height(world, x, y));
    let solids: Vec<&Surface> = new.iter().chain(&around).collect();
    let Some(field) = Field::read(&new, &carved, &solids, &land) else {
        return Built {
            too_large: true,
            ..Built::default()
        };
    };
    let paths = remaining_paths(&work, place, field.min, field.max);
    let ends = open_points(&work, place, field.min, field.max);
    let field = field.without(&paths).grown(&carved, &ends);
    let columns = field.nodes.len();
    let areas = field.areas();
    let edges = open_edges(&work, place, &field, &areas);
    let mut areas_laid = Vec::new();
    for (area, members) in areas.members.iter().enumerate() {
        let sides: Vec<&OpenEdge> = edges
            .iter()
            .filter(|(of, _)| *of == area)
            .map(|(_, edge)| edge)
            .collect();
        if sides.is_empty() {
            continue;
        }
        areas_laid.extend(lay_area(
            &mut work,
            place,
            &field,
            &areas,
            area,
            members,
            &sides,
            &paths,
            &solids,
            world.map(|world| (world, &ground)),
        ));
    }
    Built {
        repair: work.finish(areas_laid, 0, Vec::new(), carry::Carry::default()),
        columns,
        too_large: false,
        created: Vec::new(),
        quality: None,
        inside_buildings: 0,
    }
}

/// The triangles of `shape` that one of `surfaces` stands in or runs
/// through at a character's height, by number: what building paths takes
/// out, and what the scan counts (ADR 0118).
pub(crate) fn stood_in(shape: &NavmeshShape, surfaces: &[Surface]) -> Vec<u32> {
    (0u32..)
        .zip(&shape.triangles)
        .filter_map(|(number, _)| {
            let corners = triangle_corners(shape, number)?;
            let middle = centroid(&corners);
            surfaces
                .iter()
                .filter(|surface| !surface.carries_anywhere(middle))
                .any(|surface| surface.blocks_any(corners) || surface.crosses(corners))
                .then_some(number)
        })
        .collect()
}

fn triangle_corners(shape: &NavmeshShape, number: u32) -> Option<[Point; 3]> {
    let corners = shape.triangles.get(usize::try_from(number).ok()?)?;
    Some([
        vertex(shape, corners[0])?,
        vertex(shape, corners[1])?,
        vertex(shape, corners[2])?,
    ])
}

/// A column of the heightfield, by its place in the grid.
type Cell = (i64, i64);

/// The heights characters could stand at, by column.
struct Field {
    /// The west and south edge of the grid.
    min: [f64; 2],
    /// The east and north edge.
    max: [f64; 2],
    /// Every height one could stand at, by column, lowest first.
    nodes: Vec<(Cell, f64)>,
    /// The nodes of each column, by their place in `nodes`.
    by_cell: HashMap<Cell, Vec<usize>>,
}

impl Field {
    /// The heightfield around the `new` objects and the `carved` triangles,
    /// with the land and every part of `solids` facing up as ground, and
    /// their other parts as what stands in the way. `None` where it would
    /// have more than [`MOST_COLUMNS`] columns.
    fn read(
        new: &[Surface],
        carved: &[[Point; 3]],
        solids: &[&Surface],
        land: &dyn Fn(f64, f64) -> Option<f64>,
    ) -> Option<Self> {
        let mut west = f64::MAX;
        let mut south = f64::MAX;
        let mut east = f64::MIN;
        let mut north = f64::MIN;
        for surface in new {
            let (low, high) = surface.bounds();
            (west, south) = (west.min(low[0] - AROUND), south.min(low[1] - AROUND));
            (east, north) = (east.max(high[0] + AROUND), north.max(high[1] + AROUND));
        }
        for corners in carved {
            for [x, y, _] in corners {
                (west, south) = (west.min(*x), south.min(*y));
                (east, north) = (east.max(*x), north.max(*y));
            }
        }
        if !(west.is_finite() && east.is_finite() && west <= east && south <= north) {
            return Some(Self::empty());
        }
        let first = (column_of(west), column_of(south));
        let last = (column_of(east), column_of(north));
        let wide = usize::try_from(last.0 - first.0 + 1).ok()?;
        let high = usize::try_from(last.1 - first.1 + 1).ok()?;
        if wide.saturating_mul(high) > MOST_COLUMNS {
            return None;
        }
        let mut field = Self {
            min: [column_value(first.0), column_value(first.1)],
            max: [column_value(last.0 + 1), column_value(last.1 + 1)],
            ..Self::empty()
        };
        for column in first.0..=last.0 {
            for row in first.1..=last.1 {
                let (x, y) = (middle_of(column), middle_of(row));
                let in_carved = carved
                    .iter()
                    .any(|corners| plane_at(corners, x, y).is_some());
                let near_new = new.iter().any(|surface| surface.covers(x, y, AROUND));
                if !in_carved && !near_new {
                    continue;
                }
                for height in standing(x, y, carved, solids, land) {
                    field
                        .by_cell
                        .entry((column, row))
                        .or_default()
                        .push(field.nodes.len());
                    field.nodes.push(((column, row), height));
                }
            }
        }
        Some(field)
    }

    fn empty() -> Self {
        Self {
            min: [0.0; 2],
            max: [0.0; 2],
            nodes: Vec::new(),
            by_cell: HashMap::new(),
        }
    }

    /// The same field without the heights that lie on `paths`: no new
    /// paths are laid where paths run.
    fn without(self, paths: &[[Point; 3]]) -> Self {
        let mut kept = Self {
            min: self.min,
            max: self.max,
            ..Self::empty()
        };
        for (cell, height) in self.nodes {
            if on_a_path(paths, [middle_of(cell.0), middle_of(cell.1), height]) {
                continue;
            }
            kept.by_cell.entry(cell).or_default().push(kept.nodes.len());
            kept.nodes.push((cell, height));
        }
        kept
    }

    /// The same field with only the heights a character gets to from the
    /// paths around in at most [`GROW`] columns: those in the `carved`
    /// triangles, those beside the open edges whose points are `ends`, and
    /// those joined to them. A mountain side beside a mod's rock is not laid
    /// with paths the game never had.
    fn grown(self, carved: &[[Point; 3]], ends: &[Point]) -> Self {
        let mut steps: Vec<Option<u32>> = vec![None; self.nodes.len()];
        let mut queue: VecDeque<usize> = VecDeque::new();
        for (index, ((column, row), height)) in self.nodes.iter().enumerate() {
            let (x, y) = (middle_of(*column), middle_of(*row));
            let source = carved.iter().any(|corners| {
                plane_at(corners, x, y).is_some_and(|at| (at - height).abs() <= CLIMB)
            }) || ends.iter().any(|end| {
                (end[0] - x).hypot(end[1] - y) <= 1.5 * COLUMN && (end[2] - height).abs() <= CLIMB
            });
            if source && let Some(slot) = steps.get_mut(index) {
                *slot = Some(0);
                queue.push_back(index);
            }
        }
        while let Some(node) = queue.pop_front() {
            let (Some(((column, row), height)), Some(Some(step))) =
                (self.nodes.get(node).copied(), steps.get(node).copied())
            else {
                continue;
            };
            if step >= GROW {
                continue;
            }
            for next in [
                (column + 1, row),
                (column - 1, row),
                (column, row + 1),
                (column, row - 1),
            ] {
                for other in self.by_cell.get(&next).into_iter().flatten() {
                    let joins = self
                        .nodes
                        .get(*other)
                        .is_some_and(|(_, at)| (at - height).abs() <= CLIMB);
                    if joins && let Some(slot @ None) = steps.get_mut(*other) {
                        *slot = Some(step + 1);
                        queue.push_back(*other);
                    }
                }
            }
        }
        let mut kept = Self {
            min: self.min,
            max: self.max,
            ..Self::empty()
        };
        for ((cell, height), step) in self.nodes.into_iter().zip(steps) {
            if step.is_some() {
                kept.by_cell.entry(cell).or_default().push(kept.nodes.len());
                kept.nodes.push((cell, height));
            }
        }
        kept
    }

    /// The node of `area` in the column of `x`, `y` within `reach` of
    /// `height`, if any.
    fn node_at(&self, areas: &Areas, area: usize, [x, y, height]: Point, reach: f64) -> bool {
        let (column, row) = (column_of(x), column_of(y));
        let near = |at: i64, value: f64| (middle_of(at) - value).abs() <= NEAR_COLUMN;
        [-1, 0, 1]
            .iter()
            .flat_map(|dx| [-1, 0, 1].map(|dy| (column + dx, row + dy)))
            .filter(|(at_column, at_row)| near(*at_column, x) && near(*at_row, y))
            .filter_map(|cell| self.by_cell.get(&cell))
            .flatten()
            .any(|node| {
                areas.area_of.get(*node) == Some(&area)
                    && self
                        .nodes
                        .get(*node)
                        .is_some_and(|(_, at)| (at - height).abs() <= reach)
            })
    }

    /// The nodes joined into areas: neighbouring columns within [`CLIMB`]
    /// of each other, at most one node of a column in an area.
    fn areas(&self) -> Areas {
        let mut area_of = vec![usize::MAX; self.nodes.len()];
        let mut members: Vec<Vec<usize>> = Vec::new();
        for start in 0..self.nodes.len() {
            if area_of.get(start) != Some(&usize::MAX) {
                continue;
            }
            let area = members.len();
            let mut taken: HashSet<Cell> = HashSet::new();
            let mut found = Vec::new();
            let mut queue = VecDeque::from([start]);
            while let Some(node) = queue.pop_front() {
                let Some(((column, row), height)) = self.nodes.get(node).copied() else {
                    continue;
                };
                if area_of.get(node) != Some(&usize::MAX) || taken.contains(&(column, row)) {
                    continue;
                }
                if let Some(slot) = area_of.get_mut(node) {
                    *slot = area;
                }
                taken.insert((column, row));
                found.push(node);
                for next in [
                    (column + 1, row),
                    (column - 1, row),
                    (column, row + 1),
                    (column, row - 1),
                ] {
                    for other in self.by_cell.get(&next).into_iter().flatten() {
                        let joins = self
                            .nodes
                            .get(*other)
                            .is_some_and(|(_, at)| (at - height).abs() <= CLIMB);
                        if joins && area_of.get(*other) == Some(&usize::MAX) {
                            queue.push_back(*other);
                        }
                    }
                }
            }
            members.push(found);
        }
        Areas { area_of, members }
    }

    /// Whether the node is on the border of its area: a neighbouring
    /// column has no node of it.
    fn on_border(&self, areas: &Areas, node: usize) -> bool {
        let (Some(((column, row), height)), Some(area)) =
            (self.nodes.get(node).copied(), areas.area_of.get(node))
        else {
            return false;
        };
        [
            (column + 1, row),
            (column - 1, row),
            (column, row + 1),
            (column, row - 1),
        ]
        .iter()
        .any(|next| {
            !self.by_cell.get(next).into_iter().flatten().any(|other| {
                areas.area_of.get(*other) == Some(area)
                    && self
                        .nodes
                        .get(*other)
                        .is_some_and(|(_, at)| (at - height).abs() <= CLIMB)
            })
        })
    }
}

/// The areas of a field.
struct Areas {
    /// The area of each node.
    area_of: Vec<usize>,
    /// The nodes of each area.
    members: Vec<Vec<usize>>,
}

/// The heights one could stand at in the column at `x`, `y`: the land,
/// the parts of `solids` facing up and the `carved` triangles, where
/// nothing stands in the way of a character.
fn standing(
    x: f64,
    y: f64,
    carved: &[[Point; 3]],
    solids: &[&Surface],
    land: &dyn Fn(f64, f64) -> Option<f64>,
) -> Vec<f64> {
    let ground = land(x, y);
    let parts: Vec<[Point; 3]> = solids
        .iter()
        .flat_map(|surface| surface.parts_near(x, y, RADIUS))
        .collect();
    let mut heights: Vec<f64> = ground.into_iter().collect();
    heights.extend(carved.iter().filter_map(|corners| plane_at(corners, x, y)));
    heights.extend(
        parts
            .iter()
            .filter(|part| flat(part))
            .filter_map(|part| plane_at(part, x, y))
            .filter(|height| ground.is_none_or(|ground| *height >= ground - UNDERGROUND)),
    );
    heights.retain(|height| height.is_finite());
    heights.sort_by(f64::total_cmp);
    heights.dedup_by(|later, earlier| (*later - *earlier).abs() < SAME_HEIGHT);
    // From the top down: a height with another one less than a character's
    // height above it is the same ground read twice (the land and the
    // paths laid a little over it), not a floor of its own.
    let mut kept: Vec<f64> = Vec::new();
    for height in heights.into_iter().rev() {
        if in_the_way(&parts, x, y, height) || kept.iter().any(|above| above - height < HEADROOM) {
            continue;
        }
        kept.push(height);
    }
    kept.reverse();
    kept
}

/// Whether a part of a model is flat enough to walk on, whichever way its
/// corners run: models do not all turn their faces outwards.
fn flat(part: &[Point; 3]) -> bool {
    upward(*part).abs() >= WALKABLE
}

/// Whether one of `parts` stands in the way of a character standing at
/// `height` in the column at `x`, `y`: anything flat over the column lower
/// than its height (a table top, a ceiling, the top of a box it would
/// stand inside), or a steep part within [`RADIUS`] that reaches into the
/// space from a step above its feet to its head.
fn in_the_way(parts: &[[Point; 3]], x: f64, y: f64, height: f64) -> bool {
    let (low, high) = (height + RAISED, height + HEADROOM);
    parts.iter().any(|part| {
        if flat(part) {
            return plane_at(part, x, y).is_some_and(|at| at > height + SAME_HEIGHT && at < high);
        }
        z_span_near(part, x, y, RADIUS).is_some_and(|(bottom, top)| top > low && bottom < high)
    })
}

/// The lowest and highest point of `part` within the square `reach`
/// around `x`, `y`, seen from above: the part clipped to the square.
fn z_span_near(part: &[Point; 3], x: f64, y: f64, reach: f64) -> Option<(f64, f64)> {
    let mut polygon: Vec<Point> = part.to_vec();
    for (axis, bound, keep_below) in [
        (0, x + reach, true),
        (0, x - reach, false),
        (1, y + reach, true),
        (1, y - reach, false),
    ] {
        polygon = clip_by(&polygon, axis, bound, keep_below);
        if polygon.is_empty() {
            return None;
        }
    }
    let low = polygon
        .iter()
        .map(|point| point[2])
        .fold(f64::MAX, f64::min);
    let high = polygon
        .iter()
        .map(|point| point[2])
        .fold(f64::MIN, f64::max);
    Some((low, high))
}

/// The part of `polygon` on one side of a line `axis = bound`.
fn clip_by(polygon: &[Point], axis: usize, bound: f64, keep_below: bool) -> Vec<Point> {
    let inside = |point: &Point| {
        let value = point.get(axis).copied().unwrap_or_default();
        if keep_below {
            value <= bound
        } else {
            value >= bound
        }
    };
    let mut kept = Vec::new();
    for (index, current) in polygon.iter().enumerate() {
        let Some(next) = polygon.get((index + 1) % polygon.len()) else {
            continue;
        };
        if inside(current) {
            kept.push(*current);
        }
        if inside(current) != inside(next) {
            let (from, to) = (
                current.get(axis).copied().unwrap_or_default(),
                next.get(axis).copied().unwrap_or_default(),
            );
            let share = if (to - from).abs() < f64::EPSILON {
                0.0
            } else {
                (bound - from) / (to - from)
            };
            kept.push([0, 1, 2].map(|at| {
                let (a, b) = (
                    current.get(at).copied().unwrap_or_default(),
                    next.get(at).copied().unwrap_or_default(),
                );
                a + (b - a) * share
            }));
        }
    }
    kept
}

/// The height of the plane of a triangle at `x`, `y`, if the point lies in
/// it seen from above.
#[allow(clippy::many_single_char_names)]
pub(super) fn plane_at([a, b, c]: &[Point; 3], x: f64, y: f64) -> Option<f64> {
    let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if det.abs() < f64::EPSILON {
        return None;
    }
    let first = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
    let second = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
    let third = 1.0 - first - second;
    let inside = [first, second, third].iter().all(|share| *share >= -1e-9);
    inside.then_some(first * a[2] + second * b[2] + third * c[2])
}

/// The triangles of the paths in `place` that stay, near the box from
/// `min` to `max`.
fn remaining_paths(
    work: &Work<'_>,
    place: &Place,
    min: [f64; 2],
    max: [f64; 2],
) -> Vec<[Point; 3]> {
    let near = |[x, y, _]: Point| {
        x >= min[0] - AROUND && x <= max[0] + AROUND && y >= min[1] - AROUND && y <= max[1] + AROUND
    };
    let mut found = Vec::new();
    for index in work.used_in(place) {
        let Some(shape) = work.shape(index) else {
            continue;
        };
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if work.is_removed(index, number) {
                continue;
            }
            if let Some(corners) = triangle_corners(shape, number)
                && corners.iter().any(|corner| near(*corner))
            {
                found.push(corners);
            }
        }
    }
    found
}

/// The corners and middles of the open edges of the paths in `place` near
/// the box from `min` to `max`.
fn open_points(work: &Work<'_>, place: &Place, min: [f64; 2], max: [f64; 2]) -> Vec<Point> {
    let near = |[x, y, _]: Point| {
        x >= min[0] - COLUMN && x <= max[0] + COLUMN && y >= min[1] - COLUMN && y <= max[1] + COLUMN
    };
    let mut found = Vec::new();
    for index in work.used_in(place) {
        let Some(shape) = work.shape(index) else {
            continue;
        };
        for (number, (corners, edges)) in (0u32..).zip(shape.triangles.iter().zip(&shape.edges)) {
            if work.is_removed(index, number) {
                continue;
            }
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond != Beyond::Nothing {
                    continue;
                }
                let (Some(&start), Some(&end)) = (corners.get(edge), corners.get((edge + 1) % 3))
                else {
                    continue;
                };
                let (Some(from), Some(to)) = (vertex(shape, start), vertex(shape, end)) else {
                    continue;
                };
                for point in [from, midpoint(from, to), to] {
                    if near(point) {
                        found.push(point);
                    }
                }
            }
        }
    }
    found
}

/// The open edges of the paths in `place` that lead onto an area of the
/// field, by area, each turned so that its open side lies on its left.
fn open_edges(
    work: &Work<'_>,
    place: &Place,
    field: &Field,
    areas: &Areas,
) -> Vec<(usize, OpenEdge)> {
    let mut found = Vec::new();
    for index in work.used_in(place) {
        let Some(shape) = work.shape(index) else {
            continue;
        };
        for (number, (corners, edges)) in (0u32..).zip(shape.triangles.iter().zip(&shape.edges)) {
            if work.is_removed(index, number) {
                continue;
            }
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond != Beyond::Nothing {
                    continue;
                }
                let (Some(&start), Some(&end)) = (corners.get(edge), corners.get((edge + 1) % 3))
                else {
                    continue;
                };
                let (Some(from), Some(to)) = (vertex(shape, start), vertex(shape, end)) else {
                    continue;
                };
                let Some(area) = area_beyond(field, areas, from, to) else {
                    continue;
                };
                // The triangle lies left of its edge; the open side right.
                found.push((
                    area,
                    OpenEdge {
                        navmesh: index,
                        triangle: number,
                        edge,
                        from: to,
                        to: from,
                        from_vertex: end,
                        to_vertex: start,
                    },
                ));
            }
        }
    }
    found
}

/// The area that lies beyond the edge from `from` to `to` of a triangle
/// that lies on its left: a node within a column of its middle on the open
/// side, within [`CLIMB`] of its height.
fn area_beyond(field: &Field, areas: &Areas, from: Point, to: Point) -> Option<usize> {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy);
    if length < 1.0 {
        return None;
    }
    let middle = midpoint(from, to);
    // The open side is on the right of the edge as the triangle has it.
    let (right_x, right_y) = (dy / length, -dx / length);
    let mut best: Option<(f64, usize)> = None;
    for reach in [0.5 * COLUMN, COLUMN, 1.5 * COLUMN] {
        let (x, y) = (middle[0] + right_x * reach, middle[1] + right_y * reach);
        for node in field
            .by_cell
            .get(&(column_of(x), column_of(y)))
            .into_iter()
            .flatten()
        {
            let (Some((_, height)), Some(area)) =
                (field.nodes.get(*node), areas.area_of.get(*node))
            else {
                continue;
            };
            let off = (height - middle[2]).abs();
            if off <= CLIMB && best.is_none_or(|(known, _)| off < known) {
                best = Some((off, *area));
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, area)| area)
}

/// Lays new triangles over one area of the field, joined to its `sides`.
#[allow(clippy::too_many_arguments)]
fn lay_area(
    work: &mut Work<'_>,
    place: &Place,
    field: &Field,
    areas: &Areas,
    area: usize,
    members: &[usize],
    sides: &[&OpenEdge],
    paths: &[[Point; 3]],
    solids: &[&Surface],
    water: Option<(&mallet_core::facts::RecordId, &Ground<'_>)>,
) -> Vec<Laid> {
    let mut points: Vec<Point> = Vec::new();
    let mut known: HashMap<[i64; 3], usize> = HashMap::new();
    let mut ends = Vec::with_capacity(sides.len());
    for side in sides {
        let mut index_of = |point: Point| {
            *known.entry(point.map(whole)).or_insert_with(|| {
                points.push(point);
                points.len() - 1
            })
        };
        ends.push((index_of(side.from), index_of(side.to)));
    }
    let fixed = points.len();
    for node in members {
        let Some(((column, row), height)) = field.nodes.get(*node).copied() else {
            continue;
        };
        let every = if field.on_border(areas, *node) {
            BORDER_EVERY
        } else {
            INNER_EVERY
        };
        if column.rem_euclid(every) != 0 || row.rem_euclid(every) != 0 {
            continue;
        }
        let point = [middle_of(column), middle_of(row), height];
        let crowded = points
            .iter()
            .any(|other| (other[0] - point[0]).hypot(other[1] - point[1]) < SPACING);
        // A point on an edge to keep would split it, and the new triangles
        // would no longer meet the paths around along it.
        let on_a_side = sides
            .iter()
            .any(|side| flat_segment_distance(side.from, side.to, point) < SPACING / 2.0);
        if !crowded && !on_a_side {
            points.push(point);
        }
    }
    if points.len() <= fixed {
        return Vec::new();
    }
    let Some(mut tin) = Tin::new(points) else {
        return Vec::new();
    };
    for (from, to) in &ends {
        let _ = tin.keep(*from, *to);
    }
    tin.even_out();
    let side_map: HashMap<(usize, usize), &OpenEdge> = ends
        .iter()
        .zip(sides)
        .map(|(&(from, to), side)| ((from, to), *side))
        .collect();
    let side_lines: Vec<(Point, Point)> = sides.iter().map(|side| (side.from, side.to)).collect();
    let kept: Vec<[usize; 3]> = tin
        .triangles()
        .into_iter()
        .filter(|triangle| {
            corners_of(&tin.points, triangle).is_some_and(|corners| {
                fits(field, areas, area, corners, &side_lines, paths, solids)
            })
        })
        .collect();
    let mut laid = Vec::new();
    for group in joined_groups(&kept, &side_map) {
        let triangles: Vec<[usize; 3]> = group
            .iter()
            .filter_map(|index| kept.get(*index).copied())
            .collect();
        let joined = triangles
            .iter()
            .flat_map(directed_edges)
            .filter(|edge| side_map.contains_key(edge))
            .count();
        let middles: Vec<Point> = triangles
            .iter()
            .filter_map(|triangle| Some(centroid(&corners_of(&tin.points, triangle)?)))
            .collect();
        work.lay(place, &tin.points, &triangles, &side_map, water);
        laid.push(Laid {
            place: place.clone(),
            centre: centroid(&middles),
            triangles: triangles.len(),
            joined,
        });
    }
    laid
}

/// Whether a new triangle with `corners` may be laid on `area`: large
/// enough, no steeper than characters walk, every point of it on the area
/// or beside an open edge it joins, not on paths that are there, and no
/// steep part of an object running through it.
fn fits(
    field: &Field,
    areas: &Areas,
    area: usize,
    corners: [Point; 3],
    sides: &[(Point, Point)],
    paths: &[[Point; 3]],
    solids: &[&Surface],
) -> bool {
    let [a, b, c] = corners;
    if crate::tin::orient(a, b, c) / 2.0 < MIN_AREA || upward(corners) < MIN_UPWARD {
        return false;
    }
    let beside_edge = |point: Point| {
        sides
            .iter()
            .any(|(from, to)| flat_segment_distance(*from, *to, point) <= BESIDE_EDGE)
            && !on_a_path(paths, point)
    };
    let on_area = samples(corners)
        .into_iter()
        .all(|point| field.node_at(areas, area, point, CLIMB) || beside_edge(point));
    if !on_area {
        return false;
    }
    let middle = centroid(&corners);
    if on_a_path(paths, middle)
        || [(a, b), (b, c), (c, a)]
            .iter()
            .any(|(u, v)| on_a_path(paths, midpoint(*u, *v)))
    {
        return false;
    }
    !solids.iter().any(|surface| surface.crosses(corners))
}

/// Points spread over a triangle about every half column, its corners
/// left out (they are points of the area or of the paths around).
fn samples(corners: [Point; 3]) -> Vec<Point> {
    let [a, b, c] = corners;
    let longest = [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(from, to)| (to[0] - from[0]).hypot(to[1] - from[1]))
        .fold(0.0, f64::max);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = ((longest / (COLUMN / 2.0)).ceil().clamp(1.0, 64.0)) as u32;
    let step = 1.0 / f64::from(steps);
    let mut found = Vec::new();
    for along in 0..=steps {
        for across in 0..=(steps - along) {
            let shares = [
                f64::from(along) * step,
                f64::from(across) * step,
                1.0 - f64::from(along + across) * step,
            ];
            if shares.iter().any(|share| (*share - 1.0).abs() < 1e-9) {
                continue;
            }
            let at = |corner: Point, axis: usize| corner.get(axis).copied().unwrap_or_default();
            found.push([0, 1, 2].map(|axis| {
                shares[0] * at(a, axis) + shares[1] * at(b, axis) + shares[2] * at(c, axis)
            }));
        }
    }
    found
}

/// How far `point` lies from the segment from `from` to `to`, seen from
/// above.
fn flat_segment_distance(from: Point, to: Point, point: Point) -> f64 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx * dx + dy * dy;
    let along = if length < f64::EPSILON {
        0.0
    } else {
        (((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / length).clamp(0.0, 1.0)
    };
    (point[0] - from[0] - along * dx).hypot(point[1] - from[1] - along * dy)
}

/// How far apart the points are where the scan looks for ground on an
/// object without paths, in game units.
const GROUND_STEP: f64 = 64.0;

/// How much two neighbouring points of ground on an object may differ in
/// height and still join, [`GROUND_STEP`] apart: a stair.
const GROUND_CLIMB: f64 = 64.0;

/// How much ground on `surface` characters could walk on and no path of
/// `paths` covers, that they could get onto from the land or from those
/// paths, in square game units (ADR 0118): a deck, a platform, the floor
/// and stairs of a building without paths. Outside, only ground raised
/// above the land counts; the land beside the object is the cut's matter.
/// Looked at every [`GROUND_STEP`] units.
pub(crate) fn unpathed_ground(
    surface: &Surface,
    paths: &[[Point; 3]],
    land: &dyn Fn(f64, f64) -> Option<f64>,
) -> f64 {
    let (low, high) = surface.bounds();
    let index = |value: f64| {
        #[allow(clippy::cast_possible_truncation)]
        let at = (value / GROUND_STEP).floor().clamp(-1.0e7, 1.0e7) as i64;
        at
    };
    let (first, last) = (
        (index(low[0]), index(low[1])),
        (index(high[0]), index(high[1])),
    );
    if (last.0 - first.0).saturating_mul(last.1 - first.1) > 40_000 {
        return 0.0;
    }
    // Every height one could stand at on the object, by sample.
    let mut found: Vec<((i64, i64), f64, Option<f64>)> = Vec::new();
    let mut by_sample: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for column in first.0..=last.0 {
        for row in first.1..=last.1 {
            #[allow(clippy::cast_precision_loss)]
            let (x, y) = (
                (column as f64 + 0.5) * GROUND_STEP,
                (row as f64 + 0.5) * GROUND_STEP,
            );
            let parts = surface.parts_near(x, y, RADIUS);
            let ground = land(x, y);
            let mut heights: Vec<f64> = parts
                .iter()
                .filter(|part| flat(part))
                .filter_map(|part| plane_at(part, x, y))
                .filter(|height| height.is_finite())
                .filter(|height| ground.is_none_or(|ground| *height >= ground - UNDERGROUND))
                .collect();
            heights.sort_by(f64::total_cmp);
            heights.dedup_by(|later, earlier| (*later - *earlier).abs() < SAME_HEIGHT);
            for height in heights {
                if in_the_way(&parts, x, y, height) || on_a_path(paths, [x, y, height]) {
                    continue;
                }
                by_sample
                    .entry((column, row))
                    .or_default()
                    .push(found.len());
                found.push(((column, row), height, ground));
            }
        }
    }
    // Reached from the land or the paths around, step by step.
    #[allow(clippy::cast_precision_loss)]
    let seed = |((column, row), height, ground): &((i64, i64), f64, Option<f64>)| {
        let (x, y) = (
            (*column as f64 + 0.5) * GROUND_STEP,
            (*row as f64 + 0.5) * GROUND_STEP,
        );
        ground.is_some_and(|ground| (height - ground).abs() <= CLIMB)
            || paths.iter().any(|corners| {
                corners.iter().chain([&centroid(corners)]).any(|corner| {
                    (corner[0] - x).hypot(corner[1] - y) <= GROUND_STEP
                        && (corner[2] - height).abs() <= CLIMB
                })
            })
    };
    let mut reached = vec![false; found.len()];
    let mut queue: VecDeque<usize> = (0..found.len())
        .filter(|index| found.get(*index).is_some_and(&seed))
        .collect();
    while let Some(index) = queue.pop_front() {
        match reached.get_mut(index) {
            Some(slot) if !*slot => *slot = true,
            _ => continue,
        }
        let Some(((column, row), height, _)) = found.get(index).copied() else {
            continue;
        };
        for next in [
            (column + 1, row),
            (column - 1, row),
            (column, row + 1),
            (column, row - 1),
        ] {
            for other in by_sample.get(&next).into_iter().flatten() {
                if found
                    .get(*other)
                    .is_some_and(|(_, at, _)| (at - height).abs() <= GROUND_CLIMB)
                    && reached.get(*other) == Some(&false)
                {
                    queue.push_back(*other);
                }
            }
        }
    }
    let counted = found
        .iter()
        .zip(&reached)
        .filter(|((_, height, ground), reached)| {
            **reached && ground.is_none_or(|ground| *height >= ground + RAISED)
        })
        .count();
    #[allow(clippy::cast_precision_loss)]
    let area = counted as f64 * GROUND_STEP * GROUND_STEP;
    area
}

/// The column a coordinate lies in.
fn column_of(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let column = (value / COLUMN).floor().clamp(-1.0e9, 1.0e9) as i64;
    column
}

/// The west or south edge of a column.
#[allow(clippy::cast_precision_loss)]
fn column_value(column: i64) -> f64 {
    // Columns come from coordinates of the games, far below 2^52.
    column as f64 * COLUMN
}

/// The middle of a column.
fn middle_of(column: i64) -> f64 {
    column_value(column) + COLUMN / 2.0
}

#[cfg(test)]
#[path = "build_tests.rs"]
mod tests;
