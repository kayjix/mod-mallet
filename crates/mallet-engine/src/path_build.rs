//! Paths built for objects a mod placed without laying any (ADR 0118): the
//! check the page of paths asks for, and the records the plugin of paths
//! carries. Experimental. Only reads; the plugin is written into the
//! patch's archive.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mallet_analysis::navmesh_repair::{self, Built};
use mallet_analysis::reachability::{Outcome, SpotState, reach_spots, reachability};
use mallet_analysis::walkways::Hidden;
use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_core::moves::ObjectMove;
use mallet_core::path_build::{
    PathBuild, PathBuildCheck, PathBuildJoints, PathBuildQuality, PathBuildRefusal,
};
use mallet_core::paths_between::PathLocation;
use mallet_game_bethesda::navmesh_created::Created;
use mallet_game_bethesda::navmesh_records::{AddedDoor, NavmeshRecord, Repaired};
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

/// The last region laid anew that the window asked about, so that the reach
/// check right after it does not read and lay the same region again.
static LAST_RELAY: Mutex<Option<(String, Instant, Arc<Made>)>> = Mutex::new(None);

/// How long the last region laid anew is kept for the reach check after it.
const RELAY_KEPT: Duration = Duration::from_secs(60);

/// The checks made lately, by [`relay_key`]: the same place asked about again
/// (a card opened a second time, the same region checked from the list and
/// from its view) is answered from here instead of being read and laid again.
/// Forgotten with the other reads of the setup ([`forget`]).
static CHECKED: Mutex<Vec<Checked>> = Mutex::new(Vec::new());

/// A check made: its key, what it found, and the region it laid, if a region
/// laid anew.
type Checked = (String, PathBuildCheck, Option<Arc<Made>>);

/// How many checks are kept: each holds the paths around its place.
const CHECKS_KEPT: usize = 4;

/// Forgets the checks kept, so that places are read anew from the setup as it
/// now is.
pub(crate) fn forget() {
    if let Ok(mut kept) = CHECKED.lock() {
        kept.clear();
    }
    // The region last laid was read from the setup as it was: it must not
    // answer a reach check after the setup changed.
    if let Ok(mut last) = LAST_RELAY.lock() {
        *last = None;
    }
}

/// What names a region laid anew and the setup it was read from.
fn relay_key(options: &ScanOptions, build: &PathBuild) -> Option<String> {
    Some(format!(
        "{options:?}|{}",
        serde_json::to_string(build).ok()?
    ))
}

/// The region of `build` as the last check laid it, if that was a moment ago
/// and for the same build and setup.
pub(crate) fn last_relay(options: &ScanOptions, build: &PathBuild) -> Option<Arc<Made>> {
    let key = relay_key(options, build)?;
    let kept = LAST_RELAY.lock().ok()?;
    let (found, at, made) = kept.as_ref()?;
    (*found == key && at.elapsed() < RELAY_KEPT).then(|| Arc::clone(made))
}

/// What building paths for `build` would do (ADR 0118), checked on the
/// setup as it is: the triangles taken out and laid, and which places
/// characters reach only with them or no longer.
pub fn path_build(options: &ScanOptions, build: &PathBuild) -> PathBuildCheck {
    let started = std::time::Instant::now();
    let key = relay_key(options, build);
    if let Some(key) = &key
        && let Ok(kept) = CHECKED.lock()
        && let Some((_, check, made)) = kept.iter().find(|(known, _, _)| known == key)
    {
        let (check, made) = (check.clone(), made.clone());
        drop(kept);
        // The reach check after it takes the region from here.
        if let (Some(made), Ok(mut last)) = (made, LAST_RELAY.lock()) {
            *last = Some((key.clone(), Instant::now(), made));
        }
        tracing::info!(
            location = ?build.location,
            elapsed_ms = started.elapsed().as_millis(),
            "checked paths to build (as asked a moment ago)"
        );
        return check;
    }
    let own = mallet_game_bethesda::paths_plugin::file_name();
    let made = match made_for(options, build, &own, None) {
        Ok(made) => Arc::new(made),
        Err(reason) => return refused(build, reason),
    };
    if build.relay.is_some()
        && let (Some(key), Ok(mut kept)) = (key.clone(), LAST_RELAY.lock())
    {
        *kept = Some((key, Instant::now(), Arc::clone(&made)));
    }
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
    if made.built.repair.unkept > 0 {
        // Not a fault by itself (floors over each other cross seen from
        // above), but where new paths do not join, this says where to look.
        tracing::warn!(
            location = ?build.location,
            edges = made.built.repair.unkept,
            "the nets of new paths could not keep every edge of an outline or of the paths around"
        );
    }
    // Only what was worked out is kept, not what could not be read.
    if let (Some(key), Ok(mut kept)) = (key, CHECKED.lock()) {
        kept.retain(|(known, _, _)| *known != key);
        if kept.len() >= CHECKS_KEPT {
            kept.remove(0);
        }
        kept.push((
            key,
            check.clone(),
            build.relay.is_some().then(|| Arc::clone(&made)),
        ));
    }
    check
}

/// The records of the meshes `build` changes, for the plugin of paths, and
/// the meshes as the build plans them, which the read-back proof compares the
/// written plugin with.
///
/// # Errors
///
/// Why it cannot be built.
///
/// `cuts` are triangles to take out of the meshes the build writes besides
/// what it does itself, by mesh: the buried triangles a place of "Mallet your
/// world" in the same patch cuts out. A mesh is written once, so they are
/// cut in the build's version of it.
pub(crate) fn build_records(
    options: &ScanOptions,
    build: &PathBuild,
    own: &str,
    patch: Option<(&[ObjectRef], &[ObjectMove])>,
    cuts: &BTreeMap<String, BTreeSet<u32>>,
) -> Result<(Vec<NavmeshRecord>, Vec<NavmeshShape>), PathBuildRefusal> {
    let mut made = made_for(options, build, own, patch)?;
    cut_also(&mut made, cuts);
    if made.built.repair.navmeshes.is_empty() && made.built.created.is_empty() {
        return Err(PathBuildRefusal::NothingToDo);
    }
    if made.built.repair.added() > 0 && made.built.repair.laid.is_empty() {
        return Err(PathBuildRefusal::NothingJoins);
    }
    let planned: Vec<NavmeshShape> = made
        .built
        .repair
        .navmeshes
        .iter()
        .map(|mesh| mesh.after.clone())
        .chain(made.built.created.iter().map(|mesh| mesh.shape.clone()))
        .collect();
    Ok((records(options, &made, own)?, planned))
}

/// Takes the triangles of `cuts` out of the meshes `made` changes: they keep
/// their numbers, and nothing leads onto them or away from them. Triangles
/// the build took out itself, or that the mesh as read does not have, are
/// left as they are.
fn cut_also(made: &mut Made, cuts: &BTreeMap<String, BTreeSet<u32>>) {
    if cuts.is_empty() {
        return;
    }
    for mesh in &mut made.built.repair.navmeshes {
        let Some(before) = made.near.navmeshes.get(mesh.navmesh) else {
            continue;
        };
        let Some(wanted) = cuts.get(&before.id.to_string()) else {
            continue;
        };
        let old = u32::try_from(before.triangles.len()).unwrap_or(u32::MAX);
        let fresh: Vec<u32> = wanted
            .iter()
            .copied()
            .filter(|number| *number < old && !mesh.removed.contains(number))
            .collect();
        if fresh.is_empty() {
            continue;
        }
        let mut shape = mesh.after.clone();
        shape.used = true;
        let cut = mallet_analysis::reachability::cut(
            std::slice::from_ref(&shape),
            &[mallet_analysis::walkways::Carried {
                hidden: 0,
                navmesh: 0,
                triangles: fresh.clone(),
            }],
        );
        if let Some(mut cut) = cut.into_iter().next() {
            cut.used = mesh.after.used;
            mesh.after = cut;
            mesh.removed.extend(fresh);
        }
    }
}

/// The made paths of `build`: for a region laid anew, in the world
/// as the patch leaves it, `patch` being what it hides and moves (the check
/// before the patch is written takes what the choice kept).
fn made_for(
    options: &ScanOptions,
    build: &PathBuild,
    own: &str,
    patch: Option<(&[ObjectRef], &[ObjectMove])>,
) -> Result<Made, PathBuildRefusal> {
    match (&build.relay, patch) {
        (Some(_), Some((hidden, moves))) => crate::path_relay::made(options, build, hidden, moves),
        (Some(relay), None) => {
            // The patch moves what stands on a moved object with it; the
            // check lays the paths in that same world.
            let moves = with_what_goes_along(options, build, &relay.moves);
            crate::path_relay::made(options, build, &relay.hidden, &moves)
        }
        (None, _) => made(options, build, own),
    }
}

/// How far from the middle of a build's cell, in game units, a move still
/// counts for it: what it carries may stand in the region.
const MOVES_NEAR: i32 = 8_192;

/// The moves near the place of `build` with those of what stands on the
/// moved objects and has no move of its own ([`crate::carried_moves`]), as
/// the patch adds them when it is written. Outside only; inside, and where
/// nothing goes along, `moves` as they are.
fn with_what_goes_along(
    options: &ScanOptions,
    build: &PathBuild,
    moves: &[ObjectMove],
) -> Vec<ObjectMove> {
    let PathLocation::Exterior { world, x, y } = &build.location else {
        return moves.to_vec();
    };
    let centre = [
        x.saturating_mul(4096).saturating_add(2048),
        y.saturating_mul(4096).saturating_add(2048),
    ];
    let near: Vec<ObjectMove> = moves
        .iter()
        .filter(|each| {
            each.cell.is_none()
                && each.from[0].saturating_sub(centre[0]).abs() <= MOVES_NEAR
                && each.from[1].saturating_sub(centre[1]).abs() <= MOVES_NEAR
        })
        .cloned()
        .collect();
    let mut all = moves.to_vec();
    if !near.is_empty() {
        for carried in crate::separation::carried_moves(options, world, &near) {
            if !all.iter().any(|known| known.object == carried.object) {
                all.push(carried);
            }
        }
    }
    all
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
    add_doors(&mut found, &repaired)?;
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

/// Writes the door entries a repair gave to new triangles (a door re-attached
/// to the ground laid beside it) into the records: until here they only lived
/// in the planned shapes, and a written copy lost the door. A door on a
/// triangle the record cannot number is refused, not left out.
fn add_doors(
    found: &mut [NavmeshRecord],
    repaired: &[Repaired<'_>],
) -> Result<(), PathBuildRefusal> {
    for record in found {
        let Some(mesh) = repaired
            .iter()
            .find(|mesh| mesh.before.id == record.navmesh)
        else {
            continue;
        };
        let kind = record.door_kind();
        for (triangle, door) in &mesh.after.doors {
            if mesh.before.doors.contains(&(*triangle, door.clone()))
                || mesh.removed.contains(triangle)
            {
                continue;
            }
            let Ok(triangle) = u16::try_from(*triangle) else {
                return Err(PathBuildRefusal::NotCopied);
            };
            let added = AddedDoor {
                triangle,
                kind,
                door: door.clone(),
            };
            if !record.doors_in.contains(&added) {
                record.doors_in.push(added);
            }
        }
    }
    Ok(())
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
    let (mut objects, cell) = match &build.location {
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
    let (near, destinations, swimming) = reader.navmeshes_to_repair_swimming(&around);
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
    // Nearest first: when there are more objects than can be read, the ones
    // left out are the far ones, and the build is refused (see `capped`).
    let heart = [f32::midpoint(west, east), f32::midpoint(south, north)];
    objects.sort_by(|a, b| {
        let away = |object: &mallet_game_bethesda::area::AreaObject| {
            (object.position[0] - heart[0]).hypot(object.position[1] - heart[1])
        };
        away(a).total_cmp(&away(b))
    });
    let mut capped = false;
    let mut placed: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    let mut others: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    for object in &objects {
        let mine = wanted.contains(&object.id);
        if !mine && !reaches(object.position, OBJECTS_AROUND) {
            continue;
        }
        if !mine && others.len() >= most {
            capped = true;
            continue;
        }
        let shape = ObjectShape::of(&mut reader, object);
        if shape.is_shapeless() {
            // An object asked for that has no shape could not be given
            // ground to stand on: refuse, do not drop it quietly.
            ObjectShape::without_shape(mine)?;
            continue;
        }
        let Some(found) = placed_object(object, cell.as_ref()) else {
            if mine {
                return Err(PathBuildRefusal::NotRead);
            }
            continue;
        };
        if mine {
            placed.push((found, shape));
        } else {
            others.push((found, shape));
        }
    }
    drop(reader);
    // Objects left unread would be empty space to the new paths: refuse.
    if capped {
        return Err(PathBuildRefusal::TooLarge);
    }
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
            .flat_map(|hidden| {
                let into = mallet_analysis::walkways::cells_reached(hidden);
                if into.cut {
                    tracing::warn!(
                        object = %hidden.object.id,
                        "object reaches further than the cells looked at for new paths"
                    );
                }
                into.cells
            })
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
                navmesh_repair::join_swimming(&near, &new_hidden, &around_hidden, &swimming),
            )
        } else {
            fresh_built
        }
    } else {
        navmesh_repair::join_swimming(&near, &new_hidden, &around_hidden, &swimming)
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
    keep_touched(&mut result, &near, made_new);
    Ok(Made {
        near,
        destinations,
        around,
        built: result,
    })
}

/// Drops from `built` the meshes that nothing changed in. A mesh whose only
/// change is an edge (a neighbour that led onto a cut triangle, or got the
/// link back onto a new one) is kept: without it the links run one way.
/// `keep_all` keeps every mesh, for new meshes.
pub(crate) fn keep_touched(built: &mut Built, near: &NearHidden, keep_all: bool) {
    built.repair.navmeshes.retain(|mesh| {
        keep_all
            || !mesh.removed.is_empty()
            || !mesh.added.is_empty()
            || near.navmeshes.get(mesh.navmesh) != Some(&mesh.after)
    });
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
/// the repair of the second. A mesh of the game that both change takes the
/// links `fresh` wrote onto its open edges into the repair of the second,
/// where the edge is still open there and its triangle is still part of the
/// paths. Where it is not, the new mesh gives up its link, so that no link
/// runs one way.
fn merged(mut fresh: Built, joined: Built) -> Built {
    let taken: BTreeSet<usize> = joined
        .repair
        .navmeshes
        .iter()
        .map(|mesh| mesh.navmesh)
        .collect();
    let (shared, own): (Vec<_>, Vec<_>) = std::mem::take(&mut fresh.repair.navmeshes)
        .into_iter()
        .partition(|mesh| taken.contains(&mesh.navmesh));
    fresh.repair.navmeshes = own;
    let mut repair = joined.repair;
    repair.unkept = repair.unkept.saturating_add(fresh.repair.unkept);
    for mesh in shared {
        let Some(target) = repair
            .navmeshes
            .iter_mut()
            .find(|each| each.navmesh == mesh.navmesh)
        else {
            continue;
        };
        for (number, edges) in mesh.after.edges.iter().enumerate() {
            for (edge, beyond) in edges.iter().enumerate() {
                let Beyond::Link { navmesh, triangle } = beyond else {
                    continue;
                };
                let open = u32::try_from(number).is_ok_and(|numbered| {
                    !target.removed.contains(&numbered)
                        && matches!(
                            target
                                .after
                                .edges
                                .get(number)
                                .and_then(|edges| edges.get(edge)),
                            Some(Beyond::Nothing)
                        )
                });
                if open {
                    if let Some(slot) = target
                        .after
                        .edges
                        .get_mut(number)
                        .and_then(|edges| edges.get_mut(edge))
                    {
                        *slot = beyond.clone();
                    }
                    continue;
                }
                // The new mesh no longer leads onto the triangle.
                let Some(created) = fresh
                    .created
                    .iter_mut()
                    .find(|created| &created.shape.id == navmesh)
                else {
                    continue;
                };
                let Some(own) = usize::try_from(*triangle)
                    .ok()
                    .and_then(|triangle| created.shape.edges.get_mut(triangle))
                else {
                    continue;
                };
                for slot in own.iter_mut() {
                    if matches!(slot, Beyond::Link { navmesh, triangle }
                        if *navmesh == mesh.after.id && usize::try_from(*triangle).ok() == Some(number))
                    {
                        *slot = Beyond::Nothing;
                    }
                }
            }
        }
    }
    repair.navmeshes.extend(fresh.repair.navmeshes);
    repair.navmeshes.sort_by_key(|mesh| mesh.navmesh);
    Built {
        repair,
        too_large: fresh.too_large || joined.too_large,
        created: fresh.created,
        quality: fresh.quality,
        inside_buildings: fresh
            .inside_buildings
            .saturating_add(joined.inside_buildings),
        given_back: fresh.given_back.saturating_add(joined.given_back),
        overlap_millis: fresh.overlap_millis.saturating_add(joined.overlap_millis),
        steps_across: fresh.steps_across.saturating_add(joined.steps_across),
        restored: fresh.restored.union(&joined.restored).copied().collect(),
        joints: fresh.joints.plus(joined.joints),
        timings: fresh.timings.plus(joined.timings),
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
    let timings = made.built.timings;
    tracing::debug!(
        location = ?build.location,
        collision_us = timings.collision,
        voxels_us = timings.voxels,
        filter_us = timings.filter,
        regions_us = timings.regions,
        contours_us = timings.contours,
        mesh_us = timings.mesh,
        checks_us = timings.checks,
        links_us = timings.links,
        joints_us = timings.joints,
        total_us = timings.total,
        "where the time of laying paths went"
    );
    PathBuildCheck {
        build: build.clone(),
        refusal,
        taken_out: count(repair.removed()),
        laid: count(repair.added() + created_triangles(&made.built)),
        laid_square_metres: square_metres(laid_area),
        joined: count(repair.laid.iter().filter(|laid| laid.joined > 0).count()),
        navmeshes: navmeshes.into_iter().collect(),
        reached,
        lost,
        removed_triangles,
        added_triangles,
        new_meshes: count(made_new),
        inside_buildings: made.built.inside_buildings,
        quality: rate(made, &before, &after, lost_count),
        joints: corner_joints(made.built.joints),
        apart: count(repair.laid.iter().filter(|laid| laid.joined == 0).count()),
        steps_across: made.built.steps_across,
        unkept_edges: count(repair.unkept),
    }
}

/// What the repair of corner gaps did, as the check tells it; `None` where
/// there was no corner where new paths met others at a point only.
fn corner_joints(joints: mallet_analysis::navmesh_repair::Joints) -> Option<PathBuildJoints> {
    (joints.found > 0).then_some(PathBuildJoints {
        found: joints.found,
        laid: joints.triangles,
        left: joints.left,
        steep: joints.steep,
        solid: joints.solid,
        wide: joints.wide,
        covered: joints.covered,
        misshapen: joints.misshapen,
        unread: joints.unread,
        closed_in: joints.closed_in,
    })
}

/// How far (game units) a door or marker may lie from a corner of a new
/// triangle and still count as one the new paths are to reach.
const NEAR_NEW_PATHS: f64 = 512.0;

/// How far the new meshes of `made` can be trusted: what the generator says
/// of how well they follow the ground, and how many of the doors and map
/// markers they are to reach characters reach over `after`.
fn rate(
    made: &Made,
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    lost: usize,
) -> Option<PathBuildQuality> {
    let generated = made.built.quality?;
    let (place, chosen) = chosen_doors(made, before, after)?;
    let spots: Vec<[f64; 3]> = chosen
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect();
    let reached = reach_spots(after, &chosen, &spots)
        .iter()
        .filter(|spot| spot.state == SpotState::Reached)
        .count();
    let leaning = crate::relay_through::leaning(made, &place, &chosen).proofs(!chosen.is_empty());
    // No door or marker near: where every way through the region is kept,
    // those stand in for them (`relay_through`); where one is not, nothing is
    // proved, as before.
    let (reached, of) = if chosen.is_empty() {
        crate::relay_through::proof(0, 0, crate::relay_through::through_ways(made))
    } else {
        crate::relay_through::proof(
            count(reached),
            count(chosen.len()),
            crate::relay_through::Through::default(),
        )
    };
    Some(
        PathBuildQuality::rate(
            generated.coverage,
            generated.clearance,
            reached,
            of,
            count(lost),
        )
        .leaning_on_old(leaning),
    )
}

/// The doors and map markers the new paths of `made` are to reach, and the
/// place they lie in: those within [`NEAR_NEW_PATHS`] of a new triangle that
/// the old paths `before` or the new ones `after` reach. `None` where nothing
/// new is laid.
pub(crate) fn chosen_doors(
    made: &Made,
    before: &[NavmeshShape],
    after: &[NavmeshShape],
) -> Option<(Place, Vec<PlacedDestination>)> {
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
    let near_new: Vec<PlacedDestination> = made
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
    // A door or marker the old paths did not reach either (a map marker on a
    // mountain top, far from any path) proves nothing about the new ones.
    let chosen = reached_before(before, after, near_new);
    Some((place, chosen))
}

/// Of the doors and markers near the new paths, those the old paths reached
/// or the new ones reach: one neither reaches (a map marker on a mountain top,
/// far from any path) proves nothing. One only the new paths reach counts, so
/// a gain is not thrown away with the unreachable.
fn reached_before(
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    near_new: Vec<PlacedDestination>,
) -> Vec<PlacedDestination> {
    let spots: Vec<[f64; 3]> = near_new
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect();
    let was = reach_spots(before, &near_new, &spots);
    let now = reach_spots(after, &near_new, &spots);
    near_new
        .into_iter()
        .zip(was.iter().zip(&now))
        .filter(|(_, (was, now))| {
            was.state == SpotState::Reached || now.state == SpotState::Reached
        })
        .map(|(destination, _)| destination)
        .collect()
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

pub(crate) fn refused(build: &PathBuild, reason: PathBuildRefusal) -> PathBuildCheck {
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
        inside_buildings: 0,
        quality: None,
        joints: None,
        apart: 0,
        steps_across: 0,
        unkept_edges: 0,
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_corner_joints_are_told_only_where_there_were_some() {
        use mallet_analysis::navmesh_repair::Joints;
        assert_eq!(corner_joints(Joints::default()), None);
        assert_eq!(
            corner_joints(Joints {
                found: 4,
                triangles: 3,
                left: 2,
                steep: 1,
                covered: 1,
                ..Joints::default()
            }),
            Some(PathBuildJoints {
                found: 4,
                laid: 3,
                left: 2,
                steep: 1,
                solid: 0,
                wide: 0,
                covered: 1,
                misshapen: 0,
                unread: 0,
                closed_in: 0,
            })
        );
    }

    use mallet_analysis::navmesh_repair::{CreatedMesh, PathsRepair, RepairedNavmesh};
    use mallet_game_bethesda::navmesh_records::NavmeshRecord;

    use super::*;

    fn id(local: u32) -> RecordId {
        RecordId::new("Skyrim.esm", local)
    }

    #[test]
    fn what_two_builds_make_together_counts_the_edges_neither_net_could_keep() {
        let built = |unkept: usize| Built {
            repair: PathsRepair {
                unkept,
                ..PathsRepair::default()
            },
            ..Built::default()
        };
        assert_eq!(merged(built(2), built(3)).repair.unkept, 5);
        assert_eq!(merged(Built::default(), built(3)).repair.unkept, 3);
        assert_eq!(merged(built(2), Built::default()).repair.unkept, 2);
    }

    #[test]
    fn what_two_builds_make_together_counts_what_lay_inside_buildings_of_both() {
        let one = Built {
            inside_buildings: 3,
            ..Built::default()
        };
        let other = Built {
            inside_buildings: 4,
            ..Built::default()
        };
        assert_eq!(merged(one.clone(), other.clone()).inside_buildings, 7);
        assert_eq!(merged(Built::default(), other).inside_buildings, 4);
        assert_eq!(merged(one, Built::default()).inside_buildings, 3);
    }

    fn square(local: u32) -> NavmeshShape {
        NavmeshShape {
            id: id(local),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Interior { cell: id(0x20) },
            place_name: None,
            vertices: vec![[0, 0, 0], [100, 0, 0], [0, 100, 0], [100, 100, 0]],
            triangles: vec![[0, 1, 2], [1, 3, 2]],
            edges: vec![
                [Beyond::Nothing, Beyond::Triangle(1), Beyond::Nothing],
                [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(0)],
            ],
            doors: Vec::new(),
        }
    }

    fn repaired(navmesh: usize, after: NavmeshShape) -> RepairedNavmesh {
        RepairedNavmesh {
            navmesh,
            after,
            removed: BTreeSet::new(),
            added: Vec::new(),
            water: BTreeSet::new(),
            moved: BTreeSet::new(),
            blocked: BTreeSet::new(),
        }
    }

    #[test]
    fn a_neighbour_changed_only_in_an_edge_is_kept() {
        let near = NearHidden {
            navmeshes: vec![square(1), square(2)],
            ground: Vec::new(),
        };
        let mut linked = square(1);
        linked.edges[0][0] = Beyond::Link {
            navmesh: id(2),
            triangle: 0,
        };
        let mut built = Built::default();
        built.repair.navmeshes = vec![repaired(0, linked), repaired(1, square(2))];
        keep_touched(&mut built, &near, false);
        let kept: Vec<usize> = built.repair.navmeshes.iter().map(|m| m.navmesh).collect();
        assert_eq!(kept, vec![0]);
    }

    #[test]
    fn a_link_onto_a_game_mesh_is_kept_where_the_join_left_the_edge_open() {
        let link = Beyond::Link {
            navmesh: id(9),
            triangle: 0,
        };
        let mut fresh_after = square(1);
        fresh_after.edges[0][0] = link.clone();
        fresh_after.edges[1][0] = link;
        let mut created_shape = square(9);
        created_shape.edges[0][0] = Beyond::Link {
            navmesh: id(1),
            triangle: 0,
        };
        created_shape.edges[0][1] = Beyond::Link {
            navmesh: id(1),
            triangle: 1,
        };
        let mut fresh = Built::default();
        fresh.repair.navmeshes = vec![repaired(0, fresh_after)];
        fresh.created = vec![CreatedMesh {
            shape: created_shape,
            cell: None,
            water: BTreeSet::new(),
            ledges: BTreeSet::new(),
            walls: BTreeSet::new(),
            portals: BTreeSet::new(),
        }];
        // The join cut triangle 1 and left triangle 0 as it was.
        let mut joined = Built::default();
        let mut cut = repaired(0, square(1));
        cut.removed.insert(1);
        joined.repair.navmeshes = vec![cut];
        let made = merged(fresh, joined);
        assert_eq!(made.repair.navmeshes.len(), 1);
        let after = &made.repair.navmeshes[0].after;
        assert!(matches!(after.edges[0][0], Beyond::Link { .. }));
        assert_eq!(after.edges[1][0], Beyond::Nothing);
        // The new mesh keeps the link onto the triangle that stays only.
        let shape = &made.created[0].shape;
        assert!(matches!(shape.edges[0][0], Beyond::Link { .. }));
        assert_eq!(shape.edges[0][1], Beyond::Nothing);
    }

    #[test]
    fn a_door_on_a_new_triangle_goes_into_the_record() {
        let before = square(1);
        let mut after = square(1);
        after.vertices.push([200, 0, 0]);
        after.triangles.push([1, 4, 3]);
        after
            .edges
            .push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
        let door = RecordId::new("house.esp", 0x800);
        after.doors.push((2, door.clone()));
        let none = BTreeSet::new();
        let mesh = Repaired {
            before: &before,
            after: &after,
            removed: &none,
            water: &none,
        };
        let mut found = vec![NavmeshRecord {
            navmesh: id(1),
            plugin: "Skyrim.esm".to_owned(),
            masters: Vec::new(),
            flags: 0,
            form_version: 44,
            place: before.place.clone(),
            cell: id(0x20),
            grid: None,
            fields: Vec::new(),
            relinked: Vec::new(),
            doors_out: Vec::new(),
            doors_in: Vec::new(),
            kept_flags: Vec::new(),
        }];
        add_doors(&mut found, &[mesh]).unwrap();
        assert_eq!(found[0].doors_in.len(), 1);
        assert_eq!(found[0].doors_in[0].triangle, 2);
        assert_eq!(found[0].doors_in[0].door, door);
    }

    #[test]
    fn a_door_on_a_triangle_too_high_to_number_is_refused() {
        let before = square(1);
        let mut after = square(1);
        after
            .doors
            .push((70_000, RecordId::new("house.esp", 0x800)));
        let none = BTreeSet::new();
        let mesh = Repaired {
            before: &before,
            after: &after,
            removed: &none,
            water: &none,
        };
        let mut found = vec![NavmeshRecord {
            navmesh: id(1),
            plugin: "Skyrim.esm".to_owned(),
            masters: Vec::new(),
            flags: 0,
            form_version: 44,
            place: before.place.clone(),
            cell: id(0x20),
            grid: None,
            fields: Vec::new(),
            relinked: Vec::new(),
            doors_out: Vec::new(),
            doors_in: Vec::new(),
            kept_flags: Vec::new(),
        }];
        assert_eq!(
            add_doors(&mut found, &[mesh]),
            Err(PathBuildRefusal::NotCopied)
        );
    }

    fn marker(name: &str, position: [i32; 3]) -> PlacedDestination {
        PlacedDestination {
            id: id(0x900),
            plugin: "Skyrim.esm".to_owned(),
            kind: mallet_core::reach::DestinationKind::MapMarker,
            name: Some(name.to_owned()),
            spoken: true,
            place: Place::Interior { cell: id(0x20) },
            position,
            leads_to: None,
        }
    }

    /// The map marker of Kagrenar stands on a mountain top, 300 units above
    /// the nearest path: the old paths do not reach it either, so it proves
    /// nothing about the new ones and may not keep a place from *good*.
    #[test]
    fn a_marker_the_old_paths_did_not_reach_proves_nothing() {
        let near = vec![
            marker("Near", [50, 50, 0]),
            marker("Mountain top", [50, 50, 2_000]),
        ];
        let chosen = reached_before(&[square(0x100)], &[square(0x100)], near);
        let names: Vec<_> = chosen
            .iter()
            .filter_map(|each| each.name.as_deref())
            .collect();
        assert_eq!(names, ["Near"]);
    }

    /// A door only the new paths reach is kept: it counts as reached.
    #[test]
    fn a_door_only_the_new_paths_reach_is_kept() {
        let near = vec![marker("Near", [50, 50, 0])];
        let chosen = reached_before(&[], &[square(0x100)], near);
        assert_eq!(chosen.len(), 1);
    }

    /// A doorway in a wall inside a house gets paths through it in the
    /// build of the app: the objects are handed in as the build reads them
    /// (`ObjectShape`), and the door, whose kind they carry, is an opening.
    #[test]
    #[allow(clippy::many_single_char_names)]
    fn a_doorway_in_a_wall_gets_a_path_through_it() {
        use mallet_core::facts::objects::{BaseKind, Bounds, Place, PlacedObject};

        let cell = Place::Interior { cell: id(0x10) };
        let shaped = |number: u32, min: [i32; 3], max: [i32; 3], kind: Option<BaseKind>| {
            let object = PlacedObject {
                id: id(0x800 + number),
                plugin: "House.esp".to_owned(),
                base: id(0x900 + number),
                place: cell.clone(),
                position: [0, 0, 0],
                rotation: [0, 0, 0],
                scale: 1000,
                persistent: false,
                large: false,
                moved: None,
            };
            let shape = ObjectShape {
                bounds: Some(Bounds { min, max }),
                kind,
                ..ObjectShape::default()
            };
            (object, shape)
        };
        let door = Some(BaseKind::Door);
        let placed = [
            shaped(1, [0, 0, -32], [1200, 1000, 0], None),
            shaped(2, [0, 0, 0], [1200, 24, 300], None),
            shaped(3, [0, 976, 0], [1200, 1000, 300], None),
            shaped(4, [0, 0, 0], [24, 1000, 300], None),
            shaped(5, [1176, 0, 0], [1200, 1000, 300], None),
            shaped(6, [588, 24, 0], [612, 400, 300], None),
            shaped(7, [588, 600, 0], [612, 976, 300], None),
            shaped(8, [588, 400, 0], [612, 600, 200], door),
        ];
        let meshes = BTreeMap::new();
        let solids: Vec<Hidden<'_>> = placed
            .iter()
            .map(|(object, shape)| shape.hidden(object, &meshes))
            .collect();
        let built = navmesh_repair::generate(&navmesh_repair::Generation {
            near: &NearHidden::default(),
            place: &cell,
            cells: &BTreeSet::new(),
            solids: &solids,
            destinations: &[],
            own: "Mod Mallet - Paths.esp",
        });
        let covers = |x: f64, y: f64| {
            built.created.iter().any(|mesh| {
                mesh.shape.triangles.iter().any(|corners| {
                    let at = |index: u32| {
                        mesh.shape
                            .vertices
                            .get(usize::try_from(index).unwrap_or(usize::MAX))
                            .map(|v| (f64::from(v[0]), f64::from(v[1])))
                    };
                    let (Some(a), Some(b), Some(c)) =
                        (at(corners[0]), at(corners[1]), at(corners[2]))
                    else {
                        return false;
                    };
                    let side = |p: (f64, f64), q: (f64, f64)| {
                        (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0)
                    };
                    let signs = [side(a, b), side(b, c), side(c, a)];
                    signs.iter().all(|s| *s >= 0.0) || signs.iter().all(|s| *s <= 0.0)
                })
            })
        };
        assert!(covers(300.0, 500.0) && covers(900.0, 500.0));
        assert!(covers(600.0, 500.0), "a path runs through the doorway");
    }
}
