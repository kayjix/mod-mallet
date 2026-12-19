//! An independent look at paths laid anew: what a person sees when the new
//! triangles are drawn over the world. The generator rates its own work by
//! its own floors (coverage, clearance); this asks the world instead: does
//! each new triangle lie on ground or on something walkable, does anything
//! stand in it, is it a sliver, is it part of the net, and is walkable ground
//! of the region left without any path.
//!
//! Nothing here changes a repair. The probes of the real setup print these
//! numbers, and the tests of the relay pin them on made-up places.

use std::collections::{BTreeMap, BTreeSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};
use mallet_core::facts::objects::Place;

use super::generate::{PathIndex, triangle_of};
use super::{Built, centroid};
use crate::contact::Point;
use crate::walkways::{Ground, Hidden, Surface};

/// How far below a point of a new triangle the ground or a walkable surface
/// may lie, in game units: the game lays its paths a little above the ground,
/// and a flat triangle over a hollow lies above its middle.
const BELOW: f64 = 56.0;

/// How far above it: a flat triangle over a hump lies under its top.
const ABOVE: f64 = 40.0;

/// The steepest face, as the share of its normal that points up, a character
/// stands on (about 50 degrees): steeper is a wall or a rock face.
const WALKABLE: f64 = 0.64;

/// Between these heights above a point something solid stands in a
/// character's body.
const BODY: (f64, f64) = (40.0, 120.0);

/// Samples of a triangle lie about this far apart, in game units.
const SAMPLE: f64 = 32.0;

/// The share of the samples of a triangle that may hang in the air before the
/// triangle counts as floating.
const IN_THE_AIR: f64 = 0.25;

/// The least angle of a triangle that is no sliver, in degrees.
const SLIVER_ANGLE: f64 = 6.0;

/// The least area of a triangle that is no sliver, in square game units.
const SLIVER_AREA: f64 = 100.0;

/// The side of a column of the search for holes, in game units.
const COLUMN: f64 = 16.0;

/// The smallest hole that is told, in columns (about one square metre).
const HOLE: usize = 20;

/// The most columns along a side of the search for holes.
const MOST_COLUMNS: f64 = 600.0;

/// One new triangle, as the world sees it.
// Four findings about one triangle, each of its own: no state machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredTriangle {
    /// The mesh it was laid into, by its place in [`NearHidden::navmeshes`].
    pub navmesh: usize,
    /// Its number in the mesh after the repair.
    pub number: u32,
    /// Its corners.
    pub corners: [Point; 3],
    /// Its area seen from above, in square game units.
    pub area: f64,
    /// It hangs in the air: more than a quarter of its points have neither
    /// land nor a walkable surface under them.
    pub floating: bool,
    /// How far the point of it that hangs highest lies above what is under
    /// it, in game units (0 where every point is carried).
    pub above: f64,
    /// Something solid stands in it: a wall runs through it, a point of it
    /// lies inside a solid, or something hangs into a character's body.
    pub blocked: bool,
    /// It is steeper than characters walk.
    pub steep: bool,
    /// It is a sliver: a very sharp corner or next to no area.
    pub sliver: bool,
    /// The object its middle stands on, by its place in the world given, where
    /// that is not the land.
    pub stands_on: Option<usize>,
    /// The object that blocks it, by its place in the world given.
    pub blocked_by: Option<usize>,
}

/// Walkable ground of the region that no path covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// Its middle.
    pub centre: Point,
    /// Its area in square game units.
    pub area: f64,
}

/// What [`measure`] found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measured {
    /// Every new triangle.
    pub triangles: Vec<MeasuredTriangle>,
    /// The parts of the net that hold new triangles and are not the largest
    /// part: islands nobody walks to.
    pub islands: usize,
    /// The new triangles in those parts.
    pub island_triangles: usize,
    /// Open edges of new triangles that lie against another path without
    /// leading onto it: a seam that was not joined.
    pub unjoined: usize,
    /// Open edges of new triangles with another path a few steps beyond a
    /// gap: a slit nobody crosses.
    pub slits: usize,
    /// Walkable ground of the region without a path after the repair.
    pub holes: Vec<Hole>,
    /// The same before the repair, in the paths as the game has them.
    pub holes_before: Vec<Hole>,
}

impl Measured {
    /// How many new triangles hang in the air.
    #[must_use]
    pub fn floating(&self) -> usize {
        self.triangles.iter().filter(|each| each.floating).count()
    }

    /// How many new triangles something solid stands in.
    #[must_use]
    pub fn blocked(&self) -> usize {
        self.triangles.iter().filter(|each| each.blocked).count()
    }

    /// How many new triangles are steeper than characters walk.
    #[must_use]
    pub fn steep(&self) -> usize {
        self.triangles.iter().filter(|each| each.steep).count()
    }

    /// How many new triangles are slivers.
    #[must_use]
    pub fn slivers(&self) -> usize {
        self.triangles.iter().filter(|each| each.sliver).count()
    }

    /// The area of `holes` in square game units.
    #[must_use]
    pub fn area_of(holes: &[Hole]) -> f64 {
        holes.iter().map(|hole| hole.area).sum()
    }

    /// One line of the numbers, for probes.
    #[must_use]
    pub fn line(&self) -> String {
        let metres = |area: f64| area / 4900.0;
        format!(
            "laid {} | floating {} | blocked {} | steep {} | slivers {} | islands {} ({} triangles) | unjoined seams {} | slits {} | holes {} ({:.1} m2; before {} with {:.1} m2)",
            self.triangles.len(),
            self.floating(),
            self.blocked(),
            self.steep(),
            self.slivers(),
            self.islands,
            self.island_triangles,
            self.unjoined,
            self.slits,
            self.holes.len(),
            metres(Self::area_of(&self.holes)),
            self.holes_before.len(),
            metres(Self::area_of(&self.holes_before)),
        )
    }
}

/// What lies in the column of a point: the land and the faces of the solids.
struct World<'a> {
    surfaces: Vec<(usize, Surface)>,
    ground: Ground<'a>,
    worldspace: Option<&'a RecordId>,
}

/// One face (or the land) in the column of a point.
#[derive(Clone, Copy)]
struct Level {
    height: f64,
    /// Whether a character stands on it.
    walkable: bool,
    /// The object, `None` for the land.
    object: Option<usize>,
}

impl<'a> World<'a> {
    fn new(near: &'a NearHidden, place: &'a Place, world: &[Hidden<'_>]) -> Self {
        Self {
            surfaces: world
                .iter()
                .enumerate()
                .filter(|(_, object)| &object.object.place == place && !object.is_opening())
                .filter_map(|(index, object)| Some((index, Surface::of_collision(object)?)))
                .collect(),
            ground: Ground::new(near),
            worldspace: match place {
                Place::Exterior { worldspace } => Some(worldspace),
                Place::Interior { .. } => None,
            },
        }
    }

    /// Everything in the column of `x`, `y`.
    fn levels(&self, x: f64, y: f64) -> Vec<Level> {
        let mut found = Vec::new();
        if let Some(height) = self
            .worldspace
            .and_then(|world| self.ground.height(world, x, y))
        {
            found.push(Level {
                height,
                walkable: true,
                object: None,
            });
        }
        for (index, surface) in &self.surfaces {
            for part in surface.parts_near(x, y, 0.0) {
                if let Some(height) = super::build::plane_at(&part, x, y) {
                    found.push(Level {
                        height,
                        walkable: super::upward(part).abs() >= WALKABLE,
                        object: Some(*index),
                    });
                }
            }
        }
        found
    }

    /// The object that stands in a character's body at `point`, if any.
    fn in_the_body(&self, levels: &[Level], point: Point) -> Option<usize> {
        if let Some(level) = levels.iter().find(|level| {
            level.object.is_some()
                && level.height > point[2] + BODY.0
                && level.height < point[2] + BODY.1
        }) {
            return level.object;
        }
        self.surfaces
            .iter()
            .find(|(_, surface)| surface.encloses(point))
            .map(|(index, _)| *index)
    }
}

/// The points of a triangle every [`SAMPLE`] units, drawn a tenth towards
/// its middle, the middle first.
fn samples(corners: &[Point; 3]) -> Vec<Point> {
    let middle = centroid(corners);
    let [first, second, third] = *corners;
    let longest = [(first, second), (second, third), (third, first)]
        .iter()
        .map(|(from, to)| (to[0] - from[0]).hypot(to[1] - from[1]))
        .fold(0.0, f64::max);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (longest / SAMPLE).ceil().clamp(1.0, 24.0) as u32;
    let step = 1.0 / f64::from(steps);
    let mut found = vec![middle];
    for along in 0..=steps {
        for across in 0..=(steps - along) {
            let shares = [
                f64::from(along) * step,
                f64::from(across) * step,
                1.0 - f64::from(along + across) * step,
            ];
            found.push([0usize, 1, 2].map(|axis| {
                let on: f64 = shares
                    .iter()
                    .zip(corners)
                    .map(|(share, corner)| share * corner.get(axis).copied().unwrap_or_default())
                    .sum();
                let centre = middle.get(axis).copied().unwrap_or_default();
                centre + (on - centre) * 0.9
            }));
        }
    }
    found
}

/// The least angle of the triangle seen from above, in degrees.
fn least_angle(corners: &[Point; 3]) -> f64 {
    let mut least = f64::MAX;
    for corner in 0..3 {
        let (Some(at), Some(next), Some(before)) = (
            corners.get(corner),
            corners.get((corner + 1) % 3),
            corners.get((corner + 2) % 3),
        ) else {
            continue;
        };
        let (a, b) = (
            [next[0] - at[0], next[1] - at[1]],
            [before[0] - at[0], before[1] - at[1]],
        );
        let lengths = a[0].hypot(a[1]) * b[0].hypot(b[1]);
        if lengths < 1e-9 {
            return 0.0;
        }
        let cosine = ((a[0] * b[0] + a[1] * b[1]) / lengths).clamp(-1.0, 1.0);
        least = least.min(cosine.acos().to_degrees());
    }
    least
}

fn flat_area(corners: &[Point; 3]) -> f64 {
    let [a, b, c] = *corners;
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
}

/// The meshes the game uses in `place` as they are after `built` (a mesh the
/// repair does not change as it was), with the triangles taken out of each;
/// the meshes made new follow.
fn net_after<'a>(
    near: &'a NearHidden,
    built: &'a Built,
    place: &Place,
) -> Vec<(Option<usize>, &'a NavmeshShape, BTreeSet<u32>)> {
    let mut net = Vec::new();
    for (index, shape) in near.navmeshes.iter().enumerate() {
        if !shape.used || &shape.place != place {
            continue;
        }
        match built
            .repair
            .navmeshes
            .iter()
            .find(|mesh| mesh.navmesh == index)
        {
            Some(mesh) => net.push((Some(index), &mesh.after, mesh.removed.clone())),
            None => net.push((Some(index), shape, BTreeSet::new())),
        }
    }
    for mesh in &built.created {
        net.push((None, &mesh.shape, BTreeSet::new()));
    }
    net
}

/// The parts of `net`: for every triangle that is not taken out, the number
/// of the part it lies in, and the size of each part.
fn parts(
    net: &[(Option<usize>, &NavmeshShape, BTreeSet<u32>)],
) -> (BTreeMap<(usize, u32), usize>, Vec<usize>) {
    let by_id: BTreeMap<&RecordId, usize> = net
        .iter()
        .enumerate()
        .map(|(index, (_, shape, _))| (&shape.id, index))
        .collect();
    let mut part_of: BTreeMap<(usize, u32), usize> = BTreeMap::new();
    let mut sizes = Vec::new();
    for (mesh, (_, shape, removed)) in net.iter().enumerate() {
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if removed.contains(&number) || part_of.contains_key(&(mesh, number)) {
                continue;
            }
            let part = sizes.len();
            let mut size = 0usize;
            let mut open = vec![(mesh, number)];
            part_of.insert((mesh, number), part);
            while let Some((at_mesh, at)) = open.pop() {
                size += 1;
                let Some(edges) = net
                    .get(at_mesh)
                    .and_then(|(_, shape, _)| shape.edges.get(usize::try_from(at).ok()?))
                else {
                    continue;
                };
                for beyond in edges {
                    let onward = match beyond {
                        Beyond::Nothing => continue,
                        Beyond::Triangle(other) => (at_mesh, *other),
                        Beyond::Link { navmesh, triangle } => match by_id.get(navmesh) {
                            Some(found) => (*found, *triangle),
                            None => continue,
                        },
                    };
                    let cut = net
                        .get(onward.0)
                        .is_none_or(|(_, _, removed)| removed.contains(&onward.1));
                    if !cut && !part_of.contains_key(&onward) {
                        part_of.insert(onward, part);
                        open.push(onward);
                    }
                }
            }
            sizes.push(size);
        }
    }
    (part_of, sizes)
}

/// Looks at what `built` laid in `place` against `world`, the solid things
/// that stand there, and the land of `near`; holes are looked for in the box
/// from `min` to `max` (west and south corner, east and north corner).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn measure(
    near: &NearHidden,
    place: &Place,
    built: &Built,
    world: &[Hidden<'_>],
    (min, max): ([f64; 2], [f64; 2]),
) -> Measured {
    let around = World::new(near, place, world);
    let net = net_after(near, built, place);
    let mut measured = Measured::default();

    // Every path after the repair, to ask what lies beside an open edge.
    let mut all: Vec<[Point; 3]> = Vec::new();
    for (_, shape, removed) in &net {
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if !removed.contains(&number)
                && let Some(corners) = triangle_of(shape, number)
            {
                all.push(corners);
            }
        }
    }
    let after = PathIndex::new(all);
    let mut before: Vec<[Point; 3]> = Vec::new();
    for shape in near
        .navmeshes
        .iter()
        .filter(|shape| shape.used && &shape.place == place)
    {
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if let Some(corners) = triangle_of(shape, number) {
                before.push(corners);
            }
        }
    }
    let before = PathIndex::new(before);

    let (part_of, sizes) = parts(&net);
    let largest = sizes
        .iter()
        .enumerate()
        .max_by_key(|(_, size)| **size)
        .map(|(part, _)| part);
    let mut island_parts: BTreeSet<usize> = BTreeSet::new();

    for (position, (index, shape, _)) in net.iter().enumerate() {
        let added: Vec<u32> = match index {
            Some(index) => built
                .repair
                .navmeshes
                .iter()
                .find(|mesh| mesh.navmesh == *index)
                .map_or_else(Vec::new, |mesh| mesh.added.clone()),
            None => (0..u32::try_from(shape.triangles.len()).unwrap_or(0)).collect(),
        };
        for number in added {
            let Some(corners) = triangle_of(shape, number) else {
                continue;
            };
            let points = samples(&corners);
            let (mut in_the_air, mut above) = (0usize, 0.0f64);
            let mut blocked_by = None;
            let mut stands_on = None;
            for (count, point) in points.iter().enumerate() {
                let levels = around.levels(point[0], point[1]);
                let carried = levels
                    .iter()
                    .filter(|level| {
                        level.walkable
                            && level.height >= point[2] - BELOW
                            && level.height <= point[2] + ABOVE
                    })
                    .min_by(|a, b| {
                        (a.height - point[2])
                            .abs()
                            .total_cmp(&(b.height - point[2]).abs())
                    });
                if let Some(level) = carried {
                    if count == 0 {
                        stands_on = level.object;
                    }
                } else {
                    in_the_air += 1;
                    // What lies under it at all, however far.
                    let under = levels
                        .iter()
                        .filter(|level| level.walkable && level.height < point[2])
                        .map(|level| point[2] - level.height)
                        .fold(f64::MAX, f64::min);
                    if under < f64::MAX {
                        above = above.max(under);
                    }
                }
                if blocked_by.is_none() {
                    blocked_by = around.in_the_body(&levels, *point);
                }
            }
            if blocked_by.is_none() {
                blocked_by = around
                    .surfaces
                    .iter()
                    .find(|(_, surface)| surface.crosses(corners))
                    .map(|(index, _)| *index);
            }
            let area = flat_area(&corners);
            #[allow(clippy::cast_precision_loss)]
            let floating = in_the_air as f64 > points.len() as f64 * IN_THE_AIR;
            measured.triangles.push(MeasuredTriangle {
                navmesh: index.unwrap_or(usize::MAX),
                number,
                corners,
                area,
                floating,
                above,
                blocked: blocked_by.is_some(),
                steep: super::upward(corners).abs() < WALKABLE,
                sliver: least_angle(&corners) < SLIVER_ANGLE || area < SLIVER_AREA,
                stands_on,
                blocked_by,
            });
            if let Some(part) = part_of.get(&(position, number))
                && Some(*part) != largest
            {
                island_parts.insert(*part);
                measured.island_triangles += 1;
            }
            // Its open edges: what lies beyond them.
            let Some(edges) = usize::try_from(number)
                .ok()
                .and_then(|number| shape.edges.get(number))
            else {
                continue;
            };
            let middle = centroid(&corners);
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond != Beyond::Nothing {
                    continue;
                }
                let (Some(from), Some(to)) = (corners.get(edge), corners.get((edge + 1) % 3))
                else {
                    continue;
                };
                let half = [
                    f64::midpoint(from[0], to[0]),
                    f64::midpoint(from[1], to[1]),
                    f64::midpoint(from[2], to[2]),
                ];
                // Away from the triangle, across the edge.
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let length = dx.hypot(dy);
                if length < 8.0 {
                    continue;
                }
                let mut out = [dy / length, -dx / length];
                if out[0] * (middle[0] - half[0]) + out[1] * (middle[1] - half[1]) > 0.0 {
                    out = [-out[0], -out[1]];
                }
                let beyond_at = |far: f64| {
                    after.covers([half[0] + out[0] * far, half[1] + out[1] * far, half[2]])
                };
                if beyond_at(6.0) {
                    measured.unjoined += 1;
                } else if beyond_at(30.0) {
                    measured.slits += 1;
                }
            }
        }
    }
    measured.islands = island_parts.len();
    measured.holes = holes(&around, &after, min, max);
    measured.holes_before = holes(&around, &before, min, max);
    measured
}

/// The walkable ground in the box that `paths` do not cover, in patches of
/// at least [`HOLE`] columns: a column counts where a character can stand
/// (land or a walkable face, nothing in the body above it) and can step to
/// every column around it, so that the strip along a wall or a drop, where
/// no path belongs, is none.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]
fn holes(around: &World<'_>, paths: &PathIndex, min: [f64; 2], max: [f64; 2]) -> Vec<Hole> {
    let wide = ((max[0] - min[0]) / COLUMN).ceil().clamp(0.0, MOST_COLUMNS) as usize;
    let high = ((max[1] - min[1]) / COLUMN).ceil().clamp(0.0, MOST_COLUMNS) as usize;
    if wide == 0 || high == 0 {
        return Vec::new();
    }
    // Where a character stands in each column: the heights.
    let mut stand: Vec<Vec<f64>> = Vec::with_capacity(wide * high);
    for row in 0..high {
        for column in 0..wide {
            let x = min[0] + (column as f64 + 0.5) * COLUMN;
            let y = min[1] + (row as f64 + 0.5) * COLUMN;
            let levels = around.levels(x, y);
            let spots: Vec<f64> = levels
                .iter()
                .filter(|level| level.walkable)
                .filter(|level| {
                    around
                        .in_the_body(&levels, [x, y, level.height])
                        .is_none()
                        // Not the land under a floor laid a little over it.
                        && !levels.iter().any(|other| {
                            other.height > level.height + 4.0
                                && other.height <= level.height + BODY.0
                        })
                })
                .map(|level| level.height)
                .collect();
            stand.push(spots);
        }
    }
    let at = |column: usize, row: usize| stand.get(row * wide + column);
    // A spot with room: every column around has a spot a step away at most.
    let mut bare = vec![None::<f64>; wide * high];
    for row in 2..high.saturating_sub(2) {
        for column in 2..wide.saturating_sub(2) {
            let Some(spots) = at(column, row) else {
                continue;
            };
            for height in spots {
                let roomy = (-2i32..=2).all(|dy| {
                    (-2i32..=2).all(|dx| {
                        let (c, r) = (
                            column.saturating_add_signed(dx as isize),
                            row.saturating_add_signed(dy as isize),
                        );
                        at(c, r).is_some_and(|others| {
                            others.iter().any(|other| (other - height).abs() <= 44.0)
                        })
                    })
                });
                let x = min[0] + (column as f64 + 0.5) * COLUMN;
                let y = min[1] + (row as f64 + 0.5) * COLUMN;
                if roomy
                    && !paths.covers([x, y, *height])
                    && !paths.covers([x, y, *height + 40.0])
                    && let Some(slot) = bare.get_mut(row * wide + column)
                {
                    *slot = Some(*height);
                }
            }
        }
    }
    // Patches of bare columns.
    let mut seen = vec![false; wide * high];
    let mut found = Vec::new();
    for start in 0..wide * high {
        if seen.get(start).copied().unwrap_or(true) || bare.get(start).copied().flatten().is_none()
        {
            continue;
        }
        let mut open = vec![start];
        if let Some(slot) = seen.get_mut(start) {
            *slot = true;
        }
        let (mut count, mut sum) = (0usize, [0.0f64; 3]);
        while let Some(index) = open.pop() {
            let (column, row) = (index % wide, index / wide);
            count += 1;
            sum[0] += min[0] + (column as f64 + 0.5) * COLUMN;
            sum[1] += min[1] + (row as f64 + 0.5) * COLUMN;
            sum[2] += bare.get(index).copied().flatten().unwrap_or_default();
            let mut step = |c: usize, r: usize| {
                let next = r * wide + c;
                if c < wide
                    && r < high
                    && !seen.get(next).copied().unwrap_or(true)
                    && bare.get(next).copied().flatten().is_some()
                {
                    if let Some(slot) = seen.get_mut(next) {
                        *slot = true;
                    }
                    open.push(next);
                }
            };
            step(column + 1, row);
            step(column, row + 1);
            if column > 0 {
                step(column - 1, row);
            }
            if row > 0 {
                step(column, row - 1);
            }
        }
        if count >= HOLE {
            found.push(Hole {
                centre: sum.map(|value| value / count as f64),
                area: count as f64 * COLUMN * COLUMN,
            });
        }
    }
    found
}

/// The triangles of what stops characters in `place`, each with the place of
/// its object in `world`: what [`measure`] weighs new triangles against, for
/// a probe that draws it.
#[must_use]
pub fn solid_triangles(place: &Place, world: &[Hidden<'_>]) -> Vec<(usize, [Point; 3])> {
    world
        .iter()
        .enumerate()
        .filter(|(_, object)| &object.object.place == place && !object.is_opening())
        .filter_map(|(index, object)| Some((index, Surface::of_collision(object)?)))
        .flat_map(|(index, surface)| {
            surface
                .triangles()
                .iter()
                .map(|corners| (index, *corners))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The height of the land of `place` at `x`, `y`, where `near` has it.
#[must_use]
pub fn land_height(near: &NearHidden, place: &Place, x: f64, y: f64) -> Option<f64> {
    match place {
        Place::Exterior { worldspace } => Ground::new(near).height(worldspace, x, y),
        Place::Interior { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::navmeshes::GroundCell;
    use mallet_core::facts::objects::{Bounds, PlacedObject};

    use super::super::relay::{Region, relay};
    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("Skyrim.esm", 0x3C),
        }
    }

    /// Paths over a square of 1,024 units from 0,0, in squares of 256, two
    /// triangles each, joined where they meet, on flat land at height 0.
    fn ground() -> NavmeshShape {
        let (step, count) = (256, 4u32);
        let mut vertices = Vec::new();
        for row in 0..=count {
            for column in 0..=count {
                vertices.push([
                    i32::try_from(column).unwrap() * step,
                    i32::try_from(row).unwrap() * step,
                    0,
                ]);
            }
        }
        let at = |column: u32, row: u32| row * (count + 1) + column;
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        for row in 0..count {
            for column in 0..count {
                triangles.push([
                    at(column, row),
                    at(column + 1, row),
                    at(column + 1, row + 1),
                ]);
                triangles.push([
                    at(column, row),
                    at(column + 1, row + 1),
                    at(column, row + 1),
                ]);
            }
        }
        let mut edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        for (index, triangle) in triangles.iter().enumerate() {
            for edge in 0..3 {
                let (a, b) = (triangle[edge], triangle[(edge + 1) % 3]);
                if let Some(other) = triangles
                    .iter()
                    .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
                {
                    edges[index][edge] = Beyond::Triangle(u32::try_from(other).unwrap());
                }
            }
        }
        NavmeshShape {
            id: id("Skyrim.esm", 0x210),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: outside(),
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    fn near() -> NearHidden {
        NearHidden {
            navmeshes: vec![ground()],
            ground: vec![GroundCell {
                worldspace: id("Skyrim.esm", 0x3C),
                x: 0,
                y: 0,
                heights: vec![0; 33 * 33],
                water: None,
            }],
        }
    }

    /// A wall 400 long, 16 thick and 200 high across the middle.
    fn wall() -> (PlacedObject, Bounds) {
        let object = PlacedObject {
            id: id("Walls.esp", 0x800),
            plugin: "Walls.esp".to_owned(),
            base: id("Walls.esp", 0x801),
            place: outside(),
            position: [512, 640, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        (
            object,
            Bounds {
                min: [-200, -8, 0],
                max: [200, 8, 200],
            },
        )
    }

    fn laid(near: &NearHidden, world: &[Hidden<'_>]) -> Built {
        let region = Region::around([[256.0, 256.0], [768.0, 768.0]], 0.0).unwrap();
        relay(near, &outside(), &region, world, &[], &[])
    }

    const BOX: ([f64; 2], [f64; 2]) = ([128.0, 128.0], [896.0, 896.0]);

    #[test]
    fn paths_laid_on_flat_land_around_a_wall_are_clean() {
        let near = near();
        let (object, bounds) = wall();
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let built = laid(&near, &world);
        let measured = measure(&near, &outside(), &built, &world, BOX);
        assert_ne!(measured.triangles.len(), 0);
        assert_eq!(measured.floating(), 0, "{}", measured.line());
        assert_eq!(measured.blocked(), 0, "{}", measured.line());
        assert_eq!(measured.steep(), 0, "{}", measured.line());
        assert_eq!(measured.islands, 0, "{}", measured.line());
    }

    #[test]
    fn a_triangle_lifted_off_the_ground_floats() {
        let near = near();
        let mut built = laid(&near, &[]);
        let mesh = &mut built.repair.navmeshes[0];
        let number = mesh.added[0];
        let corners = mesh.after.triangles[number as usize];
        // New corners of its own, 200 units up: nothing carries them.
        let mut lifted = [0u32; 3];
        for (slot, corner) in lifted.iter_mut().zip(corners) {
            let [x, y, z] = mesh.after.vertices[corner as usize];
            mesh.after.vertices.push([x, y, z + 200]);
            *slot = u32::try_from(mesh.after.vertices.len() - 1).unwrap();
        }
        mesh.after.triangles[number as usize] = lifted;
        let measured = measure(&near, &outside(), &built, &[], BOX);
        assert_eq!(measured.floating(), 1, "{}", measured.line());
        let floating = measured
            .triangles
            .iter()
            .find(|each| each.floating)
            .unwrap();
        assert!((floating.above - 200.0).abs() < 1.0, "{floating:?}");
    }

    #[test]
    fn a_wall_put_into_laid_paths_blocks_them() {
        let near = near();
        // Laid without the wall, looked at with it: the paths run through it.
        let built = laid(&near, &[]);
        let (object, bounds) = wall();
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let measured = measure(&near, &outside(), &built, &world, BOX);
        assert!(measured.blocked() > 0, "{}", measured.line());
        assert!(
            measured
                .triangles
                .iter()
                .filter(|each| each.blocked)
                .all(|each| each.blocked_by == Some(0))
        );
    }

    #[test]
    fn ground_the_repair_leaves_bare_is_a_hole() {
        let near = near();
        // The region is cut and nothing laid: what was cut is a hole.
        let mut built = laid(&near, &[]);
        let mesh = &mut built.repair.navmeshes[0];
        let added: Vec<u32> = std::mem::take(&mut mesh.added);
        mesh.removed.extend(added);
        let measured = measure(&near, &outside(), &built, &[], BOX);
        assert_eq!(measured.holes.len(), 1, "{}", measured.line());
        assert!(measured.holes_before.is_empty(), "{}", measured.line());
        assert!(Measured::area_of(&measured.holes) > 200.0 * 200.0);
    }
}
