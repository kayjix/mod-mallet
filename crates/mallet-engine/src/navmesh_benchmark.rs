//! A benchmark of the paths the generator builds (ADR 0118) against the
//! game's own: it is run on cells of the game's own plugins, with nothing
//! but the game's models and land as input, and what it makes is compared
//! with the navigation mesh Bethesda made for the same cells.
//!
//! Two runs are made of each place:
//!
//! - **from scratch**: none of the game's paths are given. Today's
//!   generator only lays paths joined to paths that are there, so it makes
//!   nothing here; the number is the distance still to go to meshes made
//!   for cells that have none (the points below the benchmark is for).
//! - **regrown**: the middle of the place is cut out of the game's paths,
//!   the objects standing there are handed to the generator as new ones,
//!   and what it lays joins what is left.
//!
//! The reach counts a door or marker where it stands on the largest
//! connected part of the paths, for the game's meshes and the generated
//! alike (`reach_spots_in_main_net`). Inside, closed doors are left out of
//! what stops paths.
//!
//! The game's plugins only: mods installed do not change the numbers,
//! though models the game folder holds as loose files do. Only reads.

use std::collections::{BTreeSet, HashMap};

use mallet_analysis::navmesh_quality::{self, Window};
use mallet_analysis::navmesh_repair::{self, Built, Timings};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::{BaseKind, Place, PlacedObject};
use mallet_core::navmesh_quality::{NavmeshQuality, PlaceQuality};
use mallet_core::paths_between::PathLocation;
use mallet_game_bethesda::area::{AreaObject, AreaReader};
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::walkways::{ObjectShape, placed_object};

/// A cell's side, in game units.
const CELL: f32 = 4096.0;

/// The plugin the benchmark's new meshes belong to.
const BENCHMARK_PLUGIN: &str = "Benchmark.esp";

/// How far around the cell other objects are read, in game units: what new
/// paths must not run through, and what they may lie on.
const OBJECTS_AROUND: f32 = 512.0;

/// The most other objects read around a cell: their models are read.
const MOST_OBJECTS: usize = 1_500;

/// One place of the benchmark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchmarkPlace {
    /// What the place is called in the report.
    pub name: String,
    /// The cell: outside, as the cell of a worldspace; inside, by its
    /// editor ID.
    pub location: PathLocation,
}

/// Runs the benchmark on `places` with the game's own plugins of the setup
/// `options` describe, one entry per place in the same order. A place that
/// cannot be read has no scores.
pub fn navmesh_benchmark(options: &ScanOptions, places: &[BenchmarkPlace]) -> Vec<PlaceQuality> {
    navmesh_benchmark_timed(options, places).0
}

/// Where the generator's time went at one place of the benchmark, per run.
/// Where a place was run more than once, the times are the median of each
/// stage over the runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BenchmarkTimings {
    /// The name of the place, as in [`BenchmarkPlace`].
    pub name: String,
    /// How many times each of the two runs was made.
    pub runs: usize,
    /// The run from scratch (the median of its runs).
    pub from_scratch: Timings,
    /// The run that grows the middle again (the median of its runs).
    pub regrown: Timings,
    /// The fastest and the slowest whole build of the run from scratch, in
    /// microseconds: how much the runs differ.
    pub from_scratch_range: [u64; 2],
    /// The same for the run that grows the middle again.
    pub regrown_range: [u64; 2],
    /// Whether every run of the place gave the same numbers: it must, the
    /// generator is deterministic.
    pub same_every_run: bool,
}

/// As [`navmesh_benchmark`], also saying where the generator's time went at
/// each place (one entry per place that was read).
pub fn navmesh_benchmark_timed(
    options: &ScanOptions,
    places: &[BenchmarkPlace],
) -> (Vec<PlaceQuality>, Vec<BenchmarkTimings>) {
    navmesh_benchmark_runs(options, places, 1)
}

/// As [`navmesh_benchmark_timed`], making each run of a place `runs` times
/// (at least once) and giving the median of the times, so that a change to
/// the generator can be judged place by place. The scores are those of the
/// first run; the others are only timed, and
/// [`BenchmarkTimings::same_every_run`] says whether they gave the same
/// numbers.
pub fn navmesh_benchmark_runs(
    options: &ScanOptions,
    places: &[BenchmarkPlace],
    runs: usize,
) -> (Vec<PlaceQuality>, Vec<BenchmarkTimings>) {
    let runs = runs.max(1);
    let Some((game, game_dir)) = options.known_game() else {
        return (unread(places), Vec::new());
    };
    let mut reader =
        AreaReader::open(game, &game_dir, options.local_dir.as_deref()).official_only();
    let only = std::env::var("MALLET_BENCHMARK_ONLY").ok();
    let mut qualities = Vec::new();
    let mut timings = Vec::new();
    for place in places.iter().filter(|place| {
        only.as_ref()
            .is_none_or(|text| place.name.to_lowercase().contains(&text.to_lowercase()))
    }) {
        let started = std::time::Instant::now();
        let quality = match read_place(options, &mut reader, &place.location) {
            Some(read) => {
                let (from_scratch, scratch_time) = run(
                    &read,
                    None,
                    picture_of(&place.name, "from-scratch").as_deref(),
                );
                let (regrown, regrown_time) = run(
                    &read,
                    Some(hole_of(&read)),
                    picture_of(&place.name, "regrown").as_deref(),
                );
                let mut scratch_times = vec![scratch_time];
                let mut regrown_times = vec![regrown_time];
                let mut same_every_run = true;
                for _ in 1..runs {
                    let (again, time) = run(&read, None, None);
                    same_every_run &= again == from_scratch;
                    scratch_times.push(time);
                    let (again, time) = run(&read, Some(hole_of(&read)), None);
                    same_every_run &= again == regrown;
                    regrown_times.push(time);
                }
                let range = |each: &[Timings]| {
                    let totals = each.iter().map(|time| time.total);
                    [totals.clone().min().unwrap_or(0), totals.max().unwrap_or(0)]
                };
                timings.push(BenchmarkTimings {
                    name: place.name.clone(),
                    runs,
                    from_scratch: Timings::median(&scratch_times),
                    regrown: Timings::median(&regrown_times),
                    from_scratch_range: range(&scratch_times),
                    regrown_range: range(&regrown_times),
                    same_every_run,
                });
                PlaceQuality {
                    name: place.name.clone(),
                    from_scratch: Some(from_scratch),
                    regrown: Some(regrown),
                }
            }
            None => PlaceQuality {
                name: place.name.clone(),
                ..PlaceQuality::default()
            },
        };
        tracing::info!(
            place = place.name,
            from_scratch = quality.from_scratch.as_ref().map(|each| each.score),
            regrown = quality.regrown.as_ref().map(|each| each.score),
            elapsed_ms = started.elapsed().as_millis(),
            "navigation mesh benchmark of a place"
        );
        qualities.push(quality);
    }
    (qualities, timings)
}

/// Where the generator's time went at each place and summed over all, per stage
/// with the shares of the whole, as text for a developer; a measure that is
/// never compared with a baseline. Where places were run more than once, each
/// line says so and gives the median of every stage and the range of the
/// whole build; the sum over all places is the sum of the medians.
pub fn benchmark_timing_report(timings: &[BenchmarkTimings]) -> String {
    let mut out: Vec<String> = Vec::new();
    let (mut scratch, mut regrown) = (Timings::default(), Timings::default());
    let more_than_once = timings.iter().any(|place| place.runs > 1);
    let spread = |runs: usize, range: [u64; 2]| {
        if runs > 1 {
            format!(
                " [median of {runs} runs, {} to {} ms]",
                range[0] / 1000,
                range[1] / 1000
            )
        } else {
            String::new()
        }
    };
    for place in timings {
        out.push(format!("## {}", place.name));
        out.push(format!(
            "from scratch: {}{}",
            place.from_scratch.report(),
            spread(place.runs, place.from_scratch_range)
        ));
        out.push(format!(
            "regrown: {}{}",
            place.regrown.report(),
            spread(place.runs, place.regrown_range)
        ));
        if !place.same_every_run {
            out.push("the runs did not give the same numbers".to_owned());
        }
        scratch = scratch.plus(place.from_scratch);
        regrown = regrown.plus(place.regrown);
    }
    out.push(if more_than_once {
        "## all places (sum of the medians)".to_owned()
    } else {
        "## all places".to_owned()
    });
    out.push(format!("from scratch: {}", scratch.report()));
    out.push(format!("regrown: {}", regrown.report()));
    out.join("\n")
}

fn unread(places: &[BenchmarkPlace]) -> Vec<PlaceQuality> {
    places
        .iter()
        .map(|place| PlaceQuality {
            name: place.name.clone(),
            ..PlaceQuality::default()
        })
        .collect()
}

/// A place as the game has it.
struct Read {
    /// The game's meshes in and around the cell, the version it uses, and
    /// the land.
    near: NearHidden,
    /// The places characters walk to there.
    destinations: Vec<PlacedDestination>,
    /// What stands in and around the cell, with its shape.
    objects: Vec<(PlacedObject, ObjectShape)>,
    /// The models of those.
    meshes: std::collections::BTreeMap<String, ModelMesh>,
    /// The cell outside; `None` inside.
    window: Option<Window>,
    /// The worldspace or the cell the meshes lie in.
    place: Place,
    /// The cell outside, by its column and row.
    cell: Option<(i32, i32)>,
}

/// Reads the cell `location` with `reader`: the game's meshes and
/// destinations in it and the cells around, and the objects.
fn read_place(
    options: &ScanOptions,
    reader: &mut AreaReader,
    location: &PathLocation,
) -> Option<Read> {
    let mut around = Around::default();
    let (placed, cell, window): (Vec<AreaObject>, _, _) = match location {
        PathLocation::Exterior { world, x, y } => {
            let cells = around.worlds.entry(world.clone()).or_default();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                }
            }
            let (west, south) = (side(*x), side(*y));
            let centre = [west + CELL / 2.0, south + CELL / 2.0];
            let window = Window {
                min: [f64::from(west), f64::from(south)],
                max: [f64::from(west + CELL), f64::from(south + CELL)],
            };
            let radius = CELL / 2.0 + OBJECTS_AROUND;
            (reader.objects(world, centre, radius), None, Some(window))
        }
        PathLocation::Interior { cell } => {
            let id = reader.interior_cell(cell)?;
            around.interiors.insert(id.clone());
            (reader.interior(cell), Some(id), None)
        }
    };
    let (near, destinations) = reader.navmeshes_with_destinations(&around);
    let mut near = near;
    near.navmeshes.retain(|shape| shape.used);
    let place = near.navmeshes.first()?.place.clone();
    let mut objects = Vec::new();
    for object in &placed {
        let shape = ObjectShape::of(reader, object);
        if shape.passable || (shape.model.is_none() && shape.bounds.is_none()) {
            continue;
        }
        // Inside, a closed door is no wall: characters open it. (Outside, a
        // door stands in the wall of a house, which stays a wall.)
        if opens_by_itself(
            cell.is_some(),
            reader.base(&object.base).and_then(|base| base.kind),
        ) {
            continue;
        }
        if let Some(found) = placed_object(object, cell.as_ref()) {
            objects.push((found, shape));
        }
        if objects.len() >= MOST_OBJECTS {
            break;
        }
    }
    let meshes = crate::reach::meshes_of(options, &objects)?;
    let cell = match location {
        PathLocation::Exterior { x, y, .. } => Some((*x, *y)),
        PathLocation::Interior { .. } => None,
    };
    Some(Read {
        near,
        destinations,
        objects,
        meshes,
        window,
        place,
        cell,
    })
}

/// Whether an object of `kind` is left out of the solids: a closed door
/// inside is no wall, characters open it. Outside a door stands in the wall
/// of a house, which stays a wall.
fn opens_by_itself(inside: bool, kind: Option<BaseKind>) -> bool {
    inside && kind == Some(BaseKind::Door)
}

/// The west or south edge of the cell numbered `index`.
#[allow(clippy::cast_precision_loss)]
fn side(index: i32) -> f32 {
    // Cell numbers are far below 2^24.
    index as f32 * CELL
}

/// The middle of the place, cut out and grown again in the second run:
/// half its side in each direction; inside, the middle half of what the
/// meshes cover.
fn hole_of(read: &Read) -> Window {
    let (low, high) = if let Some(window) = &read.window {
        (window.min, window.max)
    } else {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for shape in &read.near.navmeshes {
            for [x, y, _] in &shape.vertices {
                let (x, y) = (f64::from(*x), f64::from(*y));
                low = [low[0].min(x), low[1].min(y)];
                high = [high[0].max(x), high[1].max(y)];
            }
        }
        (low, high)
    };
    let quarter = [(high[0] - low[0]) / 4.0, (high[1] - low[1]) / 4.0];
    Window {
        min: [low[0] + quarter[0], low[1] + quarter[1]],
        max: [high[0] - quarter[0], high[1] - quarter[1]],
    }
}

/// One run: the generator on `read`, with the game's paths inside `hole`
/// left out of what it is given (all of them without one), compared with
/// the game's paths there.
fn run(
    read: &Read,
    hole: Option<Window>,
    picture: Option<&std::path::Path>,
) -> (NavmeshQuality, Timings) {
    let compared = hole.or(read.window);
    // What the generator is given: none of the game's paths, or those
    // outside the hole.
    let given = match &hole {
        Some(hole) => navmesh_quality::cut_out(&read.near.navmeshes, hole),
        None => Vec::new(),
    };
    let near = NearHidden {
        navmeshes: given,
        ground: read.near.ground.clone(),
    };
    let standing_in = |object: &PlacedObject| {
        let [x, y, _] = object.position.map(f64::from);
        compared.is_none_or(|window| {
            x >= window.min[0] && x < window.max[0] && y >= window.min[1] && y < window.max[1]
        })
    };
    let near_window = |object: &PlacedObject| {
        let [x, y, _] = object.position.map(f64::from);
        let margin = f64::from(OBJECTS_AROUND);
        compared.is_none_or(|window| {
            x >= window.min[0] - margin
                && x < window.max[0] + margin
                && y >= window.min[1] - margin
                && y < window.max[1] + margin
        })
    };
    let new: Vec<Hidden<'_>> = read
        .objects
        .iter()
        .filter(|(object, _)| standing_in(object))
        .map(|(object, shape)| shape.hidden(object, &read.meshes))
        .collect();
    let around: Vec<Hidden<'_>> = read
        .objects
        .iter()
        .filter(|(object, _)| !standing_in(object) && near_window(object))
        .map(|(object, shape)| shape.hidden(object, &read.meshes))
        .collect();
    let built = if hole.is_none() {
        let everything: Vec<Hidden<'_>> = read
            .objects
            .iter()
            .map(|(object, shape)| shape.hidden(object, &read.meshes))
            .collect();
        let cells: BTreeSet<(i32, i32)> = read.cell.into_iter().collect();
        navmesh_repair::generate(&navmesh_repair::Generation {
            near: &near,
            place: &read.place,
            cells: &cells,
            solids: &everything,
            destinations: &in_this_place(read),
            own: BENCHMARK_PLUGIN,
        })
    } else {
        navmesh_repair::join(&near, &new, &around)
    };
    let timings = built.timings;
    tracing::debug!(
        regrown = hole.is_some(),
        voxels_us = timings.voxels,
        filter_us = timings.filter,
        regions_us = timings.regions,
        total_us = timings.total,
        "where the time of a benchmark run went"
    );
    let generated = generated_meshes(&near, &built);
    if let Some(path) = picture {
        let (min, max) = compared.map_or_else(
            || extent(&read.near.navmeshes),
            |window| (window.min, window.max),
        );
        crate::benchmark_picture::heights(
            &path.with_extension("heights.png"),
            min,
            max,
            &read.near.navmeshes,
            &generated,
        );
        crate::benchmark_picture::write(
            path,
            min,
            max,
            &read.near.navmeshes,
            &generated,
            &read.near.ground,
        );
        crate::benchmark_picture::offsets(&read.near.navmeshes, &generated);
    }
    let quality = navmesh_quality::compare(
        &read.near.navmeshes,
        &generated,
        &read.destinations,
        compared.as_ref(),
    );
    (quality, timings)
}

/// The destinations of the game, those standing in the window as places of
/// the cell's own place: Whiterun's doors belong to its own worldspace but
/// stand in the cell of the same number in Tamriel, whose meshes are
/// compared; the score of the reach counts them by where they stand, so the
/// generator is told of them by where they stand too.
fn in_this_place(read: &Read) -> Vec<PlacedDestination> {
    read.destinations
        .iter()
        .map(|destination| {
            let [x, y, _] = destination.position.map(f64::from);
            let inside = read.window.is_some_and(|window| {
                x >= window.min[0] && x < window.max[0] && y >= window.min[1] && y < window.max[1]
            });
            let mut each = destination.clone();
            if inside {
                each.place = read.place.clone();
            }
            each
        })
        .collect()
}

/// The paths the generator made, in whole: the meshes it was given with
/// what it took out left out and what it laid added.
///
/// This is the place to change when the generator makes meshes of its own:
/// what it makes new joins the list here.
fn generated_meshes(given: &NearHidden, built: &Built) -> Vec<NavmeshShape> {
    let mut meshes: Vec<NavmeshShape> = given.navmeshes.clone();
    let mut keep: HashMap<RecordId, BTreeSet<u32>> = HashMap::new();
    for mesh in &built.repair.navmeshes {
        let numbers: BTreeSet<u32> = (0u32..)
            .zip(&mesh.after.triangles)
            .map(|(number, _)| number)
            .filter(|number| !mesh.removed.contains(number))
            .collect();
        keep.insert(mesh.after.id.clone(), numbers);
        match meshes.iter_mut().find(|known| known.id == mesh.after.id) {
            Some(known) => *known = mesh.after.clone(),
            None => meshes.push(mesh.after.clone()),
        }
    }
    let mut kept = navmesh_quality::keep_only(&meshes, &keep);
    kept.extend(built.created.iter().map(|made| made.shape.clone()));
    kept
}

/// Where the picture of a run goes, if the environment asks for pictures.
fn picture_of(place: &str, run: &str) -> Option<std::path::PathBuf> {
    let folder = std::env::var_os("MALLET_BENCHMARK_PICTURES")?;
    let name: String = place
        .chars()
        .map(|each| {
            if each.is_ascii_alphanumeric() {
                each.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    std::fs::create_dir_all(&folder).ok()?;
    Some(std::path::PathBuf::from(folder).join(format!("{name}-{run}.png")))
}

/// The box around the meshes.
fn extent(shapes: &[NavmeshShape]) -> ([f64; 2], [f64; 2]) {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for shape in shapes {
        for [x, y, _] in &shape.vertices {
            let (x, y) = (f64::from(*x), f64::from(*y));
            low = [low[0].min(x), low[1].min(y)];
            high = [high[0].max(x), high[1].max(y)];
        }
    }
    (low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_is_left_out_inside_and_stays_a_wall_outside() {
        assert!(opens_by_itself(true, Some(BaseKind::Door)));
        assert!(!opens_by_itself(false, Some(BaseKind::Door)));
        assert!(!opens_by_itself(true, None));
        assert!(!opens_by_itself(true, Some(BaseKind::Static)));
    }
}
