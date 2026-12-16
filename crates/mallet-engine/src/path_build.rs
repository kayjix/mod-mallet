//! Paths built for objects a mod placed without laying any (ADR 0118): the
//! check the page of paths asks for, and the records the plugin of paths
//! carries. Experimental. Only reads; the plugin is written into the
//! patch's archive.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mallet_analysis::navmesh_repair::{self, Built};
use mallet_analysis::reachability::{Outcome, SpotState, reach_spots, reachability};
use mallet_analysis::walkways::Hidden;
use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_core::moves::ObjectMove;
use mallet_core::path_build::{PathBuild, PathBuildCheck, PathBuildQuality, PathBuildRefusal};
use mallet_core::paths_between::PathLocation;
use mallet_game_bethesda::navmesh_created::Created;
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

/// The most triangles new meshes may have together: a cell of a city has
/// up to about 8,000 and a mesh holds 65,000 at most.
const MOST_CREATED: usize = 40_000;

/// The most objects read where new meshes are made: everything that stands in
/// the cells is a wall or a floor to them.
const MOST_OBJECTS_FOR_NEW_MESHES: usize = 4_000;

/// The most new triangles one build may lay: more is a place too large
/// to build at once, and a sign it is laying ground the game never had.
const MOST_LAID: usize = 12_000;

/// The places of a build read and worked out.
pub(crate) struct Made {
    pub(crate) near: NearHidden,
    pub(crate) destinations: Vec<PlacedDestination>,
    pub(crate) around: Around,
    pub(crate) built: Built,
}

/// What building paths for `build` would do (ADR 0118), checked on the
/// setup as it is: the triangles taken out and laid, and which places
/// characters reach only with them or no longer.
pub fn path_build(options: &ScanOptions, build: &PathBuild) -> PathBuildCheck {
    let started = std::time::Instant::now();
    let own = mallet_game_bethesda::paths_plugin::file_name();
    let made = match made_for(options, build, &own, None) {
        Ok(made) => made,
        Err(reason) => return refused(build, reason),
    };
    let mut check = describe(build, &made);
    if check.refusal.is_none() && records(options, &made, &own).is_err() {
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
    own: &str,
    patch: Option<(&[ObjectRef], &[ObjectMove])>,
) -> Result<Vec<NavmeshRecord>, PathBuildRefusal> {
    let made = made_for(options, build, own, patch)?;
    if made.built.repair.navmeshes.is_empty() && made.built.created.is_empty() {
        return Err(PathBuildRefusal::NothingToDo);
    }
    if made.built.repair.added() > 0 && made.built.repair.laid.is_empty() {
        return Err(PathBuildRefusal::NothingJoins);
    }
    records(options, &made, own)
}

/// The made paths of `build`: for a region laid anew (package 2C), in the world
/// as the patch leaves it, `patch` being what it hides and moves (the check
/// before the patch is written takes what the choice kept).
fn made_for(
    options: &ScanOptions,
    build: &PathBuild,
    own: &str,
    patch: Option<(&[ObjectRef], &[ObjectMove])>,
) -> Result<Made, PathBuildRefusal> {
    match &build.relay {
        Some(relay) => {
            let (hidden, moves) = patch.unwrap_or((&relay.hidden, &relay.moves));
            crate::path_relay::made(options, build, hidden, moves)
        }
        None => made(options, build, own),
    }
}

/// The records of what `made` changes.
pub(crate) fn records(
    options: &ScanOptions,
    made: &Made,
    own: &str,
) -> Result<Vec<NavmeshRecord>, PathBuildRefusal> {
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
    let mut found = reader.navmesh_records(&made.around, &repaired);
    if found.len() < repaired.len() {
        return Err(PathBuildRefusal::NotCopied);
    }
    let created: Vec<Created<'_>> = made
        .built
        .created
        .iter()
        .map(|mesh| Created {
            shape: &mesh.shape,
            grid: mesh.cell,
            water: &mesh.water,
        })
        .collect();
    let new = reader.created_records(&created, own);
    if new.len() < created.len() {
        return Err(PathBuildRefusal::NotCopied);
    }
    found.extend(new);
    Ok(found)
}

/// Reads the place of `build` and builds its paths: new meshes for the cells
/// that have none (ADR 0119), and, where the cells have meshes, the
/// repair of ADR 0118.
#[allow(clippy::too_many_lines)]
fn made(options: &ScanOptions, build: &PathBuild, own: &str) -> Result<Made, PathBuildRefusal> {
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
        // Things the game starts switched off (by their own flag or by an
        // enable parent that is) are not in the world: nothing to build for.
        if let PathLocation::Exterior { world, x, y } = &build.location {
            #[allow(clippy::cast_precision_loss)]
            let centre = [
                (x.saturating_mul(4096).saturating_add(2048)) as f32,
                (y.saturating_mul(4096).saturating_add(2048)) as f32,
            ];
            let off = reader.switched_off(world, centre, 4096.0);
            if wanted.iter().any(|id| off.contains(id)) {
                return Err(PathBuildRefusal::SwitchedOff);
            }
        }
        return Err(PathBuildRefusal::NotRead);
    }
    let (near, destinations) = reader.navmeshes_to_repair_with_destinations(&around);
    let (mut west, mut south, mut east, mut north) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for object in &new {
        (west, east) = (west.min(object.position[0]), east.max(object.position[0]));
        (south, north) = (south.min(object.position[1]), north.max(object.position[1]));
    }
    // The cells the objects stand in and those next to them: new meshes may
    // be needed there, and then everything that stands there is read.
    let candidates = navmesh_repair::cells_of_box(
        [f64::from(west) - 256.0, f64::from(south) - 256.0],
        [f64::from(east) + 256.0, f64::from(north) + 256.0],
    );
    let mut place_of_new = None;
    for object in &new {
        if let Some(found) = placed_object(object, cell.as_ref()) {
            place_of_new = Some(found.place.clone());
            break;
        }
    }
    let place = place_of_new.ok_or(PathBuildRefusal::NotRead)?;
    let have = navmesh_repair::cells_with_meshes(&near, &place);
    let outside = matches!(place, Place::Exterior { .. });
    let missing_inside = !outside
        && !near
            .navmeshes
            .iter()
            .any(|shape| shape.used && shape.place == place);
    let missing: BTreeSet<(i32, i32)> = if outside {
        candidates.difference(&have).copied().collect()
    } else {
        BTreeSet::new()
    };
    let (box_west, box_south, box_east, box_north) = if missing.is_empty() {
        (west, south, east, north)
    } else {
        let low = missing
            .iter()
            .fold((i32::MAX, i32::MAX), |(x, y), (cx, cy)| {
                (x.min(*cx), y.min(*cy))
            });
        let high = missing
            .iter()
            .fold((i32::MIN, i32::MIN), |(x, y), (cx, cy)| {
                (x.max(*cx), y.max(*cy))
            });
        #[allow(clippy::cast_precision_loss)]
        let side = |value: i32| (value as f32) * 4096.0;
        (
            west.min(side(low.0) - 128.0),
            south.min(side(low.1) - 128.0),
            east.max(side(high.0 + 1) + 128.0),
            north.max(side(high.1 + 1) + 128.0),
        )
    };
    let reaches = |position: [f32; 3], margin: f32| {
        position[0] >= box_west - margin
            && position[0] <= box_east + margin
            && position[1] >= box_south - margin
            && position[1] <= box_north + margin
    };
    let most = if missing.is_empty() && !missing_inside {
        MOST_OBJECTS
    } else {
        MOST_OBJECTS_FOR_NEW_MESHES
    };
    let mut placed: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    let mut others: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    for object in &objects {
        let mine = wanted.contains(&object.id);
        if !mine && (!reaches(object.position, OBJECTS_AROUND) || others.len() >= most) {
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
    // Which cells need meshes of their own: those the objects reach that
    // have none.
    let wanted_cells: BTreeSet<(i32, i32)> = if outside {
        new_hidden
            .iter()
            .flat_map(|hidden| mallet_analysis::walkways::cells_reached(hidden))
            .collect()
    } else {
        BTreeSet::new()
    };
    let fresh: BTreeSet<(i32, i32)> = wanted_cells.difference(&have).copied().collect();
    let in_cells_with_meshes = wanted_cells.iter().any(|cell| have.contains(cell));
    let made_new = !fresh.is_empty() || missing_inside;
    let mut result = if made_new {
        let solids: Vec<Hidden<'_>> = placed
            .iter()
            .chain(&others)
            .filter(|(_, shape)| !shape.passable)
            .map(|(object, shape)| shape.hidden(object, &meshes))
            .collect();
        let fresh_built = navmesh_repair::generate(&navmesh_repair::Generation {
            near: &near,
            place: &place,
            cells: &fresh,
            solids: &solids,
            destinations: &destinations,
            own,
        });
        if in_cells_with_meshes || !outside && !missing_inside {
            merged(
                fresh_built,
                navmesh_repair::join(&near, &new_hidden, &around_hidden),
            )
        } else {
            fresh_built
        }
    } else {
        navmesh_repair::join(&near, &new_hidden, &around_hidden)
    };
    drop(new_hidden);
    drop(around_hidden);
    if result.too_large
        || result.repair.added() > MOST_LAID
        || created_triangles(&result) > MOST_CREATED
    {
        return Err(PathBuildRefusal::TooLarge);
    }
    // New meshes: the ones that are in the way of nobody are no loss.
    result
        .repair
        .navmeshes
        .retain(|mesh| !mesh.removed.is_empty() || !mesh.added.is_empty() || made_new);
    Ok(Made {
        near,
        destinations,
        around,
        built: result,
    })
}

/// The new triangles of the new meshes of `built`.
fn created_triangles(built: &Built) -> usize {
    built
        .created
        .iter()
        .map(|mesh| mesh.shape.triangles.len())
        .sum()
}

/// What `fresh` and `joined` make together: the new meshes of the first and
/// the repair of the second. A mesh of the game that both change is left to
/// the second.
fn merged(mut fresh: Built, joined: Built) -> Built {
    let taken: BTreeSet<usize> = joined
        .repair
        .navmeshes
        .iter()
        .map(|mesh| mesh.navmesh)
        .collect();
    fresh
        .repair
        .navmeshes
        .retain(|mesh| !taken.contains(&mesh.navmesh));
    let mut repair = joined.repair;
    repair.navmeshes.extend(fresh.repair.navmeshes);
    repair.navmeshes.sort_by_key(|mesh| mesh.navmesh);
    Built {
        repair,
        columns: joined.columns,
        too_large: fresh.too_large || joined.too_large,
        created: fresh.created,
        quality: fresh.quality,
    }
}

/// What `made` does, for the window.
pub(crate) fn describe(build: &PathBuild, made: &Made) -> PathBuildCheck {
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
    let mut after: Vec<NavmeshShape> = made
        .near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, shape)| changed.remove(&index).unwrap_or(shape).clone())
        .collect();
    after.extend(made.built.created.iter().map(|mesh| mesh.shape.clone()));
    let lost = lost_between(&before, &after, &made.destinations);
    let lost_count = lost.len();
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
    for mesh in &made.built.created {
        added_triangles.extend(triangles(
            &mesh.shape,
            &mut (0..count(mesh.shape.triangles.len())),
        ));
        navmeshes.insert(mesh.shape.id.to_string());
    }
    let laid_area: f64 = added_triangles.iter().map(flat_area).sum();
    let made_new = made.built.created.len();
    let refusal = if repair.navmeshes.is_empty() && made_new == 0 {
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
        laid: count(repair.added() + created_triangles(&made.built)),
        laid_square_metres: square_metres(laid_area),
        joined: count(repair.laid.len()),
        navmeshes: navmeshes.into_iter().collect(),
        reached,
        lost,
        removed_triangles,
        added_triangles,
        new_meshes: count(made_new),
        quality: rate(made, &after, lost_count),
    }
}

/// How far (game units) a door or marker may lie from a corner of a new
/// triangle and still count as one the new paths are to reach.
const NEAR_NEW_PATHS: f64 = 512.0;

/// How far the new meshes of `made` can be trusted: what the generator says
/// of how well they follow the ground, and how many of the doors and map
/// markers they are to reach characters reach over `after`.
fn rate(made: &Made, after: &[NavmeshShape], lost: usize) -> Option<PathBuildQuality> {
    let generated = made.built.quality?;
    // Where the new triangles lie: the new meshes, and what is laid into the
    // meshes of the game.
    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut place = None;
    let mut note = |shape: &NavmeshShape, numbers: &mut dyn Iterator<Item = u32>| {
        for number in numbers {
            let Some(corners) = usize::try_from(number)
                .ok()
                .and_then(|number| shape.triangles.get(number))
            else {
                continue;
            };
            for corner in corners {
                if let Some([x, y, _]) = usize::try_from(*corner)
                    .ok()
                    .and_then(|corner| shape.vertices.get(corner))
                {
                    let (x, y) = (f64::from(*x), f64::from(*y));
                    points.push([x, y]);
                    place.get_or_insert_with(|| shape.place.clone());
                }
            }
        }
    };
    for mesh in &made.built.created {
        note(&mesh.shape, &mut (0..count(mesh.shape.triangles.len())));
    }
    for mesh in &made.built.repair.navmeshes {
        note(&mesh.after, &mut mesh.added.iter().copied());
    }
    let place = place?;
    let chosen: Vec<PlacedDestination> = made
        .destinations
        .iter()
        .filter(|destination| {
            destination.place == place
                && matches!(
                    destination.kind,
                    mallet_core::reach::DestinationKind::Door
                        | mallet_core::reach::DestinationKind::MapMarker
                )
        })
        .filter(|destination| {
            let [x, y, _] = destination.position.map(f64::from);
            points
                .iter()
                .any(|[px, py]| (px - x).hypot(py - y) <= NEAR_NEW_PATHS)
        })
        .cloned()
        .collect();
    let spots: Vec<[f64; 3]> = chosen
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect();
    let reached = reach_spots(after, &chosen, &spots)
        .iter()
        .filter(|spot| spot.state == SpotState::Reached)
        .count();
    Some(PathBuildQuality::rate(
        generated.coverage,
        generated.clearance,
        count(reached),
        count(chosen.len()),
        count(lost),
    ))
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
        new_meshes: 0,
        quality: None,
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
