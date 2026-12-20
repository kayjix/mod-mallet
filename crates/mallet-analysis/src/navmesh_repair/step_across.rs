//! Paths on what a patch moves, and the step onto them.
//!
//! New paths are laid where they join the open edges of the paths around;
//! a stretch that joins nothing is a roof or a ledge nobody gets to, and is
//! left out. The top of a thing the patch moved is the exception: the deck
//! of a boat moved along a pier, a platform put somewhere else. No old edge
//! reaches it, because the paths that lay on it were cut where it stood, and
//! the generator keeps a character's width from every edge, so the deck and
//! the pier it lies beside end a stride apart. Without this pass the deck
//! got no path at all, and the seats that moved with the boat were lost.
//!
//! This pass looks at the stretches of new triangles that join nothing and
//! lie on what the patch brings ([`Brought::carries`]). One that is large
//! enough to walk about on, or that a place characters go to stands on, is
//! kept. Where one of its edges faces an edge of the paths around (new
//! triangles that do join, or an open edge of the paths that stay) within
//! reach ([`REACH`]) and a step in height ([`STEP`]), with nothing solid
//! between and something to stand on all the way but for a crack
//! ([`CRACK`]), two triangles are laid over the gap, each sharing an edge
//! with one side: the step a character takes from the pier onto the deck,
//! which the author of the paths draws by hand in the Creation Kit. Only the
//! part of the two edges that lies face to face is joined: a new triangle's
//! edge is cut there, an edge of the paths that stay is taken whole. Where no
//! edge faces the stretch so, it stays apart; the caller counts it and the
//! window says so.

use std::collections::BTreeSet;

use mallet_core::facts::navmeshes::PlacedDestination;
use mallet_core::facts::objects::Place;

use super::joints::lies_over;
use super::{MIN_UPWARD, OpenEdge, centroid, corners_of, directed_edges, groups_of, upward};
use crate::contact::Point;
use crate::stable::{HashMap, HashSet};
use crate::tin::orient;

/// How far apart, in game units, the edges of the paths on both sides of a
/// step may lie. The paths keep a character's half width (24) from the rim
/// on both sides and their outlines are straightened by up to 32 units, so
/// this is far more than the gap between the two things themselves, which
/// [`CRACK`] bounds.
pub(super) const REACH: f64 = 160.0;

/// The widest stretch of a step, in game units, with nothing to stand on:
/// the water between a pier and a hull. About a character's width, which is
/// what a character crosses without falling in.
pub(super) const CRACK: f64 = 48.0;

/// How far apart, in game units, a step is tried for something to stand on.
const TRIED_EVERY: f64 = 8.0;

/// How far under a step, in game units, what a character stands on may lie.
pub(super) const UNDERFOOT: f64 = 48.0;

/// How high over a step, in game units, something solid still stands in a
/// character's body: lower than a step ([`STEP`]) it is stepped onto.
pub(super) const BODY: f64 = 120.0;

/// How far apart in height, in game units, the two ends of a step may lie:
/// what a character climbs.
pub(super) const STEP: f64 = 44.0;

/// The longest edge, in game units, laid across a gap where an edge of the
/// paths that stay is taken whole: it need not end where the stretch's edge
/// does, but a long thin triangle along a rim is no step.
const SKEW: f64 = 240.0;

/// The narrowest step, in game units along the edges: half a character.
const LEAST_WIDTH: f64 = 24.0;

/// A step this wide, in game units, is as good as any wider one.
const WIDE: f64 = 128.0;

/// A cut nearer than this, in game units, to an end of an edge is made at
/// that end: no sliver is left beside the step.
const SNAP: f64 = 16.0;

/// The least area, in square game units, of a stretch that joins nothing
/// and is kept for itself: eight square metres. The top of a crate or a
/// cart that was moved is no place to walk about on.
pub(super) const ISLAND_AREA: f64 = 39_200.0;

/// The least area, in square game units, of a triangle laid across a gap.
const LEAST_AREA: f64 = 48.0;

/// How far over or under a stretch, in game units, a place characters go to
/// still stands on it.
const ON_IT: f64 = 96.0;

/// How many steps are laid onto one stretch at most.
const MOST_STEPS: usize = 3;

/// How far apart, in game units, two steps onto one stretch lie at least.
const STEPS_APART: f64 = 256.0;

/// What the laying is told about what the patch brings into a place.
pub(super) struct Brought<'a> {
    /// Whether something the patch brings (an object that stands after it
    /// where it did not stand before) carries a point.
    pub(super) carries: &'a dyn Fn(Point) -> bool,
    /// Whether a wall or a fence runs through a triangle at a character's
    /// knee or chest.
    pub(super) blocked: &'a dyn Fn([Point; 3]) -> bool,
    /// Whether there is something to stand on at a point: a solid's face or
    /// the land, from [`UNDERFOOT`] under it to a step over it.
    pub(super) supported: &'a dyn Fn(Point) -> bool,
    /// Whether something solid lies in a character's body over a point: a
    /// face more than a step and less than [`BODY`] over it.
    pub(super) in_body: &'a dyn Fn(Point) -> bool,
}

/// Where the caller keeps the corners of the new triangles by their spot, so
/// that two triangles that meet get the same corner. A step that is tried
/// asks for corners and, where it is given up, gives them back.
pub(super) trait Spots {
    /// The number of the corner at `at`, added to `corners` where there is
    /// none there yet.
    fn corner_at(&mut self, at: Point, corners: &mut Vec<Point>) -> usize;

    /// Takes the corners from number `length` on out of `corners` and
    /// forgets them: they were added for a step that was not laid, and no
    /// triangle names them.
    fn forget_from(&mut self, length: usize, corners: &mut Vec<Point>);
}

/// What [`step_across`] found.
#[derive(Debug, Default)]
pub(super) struct Stepped {
    /// One triangle (its place among the triangles) of every stretch that
    /// is kept though it may join nothing.
    pub(super) kept: Vec<usize>,
    /// How many steps were laid.
    pub(super) steps: usize,
}

/// An edge a step may end at: of new triangles that join the paths around,
/// or an open edge of the paths that stay.
#[derive(Clone, Copy)]
struct Target {
    /// Its ends as the triangle it belongs to runs along it.
    from: Point,
    to: Point,
    /// The corners, for a new triangle's edge; the open edge otherwise.
    of: Of,
}

#[derive(Clone, Copy)]
enum Of {
    New(usize, usize),
    Old(usize),
}

/// One way to lay a step: an edge of the stretch and the edge it faces.
struct Candidate {
    /// The less the better.
    score: f64,
    /// The stretch's edge, as its triangle runs along it.
    edge: (usize, usize),
    target: usize,
    /// The four corners of the step.
    step: Step,
}

/// The corners of a step: `a` to `b` on the stretch's edge (as its triangle
/// runs along it), `c` to `d` on the edge it faces (as that edge's triangle
/// runs along it). `d` lies across from `a`, `c` across from `b`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    a: Point,
    b: Point,
    c: Point,
    d: Point,
}

impl Step {
    /// The two triangles of the step, turned as paths are.
    fn triangles(&self) -> [[Point; 3]; 2] {
        [[self.b, self.a, self.d], [self.d, self.c, self.b]]
    }
}

/// Looks at the stretches of `triangles` (over `corners`) that join none of
/// the open edges `side_map` and lie on what the patch brings: keeps those
/// worth keeping and lays the steps onto them as new triangles at the end of
/// `triangles`. `sides` are all open edges of the paths that stay near, with
/// those the new triangles lie beside in `side_map`; an open edge a step ends
/// at is added to it, and its ends to `corners` (through `spots`). A step
/// that is given up leaves nothing: no cut, no join and no corner.
/// `still` are the triangles of the paths that stay: no step is laid over
/// one of them, nor over a new triangle.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn step_across<'a>(
    corners: &mut Vec<Point>,
    triangles: &mut Vec<[usize; 3]>,
    side_map: &mut HashMap<(usize, usize), &'a OpenEdge>,
    sides: &'a [OpenEdge],
    still: &[[Point; 3]],
    place: &Place,
    doors: &[PlacedDestination],
    brought: &Brought<'_>,
    spots: &mut dyn Spots,
) -> Stepped {
    let mut stepped = Stepped::default();
    let groups = groups_of(triangles);
    let joined: Vec<bool> = groups
        .iter()
        .map(|members| super::joins_a_side(triangles, members, side_map))
        .collect();
    if joined.iter().all(|joined| *joined) {
        return stepped;
    }
    // Every new triangle by its corners, as the search sees them.
    let shapes: Vec<Option<[Point; 3]>> = triangles
        .iter()
        .map(|triangle| corners_of(corners, triangle))
        .collect();
    let shape_of = |number: usize| shapes.get(number).copied().flatten();
    // Which directed edges the new triangles have: an edge whose reverse is
    // not among them, and that lies beside no open edge, ends its stretch.
    let mut has_edge: HashSet<(usize, usize)> = HashSet::default();
    for triangle in triangles.iter() {
        for edge in directed_edges(triangle) {
            has_edge.insert(edge);
        }
    }
    let ends_of = |members: &[usize]| -> Vec<((usize, usize), Point, Point)> {
        let mut found = Vec::new();
        for member in members {
            let Some(triangle) = triangles.get(*member) else {
                continue;
            };
            for edge in directed_edges(triangle) {
                if has_edge.contains(&(edge.1, edge.0)) || side_map.contains_key(&edge) {
                    continue;
                }
                if let (Some(from), Some(to)) = (corners.get(edge.0), corners.get(edge.1)) {
                    found.push((edge, *from, *to));
                }
            }
        }
        found
    };
    // The stretches kept: on what the patch brings, and large enough or with
    // a place characters go to on it.
    let mut islands: Vec<usize> = Vec::new();
    for (number, members) in groups.iter().enumerate() {
        if joined.get(number).copied().unwrap_or(true) {
            continue;
        }
        let (mut area, mut carried) = (0.0, 0.0);
        let mut own: Vec<[Point; 3]> = Vec::new();
        for shape in members.iter().filter_map(|member| shape_of(*member)) {
            let size = orient(shape[0], shape[1], shape[2]).abs() / 2.0;
            area += size;
            if (brought.carries)(centroid(&shape)) {
                carried += size;
            }
            own.push(shape);
        }
        if area <= 0.0 || carried * 2.0 < area {
            continue;
        }
        let used = || {
            doors
                .iter()
                .filter(|door| &door.place == place)
                .any(|door| {
                    let at = door.position.map(f64::from);
                    own.iter().any(|shape| {
                        inside(shape, at)
                            && super::height_in(shape[0], shape[1], shape[2], at)
                                .is_some_and(|height| (height - at[2]).abs() <= ON_IT)
                    })
                })
        };
        if area < ISLAND_AREA && !used() {
            continue;
        }
        islands.push(number);
        if let Some(first) = members.first() {
            stepped.kept.push(*first);
        }
    }
    if islands.is_empty() {
        return stepped;
    }
    // Where a step may end: the open ends of the stretches that join, and
    // the open edges of the paths that stay which no new triangle lies beside.
    let mut targets: Vec<Target> = Vec::new();
    for (number, members) in groups.iter().enumerate() {
        if joined.get(number).copied().unwrap_or(false) {
            targets.extend(ends_of(members).into_iter().map(|(edge, from, to)| Target {
                from,
                to,
                of: Of::New(edge.0, edge.1),
            }));
        }
    }
    let beside: HashSet<(usize, u32, usize)> = side_map
        .iter()
        .filter(|(edge, _)| has_edge.contains(*edge))
        .map(|(_, side)| (side.navmesh, side.triangle, side.edge))
        .collect();
    for (number, side) in sides.iter().enumerate() {
        if !beside.contains(&(side.navmesh, side.triangle, side.edge)) {
            // A new triangle runs along an open edge from its `from` to its
            // `to`; the triangle of the paths that owns it runs the other way.
            targets.push(Target {
                from: side.to,
                to: side.from,
                of: Of::Old(number),
            });
        }
    }
    // The ways to step onto each stretch, the best first.
    let mut plans: Vec<Vec<Candidate>> = Vec::new();
    for island in &islands {
        let mut candidates: Vec<Candidate> = Vec::new();
        let ends = groups
            .get(*island)
            .map_or_default(|members| ends_of(members));
        for (edge, a, b) in ends {
            for (number, target) in targets.iter().enumerate() {
                let cut = matches!(target.of, Of::New(..));
                if let Some((score, step)) = facing(a, b, target.from, target.to, cut) {
                    candidates.push(Candidate {
                        score,
                        edge,
                        target: number,
                        step,
                    });
                }
            }
        }
        candidates.sort_by(|one, other| {
            one.score
                .total_cmp(&other.score)
                .then(one.edge.cmp(&other.edge))
                .then(one.target.cmp(&other.target))
        });
        plans.push(candidates);
    }
    let mut laid: Vec<[Point; 3]> = Vec::new();
    let mut taken_targets: BTreeSet<usize> = BTreeSet::new();
    for candidates in plans {
        let mut steps: Vec<Point> = Vec::new();
        let mut taken_edges: BTreeSet<(usize, usize)> = BTreeSet::new();
        for candidate in candidates {
            if steps.len() >= MOST_STEPS {
                break;
            }
            if taken_edges.contains(&candidate.edge) || taken_targets.contains(&candidate.target) {
                continue;
            }
            let Some(target) = targets.get(candidate.target) else {
                continue;
            };
            // Only where there is something to stand on all the way but for
            // a crack: a hull curves away from the pier it lies beside.
            let cut = matches!(target.of, Of::New(..));
            let Some(step) = narrowed(&candidate.step, brought, cut) else {
                continue;
            };
            let pair = step.triangles();
            let middle = centroid(&[step.a, step.b, step.c, step.d]);
            if steps
                .iter()
                .any(|other| (other[0] - middle[0]).hypot(other[1] - middle[1]) < STEPS_APART)
            {
                continue;
            }
            if pair.iter().any(|shape| (brought.blocked)(*shape)) {
                continue;
            }
            // Nothing of the paths lies there already: not the triangles that
            // stay, not a new one, not a step laid before.
            let covered = |shape: &[Point; 3]| {
                still
                    .iter()
                    .chain(&laid)
                    .chain(shapes.iter().flatten())
                    .any(|other| lies_over(shape, other))
            };
            if pair.iter().any(covered) {
                continue;
            }
            // The corners of the step among the corners; an edge of new
            // triangles is cut where the step begins and ends. A way that is
            // given up after a cut takes the cut back with the corners it
            // added, and an open edge is joined only once the step is laid:
            // nothing is left of a step that was not.
            let mut tried = Tried::of(triangles, corners);
            let Some((a, b)) = cut_edge(
                triangles,
                corners,
                spots,
                candidate.edge,
                (step.a, step.b),
                &mut tried,
            ) else {
                tried.take_back(triangles, corners, spots);
                continue;
            };
            let ends = match target.of {
                Of::New(from, to) => cut_edge(
                    triangles,
                    corners,
                    spots,
                    (from, to),
                    (step.c, step.d),
                    &mut tried,
                )
                .map(|ends| (ends, None)),
                Of::Old(number) => sides.get(number).and_then(|side| {
                    let (to, from) = (
                        spots.corner_at(side.to, corners),
                        spots.corner_at(side.from, corners),
                    );
                    (to != from).then_some(((to, from), Some(((from, to), side))))
                }),
            };
            let Some(((c, d), join)) = ends else {
                tried.take_back(triangles, corners, spots);
                continue;
            };
            if [a, b].contains(&c) || [a, b].contains(&d) {
                tried.take_back(triangles, corners, spots);
                continue;
            }
            if let Some((edge, side)) = join {
                side_map.insert(edge, side);
            }
            triangles.push([b, a, d]);
            triangles.push([d, c, b]);
            laid.extend(pair);
            taken_edges.insert(candidate.edge);
            taken_targets.insert(candidate.target);
            steps.push(middle);
            stepped.steps += 1;
        }
    }
    stepped
}

/// Cuts the triangle of `triangles` that runs along `edge` (from its first
/// corner to its second) so that the stretch from `from` to `to` of that
/// edge is an edge of its own, and gives the corners of that stretch. Where
/// `from` and `to` are the ends of the edge nothing is cut. `None` where no
/// triangle has the edge or the cut would leave a triangle without area.
/// What it changes is noted in `tried`, to take it back.
fn cut_edge(
    triangles: &mut Vec<[usize; 3]>,
    corners: &mut Vec<Point>,
    spots: &mut dyn Spots,
    edge: (usize, usize),
    (from, to): (Point, Point),
    tried: &mut Tried,
) -> Option<(usize, usize)> {
    let (start, end) = (*corners.get(edge.0)?, *corners.get(edge.1)?);
    let same = |one: Point, other: Point| (one[0] - other[0]).hypot(one[1] - other[1]) < 0.5;
    let first = if same(from, start) {
        edge.0
    } else {
        spots.corner_at(from, corners)
    };
    let second = if same(to, end) {
        edge.1
    } else {
        spots.corner_at(to, corners)
    };
    if first == second {
        return None;
    }
    if first == edge.0 && second == edge.1 {
        return Some((first, second));
    }
    let (number, third) = triangles
        .iter()
        .enumerate()
        .find_map(|(number, triangle)| {
            let [x, y, z] = *triangle;
            [(x, y, z), (y, z, x), (z, x, y)]
                .into_iter()
                .find(|(u, v, _)| (*u, *v) == edge)
                .map(|(_, _, w)| (number, w))
        })?;
    if [first, second].contains(&third) {
        return None;
    }
    let mut chain = vec![edge.0];
    for corner in [first, second, edge.1] {
        if chain.last() != Some(&corner) {
            chain.push(corner);
        }
    }
    let mut pieces = chain
        .iter()
        .zip(chain.iter().skip(1))
        .map(|(u, v)| [*u, *v, third]);
    let (place, piece) = (triangles.get_mut(number)?, pieces.next()?);
    tried.replaced.push((number, *place));
    *place = piece;
    triangles.extend(pieces);
    Some((first, second))
}

/// What laying one step has changed among the triangles and corners so far:
/// a step that is given up half way takes it back, so that no cut and no
/// corner is left of it.
struct Tried {
    /// How many triangles there were before.
    length: usize,
    /// How many corners there were before.
    corners: usize,
    /// The triangles that were cut, with what each was, in the order cut.
    replaced: Vec<(usize, [usize; 3])>,
}

impl Tried {
    fn of(triangles: &[[usize; 3]], corners: &[Point]) -> Self {
        Self {
            length: triangles.len(),
            corners: corners.len(),
            replaced: Vec::new(),
        }
    }

    /// Puts `triangles` back as they were, and takes the corners added since
    /// out of `corners` and `spots`: after the triangles are back, none of
    /// them names one.
    fn take_back(
        self,
        triangles: &mut Vec<[usize; 3]>,
        corners: &mut Vec<Point>,
        spots: &mut dyn Spots,
    ) {
        for (number, was) in self.replaced.into_iter().rev() {
            if let Some(place) = triangles.get_mut(number) {
                *place = was;
            }
        }
        triangles.truncate(self.length);
        spots.forget_from(self.corners, corners);
    }
}

/// A point between `from` and `to`, `share` of the way.
fn between(from: Point, to: Point, share: f64) -> Point {
    [0, 1, 2].map(|axis| {
        let (start, end) = (
            from.get(axis).copied().unwrap_or_default(),
            to.get(axis).copied().unwrap_or_default(),
        );
        start + (end - start) * share
    })
}

/// How far along the way from `a` to `b` `point` lies, seen from above: 0 at
/// `a`, 1 at `b`, not kept between them.
fn along(point: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    if length < 1e-12 {
        0.0
    } else {
        ((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length
    }
}

/// The step between the edge from `a` to `b` of a stretch and the edge from
/// `c` to `d` of other paths (each as its own triangle runs along it), where
/// they face each other, and how good it is (the less the better): the part
/// of the first edge that lies across from the second, and, where the second
/// may be cut (`cut`), the part of it across from that; else the whole
/// second edge. The two triangles over the gap turn the way paths do, are no
/// slivers and no steeper than paths are laid; the ends lie within reach of
/// the other edge and a step apart in height; the step is at least half a
/// character wide.
fn facing(a: Point, b: Point, c: Point, d: Point, cut: bool) -> Option<(f64, Step)> {
    let flat = |one: Point, other: Point| (one[0] - other[0]).hypot(one[1] - other[1]);
    let own = flat(a, b);
    if own < LEAST_WIDTH || flat(c, d) < LEAST_WIDTH {
        return None;
    }
    // Snapped to the ends of an edge where a cut would lie close to one.
    let snapped = |share: f64, length: f64| {
        if share * length < SNAP {
            0.0
        } else if (1.0 - share) * length < SNAP {
            1.0
        } else {
            share
        }
    };
    // `d` lies across from `a`, `c` across from `b`.
    let low = snapped(along(d, a, b).clamp(0.0, 1.0), own);
    let high = snapped(along(c, a, b).clamp(0.0, 1.0), own);
    if high <= low {
        return None;
    }
    let (near, far) = (between(a, b, low), between(a, b, high));
    let (across_far, across_near) = if cut {
        let length = flat(c, d);
        let from = snapped(along(far, c, d).clamp(0.0, 1.0), length);
        let to = snapped(along(near, c, d).clamp(0.0, 1.0), length);
        if to <= from {
            return None;
        }
        (between(c, d, from), between(c, d, to))
    } else {
        (c, d)
    };
    let step = Step {
        a: near,
        b: far,
        c: across_far,
        d: across_near,
    };
    for shape in step.triangles() {
        if orient(shape[0], shape[1], shape[2]) / 2.0 < LEAST_AREA || upward(shape) < MIN_UPWARD {
            return None;
        }
    }
    let width = flat(step.a, step.b).min(flat(step.c, step.d));
    if width < LEAST_WIDTH {
        return None;
    }
    if (step.a[2] - step.d[2]).abs() > STEP || (step.b[2] - step.c[2]).abs() > STEP {
        return None;
    }
    if flat(step.a, step.d) > SKEW || flat(step.b, step.c) > SKEW {
        return None;
    }
    let one_end = from_segment(step.a, step.c, step.d).min(from_segment(step.d, step.a, step.b));
    let other_end = from_segment(step.b, step.c, step.d).min(from_segment(step.c, step.a, step.b));
    let gap = one_end.max(other_end);
    (gap <= REACH).then_some((gap - width.min(WIDE) / 4.0, step))
}

/// Whether a character crosses from `from` to `to`, tried every
/// [`TRIED_EVERY`] units: nothing solid in the body anywhere, and something
/// to stand on all the way but for a crack ([`CRACK`]).
fn crossed(from: Point, to: Point, brought: &Brought<'_>) -> bool {
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    let mut open = 0.0;
    let mut along = TRIED_EVERY;
    while along < length {
        let point = between(from, to, along / length);
        if (brought.in_body)(point) {
            return false;
        }
        if (brought.supported)(point) {
            open = 0.0;
        } else {
            open += TRIED_EVERY;
            if open > CRACK {
                return false;
            }
        }
        along += TRIED_EVERY;
    }
    true
}

/// The widest part of `step` a character can cross: the ways across it are
/// tried side by side every [`TRIED_EVERY`] units, and the longest run of
/// those a character crosses ([`crossed`]) is the step. `None` where that
/// run is narrower than half a character, or, where the far edge may not be
/// cut (`cut` is false), where it is not the whole step.
fn narrowed(step: &Step, brought: &Brought<'_>, cut: bool) -> Option<Step> {
    let flat = |one: Point, other: Point| (one[0] - other[0]).hypot(one[1] - other[1]);
    let width = flat(step.a, step.b).max(flat(step.c, step.d));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ways = ((width / TRIED_EVERY).ceil().clamp(1.0, 4096.0) as usize).max(1);
    #[allow(clippy::cast_precision_loss)]
    let share = |way: usize| way as f64 / ways as f64;
    let crossed = |way: usize| {
        let from = between(step.a, step.b, share(way));
        let to = between(step.d, step.c, share(way));
        crossed(from, to, brought)
    };
    // The longest run of ways that can be crossed.
    let (mut best, mut start): (Option<(usize, usize)>, Option<usize>) = (None, None);
    for way in 0..=ways {
        if crossed(way) {
            let first = *start.get_or_insert(way);
            if best.is_none_or(|(from, to)| way - first > to - from) {
                best = Some((first, way));
            }
        } else {
            start = None;
        }
    }
    let (first, last) = best?;
    if first == 0 && last == ways {
        return Some(*step);
    }
    if !cut {
        return None;
    }
    let part = Step {
        a: between(step.a, step.b, share(first)),
        b: between(step.a, step.b, share(last)),
        c: between(step.d, step.c, share(last)),
        d: between(step.d, step.c, share(first)),
    };
    (flat(part.a, part.b).min(flat(part.c, part.d)) >= LEAST_WIDTH).then_some(part)
}

/// How far `point` lies from the segment from `a` to `b`, seen from above.
fn from_segment(point: Point, a: Point, b: Point) -> f64 {
    let share = along(point, a, b).clamp(0.0, 1.0);
    (point[0] - (a[0] + (b[0] - a[0]) * share)).hypot(point[1] - (a[1] + (b[1] - a[1]) * share))
}

/// Whether `point` lies in the triangle `shape` seen from above.
fn inside(shape: &[Point; 3], point: Point) -> bool {
    let [a, b, c] = *shape;
    let total = orient(a, b, c);
    if total.abs() < 1e-9 {
        return false;
    }
    let first = orient(b, c, point) / total;
    let second = orient(c, a, point) / total;
    first >= -1e-9 && second >= -1e-9 && 1.0 - first - second >= -1e-9
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_edges_a_stride_apart_face_each_other() {
        // A deck south of a gap of 56 units, a pier north of it.
        let (a, b) = ([100.0, 0.0, 10.0], [0.0, 0.0, 10.0]);
        let (c, d) = ([0.0, 56.0, 0.0], [100.0, 56.0, 0.0]);
        let (_, step) = facing(a, b, c, d, true).unwrap();
        assert_eq!(step, Step { a, b, c, d });
    }

    #[test]
    fn edges_too_far_apart_too_high_or_back_to_back_do_not() {
        let (a, b) = ([100.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        for cut in [true, false] {
            // Out of reach.
            assert!(facing(a, b, [0.0, 200.0, 0.0], [100.0, 200.0, 0.0], cut).is_none());
            // Higher than a step.
            assert!(facing(a, b, [0.0, 56.0, 60.0], [100.0, 56.0, 60.0], cut).is_none());
            // Behind the deck's edge, on the deck's own side.
            assert!(facing(a, b, [0.0, -56.0, 0.0], [100.0, -56.0, 0.0], cut).is_none());
            // Turned the same way: its open side looks away.
            assert!(facing(a, b, [100.0, 56.0, 0.0], [0.0, 56.0, 0.0], cut).is_none());
            // Beside each other along one line, not face to face.
            assert!(facing(a, b, [200.0, 56.0, 0.0], [300.0, 56.0, 0.0], cut).is_none());
        }
    }

    fn close(one: Point, other: Point) -> bool {
        one.iter().zip(other).all(|(a, b)| (a - b).abs() < 1e-6)
    }

    #[test]
    fn only_the_part_face_to_face_is_the_step() {
        // A long rim, a short pier end across from its middle.
        let (a, b) = ([700.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let (c, d) = ([320.0, 50.0, 0.0], [380.0, 50.0, 0.0]);
        let (_, step) = facing(a, b, c, d, true).unwrap();
        assert!(close(step.a, [380.0, 0.0, 0.0]), "{step:?}");
        assert!(close(step.b, [320.0, 0.0, 0.0]), "{step:?}");
        assert_eq!((step.c, step.d), (c, d));
        // The other way round: the long edge is the one cut.
        let (_, step) = facing(c, d, a, b, true).unwrap();
        assert_eq!((step.a, step.b), (c, d));
        assert!(close(step.c, [380.0, 0.0, 0.0]), "{step:?}");
        assert!(close(step.d, [320.0, 0.0, 0.0]), "{step:?}");
        // An edge of the paths that stay is never cut: a long one whose ends
        // lie far along the rim is no step.
        assert!(facing(c, d, a, b, false).is_none());
    }

    #[test]
    fn a_wider_step_is_better_than_a_narrower_gap() {
        let (a, b) = ([100.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let (wide, _) = facing(a, b, [0.0, 56.0, 0.0], [100.0, 56.0, 0.0], true).unwrap();
        let (narrow, _) = facing(a, b, [40.0, 50.0, 0.0], [70.0, 50.0, 0.0], true).unwrap();
        assert!(wide < narrow);
    }

    #[test]
    fn a_step_is_only_as_good_as_what_lies_under_it() {
        // A deck south of 0, a pier north of 100: the paths end 24 short of
        // both rims, and the water between the rims is `water` wide.
        let step = |water: f64| Step {
            a: [100.0, -24.0, 0.0],
            b: [0.0, -24.0, 0.0],
            c: [0.0, water + 24.0, 0.0],
            d: [100.0, water + 24.0, 0.0],
        };
        let over = |water: f64| {
            let ground = move |point: Point| point[1] <= 0.0 || point[1] >= water;
            narrowed(&step(water), &world(&ground, &|_| false), true)
        };
        assert_eq!(over(24.0), Some(step(24.0)));
        assert_eq!(over(40.0), Some(step(40.0)));
        assert_eq!(over(80.0), None);
        // Nothing under any of it.
        assert_eq!(
            narrowed(&step(24.0), &world(&|_| false, &|_| false), true),
            None
        );
        // A rail along the pier's rim, at a character's chest.
        let rail = |point: Point| (20.0..28.0).contains(&point[1]);
        assert_eq!(narrowed(&step(24.0), &world(&|_| true, &rail), true), None);
    }

    /// What a step is tried against: `ground` to stand on, `solid` in the body.
    fn world<'a>(
        ground: &'a dyn Fn(Point) -> bool,
        solid: &'a dyn Fn(Point) -> bool,
    ) -> Brought<'a> {
        Brought {
            carries: &|_| true,
            blocked: &|_| false,
            supported: ground,
            in_body: solid,
        }
    }

    #[test]
    fn a_step_is_narrowed_to_where_a_character_can_cross() {
        // The rim of the deck runs away from the pier: at 0 east the water
        // is 24 wide, and it widens by a unit for every two units east.
        let step = Step {
            a: [200.0, -24.0, 0.0],
            b: [0.0, -24.0, 0.0],
            c: [0.0, 148.0, 0.0],
            d: [200.0, 148.0, 0.0],
        };
        let ground = |point: Point| point[1] <= 0.0 || point[1] >= 24.0 + point[0] / 2.0;
        let part = narrowed(&step, &world(&ground, &|_| false), true).unwrap();
        assert_eq!(part.b, step.b, "from the near end");
        assert_eq!(part.c, step.c);
        assert!(
            part.a[0] > 24.0 && part.a[0] < 80.0,
            "to where it gets too wide: {part:?}"
        );
        assert!(close(part.d, [part.a[0], 148.0, 0.0]));
        // An edge that may not be cut is crossed whole or not at all.
        assert_eq!(narrowed(&step, &world(&ground, &|_| false), false), None);
    }

    /// Corners kept as a plain list: every corner asked for is a new one.
    struct Plain;

    impl Spots for Plain {
        fn corner_at(&mut self, at: Point, corners: &mut Vec<Point>) -> usize {
            corners.push(at);
            corners.len() - 1
        }

        fn forget_from(&mut self, length: usize, corners: &mut Vec<Point>) {
            corners.truncate(length);
        }
    }

    /// As [`Plain`], but every corner north of 25 is one and the same: the
    /// two ends of the pier's edge of [`deck_and_pier`] come out as one
    /// corner, so a step onto it cannot be laid.
    struct OnePier(Option<usize>);

    impl Spots for OnePier {
        fn corner_at(&mut self, at: Point, corners: &mut Vec<Point>) -> usize {
            if at[1] > 25.0
                && let Some(known) = self.0
            {
                return known;
            }
            corners.push(at);
            if at[1] > 25.0 {
                self.0 = Some(corners.len() - 1);
            }
            corners.len() - 1
        }

        fn forget_from(&mut self, length: usize, corners: &mut Vec<Point>) {
            corners.truncate(length);
            if self.0.is_some_and(|known| known >= length) {
                self.0 = None;
            }
        }
    }

    #[test]
    fn an_edge_is_cut_where_the_step_begins_and_ends() {
        let mut corners: Vec<Point> = vec![[0.0, 0.0, 0.0], [300.0, 0.0, 0.0], [0.0, 300.0, 0.0]];
        let mut triangles = vec![[0, 1, 2]];
        let found = cut_edge(
            &mut triangles,
            &mut corners,
            &mut Plain,
            (0, 1),
            ([100.0, 0.0, 0.0], [200.0, 0.0, 0.0]),
            &mut Tried::of(&[], &[]),
        );
        assert_eq!(found, Some((3, 4)));
        assert_eq!(triangles, vec![[0, 3, 2], [3, 4, 2], [4, 1, 2]]);
        // The whole edge: nothing is cut.
        let mut whole = vec![[0, 1, 2]];
        let found = cut_edge(
            &mut whole,
            &mut corners,
            &mut Plain,
            (0, 1),
            ([0.0, 0.0, 0.0], [300.0, 0.0, 0.0]),
            &mut Tried::of(&[], &[]),
        );
        assert_eq!(found, Some((0, 1)));
        assert_eq!(whole, vec![[0, 1, 2]]);
    }

    #[test]
    fn a_cut_that_is_taken_back_leaves_the_triangles_and_corners_as_they_were() {
        let mut corners: Vec<Point> = vec![[0.0, 0.0, 0.0], [300.0, 0.0, 0.0], [0.0, 300.0, 0.0]];
        let corners_before = corners.clone();
        let before = vec![[0, 1, 2]];
        let mut triangles = before.clone();
        let mut tried = Tried::of(&triangles, &corners);
        // Two cuts, the second in a piece the first one made.
        let first = cut_edge(
            &mut triangles,
            &mut corners,
            &mut Plain,
            (0, 1),
            ([100.0, 0.0, 0.0], [200.0, 0.0, 0.0]),
            &mut tried,
        );
        assert_eq!(first, Some((3, 4)));
        let second = cut_edge(
            &mut triangles,
            &mut corners,
            &mut Plain,
            (3, 4),
            ([120.0, 0.0, 0.0], [180.0, 0.0, 0.0]),
            &mut tried,
        );
        assert_eq!(second, Some((5, 6)));
        assert_eq!(triangles.len(), 5);
        assert_eq!(corners.len(), 7);
        tried.take_back(&mut triangles, &mut corners, &mut Plain);
        assert_eq!(triangles, before);
        // The four corners the two cuts added are gone with them.
        assert_eq!(corners, corners_before);
    }

    /// A deck of one large triangle whose north edge (700 long) faces the
    /// open edge of a pier end 60 wide, 50 units north of it.
    fn deck_and_pier() -> (Vec<Point>, Vec<[usize; 3]>, Vec<OpenEdge>) {
        let corners = vec![[700.0, 0.0, 0.0], [0.0, 0.0, 0.0], [350.0, -400.0, 0.0]];
        let sides = vec![OpenEdge {
            navmesh: 0,
            triangle: 0,
            edge: 0,
            from: [380.0, 50.0, 0.0],
            to: [320.0, 50.0, 0.0],
            from_vertex: 0,
            to_vertex: 1,
        }];
        (corners, vec![[0, 1, 2]], sides)
    }

    /// Lays the steps of [`deck_and_pier`] with `spots` and gives what is
    /// left: the triangles, the joined open edges, how many steps and how
    /// many corners.
    fn stepped_with(spots: &mut dyn Spots) -> (Vec<[usize; 3]>, usize, usize, usize) {
        let (mut corners, mut triangles, sides) = deck_and_pier();
        let mut side_map: HashMap<(usize, usize), &OpenEdge> = HashMap::default();
        let place = Place::Interior {
            cell: mallet_core::facts::RecordId::new("made-up.esp", 0x800),
        };
        let stepped = step_across(
            &mut corners,
            &mut triangles,
            &mut side_map,
            &sides,
            &[],
            &place,
            &[],
            &world(&|_| true, &|_| false),
            spots,
        );
        (triangles, side_map.len(), stepped.steps, corners.len())
    }

    #[test]
    fn a_step_onto_an_edge_of_the_paths_that_stay_is_laid_and_joined() {
        let (triangles, joined, steps, corners) = stepped_with(&mut Plain);
        assert_eq!(steps, 1);
        // The deck cut in three, and the two triangles of the step.
        assert_eq!(triangles.len(), 5);
        assert_eq!(joined, 1);
        // The deck's three corners, the two of the cut and the pier's two.
        assert_eq!(corners, 7);
    }

    #[test]
    fn a_step_that_is_given_up_leaves_no_cut_no_join_and_no_corner() {
        // The two ends of the pier's edge come out as one corner: the step
        // cannot be laid after the deck's edge was cut for it.
        let mut spots = OnePier(None);
        let (triangles, joined, steps, corners) = stepped_with(&mut spots);
        assert_eq!(steps, 0);
        assert_eq!(triangles, vec![[0, 1, 2]]);
        assert_eq!(joined, 0);
        // Neither the corners of the cut nor the pier's stay in the list.
        assert_eq!(corners, 3);
        assert_eq!(spots.0, None);
    }
}
