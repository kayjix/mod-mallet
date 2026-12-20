//! What the builders of paths make ([`Built`]) and what the scan of places
//! without paths still uses of the first builder (ADR 0118): the triangles
//! objects stand in, and the ground on them that no path covers.
//!
//! The builder of ADR 0118 itself (`build`: a heightfield of the models,
//! areas, a triangulation over them) was removed on 2026-12-18: nothing
//! called it any more since the generator of ADR 0119 (`generate`, `join`,
//! `relay`) lays paths where a cell has a mesh, and it knew nothing of the
//! water flag.

use std::collections::{BTreeSet, VecDeque};

use crate::stable::HashMap;

use super::{PathsRepair, centroid, on_a_path, upward};
use mallet_core::facts::navmeshes::NavmeshShape;

use crate::contact::Point;
use crate::geometry::mesh_vertex as vertex;
use crate::walkways::{HEADROOM, RAISED, Surface};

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

/// Heights in one column closer than this are one height.
const SAME_HEIGHT: f64 = 8.0;

/// A part of a model more than this below the land is underground: the
/// foot of a house, a rock's buried side.
const UNDERGROUND: f64 = 16.0;

/// What building paths makes of the meshes in one place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Built {
    /// The meshes as they change: triangles taken out and laid, as for a
    /// repair over hidden objects.
    pub repair: PathsRepair,
    /// How many columns of the heightfield characters could stand in (0: the
    /// generator has no columns to count).
    pub columns: usize,
    /// Whether the place was too large to look at, or a stretch of its ground
    /// could not be made into triangles: nothing was changed.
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
    /// How many of the triangles cut for lying in the region were given back
    /// because nothing new lies over them and the patch does not block them.
    pub given_back: u32,
    /// The cut triangles that were given back and stay (mesh of
    /// `NearHidden::navmeshes`, number): the old paths the new ones lean on.
    pub restored: BTreeSet<(usize, u32)>,
    /// How many milliseconds the overlap rule took (joining open edges and
    /// settling given-back triangles under new ones); a measure for probes.
    pub overlap_millis: u32,
    /// How many steps were laid from the paths around onto a stretch of new
    /// paths that lies on what the patch moved (see `step_across`).
    pub steps_across: u32,
    /// Corners where new paths met the paths around them only at the corner,
    /// and what was done about them (see `joints`).
    pub joints: super::Joints,
    /// Where the time of the build went, per stage; a measure for probes and
    /// the debug log.
    pub timings: super::Timings,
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

/// How far apart the points are where the scan looks for ground on an
/// object without paths, in game units.
const GROUND_STEP: f64 = 64.0;

/// How much two neighbouring points of ground on an object may differ in
/// height and still join, [`GROUND_STEP`] apart: a stair.
const GROUND_CLIMB: f64 = 64.0;

/// The most points [`unpathed_ground`] looks at on one object: 200 by 200,
/// an object three cells wide. Nothing a mod places to walk on is larger.
const MOST_SAMPLES: i64 = 40_000;

/// How much ground on `surface` characters could walk on and no path of
/// `paths` covers, that they could get onto from the land or from those
/// paths, in square game units (ADR 0118): a deck, a platform, the floor
/// and stairs of a building without paths. Outside, only ground raised
/// above the land counts; the land beside the object is the cut's matter.
/// Looked at every [`GROUND_STEP`] units. `None` for an object too large to
/// look at (more than [`MOST_SAMPLES`] points): its ground was not measured,
/// which is not the same as having none.
pub(crate) fn unpathed_ground(
    surface: &Surface,
    paths: &[[Point; 3]],
    land: &dyn Fn(f64, f64) -> Option<f64>,
) -> Option<f64> {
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
    // The points looked at, not the spans between them: a wall no thicker
    // than one point is as many points as it is long.
    let across = (last.0 - first.0).saturating_add(1);
    let along = (last.1 - first.1).saturating_add(1);
    if across.saturating_mul(along) > MOST_SAMPLES {
        return None;
    }
    // Every height one could stand at on the object, by sample.
    let mut found: Vec<((i64, i64), f64, Option<f64>)> = Vec::new();
    let mut by_sample: HashMap<(i64, i64), Vec<usize>> = HashMap::default();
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
    Some(area)
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::objects::{Bounds, Place, PlacedObject};

    use super::*;
    use crate::walkways::Hidden;

    fn boxed(max: [i32; 3]) -> Surface {
        let object = PlacedObject {
            id: RecordId::new("Yard.esp", 0x800),
            plugin: "Yard.esp".to_owned(),
            base: RecordId::new("Yard.esp", 0x801),
            place: Place::Interior {
                cell: RecordId::new("Yard.esp", 0x700),
            },
            position: [0, 0, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        let bounds = Bounds {
            min: [0, 0, 0],
            max,
        };
        Surface::of(&Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        })
        .unwrap()
    }

    #[test]
    fn a_platform_is_measured() {
        let area = unpathed_ground(&boxed([512, 512, 32]), &[], &|_, _| None);
        assert!(area.is_some());
    }

    #[test]
    fn an_object_of_too_many_points_is_not_measured_however_thin() {
        // Wider than 200 by 200 points.
        let wide = boxed([64 * 250, 64 * 250, 32]);
        assert_eq!(unpathed_ground(&wide, &[], &|_, _| None), None);
        // One point thick and 50,000 long: its spans multiply to nothing,
        // its points do not.
        let thin = boxed([0, 64 * 50_000, 32]);
        assert_eq!(unpathed_ground(&thin, &[], &|_, _| None), None);
    }
}
