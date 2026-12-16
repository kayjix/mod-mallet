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
//! The game's plugins only: mods installed do not change the numbers,
//! though models the game folder holds as loose files do. Only reads.

use std::collections::{BTreeSet, HashMap};

use mallet_analysis::navmesh_quality::{self, Window};
use mallet_analysis::navmesh_repair::{self, Built};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::{Place, PlacedObject};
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
    let Some((game, game_dir)) = options.known_game() else {
        return unread(places);
    };
    let mut reader =
        AreaReader::open(game, &game_dir, options.local_dir.as_deref()).official_only();
    let only = std::env::var("MALLET_BENCHMARK_ONLY").ok();
    places
        .iter()
        .filter(|place| {
            only.as_ref()
                .is_none_or(|text| place.name.to_lowercase().contains(&text.to_lowercase()))
        })
        .map(|place| {
            let started = std::time::Instant::now();
            let quality = match read_place(options, &mut reader, &place.location) {
                Some(read) => PlaceQuality {
                    name: place.name.clone(),
                    from_scratch: Some(run(
                        &read,
                        None,
                        picture_of(&place.name, "from-scratch").as_deref(),
                    )),
                    regrown: Some(run(
                        &read,
                        Some(hole_of(&read)),
                        picture_of(&place.name, "regrown").as_deref(),
                    )),
                },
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
            quality
        })
        .collect()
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
fn run(read: &Read, hole: Option<Window>, picture: Option<&std::path::Path>) -> NavmeshQuality {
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
            destinations: &read.destinations,
            own: BENCHMARK_PLUGIN,
        })
    } else {
        navmesh_repair::build(&near, &new, &around)
    };
    let generated = generated_meshes(&near, &built);
    if picture.is_some() && hole.is_none() {
        report_without_collision(read);
    }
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
        crate::benchmark_picture::levels(&read.near.navmeshes, &generated);
        crate::benchmark_picture::slopes(
            &path.display().to_string(),
            &read.near.navmeshes,
            &generated,
        );
    }
    navmesh_quality::compare(
        &read.near.navmeshes,
        &generated,
        &read.destinations,
        compared.as_ref(),
    )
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

/// Lists the models without a collision that stand in the place and are
/// large: what the generator ignores.
fn report_without_collision(read: &Read) {
    let mut seen: std::collections::BTreeMap<String, (usize, i64)> =
        std::collections::BTreeMap::new();
    for (object, shape) in &read.objects {
        let Some(model) = &shape.model else {
            *seen.entry("(no model, box only)".to_owned()).or_default() = (0, 0);
            continue;
        };
        let Some(mesh) = read.meshes.get(model) else {
            let entry = seen.entry(format!("{model} (not read)")).or_default();
            entry.0 += 1;
            continue;
        };
        if std::env::var_os("MALLET_BENCH_WITH").is_some() == mesh.collision.is_some() {
            let (low, high) =
                mesh.points
                    .iter()
                    .fold(([i32::MAX; 3], [i32::MIN; 3]), |(l, h), p| {
                        (
                            [l[0].min(p[0]), l[1].min(p[1]), l[2].min(p[2])],
                            [h[0].max(p[0]), h[1].max(p[1]), h[2].max(p[2])],
                        )
                    });
            let size = i64::from(high[0] - low[0]).max(0) * i64::from(high[1] - low[1]).max(0);
            let entry = seen.entry(model.clone()).or_default();
            entry.0 += 1;
            entry.1 = size;
        }
    }
    let mut list: Vec<_> = seen.into_iter().collect();
    list.sort_by_key(|(_, (_, size))| std::cmp::Reverse(*size));
    println!(
        "models listed ({} objects; count, footprint in square units):",
        read.objects.len()
    );
    for (model, (count, size)) in list.into_iter().take(25) {
        println!("  {count:>4} {size:>12} {model}");
    }
}
