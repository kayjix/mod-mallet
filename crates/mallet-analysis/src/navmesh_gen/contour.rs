//! The third step: the outline of every region, traced along the edges of
//! its floors and simplified.
//!
//! The outline of a region is a loop of corners of columns (more than one
//! where the region has holes). Along a wall or a drop it is simplified
//! with Douglas and Peucker's rule; where it borders a region of the
//! next outside cell it keeps a corner every few columns, always the same
//! ones, so that the paths of both cells have the same corners along their
//! shared border and can be linked there.

use super::Settings;
use super::field::{DIRECTIONS, Floors};
use super::raster::Heightfield;

/// Corners kept along the border of two cells: one every this many
/// columns (counted from the world's origin).
const BORDER_EVERY: i64 = 4;

/// What lies beyond an edge of a region's outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// A wall, a drop's neighbour or some other thing in the way.
    Wall,
    /// A drop: nothing at the ground's height beyond it.
    Ledge,
    /// The region of the next cell, by its number minus one.
    Portal(usize),
}

/// One corner of an outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corner {
    /// The column corner, west to east.
    pub(crate) x: i64,
    /// The column corner, south to north.
    pub(crate) y: i64,
    /// The height unit of the ground at the corner.
    pub(crate) z: i32,
    /// What lies beyond the edge that leaves this corner for the next.
    pub(crate) beyond: Edge,
}

/// The loops of every region's outline, by region number minus one.
pub(crate) fn outlines(
    field: &Heightfield,
    floors: &Floors,
    settings: &Settings,
) -> Vec<Vec<Vec<Corner>>> {
    let mut visited = vec![0u8; floors.all.len()];
    let mut loops: Vec<Vec<Vec<Corner>>> = vec![Vec::new(); floors.regions.len()];
    let agent = whole(settings.agent_height / settings.height);
    let climb = whole(settings.climb / settings.height);
    let reach = i64::from(whole(settings.agent_radius / settings.cell)) + 2;
    let offset = field.column_origin().iter().sum::<i64>();
    for number in 0..floors.all.len() {
        let Ok(start) = u32::try_from(number) else {
            continue;
        };
        let Some(region) = floors.region_of(start) else {
            continue;
        };
        for side in 0..4 {
            let seen = visited.get(number).copied().unwrap_or(0xFF);
            if seen & (1 << side) != 0 || !edge_at(floors, start, side) {
                continue;
            }
            let Some(raw) = trace(floors, start, side, &mut visited) else {
                continue;
            };
            let lengths = raw.len();
            if lengths < 3 {
                continue;
            }
            let classify = |floor: u32, side: usize| {
                ledge_or_wall(field, floors, floor, side, agent, climb, reach)
            };
            let simple = simplify(floors, &raw, settings, offset, &classify);
            if simple.len() >= 3
                && let Some(slot) = loops.get_mut(region)
            {
                slot.push(simple);
            }
        }
    }
    loops
}

/// Whether the edge of `floor` on `side` ends the region: nothing to step
/// onto, or a floor of another region.
fn edge_at(floors: &Floors, floor: u32, side: usize) -> bool {
    match floors.beyond(floor, side) {
        None => true,
        Some(other) => floors.region_of(other) != floors.region_of(floor),
    }
}

/// A corner found while tracing, with the floor and side it was found at.
struct Raw {
    x: i64,
    y: i64,
    z: i32,
    floor: u32,
    side: usize,
}

/// Walks along the outline of the region of `start`, from its edge on
/// `side`, the region on the right hand.
fn trace(floors: &Floors, start: u32, side: usize, visited: &mut [u8]) -> Option<Vec<Raw>> {
    let mut found = Vec::new();
    let (mut floor, mut side_now) = (start, side);
    let limit = floors.all.len().saturating_mul(4).saturating_add(8);
    for _ in 0..limit {
        let here = floors.get(floor)?;
        if edge_at(floors, floor, side_now) {
            if let Some(mark) = usize::try_from(floor)
                .ok()
                .and_then(|number| visited.get_mut(number))
            {
                *mark |= 1 << side_now;
            }
            let (x, y) = match side_now {
                0 => (here.x, here.y + 1),
                1 => (here.x + 1, here.y + 1),
                2 => (here.x + 1, here.y),
                _ => (here.x, here.y),
            };
            found.push(Raw {
                x,
                y,
                z: corner_height(floors, floor, side_now),
                floor,
                side: side_now,
            });
            side_now = (side_now + 1) & 3;
        } else {
            floor = floors.beyond(floor, side_now)?;
            side_now = (side_now + 3) & 3;
        }
        if floor == start && side_now == side {
            return Some(found);
        }
    }
    None
}

/// The height of the ground at the corner that ends the edge of `floor`
/// on `side`: the highest of the floors around it.
fn corner_height(floors: &Floors, floor: u32, side: usize) -> i32 {
    let turned = (side + 1) & 3;
    let mut height = floors.get(floor).map_or(0, |floor| floor.floor);
    let mut take = |number: Option<u32>| {
        if let Some(found) = number.and_then(|number| floors.get(number)) {
            height = height.max(found.floor);
        }
    };
    let ahead = floors.beyond(floor, side);
    take(ahead);
    take(ahead.and_then(|ahead| floors.beyond(ahead, turned)));
    let beside = floors.beyond(floor, turned);
    take(beside);
    take(beside.and_then(|beside| floors.beyond(beside, side)));
    height
}

/// Whether the edge of `floor` on `side` ends at a drop or at something
/// in the way, looking on past the columns that erosion took away.
fn ledge_or_wall(
    field: &Heightfield,
    floors: &Floors,
    floor: u32,
    side: usize,
    agent: i32,
    climb: i32,
    reach: i64,
) -> Edge {
    let (Some(here), Some((dx, dy))) = (floors.get(floor), DIRECTIONS.get(side).copied()) else {
        return Edge::Wall;
    };
    for step in 1..=reach {
        let spans = field.spans(here.x + dx * step, here.y + dy * step);
        let blocked = spans
            .iter()
            .any(|span| span.min < here.floor + agent && span.max > here.floor + climb);
        if blocked {
            return Edge::Wall;
        }
        let ground = spans.iter().any(|span| span.max >= here.floor - climb);
        if !ground {
            return Edge::Ledge;
        }
    }
    Edge::Wall
}

/// The simplified outline of a traced loop.
fn simplify(
    floors: &Floors,
    raw: &[Raw],
    settings: &Settings,
    offset: i64,
    classify: &dyn Fn(u32, usize) -> Edge,
) -> Vec<Corner> {
    let count = raw.len();
    // What lies beyond the edge that ends at each corner.
    let beyond: Vec<Edge> = raw
        .iter()
        .map(|corner| match floors.beyond(corner.floor, corner.side) {
            Some(other) => floors.region_of(other).map_or(Edge::Wall, Edge::Portal),
            None => classify(corner.floor, corner.side),
        })
        .collect();
    let leaving = |index: usize| {
        beyond
            .get((index + 1) % count)
            .copied()
            .unwrap_or(Edge::Wall)
    };
    let mut kept: Vec<usize> = (0..count)
        .filter(|index| {
            let arriving = beyond.get(*index).copied().unwrap_or(Edge::Wall);
            arriving != leaving(*index)
        })
        .collect();
    if kept.is_empty() {
        let key = |index: &usize| {
            raw.get(*index)
                .map_or((i64::MAX, i64::MAX), |corner| (corner.x, corner.y))
        };
        let lowest = (0..count).min_by_key(key);
        let highest = (0..count).max_by_key(key);
        kept.extend(lowest);
        if highest != lowest {
            kept.extend(highest);
        }
        kept.sort_unstable();
    }
    // A small loop (an island a door stands on) is simplified the less, so that
    // it keeps its shape and does not shrink to nothing.
    let (mut low, mut high) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
    for corner in raw {
        low = (low.0.min(corner.x), low.1.min(corner.y));
        high = (high.0.max(corner.x), high.1.max(corner.y));
    }
    let extent = (high.0 - low.0).max(high.1 - low.1);
    let tolerance = settings.simplify.min(to_columns(extent) / 6.0);
    let mut chosen: Vec<usize> = Vec::new();
    for (position, first) in kept.iter().enumerate() {
        let Some(last) = kept.get((position + 1) % kept.len()) else {
            continue;
        };
        chosen.push(*first);
        let kind = leaving(*first);
        let mut between: Vec<usize> = Vec::new();
        let length = (last + count - first) % count;
        if length > 1 {
            let inner: Vec<usize> = (1..length).map(|step| (first + step) % count).collect();
            if matches!(kind, Edge::Portal(_)) {
                between.extend(inner.iter().copied().filter(|index| {
                    raw.get(*index)
                        .is_some_and(|corner| (corner.x + corner.y + offset) % BORDER_EVERY == 0)
                }));
            } else {
                let mut path = vec![*first];
                path.extend(inner);
                path.push(*last);
                between.extend(douglas(raw, &path, tolerance));
            }
        }
        chosen.extend(between);
    }
    let chosen = without_stairs(raw, &chosen, &|index| {
        let arriving = beyond.get(index).copied().unwrap_or(Edge::Wall);
        matches!(arriving, Edge::Portal(_)) || matches!(leaving(index), Edge::Portal(_))
    });
    chosen
        .iter()
        .filter_map(|index| {
            let corner = raw.get(*index)?;
            Some(Corner {
                x: corner.x,
                y: corner.y,
                z: corner.z,
                beyond: leaving(*index),
            })
        })
        .collect()
}

/// How far, in columns, a corner kept only because a wall becomes a drop
/// there (or a drop a wall) may lie from the line between its neighbours and
/// be left out. Every corner of a staircase of columns lies nearer than one
/// column to the line it climbs along; a post or a bend of two columns lies
/// farther and stays. One column was measured too: more slivers, the same
/// benchmark.
const STAIR: f64 = 1.5;

/// The corners `chosen` of a traced loop (in its order) without the stairs
/// of columns along a rim. A corner is kept wherever what lies beyond the
/// outline changes, and along the rim of a pier or the gunwale of a boat a
/// wall and a drop alternate from column to column: the outline kept a
/// corner at every column, and the net filled the staircase with fans of
/// slivers. Between the corners where a neighbouring region begins or ends
/// (`at_border`; they stay, as both sides share them), the corners within
/// [`STAIR`] columns of the line between their neighbours are left out, by
/// Douglas and Peucker's rule again, so nothing moves by more than that.
fn without_stairs(raw: &[Raw], chosen: &[usize], at_border: &dyn Fn(usize) -> bool) -> Vec<usize> {
    if chosen.len() < 4 {
        return chosen.to_vec();
    }
    let mut anchors: Vec<usize> = (0..chosen.len())
        .filter(|position| chosen.get(*position).is_some_and(|index| at_border(*index)))
        .collect();
    if anchors.is_empty() {
        // A loop with no neighbour: its two far ends stay, as when nothing
        // pins a corner.
        let key = |position: &usize| {
            chosen
                .get(*position)
                .and_then(|index| raw.get(*index))
                .map_or((i64::MAX, i64::MAX), |corner| (corner.x, corner.y))
        };
        anchors.extend((0..chosen.len()).min_by_key(key));
        let highest = (0..chosen.len()).max_by_key(key);
        if highest != anchors.first().copied() {
            anchors.extend(highest);
        }
        anchors.sort_unstable();
    }
    let mut kept: Vec<usize> = Vec::with_capacity(chosen.len());
    for (number, first) in anchors.iter().enumerate() {
        let Some(last) = anchors.get((number + 1) % anchors.len()) else {
            continue;
        };
        let length = (last + chosen.len() - first) % chosen.len();
        // One anchor alone: the whole loop from it back to itself.
        let length = if length == 0 && anchors.len() == 1 {
            chosen.len()
        } else {
            length
        };
        let path: Vec<usize> = (0..=length)
            .filter_map(|step| chosen.get((first + step) % chosen.len()).copied())
            .collect();
        if let Some(start) = path.first() {
            kept.push(*start);
        }
        kept.extend(douglas(raw, &path, STAIR));
    }
    // Never fewer than a triangle's corners.
    if kept.len() < 3 {
        return chosen.to_vec();
    }
    kept
}

/// Which of the inner points of `path` (the first and the last are its
/// ends) stay: those farther from the line between the ends than
/// `tolerance` columns, and so on for the stretches between those kept.
fn douglas(raw: &[Raw], path: &[usize], tolerance: f64) -> Vec<usize> {
    let mut keep = vec![false; path.len()];
    let mut stack = vec![(0usize, path.len().saturating_sub(1))];
    while let Some((from, to)) = stack.pop() {
        let (Some(&first), Some(&last)) = (path.get(from), path.get(to)) else {
            continue;
        };
        let (Some(a), Some(b)) = (raw.get(first), raw.get(last)) else {
            continue;
        };
        let mut worst: Option<(f64, usize)> = None;
        for position in from + 1..to {
            let Some(point) = path.get(position).and_then(|index| raw.get(*index)) else {
                continue;
            };
            let off = distance_to_segment((a.x, a.y), (b.x, b.y), (point.x, point.y));
            if worst.is_none_or(|(known, _)| off > known) {
                worst = Some((off, position));
            }
        }
        if let Some((off, position)) = worst
            && off > tolerance
        {
            if let Some(slot) = keep.get_mut(position) {
                *slot = true;
            }
            stack.push((from, position));
            stack.push((position, to));
        }
    }
    path.iter()
        .zip(keep)
        .filter_map(|(index, kept)| kept.then_some(*index))
        .collect()
}

#[allow(clippy::cast_precision_loss)]
fn to_columns(value: i64) -> f64 {
    value as f64
}

/// How far `point` lies from the segment from `a` to `b`, in columns.
#[allow(clippy::cast_precision_loss)]
fn distance_to_segment(a: (i64, i64), b: (i64, i64), point: (i64, i64)) -> f64 {
    let (ax, ay) = (a.0 as f64, a.1 as f64);
    let (bx, by) = (b.0 as f64, b.1 as f64);
    let (px, py) = (point.0 as f64, point.1 as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let share = if length < 1e-12 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / length).clamp(0.0, 1.0)
    };
    (px - (ax + dx * share)).hypot(py - (ay + dy * share))
}

#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i32 {
    value.ceil().clamp(0.0, f64::from(i32::MAX / 4)) as i32
}
