//! Slits in the paths over roads (concept v2, section 4, decision 5).
//!
//! In doubt a hole in the paths is meant to be there: a rock pile, a
//! campfire, anything characters should not walk over. Roads are the
//! exception: a road should be covered completely. Where open edges of one
//! mesh face each other across at most [`MOST_WIDTH`] game units, over a
//! road, and the ground between is walkable, the slit is closed with
//! triangles that share an edge with each side, so that characters can step
//! across. Wider holes over roads are only counted.
//!
//! A road is told from the land's texture layers (ADR 0047): a point of the
//! land is road where the layers of its quarter, laid over each other as the
//! game does, leave mostly a road texture ([`Roads`]). That is read from the
//! landscape records the 3D views read already, costs nothing extra in
//! the paths and finds the paths and trails the game paints. The stone paving
//! of towns is laid as objects, not painted, and is not found.
//!
//! Nothing here reads a file. [`candidates`] finds the slits over roads by
//! growing triangles from open edges, [`decide`] tells which of them are
//! closed and why the others are not, [`lay`] writes the triangles into a copy
//! of the mesh. A slit is never closed over water, across a door, within
//! [`NEAR_ANCHOR`] of a thing characters walk to or start from, where
//! something solid stands, where the floor is steep or far from the land, or
//! where a triangle lies over it already.

use std::collections::{BTreeSet, HashMap, HashSet};

use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
use mallet_core::facts::objects::Place;
use mallet_core::grid::{CELL_SIDE, cell_of};

use super::joints::{blocked_by, footprint, lies_over};
use super::limits::{LEAST_FILL_DOUBLED, MIN_UPWARD};
use super::upward;
use crate::contact::Point;
use crate::navmesh_audit::{Anchor, AnchorKind, distance_to};
use crate::tin::orient;
use crate::walkways::{Ground, Hidden, Surface};

/// The widest slit that is closed, in game units: no point of a triangle
/// laid in it lies further than half of this from the open edges it joins.
pub const MOST_WIDTH: f64 = 160.0;

/// The widest hole over a road that is looked at and counted, in game units.
const MOST_LOOKED_AT: f64 = 640.0;

/// How close to a place characters walk to or start from a slit is left
/// alone, in game units (an anchor with a wider reach of its own counts by
/// that).
pub const NEAR_ANCHOR: f64 = 256.0;

/// The share of a slit that must lie on a road for it to count as one.
const ROAD_SHARE: f64 = 0.5;

/// The share of road at a spot that makes an edge worth looking at.
const ROAD_AT_EDGE: f64 = 0.25;

/// How far apart the points are at which a slit is tested for road, water
/// and the land, in game units.
const SAMPLE: f64 = 32.0;

/// The most steps along a side that a triangle is sampled in by its sides
/// alone: a triangle with no side longer than this many steps of [`SAMPLE`]
/// (768 units) gets a point at every step along each side and at the same
/// shares between them. A longer triangle sampled that way would get as many
/// points across as along, a few units apart across a thin one, so it is
/// sampled by its area instead ([`spread`]).
const SIDE_STEPS: f64 = 24.0;

/// The longest side of a triangle laid in a slit that is tested: a cell's
/// side. A slit with a longer one is left open ([`tested_closely`]).
const LONGEST_SIDE: f64 = 4096.0;

/// The most points one triangle is tested at. A triangle that needs more
/// for its points to lie [`SAMPLE`] apart is sampled more widely and counts
/// as not tested closely. No triangle of a slit that is closed comes near
/// it: one with no side longer than [`LONGEST_SIDE`] and no point further
/// than half of [`MOST_WIDTH`] from its sides needs about 1,100.
const MOST_POINTS: f64 = 2048.0;

/// Two edges face each other when the cosine of the angle between their
/// directions is at most this: about 45 degrees off parallel.
const FACING: f64 = -0.7;

/// How far below the land a new triangle's middle may lie, in game units.
const BELOW_LAND: f64 = 128.0;

/// How far above the land a new triangle's middle may lie, in game units.
const ABOVE_LAND: f64 = 96.0;

/// The side of the squares open edges are sorted into, in game units.
const SQUARE: f64 = 512.0;

/// The most open edges of one mesh that are looked at: beyond this the rest
/// is left alone (a mesh made of slits is no road) and counted
/// ([`Candidates::unseen`]).
const MOST_EDGES: usize = 6_000;

/// The most squares along one side of a box that are listed: a box that
/// touches more is not listed at all ([`squares_of`]).
const MOST_SQUARES: i64 = 64;

/// The points of the land of each cell that are road, for the cells of one
/// worldspace.
#[derive(Debug, Clone, Default)]
pub struct Roads {
    cells: HashMap<(i32, i32), Vec<u8>>,
}

/// Points per side of a cell's land.
const POINTS: usize = 33;

/// Game units between the points of the land.
const STEP: f64 = 128.0;

impl Roads {
    /// No road anywhere.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Notes how much of each of the 33 by 33 points of the cell `cell` is
    /// road, from 0 to 255, the southern row first. A grid of another size
    /// is ignored.
    pub fn insert(&mut self, cell: (i32, i32), coverage: Vec<u8>) {
        if coverage.len() == POINTS * POINTS && coverage.iter().any(|share| *share > 0) {
            self.cells.insert(cell, coverage);
        }
    }

    /// Whether no cell has any road.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// How much of the land at `x`, `y` is road, from 0 to 1, between the
    /// four nearest points; 0 where the cell has none.
    #[must_use]
    pub fn coverage(&self, x: f64, y: f64) -> f64 {
        let (column, row) = (cell_of(x), cell_of(y));
        let Some(grid) = self.cells.get(&(column, row)) else {
            return 0.0;
        };
        let local = |value: f64, cell: i32| {
            ((value - f64::from(cell) * f64::from(CELL_SIDE)) / STEP).clamp(0.0, 32.0)
        };
        let (east, north) = (local(x, column), local(y, row));
        let (point, line) = (whole(east).min(31), whole(north).min(31));
        let (along, across) = (east - value(point), north - value(line));
        let at = |point: usize, line: usize| {
            grid.get(line * POINTS + point)
                .map_or(0.0, |share| f64::from(*share) / 255.0)
        };
        let southern = at(point, line) * (1.0 - along) + at(point + 1, line) * along;
        let northern = at(point, line + 1) * (1.0 - along) + at(point + 1, line + 1) * along;
        southern * (1.0 - across) + northern * across
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(value: f64) -> usize {
    // Clamped to 0..=32 by the caller.
    value.floor().clamp(0.0, 32.0) as usize
}

#[allow(clippy::cast_precision_loss)]
fn value(index: usize) -> f64 {
    // At most 32.
    index as f64
}

/// What the closing of slits found and did in one place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Left {
    /// Holes over a road that are wider than a slit.
    pub wide: u32,
    /// Slits over water.
    pub water: u32,
    /// Slits at a door.
    pub door: u32,
    /// Slits near a place characters walk to or start from.
    pub anchor: u32,
    /// Slits where something solid stands, the floor is steep or far from
    /// the land, a triangle lies over it, the land under it was not read, or
    /// a triangle in it is too large to be tested closely for water and land
    /// (those are counted apart as well, in [`Found::untested`]).
    pub blocked: u32,
}

impl Left {
    /// How many holes over roads are left.
    #[must_use]
    pub fn total(self) -> u32 {
        self.wide
            .saturating_add(self.water)
            .saturating_add(self.door)
            .saturating_add(self.anchor)
            .saturating_add(self.blocked)
    }

    /// What both counts together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            wide: self.wide.saturating_add(other.wide),
            water: self.water.saturating_add(other.water),
            door: self.door.saturating_add(other.door),
            anchor: self.anchor.saturating_add(other.anchor),
            blocked: self.blocked.saturating_add(other.blocked),
        }
    }
}

/// What lies against one edge of a triangle laid in a slit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Join {
    /// Nothing: the edge stays open.
    Open,
    /// An edge of the mesh's own triangle: its number and edge.
    Old(u32, usize),
    /// Another triangle laid in the same slit, by its place in the list.
    New(usize),
}

/// A triangle laid in a slit.
#[derive(Debug, Clone, Copy)]
struct Laying {
    vertices: [u32; 3],
    corners: [Point; 3],
    joins: [Join; 3],
}

/// A slit over a road: the open edges of one mesh it joins, and the triangles
/// that close it. A hole too wide to be a slit has two edges and no triangles.
#[derive(Debug, Clone)]
pub struct Slit {
    /// The open edges the triangles are joined to: the triangle and its edge.
    claims: Vec<(u32, usize)>,
    width: f64,
    middle: Point,
    laid: Vec<Laying>,
}

impl Slit {
    /// How wide the hole is, in game units: for a slit, the farthest a corner
    /// of a laid triangle lies from the side it stands on.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The middle of the hole.
    #[must_use]
    pub fn middle(&self) -> [f64; 3] {
        self.middle
    }

    /// The corners of the triangles that close it, in whole game units;
    /// none for a hole that is too wide.
    #[must_use]
    pub fn triangles(&self) -> Vec<[[i32; 3]; 3]> {
        self.laid
            .iter()
            .map(|laying| laying.corners.map(|corner| corner.map(round)))
            .collect()
    }

    /// The triangles of the mesh the hole lies between.
    #[must_use]
    pub fn sides(&self) -> Vec<u32> {
        self.claims.iter().map(|(triangle, _)| *triangle).collect()
    }
}

#[allow(clippy::cast_possible_truncation)]
fn round(value: f64) -> i32 {
    // Corners of a mesh came from whole numbers; the clamp keeps it exact.
    value.round().clamp(-2.0e9, 2.0e9) as i32
}

/// A corner of the mesh, by its place.
type Corner = [i32; 3];

/// An open edge of a triangle, as it runs.
#[derive(Debug, Clone, Copy)]
struct Open {
    triangle: u32,
    edge: usize,
    from: u32,
    to: u32,
    from_at: Corner,
    to_at: Corner,
    a: Point,
    b: Point,
    /// 1 where the triangle turns anticlockwise, -1 where it turns the
    /// other way.
    turn: f64,
}

/// The open edges of `shape` (no neighbour at all) of triangles that have
/// an area, in the order of the triangles.
fn open_edges(shape: &NavmeshShape) -> Vec<Open> {
    let mut found = Vec::new();
    if shape.edges.len() != shape.triangles.len() {
        return found;
    }
    for ((number, corners), edges) in (0u32..).zip(&shape.triangles).zip(&shape.edges) {
        let Some(points) = corners_of(shape, *corners) else {
            continue;
        };
        let area = orient(points[0], points[1], points[2]);
        if area.abs() < LEAST_FILL_DOUBLED {
            continue;
        }
        for (edge, beyond) in edges.iter().enumerate() {
            if *beyond != Beyond::Nothing {
                continue;
            }
            let (Some(from), Some(to)) = (
                corners.get(edge).copied(),
                corners.get((edge + 1) % 3).copied(),
            ) else {
                continue;
            };
            let (Some(a), Some(b)) = (
                points.get(edge).copied(),
                points.get((edge + 1) % 3).copied(),
            ) else {
                continue;
            };
            let at = |index: u32| shape.vertices.get(usize::try_from(index).ok()?).copied();
            let (Some(from_at), Some(to_at)) = (at(from), at(to)) else {
                continue;
            };
            if flat(a, b) < 1.0 {
                continue;
            }
            found.push(Open {
                triangle: number,
                edge,
                from,
                to,
                from_at,
                to_at,
                a,
                b,
                turn: area.signum(),
            });
        }
    }
    found
}

fn corners_of(shape: &NavmeshShape, triangle: [u32; 3]) -> Option<[Point; 3]> {
    crate::geometry::mesh_corners(shape, triangle)
}

fn flat(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far `point` lies from the line of `open`, on the side away from its
/// triangle: positive in the slit, negative inside the triangle's side.
fn gap_side(open: &Open, point: Point) -> f64 {
    let length = flat(open.a, open.b);
    -open.turn * orient(open.a, open.b, point) / length
}

/// The largest share of road along the edge.
fn road_at(roads: &Roads, open: &Open) -> f64 {
    (0..=4)
        .map(|step| {
            let along = f64::from(step) / 4.0;
            roads.coverage(
                open.a[0] + (open.b[0] - open.a[0]) * along,
                open.a[1] + (open.b[1] - open.a[1]) * along,
            )
        })
        .fold(0.0, f64::max)
}

/// The square of `size` units that `value` lies in, along one axis.
#[allow(clippy::cast_possible_truncation)]
fn square_at(value: f64, size: f64) -> i64 {
    // Positions of the games lie within a few hundred thousand units; the
    // cast saturates beyond what a number of this kind holds.
    (value / size).floor() as i64
}

/// The square of `size` units the point `at` lies in.
fn square_of(at: Point, size: f64) -> (i64, i64) {
    (square_at(at[0], size), square_at(at[1], size))
}

/// The squares of `size` units the box of `a` to `b`, widened by `margin`,
/// touches; `None` where it touches more than [`MOST_SQUARES`] a side past
/// the first, so that a part of the box is never taken for the whole.
fn squares_of(a: Point, b: Point, margin: f64, size: f64) -> Option<Vec<(i64, i64)>> {
    let low = |a: f64, b: f64| square_at(a.min(b) - margin, size);
    let high = |a: f64, b: f64| square_at(a.max(b) + margin, size);
    let (west, east) = (low(a[0], b[0]), high(a[0], b[0]));
    let (south, north) = (low(a[1], b[1]), high(a[1], b[1]));
    if east.saturating_sub(west) > MOST_SQUARES || north.saturating_sub(south) > MOST_SQUARES {
        return None;
    }
    let mut squares = Vec::new();
    for x in west..=east {
        for y in south..=north {
            squares.push((x, y));
        }
    }
    Some(squares)
}

/// The side of the squares the corners of open edges are sorted into.
const POINT_SQUARE: f64 = 256.0;

/// The most triangles laid in one slit.
const MOST_TRIANGLES: usize = 16;

/// The longest side a triangle laid in a slit may leave open at its end, in
/// game units: where a slit ends the two sides are no further apart than
/// this.
const END_CAP: f64 = 240.0;

/// The open edges over roads of one mesh, and where their corners lie.
struct Edges {
    open: Vec<Open>,
    /// The open edges by the squares their boxes touch.
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// The corners of open edges by the squares they lie in, each place once.
    corners: HashMap<(i64, i64), Vec<(Corner, u32)>>,
    /// The open edges by where they run from and to.
    runs: HashMap<(Corner, Corner), usize>,
    /// Open edges over a road that are in none of the lists: those beyond
    /// [`MOST_EDGES`], and those too long for the squares around them to be
    /// listed.
    unseen: usize,
}

impl Edges {
    fn of(shape: &NavmeshShape, roads: &Roads) -> Self {
        let mut open: Vec<Open> = Vec::new();
        let mut unseen = 0usize;
        for edge in open_edges(shape) {
            if road_at(roads, &edge) < ROAD_AT_EDGE {
                continue;
            }
            // An edge is looked at only where everything near it can be
            // listed: its own squares, and those its third corners and the
            // edges facing it are looked for in, of which the squares of
            // corners are the smallest.
            let listed = squares_of(edge.a, edge.b, MOST_LOOKED_AT, POINT_SQUARE).is_some();
            if open.len() >= MOST_EDGES || !listed {
                unseen = unseen.saturating_add(1);
                continue;
            }
            open.push(edge);
        }
        let mut squares: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let mut corners: HashMap<(i64, i64), Vec<(Corner, u32)>> = HashMap::new();
        let mut runs = HashMap::new();
        for (index, edge) in open.iter().enumerate() {
            for square in squares_of(edge.a, edge.b, 0.0, SQUARE).unwrap_or_default() {
                squares.entry(square).or_default().push(index);
            }
            for (at, vertex, point) in [
                (edge.from_at, edge.from, edge.a),
                (edge.to_at, edge.to, edge.b),
            ] {
                let square = square_of(point, POINT_SQUARE);
                let list = corners.entry(square).or_default();
                if !list.iter().any(|(known, _)| *known == at) {
                    list.push((at, vertex));
                }
            }
            runs.entry((edge.from_at, edge.to_at)).or_insert(index);
        }
        Self {
            open,
            squares,
            corners,
            runs,
            unseen,
        }
    }

    /// The corners of open edges within `margin` of the box of `a` to `b`;
    /// none where the box is too large for its squares to be listed, so that
    /// a side that long is not stood on.
    fn corners_near(&self, a: Point, b: Point, margin: f64) -> Vec<(Corner, u32)> {
        let mut found = Vec::new();
        for square in squares_of(a, b, margin, POINT_SQUARE).unwrap_or_default() {
            if let Some(list) = self.corners.get(&square) {
                found.extend(list.iter().copied());
            }
        }
        found
    }

    /// The open edge that runs from `from` to `to`, if it is not taken.
    fn free_run(
        &self,
        from: Corner,
        to: Corner,
        taken: &[usize],
        claimed: &HashSet<usize>,
    ) -> Option<usize> {
        self.runs
            .get(&(from, to))
            .filter(|run| !taken.contains(run) && !claimed.contains(run))
            .copied()
    }
}

/// What a triangle is stood on: the open edge of the mesh it is joined to,
/// or the open side of another triangle laid in the slit.
#[derive(Debug, Clone, Copy)]
enum Link {
    Old(usize),
    New(usize, usize),
}

/// A side a triangle is laid on, from `p` to `q`, the way the new triangle
/// runs along it.
#[derive(Debug, Clone, Copy)]
struct Base {
    p: (Corner, u32),
    q: (Corner, u32),
    link: Link,
    /// Whether the side is short enough to be the slit's end: a triangle is
    /// laid on it only if that joins an open edge of the mesh.
    optional: bool,
}

/// What the growing of a slit left.
#[derive(Clone)]
struct Region {
    laid: Vec<Laying>,
    /// The open edges joined, by their place in [`Edges::open`].
    used: Vec<usize>,
    width: f64,
}

/// The place `at` of the mesh as a point.
fn point_of(at: Corner) -> Point {
    at.map(f64::from)
}

/// How far a point lies from the segment from `a` to `b`, seen from above.
fn from_segment(point: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let along = if length < 1e-9 {
        0.0
    } else {
        (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    (point[0] - a[0] - along * dx).hypot(point[1] - a[1] - along * dy)
}

/// The smallest corner of a triangle, in radians.
fn least_angle([first, second, third]: [Point; 3]) -> f64 {
    let at = |corner: Point, one: Point, other: Point| {
        let (along, across) = (
            [one[0] - corner[0], one[1] - corner[1]],
            [other[0] - corner[0], other[1] - corner[1]],
        );
        (along[0] * across[1] - along[1] * across[0])
            .abs()
            .atan2(along[0] * across[0] + along[1] * across[1])
    };
    at(first, second, third)
        .min(at(second, third, first))
        .min(at(third, first, second))
}

/// How good a third corner is for a triangle: how many of its two new sides
/// an open edge closes already, then how round the triangle is, then how
/// short.
type Score = (usize, f64, f64);

/// The third corners a triangle laid on `base` may have, the best first, at
/// most [`MOST_CORNERS`]: of the corners of open edges near the side, on the
/// side the slit lies, those that make a triangle that fits; the one that
/// closes most of its sides at once comes first, then the roundest, then the
/// shortest.
fn third_corners(
    base: &Base,
    turn: f64,
    edges: &Edges,
    boxes: &Boxes,
    region: &Region,
    claimed: &HashSet<usize>,
) -> Vec<(Score, (Corner, u32))> {
    let (p, q) = (point_of(base.p.0), point_of(base.q.0));
    let mut found: Vec<(Score, (Corner, u32))> = Vec::new();
    for (at, vertex) in edges.corners_near(p, q, MOST_LOOKED_AT) {
        if at == base.p.0 || at == base.q.0 {
            continue;
        }
        let x = point_of(at);
        if from_segment(x, p, q) > MOST_LOOKED_AT || turn * orient(p, q, x) < LEAST_FILL_DOUBLED {
            continue;
        }
        let closes = [(at, base.q.0), (base.p.0, at)]
            .iter()
            .filter(|(from, to)| edges.free_run(*from, *to, &region.used, claimed).is_some())
            .count();
        let score: Score = (
            closes,
            least_angle([p, q, x]),
            -(flat(p, q) + flat(q, x) + flat(x, p)),
        );
        found.push((score, (at, vertex)));
    }
    found.sort_by(|a, b| {
        b.0.0
            .cmp(&a.0.0)
            .then(b.0.1.total_cmp(&a.0.1))
            .then(b.0.2.total_cmp(&a.0.2))
    });
    let mut fitting = Vec::new();
    for (score, (at, vertex)) in found {
        if fitting.len() >= MOST_CORNERS {
            break;
        }
        if fits(&[p, q, point_of(at)], boxes, &region.laid) {
            fitting.push((score, (at, vertex)));
        }
    }
    fitting
}

/// How many third corners are tried for a side, best first.
const MOST_CORNERS: usize = 3;

/// How many triangles may be tried in all, laid and taken back, to close one
/// slit.
const MOST_TRIES: usize = 48;

/// What growing a slit works with, besides the region itself.
struct Grower<'a> {
    edges: &'a Edges,
    boxes: &'a Boxes,
    claimed: &'a HashSet<usize>,
    roads: &'a Roads,
    turn: f64,
    /// How many more triangles may be tried.
    tries: std::cell::Cell<usize>,
}

impl Grower<'_> {
    /// Lays the triangle on `base` with `corner` as its third corner, and
    /// adds the sides it leaves open to `todo`.
    fn place(
        &self,
        base: &Base,
        corner: (Corner, u32),
        region: &mut Region,
        todo: &mut Vec<Base>,
    ) -> Option<()> {
        let number = region.laid.len();
        let mut laying = Laying {
            vertices: [base.p.1, base.q.1, corner.1],
            corners: [point_of(base.p.0), point_of(base.q.0), point_of(corner.0)],
            joins: [Join::Open; 3],
        };
        match base.link {
            Link::Old(index) => {
                let open = self.edges.open.get(index)?;
                *laying.joins.get_mut(0)? = Join::Old(open.triangle, open.edge);
            }
            Link::New(other, side) => {
                *laying.joins.get_mut(0)? = Join::New(other);
                *region.laid.get_mut(other)?.joins.get_mut(side)? = Join::New(number);
            }
        }
        // The new sides: from the second corner to the third, and from the
        // third back to the first. An open edge that runs the other way
        // closes a side; any other is stood on by a triangle of its own, a
        // short one only if that joins an open edge.
        for (side, (from, to)) in [(1, (base.q, corner)), (2, (corner, base.p))] {
            if let Some(run) = self
                .edges
                .free_run(to.0, from.0, &region.used, self.claimed)
            {
                let open = self.edges.open.get(run)?;
                *laying.joins.get_mut(side)? = Join::Old(open.triangle, open.edge);
                region.used.push(run);
            } else {
                todo.push(Base {
                    p: to,
                    q: from,
                    link: Link::New(number, side),
                    optional: flat(point_of(from.0), point_of(to.0)) <= END_CAP,
                });
            }
        }
        region.laid.push(laying);
        Some(())
    }

    /// Lays triangles on every side of `todo` until none is left. A long side
    /// must be stood on; a short one is the slit's end unless an open edge
    /// lies beyond it, in which case the slit is carried on only if it can be
    /// carried on to the end within the width of a slit; if not, it ends there.
    fn run(&self, mut region: Region, mut todo: Vec<Base>) -> Option<Region> {
        while let Some(base) = todo.pop() {
            if region.laid.len() >= MOST_TRIANGLES {
                if base.optional {
                    continue;
                }
                return None;
            }
            let mut corners = third_corners(
                &base,
                self.turn,
                self.edges,
                self.boxes,
                &region,
                self.claimed,
            );
            if base.optional {
                corners.retain(|(score, _)| score.0 >= 1);
            }
            // Each corner is tried on a copy of what is laid so far, with the
            // rest of the slit grown from there; the first to close it wins.
            for (_, corner) in corners {
                if self.tries.get() == 0 {
                    break;
                }
                self.tries.set(self.tries.get() - 1);
                let (mut trial, mut rest) = (region.clone(), todo.clone());
                if self.place(&base, corner, &mut trial, &mut rest).is_some()
                    && let Some(done) = self.run(trial, rest)
                {
                    return Some(done);
                }
            }
            if !base.optional {
                return None;
            }
        }
        let reach = reach_of(&region, self.edges);
        if reach > MOST_WIDTH / 2.0 + HALF_TOLERANCE || !on_road(&region, self.roads) {
            return None;
        }
        region.width = 2.0 * reach;
        Some(region)
    }
}

/// Whether the triangles of `region` lie on a road: at least [`ROAD_SHARE`] of
/// the points sampled over them.
fn on_road(region: &Region, roads: &Roads) -> bool {
    let (mut road, mut points) = (0.0, 0.0);
    for laying in &region.laid {
        for [x, y] in samples(&laying.corners) {
            road += roads.coverage(x, y);
            points += 1.0;
        }
    }
    points > 0.0 && road / points >= ROAD_SHARE
}

/// Tries to close the slit that the open edge `seed` borders: a triangle on
/// it, then one on each of its new sides that no open edge of the mesh
/// closes already, and so on, with a corner of an open edge near the side as
/// the third corner. The slit is closed where every side ends against an open
/// edge or is no longer than [`END_CAP`] with no open edge beyond it that it
/// can be carried on to, and no point of the new triangles lies further than
/// half of [`MOST_WIDTH`] from the open edges they join (so a hole that is
/// wide anywhere is not closed by thin triangles fanned over it); otherwise
/// nothing is laid.
fn grow(
    seed: usize,
    edges: &Edges,
    boxes: &Boxes,
    claimed: &HashSet<usize>,
    roads: &Roads,
) -> Option<Region> {
    let first = edges.open.get(seed)?;
    let grower = Grower {
        edges,
        boxes,
        claimed,
        roads,
        turn: first.turn,
        tries: std::cell::Cell::new(MOST_TRIES),
    };
    let region = Region {
        laid: Vec::new(),
        used: vec![seed],
        width: 0.0,
    };
    let todo = vec![Base {
        p: (first.to_at, first.to),
        q: (first.from_at, first.from),
        link: Link::Old(seed),
        optional: false,
    }];
    grower.run(region, todo)
}

/// How far from the open edges it joins the farthest point of the triangles of
/// `region` lies.
fn reach_of(region: &Region, edges: &Edges) -> f64 {
    let sides: Vec<(Point, Point)> = region
        .used
        .iter()
        .filter_map(|index| edges.open.get(*index))
        .map(|open| (open.a, open.b))
        .collect();
    region
        .laid
        .iter()
        .flat_map(|laying| samples(&laying.corners))
        .map(|[x, y]| {
            sides
                .iter()
                .map(|(a, b)| from_segment([x, y, 0.0], [a[0], a[1], 0.0], [b[0], b[1], 0.0]))
                .fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max)
}

/// How much more than half the width of a slit a point of it may lie from the
/// open edges: the points are sampled, and a slit's ends are slanted.
const HALF_TOLERANCE: f64 = 4.0;

/// Whether a triangle with `corners` may be laid: no triangle of the mesh and
/// none laid in the slit already lies over it.
fn fits(corners: &[Point; 3], boxes: &Boxes, laid: &[Laying]) -> bool {
    !covered(std::slice::from_ref(corners), boxes)
        && !laid.iter().any(|other| lies_over(corners, &other.corners))
}

/// The slits over roads in `shape`: each closed by the triangles that join
/// open edges of one mesh over a road within [`MOST_WIDTH`] of each other,
/// and the holes there that are wider (up to [`MOST_LOOKED_AT`]), which have
/// no triangles. Only meshes outside have any; nothing is found where there is
/// no road. No check of walkability is made here: that is [`decide`]'s.
#[must_use]
pub fn candidates(shape: &NavmeshShape, roads: &Roads) -> Candidates {
    if roads.is_empty() || !matches!(shape.place, Place::Exterior { .. }) {
        return Candidates::default();
    }
    let edges = Edges::of(shape, roads);
    Candidates {
        slits: slits_of(shape, &edges, roads),
        unseen: count(edges.unseen),
    }
}

/// The holes over roads of one mesh that [`candidates`] found.
#[derive(Debug, Clone, Default)]
pub struct Candidates {
    /// The slits, each with the triangles that close it, and the holes that
    /// are wider, which have none.
    pub slits: Vec<Slit>,
    /// Open edges over a road that were not looked at: the mesh has more of
    /// them than are looked at (6,000), or the edge is too long (about
    /// 15,000 units). A hole at one of them is neither closed nor counted.
    pub unseen: u32,
}

impl Candidates {
    /// Whether nothing was found and nothing was left unseen.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slits.is_empty() && self.unseen == 0
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The slits and wider holes between the open edges `edges` of `shape`.
fn slits_of(shape: &NavmeshShape, edges: &Edges, roads: &Roads) -> Vec<Slit> {
    if edges.open.len() < 2 {
        return Vec::new();
    }
    let boxes = boxes(shape);
    let mut claimed: HashSet<usize> = HashSet::new();
    let mut found = Vec::new();
    for seed in 0..edges.open.len() {
        if claimed.contains(&seed) {
            continue;
        }
        let Some(region) = grow(seed, edges, &boxes, &claimed, roads) else {
            continue;
        };
        found.push(slit_of(edges, region, &mut claimed));
    }
    found.extend(wide_holes(edges, roads, &mut claimed));
    found
}

/// The slit a grown region makes; its edges are claimed.
fn slit_of(edges: &Edges, region: Region, claimed: &mut HashSet<usize>) -> Slit {
    let all: Vec<Point> = region
        .laid
        .iter()
        .flat_map(|laying| laying.corners)
        .collect();
    let claims = region
        .used
        .iter()
        .filter_map(|index| edges.open.get(*index))
        .map(|open| (open.triangle, open.edge))
        .collect();
    claimed.extend(region.used.iter().copied());
    Slit {
        claims,
        width: region.width,
        middle: super::centroid(&all),
        laid: region.laid,
    }
}

/// The holes over roads between two open edges that face each other more
/// than [`MOST_WIDTH`] but at most [`MOST_LOOKED_AT`] apart, each edge in one
/// hole at most (the nearest facing edge): they have no triangles.
fn wide_holes(edges: &Edges, roads: &Roads, claimed: &mut HashSet<usize>) -> Vec<Slit> {
    let mut found = Vec::new();
    for (index, open) in edges.open.iter().enumerate() {
        if claimed.contains(&index) {
            continue;
        }
        let mut partners: BTreeSet<usize> = BTreeSet::new();
        // Listed for every edge that is looked at (see `Edges::of`).
        for square in squares_of(open.a, open.b, MOST_LOOKED_AT, SQUARE).unwrap_or_default() {
            if let Some(list) = edges.squares.get(&square) {
                partners.extend(list.iter().copied().filter(|other| *other > index));
            }
        }
        let best = partners
            .into_iter()
            .filter(|other| !claimed.contains(other))
            .filter_map(|other| {
                let second = edges.open.get(other)?;
                let gap = facing(open, second, MOST_LOOKED_AT)?;
                Some((gap, other))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((gap, other)) = best else {
            continue;
        };
        let Some(second) = edges.open.get(other) else {
            continue;
        };
        // On a road between the two edges, along their middles.
        let middles = [
            [
                f64::midpoint(open.a[0], second.b[0]),
                f64::midpoint(open.a[1], second.b[1]),
            ],
            [
                f64::midpoint(open.b[0], second.a[0]),
                f64::midpoint(open.b[1], second.a[1]),
            ],
        ];
        let share = (0..=4)
            .map(|step| {
                let along = f64::from(step) / 4.0;
                roads.coverage(
                    middles[0][0] + (middles[1][0] - middles[0][0]) * along,
                    middles[0][1] + (middles[1][1] - middles[0][1]) * along,
                )
            })
            .sum::<f64>()
            / 5.0;
        if share < ROAD_SHARE || gap <= MOST_WIDTH {
            continue;
        }
        claimed.insert(index);
        claimed.insert(other);
        found.push(Slit {
            claims: vec![(open.triangle, open.edge), (second.triangle, second.edge)],
            width: gap,
            middle: [
                f64::midpoint(middles[0][0], middles[1][0]),
                f64::midpoint(middles[0][1], middles[1][1]),
                f64::midpoint(open.a[2], second.a[2]),
            ],
            laid: Vec::new(),
        });
    }
    found
}

/// How far apart two open edges lie, across, if they face each other, at most
/// `limit` units apart and overlapping along their length; else `None`.
fn facing(first: &Open, second: &Open, limit: f64) -> Option<f64> {
    if (first.turn - second.turn).abs() > 0.5 {
        return None;
    }
    let (length_a, length_b) = (flat(first.a, first.b), flat(second.a, second.b));
    let along = [
        (first.b[0] - first.a[0]) / length_a,
        (first.b[1] - first.a[1]) / length_a,
    ];
    let against = [
        (second.b[0] - second.a[0]) / length_b,
        (second.b[1] - second.a[1]) / length_b,
    ];
    if along[0] * against[0] + along[1] * against[1] > FACING {
        return None;
    }
    let sides = [
        gap_side(first, second.a),
        gap_side(first, second.b),
        gap_side(second, first.a),
        gap_side(second, first.b),
    ];
    if sides.iter().any(|side| *side < -0.5 || *side > limit) {
        return None;
    }
    // The second edge's ends along the first edge.
    let project =
        |point: Point| (point[0] - first.a[0]) * along[0] + (point[1] - first.a[1]) * along[1];
    let (low, high) = (
        project(second.a).min(project(second.b)),
        project(second.a).max(project(second.b)),
    );
    if low.max(0.0) + 8.0 >= high.min(length_a) {
        return None;
    }
    Some(sides.iter().sum::<f64>() / 4.0)
}

/// How the open edges of a mesh over roads are taken, for measuring.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Survey {
    /// Open edges over a road.
    pub open: u32,
    /// Of them, those a slit of at most [`MOST_WIDTH`] is joined to.
    pub in_slits: u32,
    /// Of them, those that border a hole too wide to be a slit.
    pub in_wide_holes: u32,
    /// Open edges over a road that were not looked at, and are not among
    /// `open` ([`Candidates::unseen`]).
    pub unseen: u32,
}

/// Counts how the open edges of `shape` over roads are taken (see
/// [`Survey`]).
#[must_use]
pub fn survey(shape: &NavmeshShape, roads: &Roads) -> Survey {
    if roads.is_empty() || !matches!(shape.place, Place::Exterior { .. }) {
        return Survey::default();
    }
    let edges = Edges::of(shape, roads);
    let (mut in_slits, mut in_wide_holes) = (0usize, 0usize);
    for slit in slits_of(shape, &edges, roads) {
        if slit.laid.is_empty() {
            in_wide_holes += slit.claims.len();
        } else {
            in_slits += slit.claims.len();
        }
    }
    Survey {
        open: count(edges.open.len()),
        in_slits: count(in_slits),
        in_wide_holes: count(in_wide_holes),
        unseen: count(edges.unseen),
    }
}

/// The corners and the footprint of every triangle of the mesh.
type Boxes = Vec<Option<([Point; 3], [f64; 2], [f64; 2])>>;

fn boxes(shape: &NavmeshShape) -> Boxes {
    shape
        .triangles
        .iter()
        .map(|triangle| {
            let corners = corners_of(shape, *triangle)?;
            let (low, high) = footprint(&corners);
            Some((corners, low, high))
        })
        .collect()
}

/// Points spread over a triangle, seen from above, [`SAMPLE`] apart, but
/// for a triangle that would need more than [`MOST_POINTS`] of them, where
/// they lie further apart ([`tested_closely`] tells). A triangle with no
/// side longer than [`SIDE_STEPS`] steps is sampled by its sides, a longer
/// one by its area, so that a long thin one costs what its area does and
/// not the square of its length.
fn samples(corners: &[Point; 3]) -> Vec<[f64; 2]> {
    let longest = longest_side(corners);
    if longest <= SIDE_STEPS * SAMPLE {
        by_sides(corners, (longest / SAMPLE).ceil().max(1.0))
    } else {
        spread(corners, spacing_of(corners))
    }
}

// a, b, c are the corners; u, v, w the shares of them.
#[allow(clippy::many_single_char_names)]
/// The points of a triangle at every share of `steps` along two sides: as
/// far apart along each side as the side is long by `steps`.
fn by_sides(corners: &[Point; 3], steps: f64) -> Vec<[f64; 2]> {
    let [a, b, c] = *corners;
    let whole = steps_to_whole(steps);
    let mut points = Vec::new();
    for along in 0..=whole {
        for across in 0..=(whole - along) {
            let (u, v) = (f64::from(along) / steps, f64::from(across) / steps);
            let w = 1.0 - u - v;
            points.push([
                u * a[0] + v * b[0] + w * c[0],
                u * a[1] + v * b[1] + w * c[1],
            ]);
        }
    }
    points
}

/// The longest side of a triangle, seen from above.
fn longest_side(corners: &[Point; 3]) -> f64 {
    let [a, b, c] = *corners;
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(from, to)| flat(*from, *to))
        .fold(0.0, f64::max)
}

/// How many points [`spread`] makes of a triangle at most, `spacing` apart:
/// its area in squares of the spacing, half its outline for the points of
/// the grid along it and its outline for the points on its sides (the one
/// and a half outlines of [`measures`]), and its corners.
fn most_points(corners: &[Point; 3], spacing: f64) -> f64 {
    let (area, outline) = measures(corners);
    area / (spacing * spacing) + outline / spacing + 4.0
}

/// The area of a triangle seen from above, and one and a half times its
/// outline: what the number of its points grows with.
fn measures(corners: &[Point; 3]) -> (f64, f64) {
    let [a, b, c] = *corners;
    (
        orient(a, b, c).abs() / 2.0,
        1.5 * (flat(a, b) + flat(b, c) + flat(c, a)),
    )
}

/// How far apart the points of a triangle sampled by its area lie:
/// [`SAMPLE`], or as much more as keeps them to [`MOST_POINTS`].
fn spacing_of(corners: &[Point; 3]) -> f64 {
    if most_points(corners, SAMPLE) <= MOST_POINTS {
        return SAMPLE;
    }
    // The spacing at which [`most_points`] is the most allowed: with u for
    // one by the spacing, area * u * u + outline * u = room.
    let (area, outline) = measures(corners);
    let room = MOST_POINTS - 4.0;
    let per_unit = if area < 1e-9 {
        room / outline
    } else {
        ((outline * outline + 4.0 * area * room).sqrt() - outline) / (2.0 * area)
    };
    if per_unit.is_finite() && per_unit > 0.0 {
        (1.0 / per_unit).max(SAMPLE)
    } else {
        f64::INFINITY
    }
}

/// Points over a triangle, seen from above, no point of it further than
/// about `spacing` from one of them: its corners, its sides at most
/// `spacing` apart, and every point within it of the grid of the world that
/// has `spacing` between its lines. Only the corners where a number is not
/// one.
fn spread(corners: &[Point; 3], spacing: f64) -> Vec<[f64; 2]> {
    let [a, b, c] = *corners;
    let mut points = vec![[a[0], a[1]], [b[0], b[1]], [c[0], c[1]]];
    let finite = corners
        .iter()
        .all(|corner| corner[0].is_finite() && corner[1].is_finite());
    if !finite || !spacing.is_finite() || spacing <= 0.0 {
        return points;
    }
    let sides = [(a, b), (b, c), (c, a)];
    for (from, to) in sides {
        let steps = (flat(from, to) / spacing).ceil();
        let mut step = 1.0;
        while step < steps {
            let along = step / steps;
            points.push([
                from[0] + (to[0] - from[0]) * along,
                from[1] + (to[1] - from[1]) * along,
            ]);
            step += 1.0;
        }
    }
    let south = a[1].min(b[1]).min(c[1]);
    let north = a[1].max(b[1]).max(c[1]);
    let mut line = (south / spacing).ceil();
    while line * spacing <= north {
        let north_of = line * spacing;
        // Where the line enters and leaves the triangle.
        let (mut west, mut east) = (f64::MAX, f64::MIN);
        for (from, to) in sides {
            let (low, high) = if from[1] <= to[1] {
                (from, to)
            } else {
                (to, from)
            };
            if north_of < low[1] || north_of > high[1] {
                continue;
            }
            let rise = high[1] - low[1];
            let ends = if rise < 1e-9 {
                [low[0], high[0]]
            } else {
                let crossing = low[0] + (high[0] - low[0]) * (north_of - low[1]) / rise;
                [crossing, crossing]
            };
            west = west.min(ends[0]).min(ends[1]);
            east = east.max(ends[0]).max(ends[1]);
        }
        let mut column = (west / spacing).ceil();
        while column * spacing <= east {
            points.push([column * spacing, north_of]);
            column += 1.0;
        }
        line += 1.0;
    }
    points
}

/// Whether the points of [`samples`] lie no further apart than [`SAMPLE`]
/// over this triangle: not where a side is longer than [`LONGEST_SIDE`], nor
/// where it would take more than [`MOST_POINTS`] of them.
fn tested_closely(corners: &[Point; 3]) -> bool {
    let longest = longest_side(corners);
    longest <= SIDE_STEPS * SAMPLE
        || (longest <= LONGEST_SIDE && most_points(corners, SAMPLE) <= MOST_POINTS)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn steps_to_whole(steps: f64) -> u32 {
    // Between 1 and SIDE_STEPS.
    steps.clamp(1.0, SIDE_STEPS) as u32
}

/// Whether a triangle of the mesh lies over one of the triangles `laid`.
fn covered(laid: &[[Point; 3]], triangles: &Boxes) -> bool {
    laid.iter().any(|corners| {
        let (low, high) = footprint(corners);
        triangles
            .iter()
            .flatten()
            .any(|(other, other_low, other_high)| {
                other_low[0] < high[0]
                    && low[0] < other_high[0]
                    && other_low[1] < high[1]
                    && low[1] < other_high[1]
                    && lies_over(corners, other)
            })
    })
}

/// What [`decide`] needs to know besides the mesh.
pub struct Context<'a> {
    /// The land of the cells around, with the water over it.
    pub ground: &'a [GroundCell],
    /// The objects near the slits, with the surfaces of their models.
    pub solids: &'a [Hidden<'a>],
    /// The things characters walk to or start from, in the mesh's place.
    pub anchors: &'a [Anchor],
}

/// What was decided about the candidates of one mesh.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// The slits to close, the narrowest first.
    pub closed: Vec<Slit>,
    /// Why the others stay open.
    pub left: Left,
    /// The middle of each hole that stays open, to show where.
    pub left_at: Vec<[f64; 3]>,
    /// Of the slits counted as blocked, how many were left because a
    /// triangle in them could not be tested closely for water and land: a
    /// side longer than a cell's, or more points to test than are tested.
    pub untested: u32,
    /// Open edges over a road that were not looked at
    /// ([`Candidates::unseen`]): holes there are in none of the counts.
    pub unseen: u32,
}

/// Tells which of `candidates` are closed and why the others are not.
#[must_use]
pub fn decide(shape: &NavmeshShape, candidates: Candidates, context: &Context<'_>) -> Found {
    let mut found = Found {
        unseen: candidates.unseen,
        ..Found::default()
    };
    let mut candidates = candidates.slits;
    let Place::Exterior { worldspace } = &shape.place else {
        return found;
    };
    candidates.sort_by(|a, b| {
        a.width
            .total_cmp(&b.width)
            .then(a.claims.first().cmp(&b.claims.first()))
    });
    let surfaces: Vec<Surface> = context
        .solids
        .iter()
        .filter_map(Surface::of_collision)
        .collect();
    let solid = blocked_by(&surfaces);
    let ground = Ground::of_cells(context.ground);
    let doors: HashSet<u32> = shape.doors.iter().map(|(triangle, _)| *triangle).collect();
    let mut taken: Vec<[Point; 3]> = Vec::new();
    for slit in candidates {
        if slit.laid.is_empty() {
            found.left.wide += 1;
            found.left_at.push(slit.middle);
            continue;
        }
        let points: Vec<[f64; 2]> = slit
            .laid
            .iter()
            .flat_map(|laying| samples(&laying.corners))
            .collect();
        if wet(&ground, worldspace, &slit, &points) {
            found.left.water += 1;
            found.left_at.push(slit.middle);
            continue;
        }
        if slit.sides().iter().any(|side| doors.contains(side))
            || near_anchor(&slit, context.anchors, |kind| kind == AnchorKind::Door)
        {
            found.left.door += 1;
            found.left_at.push(slit.middle);
            continue;
        }
        if near_anchor(&slit, context.anchors, |_| true) {
            found.left.anchor += 1;
            found.left_at.push(slit.middle);
            continue;
        }
        // Nothing is laid where the points lie too far apart to find water
        // or missing land between them.
        let close = slit
            .laid
            .iter()
            .all(|laying| tested_closely(&laying.corners));
        if !close
            || !walkable(&slit, &ground, worldspace, &solid, &points)
            || slit
                .laid
                .iter()
                .any(|laying| taken.iter().any(|other| lies_over(&laying.corners, other)))
        {
            if !close {
                found.untested = found.untested.saturating_add(1);
            }
            found.left.blocked += 1;
            found.left_at.push(slit.middle);
            continue;
        }
        taken.extend(slit.laid.iter().map(|laying| laying.corners));
        found.closed.push(slit);
    }
    found
}

/// Whether the slit lies where the land is under water, or the paths are.
/// Land that was not read is not water: such a slit is left for that
/// ([`walkable`]), not counted as one over water.
fn wet(
    ground: &Ground<'_>,
    world: &mallet_core::facts::RecordId,
    slit: &Slit,
    points: &[[f64; 2]],
) -> bool {
    let low = slit
        .laid
        .iter()
        .flat_map(|laying| laying.corners)
        .map(|corner| corner[2])
        .fold(f64::MAX, f64::min);
    points
        .iter()
        .chain(std::iter::once(&[slit.middle[0], slit.middle[1]]))
        .any(|point| {
            ground
                .water(world, point[0], point[1])
                .is_some_and(|water| {
                    low < water
                        || ground
                            .height(world, point[0], point[1])
                            .is_some_and(|land| land < water)
                })
        })
}

/// Whether an anchor of a kind `of` stands within reach of the slit.
fn near_anchor(slit: &Slit, anchors: &[Anchor], of: impl Fn(AnchorKind) -> bool) -> bool {
    anchors
        .iter()
        .filter(|anchor| of(anchor.kind))
        .any(|anchor| {
            let reach = NEAR_ANCHOR.max(anchor.radius());
            let at = anchor.position.map(f64::from);
            slit.laid
                .iter()
                .any(|laying| distance_to(&laying.corners, at) <= reach)
        })
}

/// Whether the floor in the slit is one characters walk on: no steeper than
/// paths are laid, near the land, with nothing solid on it. Where the land
/// was not read under one of `points` (the places the slit was tried at) or
/// under a new triangle, it is not: nothing is laid over land nobody knows.
/// Whether `points` lie close enough to find that is the caller's to check
/// ([`tested_closely`]).
fn walkable(
    slit: &Slit,
    ground: &Ground<'_>,
    world: &mallet_core::facts::RecordId,
    solid: &dyn Fn([Point; 3]) -> bool,
    points: &[[f64; 2]],
) -> bool {
    if points
        .iter()
        .any(|point| ground.height(world, point[0], point[1]).is_none())
    {
        return false;
    }
    slit.laid.iter().all(|laying| {
        if upward(laying.corners) < MIN_UPWARD || solid(laying.corners) {
            return false;
        }
        let middle = super::centroid(&laying.corners);
        ground
            .height(world, middle[0], middle[1])
            .is_some_and(|land| middle[2] - land <= ABOVE_LAND && land - middle[2] <= BELOW_LAND)
    })
}

/// Lays the triangles of `slits` into `shape`, after its others, joined to
/// the triangles on both sides and to each other; a slit one of whose sides
/// is in `removed` or no longer has its open edge is left out. Returns the
/// numbers of the new triangles. A mesh whose triangles and edges do not
/// match is left as it is.
pub fn lay(shape: &mut NavmeshShape, removed: &BTreeSet<u32>, slits: &[Slit]) -> Vec<u32> {
    let mut numbers = Vec::new();
    if shape.edges.len() != shape.triangles.len() {
        return numbers;
    }
    for slit in slits {
        let open = |side: (u32, usize)| {
            !removed.contains(&side.0)
                && usize::try_from(side.0)
                    .ok()
                    .and_then(|triangle| shape.edges.get(triangle))
                    .and_then(|edges| edges.get(side.1))
                    .is_some_and(|beyond| *beyond == Beyond::Nothing)
        };
        if slit.laid.is_empty() || !slit.claims.iter().all(|side| open(*side)) {
            continue;
        }
        let Ok(base) = u32::try_from(shape.triangles.len()) else {
            return numbers;
        };
        for (index, laying) in (0u32..).zip(&slit.laid) {
            let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
            for (edge, join) in laying.joins.iter().enumerate() {
                let beyond = match join {
                    Join::Open => continue,
                    Join::Old(triangle, _) => Beyond::Triangle(*triangle),
                    Join::New(other) => {
                        let Ok(other) = u32::try_from(*other) else {
                            continue;
                        };
                        Beyond::Triangle(base.saturating_add(other))
                    }
                };
                if let Some(slot) = edges.get_mut(edge) {
                    *slot = beyond;
                }
            }
            shape.triangles.push(laying.vertices);
            shape.edges.push(edges);
            numbers.push(base.saturating_add(index));
            for join in &laying.joins {
                if let Join::Old(triangle, side) = join
                    && let Some(slot) = usize::try_from(*triangle)
                        .ok()
                        .and_then(|triangle| shape.edges.get_mut(triangle))
                        .and_then(|edges| edges.get_mut(*side))
                {
                    *slot = Beyond::Triangle(base.saturating_add(index));
                }
            }
        }
    }
    numbers
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::objects::Place;

    use super::*;

    fn world() -> RecordId {
        RecordId {
            plugin: "skyrim.esm".to_owned(),
            local_id: 0x3C,
        }
    }

    fn mesh(vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
        let count = triangles.len();
        let mut shape = NavmeshShape {
            id: RecordId {
                plugin: "skyrim.esm".to_owned(),
                local_id: 0x210,
            },
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: world(),
            },
            place_name: None,
            vertices,
            triangles,
            edges: vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; count],
            doors: Vec::new(),
        };
        // Triangles share an edge where one runs from a to b and the other
        // from b to a.
        for first in 0..count {
            for second in 0..count {
                if first == second {
                    continue;
                }
                for a in 0..3 {
                    for b in 0..3 {
                        let (t, u) = (shape.triangles[first], shape.triangles[second]);
                        if t[a] == u[(b + 1) % 3] && t[(a + 1) % 3] == u[b] {
                            shape.edges[first][a] =
                                Beyond::Triangle(u32::try_from(second).unwrap());
                        }
                    }
                }
            }
        }
        shape
    }

    /// Two blocks of two triangles each, 1,000 wide and 500 long, with a
    /// slit of `gap` units between them, at the height 0 and from `start`
    /// to the north.
    fn two_blocks(gap: i32, start: i32) -> NavmeshShape {
        let (left, right) = (1000, 1000 + gap);
        let (south, north) = (start, start + 500);
        mesh(
            vec![
                [0, south, 0],
                [left, south, 0],
                [left, north, 0],
                [0, north, 0],
                [right, south, 0],
                [right + 1000, south, 0],
                [right + 1000, north, 0],
                [right, north, 0],
            ],
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        )
    }

    /// How many places the triangles form that characters can walk
    /// between.
    fn components(shape: &NavmeshShape) -> usize {
        let count = shape.triangles.len();
        let mut seen = vec![false; count];
        let mut places = 0;
        for start in 0..count {
            if seen[start] {
                continue;
            }
            places += 1;
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(at) = stack.pop() {
                for beyond in &shape.edges[at] {
                    if let Beyond::Triangle(other) = beyond {
                        let other = *other as usize;
                        if !seen[other] {
                            seen[other] = true;
                            stack.push(other);
                        }
                    }
                }
            }
        }
        places
    }
    fn road() -> Roads {
        let mut roads = Roads::new();
        roads.insert((0, 0), vec![255; POINTS * POINTS]);
        roads
    }

    fn land(water: Option<i32>) -> Vec<GroundCell> {
        vec![GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![0; POINTS * POINTS],
            water,
        }]
    }

    fn run(
        shape: &NavmeshShape,
        roads: &Roads,
        ground: &[GroundCell],
        anchors: &[Anchor],
    ) -> Found {
        let context = Context {
            ground,
            solids: &[],
            anchors,
        };
        decide(shape, candidates(shape, roads), &context)
    }

    #[test]
    fn a_slit_of_100_over_a_road_is_closed_with_proper_links() {
        let shape = two_blocks(100, 0);
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1);
        assert_eq!(found.left, Left::default());
        let mut after = shape.clone();
        let numbers = lay(&mut after, &BTreeSet::new(), &found.closed);
        assert_eq!(numbers, vec![4, 5]);
        assert_eq!(after.triangles.len(), 6);
        assert_eq!(after.edges.len(), 6);
        // Every edge between two triangles is named by both.
        for (number, edges) in after.edges.iter().enumerate() {
            for beyond in edges {
                if let Beyond::Triangle(other) = beyond {
                    let back = after.edges[usize::try_from(*other).unwrap()]
                        .iter()
                        .any(|edge| *edge == Beyond::Triangle(u32::try_from(number).unwrap()));
                    assert!(back, "triangle {number} leads to {other} and not back");
                }
            }
        }
        // The two blocks are one place now.
        let reached = components(&after);
        assert_eq!(reached, 1);
    }

    #[test]
    fn a_slit_of_200_is_left_and_counted_as_too_wide() {
        let shape = two_blocks(200, 0);
        let found = run(&shape, &road(), &land(None), &[]);
        assert!(found.closed.is_empty());
        assert_eq!(
            found.left,
            Left {
                wide: 1,
                ..Left::default()
            }
        );
    }

    #[test]
    fn a_slit_over_water_is_left() {
        let shape = two_blocks(100, 0);
        let found = run(&shape, &road(), &land(Some(500)), &[]);
        assert!(found.closed.is_empty());
        assert_eq!(
            found.left,
            Left {
                water: 1,
                ..Left::default()
            }
        );
    }

    #[test]
    fn a_slit_over_land_that_was_not_read_is_left_and_not_called_water() {
        // The cell has water far under the paths, and its land did not come
        // out whole: nothing says the slit lies over water.
        let mut ground = land(Some(-100));
        ground[0].heights.clear();
        let shape = two_blocks(100, 0);
        let found = run(&shape, &road(), &ground, &[]);
        assert!(found.closed.is_empty());
        assert_eq!(
            found.left,
            Left {
                blocked: 1,
                ..Left::default()
            }
        );
        // The same where no land was read at all.
        let found = run(&shape, &road(), &[], &[]);
        assert!(found.closed.is_empty());
        assert_eq!(found.left.water, 0);
        assert_eq!(found.left.blocked, 1);
    }

    #[test]
    fn a_slit_is_left_where_the_land_is_known_under_only_a_part_of_it() {
        // The slit runs north over the border of two cells; the land of the
        // northern one was not read, where only its far end lies.
        let shape = two_blocks(100, 3_650);
        let mut roads = road();
        roads.insert((0, 1), vec![255; POINTS * POINTS]);
        let whole = {
            let mut ground = land(None);
            let mut north = ground[0].clone();
            north.y = 1;
            ground.push(north);
            ground
        };
        assert_eq!(run(&shape, &roads, &whole, &[]).closed.len(), 1);
        let found = run(&shape, &roads, &land(None), &[]);
        assert!(found.closed.is_empty(), "{:?}", found.left);
        assert_eq!(found.left.blocked, 1);
    }

    #[test]
    fn a_slit_near_an_anchor_is_left() {
        let shape = two_blocks(100, 0);
        let anchor = Anchor::point(AnchorKind::Activator, [1050, 250 + 255, 0]);
        let found = run(&shape, &road(), &land(None), &[anchor]);
        assert!(found.closed.is_empty());
        assert_eq!(
            found.left,
            Left {
                anchor: 1,
                ..Left::default()
            }
        );
        // Far enough away it is closed.
        let far = Anchor::point(AnchorKind::Activator, [1050, 250 + 3000, 0]);
        assert_eq!(run(&shape, &road(), &land(None), &[far]).closed.len(), 1);
    }

    #[test]
    fn a_slit_at_a_door_is_left() {
        let mut shape = two_blocks(100, 0);
        shape.doors.push((
            0,
            RecordId {
                plugin: "skyrim.esm".to_owned(),
                local_id: 5,
            },
        ));
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(
            found.left,
            Left {
                door: 1,
                ..Left::default()
            }
        );
        let near = Anchor::point(AnchorKind::Door, [1050, 3200, 0]);
        let shape = two_blocks(100, 0);
        assert_eq!(run(&shape, &road(), &land(None), &[near]).closed.len(), 1);
    }

    #[test]
    fn a_slit_that_is_not_over_a_road_is_not_even_counted() {
        let shape = two_blocks(100, 0);
        let found = run(&shape, &Roads::new(), &land(None), &[]);
        assert!(found.closed.is_empty());
        assert_eq!(found.left, Left::default());
        // A road at the far end of the cell only.
        let mut elsewhere = Roads::new();
        let mut grid = vec![0u8; POINTS * POINTS];
        for point in grid.iter_mut().skip(POINTS * 30) {
            *point = 255;
        }
        elsewhere.insert((0, 0), grid);
        let found = run(&shape, &elsewhere, &land(None), &[]);
        assert!(found.closed.is_empty());
        assert_eq!(found.left, Left::default());
    }

    #[test]
    fn a_slit_far_from_the_land_or_steep_is_left() {
        // The land lies 400 units below the paths.
        let mut ground = land(None);
        ground[0].heights = vec![-400; POINTS * POINTS];
        let shape = two_blocks(100, 0);
        let found = run(&shape, &road(), &ground, &[]);
        assert_eq!(
            found.left,
            Left {
                blocked: 1,
                ..Left::default()
            }
        );
        // A cliff: the right block 400 units higher.
        let mut cliff = two_blocks(100, 0);
        for vertex in cliff.vertices.iter_mut().skip(4) {
            vertex[2] = 400;
        }
        let mut ground = land(None);
        ground[0].heights = vec![200; POINTS * POINTS];
        assert!(run(&cliff, &road(), &ground, &[]).closed.is_empty());
    }

    #[test]
    fn a_long_triangle_is_sampled_as_closely_as_a_short_one() {
        // A side of 3,000 units: its points lie no further apart than a
        // short side's (24 steps at most left 125 units between them).
        let corners = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [0.0, 100.0, 0.0]];
        let mut along: Vec<f64> = samples(&corners)
            .iter()
            .filter(|point| point[1].abs() < 1e-9)
            .map(|point| point[0])
            .collect();
        along.sort_by(f64::total_cmp);
        assert!(along.len() > 90, "{}", along.len());
        assert!(
            along
                .windows(2)
                .all(|pair| pair[1] - pair[0] <= SAMPLE + 1e-9)
        );
        assert!(tested_closely(&corners));
        // Longer than a cell: the points cannot lie that close any more.
        assert!(!tested_closely(&[
            [0.0, 0.0, 0.0],
            [5000.0, 0.0, 0.0],
            [0.0, 100.0, 0.0]
        ]));
    }

    /// Two blocks `long` units long from south to north with a slit of 100
    /// units between them, over two cells of level, dry land that is road.
    fn long_slit(long: i32) -> Found {
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, long, 0],
                [0, long, 0],
                [1100, 0, 0],
                [2100, 0, 0],
                [2100, long, 0],
                [1100, long, 0],
            ],
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        );
        let mut roads = Roads::new();
        let mut ground = Vec::new();
        for y in 0..2 {
            roads.insert((0, y), vec![255; POINTS * POINTS]);
            ground.push(GroundCell {
                worldspace: world(),
                x: 0,
                y,
                heights: vec![0; POINTS * POINTS],
                water: None,
            });
        }
        run(&shape, &roads, &ground, &[])
    }

    #[test]
    fn a_slit_too_long_to_be_tested_closely_is_left() {
        // Up to a cell's side the slit is tested and closed.
        let found = long_slit(4000);
        assert_eq!(found.closed.len(), 1);
        assert_eq!(found.left, Left::default());
        // Beyond it the points would lie too far apart to find a pocket of
        // water or of land nobody read: nothing is laid for a guess.
        let found = long_slit(5000);
        assert!(found.closed.is_empty());
        assert_eq!(
            found.left,
            Left {
                blocked: 1,
                ..Left::default()
            }
        );
    }

    #[test]
    fn a_triangle_over_the_slit_keeps_it_from_being_called_a_hole() {
        let mut shape = two_blocks(100, 0);
        // A bridge over the slit at the same height.
        shape
            .vertices
            .extend([[900, 100, 0], [1200, 100, 0], [1050, 400, 0]]);
        shape.triangles.push([8, 9, 10]);
        shape
            .edges
            .push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
        let found = run(&shape, &road(), &land(None), &[]);
        assert!(found.closed.is_empty());
    }

    #[test]
    fn two_edges_that_meet_at_a_corner_are_closed_with_one_triangle() {
        // A wedge: the second triangle's open edge ends where the first
        // block's starts.
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 500, 0],
                [1100, 500, 0],
                [1000, 0, 0],
                [1500, 0, 0],
            ],
            vec![[0, 1, 2], [3, 4, 5]],
        );
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1);
        assert_eq!(found.closed[0].triangles().len(), 1);
        let mut after = shape.clone();
        lay(&mut after, &BTreeSet::new(), &found.closed);
        assert_eq!(components(&after), 1);
    }

    #[test]
    fn a_slit_between_unequal_edges_is_closed_by_two_triangles() {
        // The right block is shorter: its edge starts 100 units further up.
        let shape = two_blocks(100, 0);
        let mut shape = shape;
        for vertex in shape.vertices.iter_mut().skip(4) {
            vertex[1] += 40;
        }
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1);
        assert_eq!(found.closed[0].triangles().len(), 2);
    }

    #[test]
    fn a_solid_object_in_the_slit_keeps_it_open() {
        use mallet_core::facts::objects::{Bounds, PlacedObject};
        let shape = two_blocks(100, 0);
        let object = |x: i32| PlacedObject {
            id: RecordId {
                plugin: "skyrim.esm".to_owned(),
                local_id: 0x900,
            },
            plugin: "Skyrim.esm".to_owned(),
            base: RecordId {
                plugin: "skyrim.esm".to_owned(),
                local_id: 0x901,
            },
            place: Place::Exterior {
                worldspace: world(),
            },
            position: [x, 250, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        let bounds = Bounds {
            min: [-40, -40, 0],
            max: [40, 40, 200],
        };
        let ground = land(None);
        let run_with = |x: i32| {
            let placed = object(x);
            let hidden = [Hidden {
                object: &placed,
                mesh: None,
                bounds: Some(&bounds),
                kind: None,
            }];
            let context = Context {
                ground: &ground,
                solids: &hidden,
                anchors: &[],
            };
            decide(&shape, candidates(&shape, &road()), &context)
        };
        // A rock in the slit: left, counted.
        let blocked = run_with(1050);
        assert!(blocked.closed.is_empty());
        assert_eq!(
            blocked.left,
            Left {
                blocked: 1,
                ..Left::default()
            }
        );
        // A rock far from it: the slit is closed.
        assert_eq!(run_with(1800).closed.len(), 1);
    }

    /// Every edge between two triangles is named by both of them.
    fn assert_edges_agree(shape: &NavmeshShape) {
        for (number, edges) in shape.edges.iter().enumerate() {
            for beyond in edges {
                if let Beyond::Triangle(other) = beyond {
                    let back = shape.edges[usize::try_from(*other).unwrap()]
                        .iter()
                        .any(|edge| *edge == Beyond::Triangle(u32::try_from(number).unwrap()));
                    assert!(back, "triangle {number} leads to {other} and not back");
                }
            }
        }
    }

    /// A block of two triangles from `west` to `east` and `south` to `north`,
    /// with its corners numbered from `first`.
    fn block(
        (west, east): (i32, i32),
        (south, north): (i32, i32),
        first: u32,
    ) -> (Vec<[i32; 3]>, Vec<[u32; 3]>) {
        (
            vec![
                [west, south, 0],
                [east, south, 0],
                [east, north, 0],
                [west, north, 0],
            ],
            vec![[first, first + 1, first + 2], [first, first + 2, first + 3]],
        )
    }

    #[test]
    fn a_slit_between_one_long_edge_and_two_short_ones_is_closed_with_three_triangles() {
        // The left block's edge is 500 long; the right side is two blocks
        // of 250, one above the other: their open edges meet the long one
        // at a T.
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (index, (x, y)) in [
            ((0, 1000), (0, 500)),
            ((1100, 2100), (0, 250)),
            ((1100, 2100), (250, 500)),
        ]
        .into_iter()
        .enumerate()
        {
            let (corners, parts) = block(x, y, u32::try_from(index * 4).unwrap());
            vertices.extend(corners);
            triangles.extend(parts);
        }
        let shape = mesh(vertices, triangles);
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1);
        assert_eq!(found.closed[0].triangles().len(), 3);
        assert_eq!(found.left, Left::default());
        let mut after = shape.clone();
        assert_eq!(lay(&mut after, &BTreeSet::new(), &found.closed).len(), 3);
        assert_edges_agree(&after);
        assert_eq!(components(&after), 1);
    }

    #[test]
    fn a_slit_between_edges_that_are_staggered_on_both_sides_is_closed() {
        // Left side: corners at 0, 300 and 700 up the slit; right side: at
        // 0, 450 and 700, a little further out where the road bends.
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 300, 0],
                [1010, 700, 0],
                [0, 700, 0],
                [1100, 0, 0],
                [2000, 0, 0],
                [2000, 700, 0],
                [1100, 450, 0],
                [1120, 700, 0],
            ],
            vec![
                [0, 1, 2],
                [0, 2, 3],
                [0, 3, 4],
                [5, 6, 7],
                [5, 7, 9],
                [5, 9, 8],
            ],
        );
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1, "{:?}", found.left);
        let mut after = shape.clone();
        lay(&mut after, &BTreeSet::new(), &found.closed);
        assert_edges_agree(&after);
        assert_eq!(components(&after), 1);
    }

    #[test]
    fn a_hole_that_widens_into_open_ground_is_not_closed_by_halves() {
        // The slit is 100 wide at one end and 400 wide at the other: no
        // triangle of at most 160 closes all of it, so nothing is laid.
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 800, 0],
                [0, 800, 0],
                [1100, 0, 0],
                [2000, 0, 0],
                [2000, 800, 0],
                [1400, 800, 0],
            ],
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        );
        let found = run(&shape, &road(), &land(None), &[]);
        assert!(found.closed.is_empty());
    }

    #[test]
    fn a_wide_hole_ringed_by_open_edges_is_not_closed_by_thin_triangles() {
        // Four blocks round a hole of 400 by 400 units: every open edge
        // faces another across 400, and any fan of thin triangles over it
        // would lie more than 80 from the edges in the middle.
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (index, (x, y)) in [
            ((0, 1400), (0, 500)),
            ((0, 1400), (900, 1400)),
            ((0, 500), (500, 900)),
            ((900, 1400), (500, 900)),
        ]
        .into_iter()
        .enumerate()
        {
            let (corners, parts) = block(x, y, u32::try_from(index * 4).unwrap());
            vertices.extend(corners);
            triangles.extend(parts);
        }
        let shape = mesh(vertices, triangles);
        let found = run(&shape, &road(), &land(None), &[]);
        assert!(found.closed.is_empty());
        assert!(found.left.wide >= 1, "{:?}", found.left);
    }

    #[test]
    fn a_slit_that_widens_part_way_is_closed_up_to_where_it_widens() {
        // Both sides have a corner 500 units up. Up to there the slit is 100
        // wide; above, the right side bends away to 500 wide.
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 500, 0],
                [1000, 1000, 0],
                [0, 1000, 0],
                [1100, 0, 0],
                [2000, 0, 0],
                [2000, 1000, 0],
                [1500, 1000, 0],
                [1100, 500, 0],
            ],
            vec![
                [0, 1, 2],
                [0, 2, 3],
                [0, 3, 4],
                [5, 6, 7],
                [5, 7, 8],
                [5, 8, 9],
            ],
        );
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1);
        // The lower half only: two triangles, none above 500 units.
        let laid = found.closed[0].triangles();
        assert_eq!(laid.len(), 2);
        assert!(laid.iter().flatten().all(|corner| corner[1] <= 500));
        let mut after = shape.clone();
        lay(&mut after, &BTreeSet::new(), &found.closed);
        assert_edges_agree(&after);
    }

    #[test]
    fn a_small_hole_between_two_short_edges_is_closed() {
        // The shape seen on the real setup: two short edges of 90 and 90
        // units that face each other across 90 units, each the only open
        // edge worth the name of a triangle that has no other neighbour.
        let shape = mesh(
            vec![
                [1648, 256, 0],
                [1712, 320, 0],
                [1600, 340, 0],
                [1840, 320, 0],
                [1776, 256, 0],
                [1850, 250, 0],
            ],
            vec![[0, 1, 2], [3, 4, 5]],
        );
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 1, "{:?}", found.left);
    }

    #[test]
    fn a_triangle_removed_by_another_step_keeps_its_slit_open() {
        let shape = two_blocks(100, 0);
        let found = run(&shape, &road(), &land(None), &[]);
        let mut after = shape.clone();
        let removed: BTreeSet<u32> = [0u32].into_iter().collect();
        assert_eq!(lay(&mut after, &removed, &found.closed), Vec::<u32>::new());
        assert_eq!(after, shape);
    }

    #[test]
    fn slits_that_share_an_edge_are_closed_once() {
        // Three blocks side by side with two slits: both close, neither
        // twice.
        let block = |west: i32, first: u32| {
            (
                vec![
                    [west, 0, 0],
                    [west + 1000, 0, 0],
                    [west + 1000, 500, 0],
                    [west, 500, 0],
                ],
                vec![[first, first + 1, first + 2], [first, first + 2, first + 3]],
            )
        };
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        for (index, west) in [0, 1100, 2200].into_iter().enumerate() {
            let (corners, parts) = block(west, u32::try_from(index * 4).unwrap());
            vertices.extend(corners);
            triangles.extend(parts);
        }
        let shape = mesh(vertices, triangles);
        let found = run(&shape, &road(), &land(None), &[]);
        assert_eq!(found.closed.len(), 2);
        assert_eq!(found.left, Left::default());
        let mut after = shape.clone();
        assert_eq!(lay(&mut after, &BTreeSet::new(), &found.closed).len(), 4);
        assert_eq!(components(&after), 1);
    }

    /// Strips 150 units wide and `long` units long from south to north, side
    /// by side with `gap` units between them, over level, dry land that is
    /// road.
    fn strips(count: i32, long: i32, gap: i32) -> (NavmeshShape, Roads, Vec<GroundCell>) {
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        for index in 0..count {
            let west = index * (150 + gap);
            let first = u32::try_from(index * 4).unwrap();
            vertices.extend([
                [west, 0, 0],
                [west + 150, 0, 0],
                [west + 150, long, 0],
                [west, long, 0],
            ]);
            triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        }
        let shape = mesh(vertices, triangles);
        let mut roads = Roads::new();
        let mut ground = Vec::new();
        for x in 0..2 {
            for y in 0..2 {
                roads.insert((x, y), vec![255; POINTS * POINTS]);
                ground.push(GroundCell {
                    worldspace: world(),
                    x,
                    y,
                    heights: vec![0; POINTS * POINTS],
                    water: None,
                });
            }
        }
        (shape, roads, ground)
    }

    #[test]
    fn many_long_slits_side_by_side_are_closed() {
        // The large case the cost of sampling was measured on: twenty
        // strips nearly a cell long.
        let (shape, roads, ground) = strips(20, 4000, 100);
        let found = run(&shape, &roads, &ground, &[]);
        assert_eq!(found.closed.len(), 19);
        assert_eq!(found.left, Left::default());
        assert_eq!((found.untested, found.unseen), (0, 0));
    }

    /// Whether `point` lies in the triangle, seen from above.
    fn within(corners: &[Point; 3], point: [f64; 2]) -> bool {
        let at = [point[0], point[1], 0.0];
        let turns = [
            orient(corners[0], corners[1], at),
            orient(corners[1], corners[2], at),
            orient(corners[2], corners[0], at),
        ];
        turns.iter().all(|turn| *turn >= -1e-6) || turns.iter().all(|turn| *turn <= 1e-6)
    }

    #[test]
    fn a_long_thin_triangle_costs_its_area_and_not_the_square_of_its_length() {
        for corners in [
            [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [0.0, 160.0, 0.0]],
            [
                [-37.0, 11.0, 0.0],
                [2900.0, 2800.0, 0.0],
                [-150.0, 130.0, 0.0],
            ],
            [[5.0, -3.0, 0.0], [9.0, 4000.0, 0.0], [120.0, 2000.0, 0.0]],
        ] {
            let points = samples(&corners);
            // 128 steps along every side made 8,385 points of each.
            assert!(points.len() < 1000, "{}", points.len());
            assert!(tested_closely(&corners));
            assert!(points.iter().all(|point| within(&corners, *point)));
            // No spot of the triangle lies further than a step from a point.
            let (low, high) = footprint(&corners);
            let mut x = low[0];
            while x <= high[0] {
                let mut y = low[1];
                while y <= high[1] {
                    if within(&corners, [x, y]) {
                        let near = points
                            .iter()
                            .map(|point| (point[0] - x).hypot(point[1] - y))
                            .fold(f64::MAX, f64::min);
                        assert!(near <= SAMPLE, "{near} at {x}, {y}");
                    }
                    y += 7.0;
                }
                x += 7.0;
            }
        }
    }

    #[test]
    fn a_triangle_of_too_many_points_is_sampled_more_widely_and_said_so() {
        // Sides as long as a cell and as wide: 8,000 points at every step.
        let corners = [[0.0, 0.0, 0.0], [4096.0, 0.0, 0.0], [0.0, 4096.0, 0.0]];
        assert!(!tested_closely(&corners));
        let points = samples(&corners);
        assert!(points.len() > 1000, "{}", points.len());
        #[allow(clippy::cast_precision_loss)]
        let count = points.len() as f64;
        assert!(count <= MOST_POINTS + 4.0, "{count}");
        // Numbers that are none give the corners and no endless walk.
        let broken = [
            [0.0, 0.0, 0.0],
            [f64::NAN, 0.0, 0.0],
            [0.0, f64::INFINITY, 0.0],
        ];
        assert_eq!(spread(&broken, SAMPLE).len(), 3);
        assert_eq!(spread(&corners, 0.0).len(), 3);
    }

    #[test]
    fn a_small_pocket_of_water_in_a_long_slit_is_found() {
        // Two blocks 3,000 long with a slit of 100 between them; the land
        // dips under the water at one point of it, some 50 units across.
        // Points 125 units apart (24 steps along the slit) could step over
        // that.
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 3000, 0],
                [0, 3000, 0],
                [1100, 0, 0],
                [2100, 0, 0],
                [2100, 3000, 0],
                [1100, 3000, 0],
            ],
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        );
        let mut heights = vec![0; POINTS * POINTS];
        // The point of the land at 1,024 east and 1,472 north.
        heights[11 * POINTS + 8] = -50;
        let ground = vec![GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights,
            water: Some(-40),
        }];
        let dry = run(&shape, &road(), &land(Some(-40)), &[]);
        assert_eq!(dry.closed.len(), 1, "{:?}", dry.left);
        let found = run(&shape, &road(), &ground, &[]);
        assert!(found.closed.is_empty());
        assert_eq!(
            found.left,
            Left {
                water: 1,
                ..Left::default()
            }
        );
    }

    #[test]
    fn open_edges_beyond_the_most_looked_at_are_counted() {
        // Small triangles 8,192 units apart along a line, each with three
        // open edges over a road: more edges than are looked at.
        let triangles = MOST_EDGES / 3 + 100;
        let mut vertices = Vec::new();
        let mut corners = Vec::new();
        let mut roads = Roads::new();
        for index in 0..triangles {
            let west = i32::try_from(index).unwrap() * 8192;
            let first = u32::try_from(index * 3).unwrap();
            vertices.extend([[west, 0, 0], [west + 40, 0, 0], [west, 40, 0]]);
            corners.push([first, first + 1, first + 2]);
            roads.insert(
                (i32::try_from(index).unwrap() * 2, 0),
                vec![255; POINTS * POINTS],
            );
        }
        let shape = mesh_of_loose_triangles(vertices, corners);
        let edges = Edges::of(&shape, &roads);
        assert_eq!(edges.open.len(), MOST_EDGES);
        assert_eq!(edges.unseen, 300);
        let found = candidates(&shape, &roads);
        assert_eq!(found.unseen, 300);
        assert!(!found.is_empty());
        assert_eq!(survey(&shape, &roads).unseen, 300);
        let decided = decide(
            &shape,
            found,
            &Context {
                ground: &[],
                solids: &[],
                anchors: &[],
            },
        );
        assert_eq!(decided.unseen, 300);
    }

    /// A mesh of triangles none of which shares an edge with another.
    fn mesh_of_loose_triangles(vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
        let mut shape = mesh(Vec::new(), Vec::new());
        shape.edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        shape.vertices = vertices;
        shape.triangles = triangles;
        shape
    }

    #[test]
    fn an_open_edge_too_long_to_sort_is_counted_and_not_half_looked_at() {
        // A strip 20,000 units long beside a short one: the squares around
        // its long edges are more than are listed.
        let shape = mesh(
            vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 20_000, 0],
                [0, 20_000, 0],
                [1100, 0, 0],
                [2100, 0, 0],
                [2100, 500, 0],
                [1100, 500, 0],
            ],
            vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
        );
        let mut roads = Roads::new();
        for y in 0..5 {
            roads.insert((0, y), vec![255; POINTS * POINTS]);
        }
        assert!(squares_of([0.0; 3], [0.0, 20_000.0, 0.0], 0.0, POINT_SQUARE).is_none());
        assert_eq!(
            squares_of([0.0; 3], [600.0, 300.0, 0.0], 0.0, POINT_SQUARE).map(|list| list.len()),
            Some(6)
        );
        let found = candidates(&shape, &roads);
        // The two long sides of the long strip.
        assert_eq!(found.unseen, 2);
        // Nothing is joined to an edge that was not looked at.
        assert!(
            found
                .slits
                .iter()
                .all(|slit| slit.triangles().is_empty()
                    || !slit.sides().iter().any(|side| *side < 2))
        );
    }

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn never_panics_on_any_soup_of_triangles(
            vertices in proptest::collection::vec((-3000i32..3000, -3000i32..3000, -200i32..200), 0..14),
            triangles in proptest::collection::vec((0u32..16, 0u32..16, 0u32..16), 0..16),
            links in proptest::collection::vec((0u32..20, 0u32..20), 0..24),
            // Road as it comes: a grid of another size (which is ignored, so
            // there is no road), a whole grid of any shares, or road
            // everywhere, which is what makes slits be looked for at all.
            coverage in prop_oneof![
                proptest::collection::vec(any::<u8>(), 0..1200),
                proptest::collection::vec(any::<u8>(), POINTS * POINTS),
                proptest::collection::vec(200u8..=255, POINTS * POINTS),
            ],
            water in proptest::option::of(-300i32..300),
        ) {
            let count = triangles.len();
            let mut shape = mesh(
                vertices.iter().map(|(x, y, z)| [*x, *y, *z]).collect(),
                triangles.iter().map(|(a, b, c)| [*a, *b, *c]).collect(),
            );
            for (triangle, other) in &links {
                if let Some(edges) = shape.edges.get_mut(usize::try_from(*triangle).unwrap()) {
                    edges[0] = Beyond::Triangle(*other);
                }
            }
            let mut roads = Roads::new();
            roads.insert((0, 0), coverage);
            let found = run(&shape, &roads, &land(water), &[]);
            let mut after = shape.clone();
            let numbers = lay(&mut after, &BTreeSet::new(), &found.closed);
            prop_assert_eq!(after.triangles.len(), count + numbers.len());
            prop_assert_eq!(after.edges.len(), after.triangles.len());
        }

        #[test]
        fn the_road_coverage_never_panics(x in -1.0e7f64..1.0e7, y in -1.0e7f64..1.0e7) {
            let _ = road().coverage(x, y);
            let _ = Roads::new().coverage(x, y);
            prop_assert!(road().coverage(x, y) <= 1.0);
        }
    }
}
