//! Paths built for objects a mod placed without laying any (ADR 0118): the
//! check the page of paths asks for, and the records the plugin of paths
//! carries. Experimental. Only reads; the plugin is written into the
//! patch's archive.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mallet_analysis::navmesh_repair::{self, Built};
use mallet_analysis::reachability::{Outcome, reachability};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::PlacedObject;
use mallet_core::path_build::{PathBuild, PathBuildCheck, PathBuildRefusal};
use mallet_core::paths_between::PathLocation;
use mallet_game_bethesda::navmesh_records::{NavmeshRecord, Repaired};
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;
use crate::walkways::{ObjectShape, placed_object, record_id};

/// How far around the mod's objects other objects are read, in game
/// units: what new paths must not run through, and what they may lie on.
const OBJECTS_AROUND: f32 = 512.0;

/// The most other objects read around a build: their models are read.
const MOST_OBJECTS: usize = 800;

/// The most new triangles one build may lay: more is a place too large
/// to build at once, and a sign it is laying ground the game never had.
const MOST_LAID: usize = 6_000;

/// The places of a build read and worked out.
struct Made {
    near: NearHidden,
    destinations: Vec<PlacedDestination>,
    around: Around,
    built: Built,
}

/// What building paths for `build` would do (ADR 0118), checked on the
/// setup as it is: the triangles taken out and laid, and which places
/// characters reach only with them or no longer.
pub fn path_build(options: &ScanOptions, build: &PathBuild) -> PathBuildCheck {
    let started = std::time::Instant::now();
    let made = match made(options, build) {
        Ok(made) => made,
        Err(reason) => return refused(build, reason),
    };
    let mut check = describe(build, &made);
    if check.refusal.is_none() && records(options, &made).is_err() {
        check.refusal = Some(PathBuildRefusal::NotCopied);
    }
    tracing::info!(
        plugin = build.plugin,
        location = ?build.location,
        taken_out = check.taken_out,
        laid = check.laid,
        reached = check.reached.len(),
        lost = check.lost.len(),
        refusal = ?check.refusal,
        elapsed_ms = started.elapsed().as_millis(),
        "checked paths to build"
    );
    check
}

/// The records of the meshes `build` changes, for the plugin of paths.
///
/// # Errors
///
/// Why it cannot be built.
pub(crate) fn build_records(
    options: &ScanOptions,
    build: &PathBuild,
) -> Result<Vec<NavmeshRecord>, PathBuildRefusal> {
    let made = made(options, build)?;
    if made.built.repair.navmeshes.is_empty() {
        return Err(PathBuildRefusal::NothingToDo);
    }
    if made.built.repair.added() > 0 && made.built.repair.laid.is_empty() {
        return Err(PathBuildRefusal::NothingJoins);
    }
    records(options, &made)
}

/// The records of what `made` changes.
fn records(options: &ScanOptions, made: &Made) -> Result<Vec<NavmeshRecord>, PathBuildRefusal> {
    let repaired: Vec<Repaired<'_>> = made
        .built
        .repair
        .navmeshes
        .iter()
        .filter_map(|mesh| {
            Some(Repaired {
                before: made.near.navmeshes.get(mesh.navmesh)?,
                after: &mesh.after,
                removed: &mesh.removed,
                water: &mesh.water,
            })
        })
        .collect();
    let reader = reader(options).ok_or(PathBuildRefusal::NotRead)?;
    let reader = reader.lock().map_err(|_| PathBuildRefusal::NotRead)?;
    let found = reader.navmesh_records(&made.around, &repaired);
    if found.len() < repaired.len() {
        return Err(PathBuildRefusal::NotCopied);
    }
    Ok(found)
}

/// Reads the place of `build` and builds its paths.
fn made(options: &ScanOptions, build: &PathBuild) -> Result<Made, PathBuildRefusal> {
    let game = options.game().map_err(|_| PathBuildRefusal::NotRead)?;
    if mallet_game_bethesda::moves::plugin_format(game).is_none() {
        return Err(PathBuildRefusal::OtherGame);
    }
    let wanted: HashSet<RecordId> = build.objects.iter().map(record_id).collect();
    let reader = reader(options).ok_or(PathBuildRefusal::NotRead)?;
    let mut reader = reader.lock().map_err(|_| PathBuildRefusal::NotRead)?;
    let mut around = Around::default();
    let (objects, cell) = match &build.location {
        PathLocation::Exterior { world, x, y } => {
            let cells = around.worlds.entry(world.clone()).or_default();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                }
            }
            // Game coordinates are far below 2^24.
            #[allow(clippy::cast_precision_loss)]
            let centre = [
                (x.saturating_mul(4096).saturating_add(2048)) as f32,
                (y.saturating_mul(4096).saturating_add(2048)) as f32,
            ];
            (reader.objects(world, centre, 4096.0), None)
        }
        PathLocation::Interior { cell } => {
            let id = reader
                .interior_cell(cell)
                .ok_or(PathBuildRefusal::NotRead)?;
            around.interiors.insert(id.clone());
            (reader.interior(cell), Some(id))
        }
    };
    let new: Vec<_> = objects
        .iter()
        .filter(|object| wanted.contains(&object.id))
        .collect();
    if new.is_empty() {
        return Err(PathBuildRefusal::NotRead);
    }
    let (mut west, mut south, mut east, mut north) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for object in &new {
        (west, east) = (west.min(object.position[0]), east.max(object.position[0]));
        (south, north) = (south.min(object.position[1]), north.max(object.position[1]));
    }
    let near_new = |position: [f32; 3]| {
        position[0] >= west - OBJECTS_AROUND
            && position[0] <= east + OBJECTS_AROUND
            && position[1] >= south - OBJECTS_AROUND
            && position[1] <= north + OBJECTS_AROUND
    };
    let mut placed: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    let mut others: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    for object in &objects {
        let mine = wanted.contains(&object.id);
        if !mine && (!near_new(object.position) || others.len() >= MOST_OBJECTS) {
            continue;
        }
        let shape = ObjectShape::of(&mut reader, object);
        if shape.model.is_none() && shape.bounds.is_none() {
            continue;
        }
        let Some(found) = placed_object(object, cell.as_ref()) else {
            continue;
        };
        if mine {
            placed.push((found, shape));
        } else {
            others.push((found, shape));
        }
    }
    let (near, destinations) = reader.navmeshes_to_repair_with_destinations(&around);
    drop(reader);
    let all: Vec<(PlacedObject, ObjectShape)> = placed.iter().chain(&others).cloned().collect();
    let meshes: BTreeMap<String, ModelMesh> =
        crate::reach::meshes_of(options, &all).ok_or(PathBuildRefusal::NotRead)?;
    let new_hidden: Vec<Hidden<'_>> = placed
        .iter()
        .map(|(object, shape)| shape.hidden(object, &meshes))
        .collect();
    let around_hidden: Vec<Hidden<'_>> = others
        .iter()
        .map(|(object, shape)| shape.hidden(object, &meshes))
        .collect();
    let result = navmesh_repair::build(&near, &new_hidden, &around_hidden);
    drop(new_hidden);
    drop(around_hidden);
    if result.too_large || result.repair.added() > MOST_LAID {
        return Err(PathBuildRefusal::TooLarge);
    }
    Ok(Made {
        near,
        destinations,
        around,
        built: result,
    })
}

/// What `made` does, for the window.
fn describe(build: &PathBuild, made: &Made) -> PathBuildCheck {
    let repair = &made.built.repair;
    let before: Vec<NavmeshShape> = made
        .near
        .navmeshes
        .iter()
        .filter(|shape| shape.used)
        .cloned()
        .collect();
    let mut changed: BTreeMap<usize, &NavmeshShape> = repair
        .navmeshes
        .iter()
        .map(|mesh| (mesh.navmesh, &mesh.after))
        .collect();
    let after: Vec<NavmeshShape> = made
        .near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, shape)| changed.remove(&index).unwrap_or(shape).clone())
        .collect();
    let lost = lost_between(&before, &after, &made.destinations);
    let reached = lost_between(&after, &before, &made.destinations);
    let triangles = |shape: &NavmeshShape, numbers: &mut dyn Iterator<Item = u32>| {
        numbers
            .filter_map(|number| {
                let corners = shape.triangles.get(usize::try_from(number).ok()?)?;
                let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
                Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
            })
            .collect::<Vec<_>>()
    };
    let mut removed_triangles = Vec::new();
    let mut added_triangles = Vec::new();
    let mut navmeshes = BTreeSet::new();
    for mesh in &repair.navmeshes {
        if let Some(shape) = made.near.navmeshes.get(mesh.navmesh) {
            removed_triangles.extend(triangles(shape, &mut mesh.removed.iter().copied()));
            navmeshes.insert(shape.id.to_string());
        }
        added_triangles.extend(triangles(&mesh.after, &mut mesh.added.iter().copied()));
    }
    let laid_area: f64 = added_triangles.iter().map(flat_area).sum();
    let refusal = if repair.navmeshes.is_empty() {
        Some(PathBuildRefusal::NothingToDo)
    } else if repair.added() > 0 && repair.laid.is_empty() {
        Some(PathBuildRefusal::NothingJoins)
    } else {
        None
    };
    PathBuildCheck {
        build: build.clone(),
        refusal,
        taken_out: count(repair.removed()),
        laid: count(repair.added()),
        laid_square_metres: square_metres(laid_area),
        joined: count(repair.laid.len()),
        navmeshes: navmeshes.into_iter().collect(),
        reached,
        lost,
        removed_triangles,
        added_triangles,
    }
}

/// The names of the destinations characters reach with the paths `before`
/// and no longer with those `after`: gone or cut off.
pub(crate) fn lost_between(
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    destinations: &[PlacedDestination],
) -> Vec<String> {
    let mut names: Vec<String> = reachability(before, after, destinations)
        .reaches
        .iter()
        .filter(|reach| matches!(reach.outcome, Outcome::Gone | Outcome::CutOff))
        .filter_map(|reach| destinations.get(reach.destination))
        .map(|destination| {
            destination
                .name
                .clone()
                .unwrap_or_else(|| format!("{:?}", destination.kind).to_lowercase())
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

fn refused(build: &PathBuild, reason: PathBuildRefusal) -> PathBuildCheck {
    tracing::info!(
        plugin = build.plugin,
        location = ?build.location,
        ?reason,
        "paths to build refused"
    );
    PathBuildCheck {
        build: build.clone(),
        refusal: Some(reason),
        taken_out: 0,
        laid: 0,
        laid_square_metres: 0,
        joined: 0,
        navmeshes: Vec::new(),
        reached: Vec::new(),
        lost: Vec::new(),
        removed_triangles: Vec::new(),
        added_triangles: Vec::new(),
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The area of a triangle seen from above, in square game units.
fn flat_area([a, b, c]: &[[i32; 3]; 3]) -> f64 {
    let at = |corner: &[i32; 3]| [f64::from(corner[0]), f64::from(corner[1])];
    let ([ax, ay], [bx, by], [cx, cy]) = (at(a), at(b), at(c));
    ((bx - ax) * (cy - ay) - (cx - ax) * (by - ay)).abs() / 2.0
}

/// Square game units in whole square metres, rounded up.
fn square_metres(area: f64) -> u32 {
    let metres = (area / (70.0 * 70.0)).ceil();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = metres.clamp(0.0, f64::from(u32::MAX)) as u32;
    whole
}
