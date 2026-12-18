//! How well generated navigation meshes match the game's own: the
//! measurements behind the benchmark of `cargo xtask reference-places`.
//!
//! Both sets of meshes are laid on a grid of [`CELL`]-sized columns, each
//! holding the heights characters could stand at. From that and from the
//! edges that end the paths:
//!
//! - the **area ratio**: ground covered by the generated paths over ground
//!   covered by the game's;
//! - the **overlap**: columns both cover at about the same height
//!   ([`SAME_HEIGHT`]) over columns either covers;
//! - the **wall distance**: how far, on average, the edges that end the
//!   paths (walls, drops) lie from those of the other set, both ways;
//! - the **reach**: which doors and map markers stand on the largest
//!   connected part of the game's paths and stand on that of the generated
//!   paths too (a door on a small net of its own is cut off).
//!
//! The score puts overlap, wall distance and reach into one number from 0
//! to 100. Nothing here reads a file; the meshes are given.

use std::collections::{BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, PlacedDestination};
use mallet_core::navmesh_quality::{NavmeshQuality, ReachQuality};
use mallet_core::reach::DestinationKind;

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::reachability::{SpotReach, SpotState, reach_spots_in_main_net};

/// The side of a column of the grid, in game units.
pub const CELL: f64 = 32.0;

/// How much two heights in a column may differ and count as the same
/// ground: a step, as for the generator's own climb.
pub const SAME_HEIGHT: f64 = 40.0;

/// The mean distance between the walls of two sets of meshes at which the
/// wall part of the score is nothing, in game units: about two metres.
pub const WALL_FAR: f64 = 128.0;

/// How far from the edge of the window walls are looked at, in game
/// units: edges cut along the window are not walls.
const WALL_INSET: f64 = 2.0 * CELL;

/// Heights in one column this close are one height: a column on the edge
/// between two triangles.
const SAME_SPOT: f64 = 2.0;

/// The side of the buckets walls are found in, in game units.
const BUCKET: f64 = 64.0;

/// The most columns one triangle may cover: a larger one is no ground of
/// a place and would only cost time.
const MOST_COLUMNS_PER_TRIANGLE: i64 = 1_000_000;

/// The share of the score that is the overlap.
const WEIGHT_OVERLAP: f64 = 0.5;

/// The share of the score that is the wall distance.
const WEIGHT_WALLS: f64 = 0.25;

/// The share of the score that is the reach.
const WEIGHT_REACH: f64 = 0.25;

/// A square of a place, in game units, seen from above: what is compared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// The west and south corner.
    pub min: [f64; 2],
    /// The east and north corner.
    pub max: [f64; 2],
}

impl Window {
    /// Whether `x` and `y` lie in the window, `inset` units inside its edge.
    fn holds(&self, x: f64, y: f64, inset: f64) -> bool {
        x >= self.min[0] + inset
            && x < self.max[0] - inset
            && y >= self.min[1] + inset
            && y < self.max[1] - inset
    }
}

/// Whether the point lies in `window`, or anywhere without one.
fn inside(window: Option<&Window>, x: f64, y: f64, inset: f64) -> bool {
    window.is_none_or(|window| window.holds(x, y, inset))
}

/// The heights characters could stand at, by column.
type Grid = HashMap<(i64, i64), Vec<f64>>;

/// The meshes `generated` against the meshes `reference` of the game, in
/// `window` (the whole of both without one), with the doors and map
/// markers among `destinations` that stand in it.
pub fn compare(
    reference: &[NavmeshShape],
    generated: &[NavmeshShape],
    destinations: &[PlacedDestination],
    window: Option<&Window>,
) -> NavmeshQuality {
    let (reference_grid, reference_triangles) = raster(reference, window);
    let (generated_grid, generated_triangles) = raster(generated, window);
    let reference_cells: usize = reference_grid.values().map(Vec::len).sum();
    let generated_cells: usize = generated_grid.values().map(Vec::len).sum();
    let area_ratio = ratio(generated_cells, reference_cells);
    let overlap = overlap(&reference_grid, &generated_grid);
    let wall_distance = wall_distance(reference, generated, window);
    let reach = reach(reference, generated, destinations, window);

    let mut parts = vec![(WEIGHT_OVERLAP, overlap)];
    match wall_distance {
        Some(far) => parts.push((WEIGHT_WALLS, (1.0 - far / WALL_FAR).max(0.0))),
        // The game's paths have walls here and nothing generated has any:
        // nothing of them is right.
        None if reference_triangles > 0 && generated_triangles == 0 => {
            parts.push((WEIGHT_WALLS, 0.0));
        }
        None => {}
    }
    if let Some(reach) = reach {
        parts.push((WEIGHT_REACH, ratio(reach.kept, reach.reference)));
    }
    let weights: f64 = parts.iter().map(|(weight, _)| weight).sum();
    let score = if reference_triangles == 0 || weights <= 0.0 {
        0.0
    } else {
        100.0
            * parts
                .iter()
                .map(|(weight, part)| weight * part)
                .sum::<f64>()
            / weights
    };
    NavmeshQuality {
        reference_triangles,
        generated_triangles,
        area_ratio: round(area_ratio, 3),
        overlap: round(overlap, 3),
        wall_distance: wall_distance.map(|far| round(far, 1)),
        reach,
        score: round(score, 1),
        extra: std::collections::BTreeMap::new(),
    }
}

/// The mesh `shape` with only the triangles in `keep`, by number, renumbered;
/// what led onto a triangle left out leads nowhere. Door entries of
/// triangles left out go.
pub fn subset(shape: &NavmeshShape, keep: &BTreeSet<u32>) -> NavmeshShape {
    let maps = HashMap::from([(shape.id.clone(), renumbering(shape, keep))]);
    subset_with(shape, &maps)
}

/// How the triangles of `shape` are numbered once only those of `keep`
/// are left.
fn renumbering(shape: &NavmeshShape, keep: &BTreeSet<u32>) -> HashMap<u32, u32> {
    (0u32..)
        .zip(&shape.triangles)
        .map(|(number, _)| number)
        .filter(|number| keep.contains(number))
        .zip(0u32..)
        .collect()
}

/// The meshes `shapes` with only the triangles `keep` lists for each mesh
/// (by its identity) left, renumbered, and the links between meshes
/// following; a mesh `keep` does not list is kept whole.
#[allow(clippy::implicit_hasher)]
pub fn keep_only(
    shapes: &[NavmeshShape],
    keep: &HashMap<RecordId, BTreeSet<u32>>,
) -> Vec<NavmeshShape> {
    let maps: HashMap<RecordId, HashMap<u32, u32>> = shapes
        .iter()
        .filter_map(|shape| Some((shape.id.clone(), renumbering(shape, keep.get(&shape.id)?))))
        .collect();
    shapes
        .iter()
        .map(|shape| subset_with(shape, &maps))
        .collect()
}

/// The meshes `shapes` without the triangles whose middle lies in
/// `window`.
pub fn cut_out(shapes: &[NavmeshShape], window: &Window) -> Vec<NavmeshShape> {
    let keep: HashMap<RecordId, BTreeSet<u32>> = shapes
        .iter()
        .map(|shape| {
            let inside = triangles_in(shape, window);
            let kept = (0u32..)
                .zip(&shape.triangles)
                .map(|(number, _)| number)
                .filter(|number| !inside.contains(number))
                .collect();
            (shape.id.clone(), kept)
        })
        .collect();
    keep_only(shapes, &keep)
}

/// `shape` renumbered as `maps` tell for each mesh (by its identity): a
/// triangle a map does not list is left out; a mesh without a map is whole.
fn subset_with(shape: &NavmeshShape, maps: &HashMap<RecordId, HashMap<u32, u32>>) -> NavmeshShape {
    let Some(own) = maps.get(&shape.id) else {
        return shape.clone();
    };
    let mut kept: Vec<(u32, u32)> = own.iter().map(|(old, new)| (*new, *old)).collect();
    kept.sort_unstable();
    let triangles = kept
        .iter()
        .filter_map(|(_, old)| shape.triangles.get(usize::try_from(*old).ok()?).copied())
        .collect();
    let edges = kept
        .iter()
        .map(|(_, old)| {
            let beyond = usize::try_from(*old)
                .ok()
                .and_then(|index| shape.edges.get(index))
                .cloned()
                .unwrap_or([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
            beyond.map(|beyond| match beyond {
                Beyond::Triangle(other) => own
                    .get(&other)
                    .map_or(Beyond::Nothing, |new| Beyond::Triangle(*new)),
                Beyond::Link { navmesh, triangle } => match maps.get(&navmesh) {
                    Some(theirs) => {
                        theirs
                            .get(&triangle)
                            .map_or(Beyond::Nothing, |new| Beyond::Link {
                                navmesh,
                                triangle: *new,
                            })
                    }
                    None => Beyond::Link { navmesh, triangle },
                },
                Beyond::Nothing => Beyond::Nothing,
            })
        })
        .collect();
    let doors = shape
        .doors
        .iter()
        .filter_map(|(number, door)| Some((*own.get(number)?, door.clone())))
        .collect();
    NavmeshShape {
        triangles,
        edges,
        doors,
        ..shape.clone()
    }
}

/// The numbers of the triangles of `shape` whose middle lies in `window`.
pub fn triangles_in(shape: &NavmeshShape, window: &Window) -> BTreeSet<u32> {
    (0u32..)
        .zip(&shape.triangles)
        .filter(|(_, triangle)| {
            mesh_corners(shape, **triangle).is_some_and(|corners| {
                let middle = triangle_middle(&corners);
                window.holds(middle[0], middle[1], 0.0)
            })
        })
        .map(|(number, _)| number)
        .collect()
}

fn ratio(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        count(part) / count(whole)
    }
}

/// A count as a float.
#[allow(clippy::cast_precision_loss)]
fn count(value: usize) -> f64 {
    // Counts of columns are far below 2^52.
    value as f64
}

fn round(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    let rounded = (value * scale).round() / scale;
    // No negative zero in the text.
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// The number of the column `value` lies in.
#[allow(clippy::cast_possible_truncation)]
fn column(value: f64) -> Option<i64> {
    let scaled = (value / CELL).floor();
    (scaled.is_finite() && scaled.abs() < 1.0e12).then_some(scaled as i64)
}

/// The middle of column `index`.
#[allow(clippy::cast_precision_loss)]
fn middle(index: i64) -> f64 {
    (index as f64 + 0.5) * CELL
}

/// The columns the meshes cover, each with its heights, and how many
/// triangles lie in the window.
fn raster(shapes: &[NavmeshShape], window: Option<&Window>) -> (Grid, usize) {
    let mut grid = Grid::new();
    let mut triangles = 0;
    for shape in shapes {
        for triangle in &shape.triangles {
            let Some(corners) = mesh_corners(shape, *triangle) else {
                continue;
            };
            let at = triangle_middle(&corners);
            if !inside(window, at[0], at[1], 0.0) {
                continue;
            }
            triangles += 1;
            lay(&mut grid, &corners, window);
        }
    }
    (grid, triangles)
}

/// Adds the columns whose middle lies on the triangle `corners`.
#[allow(clippy::many_single_char_names)]
fn lay(grid: &mut Grid, corners: &[Point; 3], window: Option<&Window>) {
    let [a, b, c] = *corners;
    let denominator = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if denominator.abs() < 1.0e-9 {
        return;
    }
    let lowest = |one: f64, two: f64, three: f64| one.min(two).min(three);
    let highest = |one: f64, two: f64, three: f64| one.max(two).max(three);
    let (Some(west), Some(east), Some(south), Some(north)) = (
        column(lowest(a[0], b[0], c[0])),
        column(highest(a[0], b[0], c[0])),
        column(lowest(a[1], b[1], c[1])),
        column(highest(a[1], b[1], c[1])),
    ) else {
        return;
    };
    if (east - west + 1).saturating_mul(north - south + 1) > MOST_COLUMNS_PER_TRIANGLE {
        return;
    }
    for x_at in west..=east {
        for y_at in south..=north {
            let (x, y) = (middle(x_at), middle(y_at));
            if !inside(window, x, y, 0.0) {
                continue;
            }
            let first = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / denominator;
            let second = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / denominator;
            let third = 1.0 - first - second;
            let slack = -1.0e-9;
            if first >= slack && second >= slack && third >= slack {
                let height = first * a[2] + second * b[2] + third * c[2];
                let heights = grid.entry((x_at, y_at)).or_default();
                // A column on the edge two triangles share is one height.
                if !heights
                    .iter()
                    .any(|known| (known - height).abs() < SAME_SPOT)
                {
                    heights.push(height);
                }
            }
        }
    }
}

/// The columns both grids cover at about the same height over the columns
/// either covers: 0 where neither covers any.
fn overlap(reference: &Grid, generated: &Grid) -> f64 {
    let mut both = 0usize;
    let mut union = 0usize;
    let mut seen: BTreeSet<(i64, i64)> = BTreeSet::new();
    for (key, heights) in reference {
        seen.insert(*key);
        let other = generated.get(key).map_or(&[][..], Vec::as_slice);
        let matched = matched(heights, other);
        both += matched;
        union += heights.len() + other.len() - matched;
    }
    for (key, heights) in generated {
        if !seen.contains(key) {
            union += heights.len();
        }
    }
    ratio(both, union)
}

/// How many heights of `one` have another of `other` within
/// [`SAME_HEIGHT`], each used once.
fn matched(one: &[f64], other: &[f64]) -> usize {
    let mut taken = vec![false; other.len()];
    let mut found = 0;
    for height in one {
        let pick = other
            .iter()
            .zip(&taken)
            .enumerate()
            .filter(|(_, (candidate, used))| !**used && (**candidate - height).abs() <= SAME_HEIGHT)
            .min_by(|(_, (a, _)), (_, (b, _))| {
                (**a - height)
                    .abs()
                    .partial_cmp(&(**b - height).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index);
        if let Some(flag) = pick.and_then(|index| taken.get_mut(index)) {
            *flag = true;
            found += 1;
        }
    }
    found
}

/// Points along the edges that end the paths of `shapes` in `window`,
/// every [`CELL`] units.
fn walls(shapes: &[NavmeshShape], window: Option<&Window>) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for shape in shapes {
        for (triangle, beyond) in shape.triangles.iter().zip(&shape.edges) {
            let Some(corners) = mesh_corners(shape, *triangle) else {
                continue;
            };
            for (index, edge) in beyond.iter().enumerate() {
                if *edge != Beyond::Nothing {
                    continue;
                }
                let (Some(from), Some(to)) = (corners.get(index), corners.get((index + 1) % 3))
                else {
                    continue;
                };
                let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
                let steps = (length / CELL).ceil().clamp(1.0, 10_000.0);
                let mut step = 0.0;
                while step < steps {
                    let along = (step + 0.5) / steps;
                    let x = from[0] + (to[0] - from[0]) * along;
                    let y = from[1] + (to[1] - from[1]) * along;
                    if inside(window, x, y, WALL_INSET) {
                        points.push([x, y]);
                    }
                    step += 1.0;
                }
            }
        }
    }
    points
}

/// The mean distance from each wall point of one set to the nearest of the
/// other, both ways: each distance counted up to twice [`WALL_FAR`]. `None`
/// if either set has no walls.
fn wall_distance(
    reference: &[NavmeshShape],
    generated: &[NavmeshShape],
    window: Option<&Window>,
) -> Option<f64> {
    let one = walls(reference, window);
    let other = walls(generated, window);
    if one.is_empty() || other.is_empty() {
        return None;
    }
    let to_other = mean_nearest(&one, &other);
    let to_one = mean_nearest(&other, &one);
    Some(f64::midpoint(to_other, to_one))
}

/// The bucket a point lies in.
fn bucket(x: f64, y: f64) -> (i64, i64) {
    #[allow(clippy::cast_possible_truncation)]
    let at = |value: f64| (value / BUCKET).floor().clamp(-1.0e12, 1.0e12) as i64;
    (at(x), at(y))
}

/// The mean over `from` of the distance to the nearest of `to`, at most
/// twice [`WALL_FAR`] each.
fn mean_nearest(from: &[[f64; 2]], to: &[[f64; 2]]) -> f64 {
    let cap = 2.0 * WALL_FAR;
    let mut buckets: HashMap<(i64, i64), Vec<[f64; 2]>> = HashMap::new();
    for point in to {
        buckets
            .entry(bucket(point[0], point[1]))
            .or_default()
            .push(*point);
    }
    #[allow(clippy::cast_possible_truncation)]
    let reach = (cap / BUCKET).ceil() as i64;
    let mut total = 0.0;
    for point in from {
        let (column, row) = bucket(point[0], point[1]);
        let mut nearest = cap;
        for dx in -reach..=reach {
            for dy in -reach..=reach {
                let key = (column.saturating_add(dx), row.saturating_add(dy));
                for other in buckets.get(&key).into_iter().flatten() {
                    let far =
                        ((other[0] - point[0]).powi(2) + (other[1] - point[1]).powi(2)).sqrt();
                    nearest = nearest.min(far);
                }
            }
        }
        total += nearest;
    }
    total / count(from.len()).max(1.0)
}

/// Which doors and map markers of `destinations` in `window` the paths
/// `reference` reach and `generated` reach too; `None` if the first reach
/// none.
fn reach(
    reference: &[NavmeshShape],
    generated: &[NavmeshShape],
    destinations: &[PlacedDestination],
    window: Option<&Window>,
) -> Option<ReachQuality> {
    let chosen: Vec<&PlacedDestination> = destinations
        .iter()
        .filter(|destination| {
            matches!(
                destination.kind,
                DestinationKind::Door | DestinationKind::MapMarker
            )
        })
        .filter(|destination| {
            let [x, y, _] = destination.position.map(f64::from);
            inside(window, x, y, 0.0)
        })
        .collect();
    if chosen.is_empty() {
        return None;
    }
    let owned: Vec<PlacedDestination> = chosen.iter().map(|each| (*each).clone()).collect();
    let spots: Vec<[f64; 3]> = owned
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect();
    let used = |shapes: &[NavmeshShape]| -> Vec<NavmeshShape> {
        shapes
            .iter()
            .map(|shape| NavmeshShape {
                used: true,
                ..shape.clone()
            })
            .collect()
    };
    let there = reach_spots_in_main_net(&used(reference), &owned, &spots);
    let here = reach_spots_in_main_net(&used(generated), &owned, &spots);
    let reached =
        |state: Option<&SpotReach>| state.is_some_and(|spot| spot.state == SpotState::Reached);
    let mut quality = ReachQuality::default();
    for index in 0..spots.len() {
        if reached(there.get(index)) {
            quality.reference += 1;
            if reached(here.get(index)) {
                quality.kept += 1;
            }
        }
    }
    (quality.reference > 0).then_some(quality)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use mallet_core::facts::objects::Place;

    use super::*;

    /// A flat square of two triangles, `side` units wide, from `(x, y)`.
    fn square(x: i32, y: i32, side: i32, height: i32) -> NavmeshShape {
        NavmeshShape {
            id: RecordId::new("skyrim.esm", 0x10),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Interior {
                cell: RecordId::new("skyrim.esm", 0x20),
            },
            place_name: None,
            vertices: vec![
                [x, y, height],
                [x + side, y, height],
                [x, y + side, height],
                [x + side, y + side, height],
            ],
            triangles: vec![[0, 1, 2], [1, 3, 2]],
            edges: vec![
                [Beyond::Nothing, Beyond::Triangle(1), Beyond::Nothing],
                [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(0)],
            ],
            doors: Vec::new(),
        }
    }

    #[test]
    fn the_same_paths_score_full() {
        let paths = [square(0, 0, 1024, 0)];
        let quality = compare(&paths, &paths, &[], None);
        assert_eq!(quality.overlap, 1.0);
        assert_eq!(quality.area_ratio, 1.0);
        assert_eq!(quality.wall_distance, Some(0.0));
        assert_eq!(quality.score, 100.0);
        assert_eq!(quality.reference_triangles, 2);
    }

    #[test]
    fn no_paths_score_nothing() {
        let quality = compare(&[square(0, 0, 1024, 0)], &[], &[], None);
        assert_eq!(quality.generated_triangles, 0);
        assert_eq!(quality.overlap, 0.0);
        assert_eq!(quality.area_ratio, 0.0);
        assert_eq!(quality.wall_distance, None);
        assert_eq!(quality.score, 0.0);
    }

    #[test]
    fn paths_at_another_height_do_not_overlap() {
        let quality = compare(
            &[square(0, 0, 1024, 0)],
            &[square(0, 0, 1024, 300)],
            &[],
            None,
        );
        assert_eq!(quality.overlap, 0.0);
        assert_eq!(quality.area_ratio, 1.0);
    }

    #[test]
    fn a_quarter_of_the_ground_is_a_quarter_of_the_overlap() {
        let quality = compare(&[square(0, 0, 1024, 0)], &[square(0, 0, 512, 0)], &[], None);
        assert!((quality.area_ratio - 0.25).abs() < 0.01);
        assert!((quality.overlap - 0.25).abs() < 0.01);
        assert!(quality.score < 60.0);
    }

    #[test]
    fn only_the_window_is_compared() {
        let window = Window {
            min: [0.0, 0.0],
            max: [512.0, 1024.0],
        };
        let quality = compare(
            &[square(0, 0, 1024, 0)],
            &[square(0, 0, 512, 0)],
            &[],
            Some(&window),
        );
        assert!(quality.overlap > 0.45);
    }

    #[test]
    fn a_subset_renumbers_and_cuts_its_edges() {
        let shape = square(0, 0, 100, 0);
        let kept = subset(&shape, &BTreeSet::from([1]));
        assert_eq!(kept.triangles.len(), 1);
        assert_eq!(
            kept.edges,
            vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]]
        );
        assert_eq!(subset(&shape, &BTreeSet::new()).triangles.len(), 0);
        assert_eq!(subset(&shape, &BTreeSet::from([0, 1])), shape);
    }

    #[test]
    fn triangles_are_chosen_by_their_middle() {
        let shape = square(0, 0, 100, 0);
        let window = Window {
            min: [0.0, 0.0],
            max: [50.0, 100.0],
        };
        assert_eq!(triangles_in(&shape, &window), BTreeSet::from([0]));
    }

    proptest! {
        #[test]
        fn comparing_never_panics(
            vertices in proptest::collection::vec(
                (-3000i32..3000, -3000i32..3000, -500i32..500).prop_map(|(x, y, z)| [x, y, z]),
                0..8,
            ),
            triangles in proptest::collection::vec(
                (0u32..10, 0u32..10, 0u32..10).prop_map(|(a, b, c)| [a, b, c]),
                0..6,
            ),
        ) {
            let mut shape = square(0, 0, 100, 0);
            shape.vertices = vertices;
            shape.triangles = triangles;
            let window = Window { min: [-1000.0, -1000.0], max: [1000.0, 1000.0] };
            let _ = compare(&[shape.clone()], &[shape.clone()], &[], Some(&window));
            let _ = compare(&[shape.clone()], &[], &[], None);
            let all: BTreeSet<u32> = (0..6).collect();
            let _ = subset(&shape, &all);
            let _ = triangles_in(&shape, &window);
        }
    }
}
