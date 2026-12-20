//! The paths carried along with moved objects (ADR 0096): for the move
//! panel, what a move does to the paths characters walk on and where they
//! still go; for the plugin of paths, the navigation mesh records. Only
//! reads.
//!
//! The objects are read as they stand without Mod Mallet's plugins of
//! moves, and the meshes without its plugins of paths, so that a move is
//! always worked out from where the game had the object.

use std::collections::{BTreeMap, HashSet};

use mallet_analysis::navmesh_repair::{self, Moved, PathsRepair};
use mallet_analysis::reachability;
use mallet_analysis::walkways::{self, Hidden};
use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::{Bounds, PlacedObject};
use mallet_core::grid::whole;
use mallet_core::moves::{MovedPaths, ObjectMove};
use mallet_core::reach::{ReachAfter, WalkwayReach};
use mallet_core::walkway_repair::RepairedPaths;
use mallet_game_bethesda::area::AreaObject;
use mallet_game_bethesda::navmesh_records::{AddedDoor, NavmeshRecord, Repaired};
use mallet_game_bethesda::walkways::{Around, Swimming};

use crate::ScanOptions;
use crate::area::reader;
use crate::walkways::{ObjectShape, SEARCH_RADIUS, placed_object, record_id};

/// How far around where a moved object stood and now stands the objects
/// that stay are read as what new paths must not run into, in game units
/// (about 11 m): further than the paths are laid.
const STANDING_REACH: f32 = 768.0;

/// The most objects that stay read as obstacles: their models are read.
const MOST_STANDING: usize = 400;

/// What a move is worked out on: the objects as they stood, their models,
/// and the paths and places characters go of the cells around.
struct Area {
    /// Inside, the cell.
    cell: Option<RecordId>,
    /// Every object around, as it stood.
    around_objects: Vec<AreaObject>,
    /// The moved objects found, as they stood, with their moves.
    moved: Vec<(Shaped, ObjectMove)>,
    /// The objects the patch hides there.
    hidden: Vec<Shaped>,
    /// The objects that stay near the moved ones.
    standing: Vec<Shaped>,
    /// How many more stood near them than [`MOST_STANDING`] and were not read.
    standing_left_out: usize,
    /// How many moved objects were not found or have no model.
    moves_not_found: usize,
    /// The models read.
    meshes: BTreeMap<String, ModelMesh>,
    /// Every version of the meshes of the cells around.
    near: NearHidden,
    /// By mesh of `near`, the triangles the plugins flag as water: characters
    /// swim there, and what is laid where such a triangle was taken out is
    /// water too.
    swimming: Swimming,
    /// The places characters walk to there.
    destinations: Vec<PlacedDestination>,
    /// The cells read.
    around: Around,
}

/// An object as it stood, with its model and, where the model cannot be
/// read, the box its record gives.
#[derive(Debug, Clone)]
struct Shaped {
    object: PlacedObject,
    model: Option<String>,
    bounds: Option<Bounds>,
}

impl Area {
    fn shape<'a>(&'a self, shaped: &'a Shaped) -> Hidden<'a> {
        let mesh = shaped
            .model
            .as_ref()
            .and_then(|model| self.meshes.get(model));
        Hidden {
            object: &shaped.object,
            mesh,
            bounds: mesh.is_none().then_some(shaped.bounds.as_ref()).flatten(),
            kind: None,
        }
    }

    /// The repair of the paths: those over hidden objects as ADR 0058
    /// repairs them, those on moved objects carried along.
    fn repair(&self) -> PathsRepair {
        let moved: Vec<Moved<'_>> = self
            .moved
            .iter()
            .map(|(shaped, each)| Moved {
                object: self.shape(shaped),
                offset: each.offset.map(f64::from),
                turn: f64::from(each.turn),
            })
            .collect();
        let moved_objects: Vec<Hidden<'_>> = self
            .moved
            .iter()
            .map(|(shaped, _)| self.shape(shaped))
            .collect();
        let hidden: Vec<Hidden<'_>> = self
            .hidden
            .iter()
            .map(|shaped| self.shape(shaped))
            .collect();
        let standing: Vec<Hidden<'_>> = self
            .standing
            .iter()
            .map(|shaped| self.shape(shaped))
            .collect();
        let carried = walkways::carried(&hidden, &self.near);
        let carried_moved = walkways::carried(&moved_objects, &self.near);
        navmesh_repair::repair_with_moves_swimming(
            &self.near,
            &hidden,
            &carried,
            &moved,
            &carried_moved,
            &standing,
            &self.swimming,
        )
    }

    /// Where a point that stood with the moved object `index` stands now.
    fn carry(&self, index: usize, point: [f64; 3]) -> Option<[f64; 3]> {
        let (shaped, each) = self.moved.get(index)?;
        Some(
            Moved {
                object: Hidden {
                    object: &shaped.object,
                    mesh: None,
                    bounds: None,
                    kind: None,
                },
                offset: each.offset.map(f64::from),
                turn: f64::from(each.turn),
            }
            .carry(point),
        )
    }
}

/// Reads what the `moves` in the worldspace `place` near `centre`, or,
/// without a centre, in the interior cell `place`, are worked out on, with
/// the objects of `hidden` that stand there. `None` if the setup cannot be
/// read.
fn read_area(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    moves: &[ObjectMove],
    hidden: &[ObjectRef],
) -> Option<Area> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let (around_objects, cell) = if let Some(centre) = centre {
        (reader.objects(place, centre, SEARCH_RADIUS), None)
    } else {
        let cell = reader.interior_cell(place)?;
        (reader.interior(place), Some(cell))
    };
    let by_id: BTreeMap<&RecordId, &AreaObject> = around_objects
        .iter()
        .map(|object| (&object.id, object))
        .collect();
    let mut found_moves = Vec::new();
    let mut moves_not_found = 0;
    for each in moves.iter().filter(|each| !each.is_still()) {
        let Some(object) = by_id.get(&record_id(&each.object)) else {
            moves_not_found += 1;
            continue;
        };
        if let Some(shaped) = shaped(&mut reader, object, cell.as_ref()) {
            found_moves.push((shaped, each.clone()));
        } else {
            moves_not_found += 1;
        }
    }
    let moved_ids: HashSet<RecordId> = found_moves
        .iter()
        .map(|(shaped, _)| shaped.object.id.clone())
        .collect();
    let hidden_ids: HashSet<RecordId> = hidden
        .iter()
        .map(record_id)
        .filter(|id| !moved_ids.contains(id))
        .collect();
    let mut hidden_found = Vec::new();
    for object in around_objects
        .iter()
        .filter(|object| hidden_ids.contains(&object.id))
    {
        hidden_found.extend(shaped(&mut reader, object, cell.as_ref()));
    }
    // Where the moved objects stood and stand now.
    let spots: Vec<[f32; 2]> = found_moves
        .iter()
        .flat_map(|(shaped, each)| {
            let [x, y, _] = shaped.object.position.map(as_f32);
            [
                [x, y],
                [x + as_f32(each.offset[0]), y + as_f32(each.offset[1])],
            ]
        })
        .collect();
    let skip: HashSet<&RecordId> = moved_ids.iter().chain(&hidden_ids).collect();
    let (standing, standing_left_out) =
        standing_near(&mut reader, &around_objects, &spots, &skip, cell.as_ref());
    warn_left_out(place, moves_not_found, standing_left_out);
    let around = cells_around(place, cell.as_ref(), &spots);
    let (near, destinations, swimming) = if found_moves.is_empty() {
        (NearHidden::default(), Vec::new(), Vec::new())
    } else {
        reader.navmeshes_to_repair_swimming(&around)
    };
    drop(reader);

    let all: Vec<(PlacedObject, ObjectShape)> = found_moves
        .iter()
        .map(|(shaped, _)| shaped)
        .chain(&hidden_found)
        .chain(&standing)
        .map(|shaped| {
            (
                shaped.object.clone(),
                ObjectShape {
                    model: shaped.model.clone(),
                    bounds: shaped.bounds,
                    passable: false,
                    kind: None,
                },
            )
        })
        .collect();
    let meshes = crate::reach::meshes_of(options, &all)?;
    Some(Area {
        cell,
        around_objects,
        moved: found_moves,
        hidden: hidden_found,
        standing,
        standing_left_out,
        moves_not_found,
        meshes,
        near,
        swimming,
        destinations,
        around,
    })
}

/// Says in the log what a read left out: moved objects not found or without
/// a model (their paths are not carried along), and objects standing near
/// them beyond the most that is read (the paths may run into those).
fn warn_left_out(place: &str, moves_not_found: usize, standing_left_out: usize) {
    if moves_not_found > 0 {
        tracing::warn!(
            place,
            moves_not_found,
            "moved objects not found or without a model: their paths are not carried along"
        );
    }
    if standing_left_out > 0 {
        tracing::warn!(
            place,
            standing_left_out,
            most = MOST_STANDING,
            "more objects stand near the moved ones than are read: the paths may run into the rest"
        );
    }
}

/// An object read up close as the analyses know it, with its model and
/// box; `None` if it has no model to draw or lies nowhere.
fn shaped(
    reader: &mut mallet_game_bethesda::area::AreaReader,
    object: &AreaObject,
    cell: Option<&RecordId>,
) -> Option<Shaped> {
    let base = reader.base(&object.base)?;
    let (model, bounds) = (base.model.clone(), base.bounds);
    Some(Shaped {
        object: placed_object(object, cell)?,
        model: (!model.is_empty()).then_some(model),
        bounds,
    })
}

/// The objects of `objects` with a model that stand within
/// [`STANDING_REACH`] of one of `spots`, but those of `skip`: what new
/// paths must not run into, and how many more there are than
/// [`MOST_STANDING`] allows, which are left out.
fn standing_near(
    reader: &mut mallet_game_bethesda::area::AreaReader,
    objects: &[AreaObject],
    spots: &[[f32; 2]],
    skip: &HashSet<&RecordId>,
    cell: Option<&RecordId>,
) -> (Vec<Shaped>, usize) {
    let near_spot = |object: &AreaObject| {
        spots.iter().any(|[x, y]| {
            (object.position[0] - x).abs() <= STANDING_REACH
                && (object.position[1] - y).abs() <= STANDING_REACH
        })
    };
    let mut standing = Vec::new();
    let mut left_out = 0;
    for object in objects {
        if skip.contains(&object.id) || !near_spot(object) {
            continue;
        }
        if standing.len() >= MOST_STANDING {
            left_out += 1;
            continue;
        }
        standing.extend(shaped(reader, object, cell));
    }
    (standing, left_out)
}

/// The cells to read: inside the cell, outside those of `spots` and
/// around them.
fn cells_around(place: &str, cell: Option<&RecordId>, spots: &[[f32; 2]]) -> Around {
    let mut around = Around::default();
    if let Some(cell) = cell {
        around.interiors.insert(cell.clone());
        return around;
    }
    let cells = around.worlds.entry(place.to_owned()).or_default();
    for [x, y] in spots {
        let (column, row) = (
            mallet_core::grid::cell_of(*x),
            mallet_core::grid::cell_of(*y),
        );
        for dx in -1..=1 {
            for dy in -1..=1 {
                cells.insert((column + dx, row + dy));
            }
        }
    }
    around
}

/// What moving objects by `moves` does to the paths characters walk on
/// (ADR 0096), for the move panel: the objects stand in the worldspace
/// `place` near `centre`, or, without a centre, in the interior cell
/// `place`; `hidden` are the objects the patch hides, whose paths are
/// repaired as it repairs them. `None` if the setup cannot be read.
pub fn moved_walkways(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    moves: &[ObjectMove],
    hidden: &[ObjectRef],
) -> Option<MovedPaths> {
    let started = std::time::Instant::now();
    let area = read_area(options, place, centre, moves, hidden)?;
    let repair = area.repair();
    let after = after_shapes(&area.near, &repair);

    // What quests and routines send characters to, and the destinations
    // that move with their objects.
    let mut destinations = area.destinations.clone();
    let mut used_by: BTreeMap<RecordId, String> = BTreeMap::new();
    if !area.moved.is_empty() {
        crate::reach::add_used(
            options,
            place,
            &area.around_objects,
            area.cell.as_ref(),
            &mut destinations,
            &mut used_by,
        );
    }
    let moved_index: BTreeMap<&RecordId, usize> = area
        .moved
        .iter()
        .enumerate()
        .map(|(index, (shaped, _))| (&shaped.object.id, index))
        .collect();
    let now: Vec<PlacedDestination> = destinations
        .iter()
        .map(|destination| {
            let mut now = destination.clone();
            if let Some(index) = moved_index.get(&destination.id)
                && let Some(point) = area.carry(*index, destination.position.map(f64::from))
            {
                now.position = point.map(whole);
            }
            now
        })
        .collect();
    let found = if repair.navmeshes.is_empty() {
        reachability::Reachability::default()
    } else {
        reachability::reachability_moved(&area.near.navmeshes, &after, &destinations, &now)
    };
    let inside = area.cell.is_some();
    let changes = crate::reach::changes_of(&found, &destinations, &used_by, |destination| {
        crate::reach::cell_name(place, inside, destination)
    });
    let paths = summary(
        place,
        &area,
        &repair,
        WalkwayReach {
            place: place.to_owned(),
            after: ReachAfter::Moved,
            checked: count(found.checked),
            changes,
        },
    );
    tracing::info!(
        place,
        moves = moves.len(),
        found = area.moved.len(),
        carrying = paths.carrying,
        carried = paths.carried,
        joined = paths.joined,
        open = paths.open,
        blocked = paths.blocked,
        laid = paths.laid,
        doors_followed = paths.doors_followed,
        changes = paths.reach.changes.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "worked out the paths carried along with a move"
    );
    Some(paths)
}

/// The meshes the `moves` change, as the patch leaves them where it only
/// carries the paths along (ADR 0096). For the ways characters walk, which are then found
/// over the deck where it now stands. `None` if the setup cannot be read
/// or the moves change no mesh.
pub(crate) fn shapes_after_moves(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    moves: &[ObjectMove],
    hidden: &[ObjectRef],
) -> Option<Vec<NavmeshShape>> {
    let area = read_area(options, place, centre, moves, hidden)?;
    let repair = area.repair();
    if repair.navmeshes.is_empty() {
        return None;
    }
    Some(
        repair
            .navmeshes
            .iter()
            .map(|mesh| mesh.after.clone())
            .collect(),
    )
}

/// The versions the game uses of the meshes in `near` as `repair` leaves
/// them.
fn after_shapes(near: &NearHidden, repair: &PathsRepair) -> Vec<NavmeshShape> {
    let mut changed: BTreeMap<usize, &NavmeshShape> = repair
        .navmeshes
        .iter()
        .map(|mesh| (mesh.navmesh, &mesh.after))
        .collect();
    near.navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, shape)| changed.remove(&index).unwrap_or(shape).clone())
        .collect()
}

/// What `repair` does, for the window.
fn summary(place: &str, area: &Area, repair: &PathsRepair, reach: WalkwayReach) -> MovedPaths {
    let corners = |shape: &NavmeshShape, triangle: u32| -> Option<[[i32; 3]; 3]> {
        let corners = shape.triangles.get(usize::try_from(triangle).ok()?)?;
        let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
        Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
    };
    let navmeshes: Vec<RepairedPaths> = repair
        .navmeshes
        .iter()
        .filter(|mesh| !mesh.removed.is_empty() || !mesh.added.is_empty() || !mesh.moved.is_empty())
        .filter_map(|mesh| {
            let before = area.near.navmeshes.get(mesh.navmesh)?;
            Some(RepairedPaths {
                navmesh: before.id.to_string(),
                plugin: before.plugin.clone(),
                cell: before.place_name.clone(),
                // Where the carried triangles were, and those taken out.
                removed: mesh
                    .removed
                    .iter()
                    .chain(&mesh.moved)
                    .filter_map(|triangle| corners(before, *triangle))
                    .collect(),
                added: mesh
                    .added
                    .iter()
                    .filter_map(|triangle| corners(&mesh.after, *triangle))
                    .collect(),
                moved: mesh
                    .moved
                    .iter()
                    .filter_map(|triangle| corners(&mesh.after, *triangle))
                    .collect(),
                water: count(mesh.water.len()),
                writable: true,
            })
        })
        .collect();
    let along = &repair.carried;
    MovedPaths {
        place: place.to_owned(),
        carrying: count(along.iter().filter(|each| each.triangles > 0).count()),
        carried: count(along.iter().map(|each| each.triangles).sum()),
        joined: count(along.iter().map(|each| each.kept + each.rejoined).sum()),
        open: count(along.iter().map(|each| each.open).sum()),
        blocked: count(repair.navmeshes.iter().map(|mesh| mesh.blocked.len()).sum()),
        laid: count(repair.added()),
        doors_followed: count(repair.doors_followed.len()),
        doors_left: repair.doors_left.iter().map(ToString::to_string).collect(),
        lost_doors: repair.lost_doors.iter().map(ToString::to_string).collect(),
        navmeshes,
        reach,
        standing_left_out: count(area.standing_left_out),
        moves_not_found: count(area.moves_not_found),
    }
}

/// One copy per mesh of `repair`, in the same order, with the doors of the
/// version before it; `None` for a mesh without a version before it.
fn copies_with_doors(repair: &PathsRepair, near: &NearHidden) -> Vec<Option<NavmeshShape>> {
    repair
        .navmeshes
        .iter()
        .map(|mesh| {
            let before = near.navmeshes.get(mesh.navmesh)?;
            let mut copy = mesh.after.clone();
            copy.doors.clone_from(&before.doors);
            Some(copy)
        })
        .collect()
}

/// The meshes of `repair` with their `copies` ([`copies_with_doors`]): a
/// mesh without a copy is left out and shifts the pairing of none of the
/// others.
fn repaired_pairs<'a>(
    repair: &'a PathsRepair,
    near: &'a NearHidden,
    copies: &'a [Option<NavmeshShape>],
) -> Vec<Repaired<'a>> {
    repair
        .navmeshes
        .iter()
        .zip(copies)
        .filter_map(|(mesh, copy)| {
            Some(Repaired {
                before: near.navmeshes.get(mesh.navmesh)?,
                after: copy.as_ref()?,
                removed: &mesh.removed,
                water: &mesh.water,
            })
        })
        .collect()
}

/// The records of the navigation meshes that `moves` change, with the
/// paths over the objects of `hidden` there repaired in the same copies
/// (ADR 0096), for the plugin of paths; and what the repair does. The
/// moves stand in `place` near `centre` as for [`moved_walkways`]. `None`
/// if the setup cannot be read.
pub(crate) fn carried_records(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    moves: &[ObjectMove],
    hidden: &[ObjectRef],
) -> Option<(Vec<NavmeshRecord>, MovedPaths)> {
    let area = read_area(options, place, centre, moves, hidden)?;
    let repair = area.repair();
    // The writer takes the doors from the version copied; the doors that
    // follow their doors are changed in the records below.
    // One copy per mesh of the repair, in the same order, so that a mesh
    // without a version before it cannot shift the pairing of the others.
    let copies = copies_with_doors(&repair, &area.near);
    let repaired = repaired_pairs(&repair, &area.near, &copies);
    let mut records = if repaired.is_empty() {
        Vec::new()
    } else {
        let reader = reader(options)?;
        let reader = reader.lock().ok()?;
        reader.navmesh_records(&area.around, &repaired)
    };
    for followed in &repair.doors_followed {
        let (Some(from), Some(to)) = (
            area.near.navmeshes.get(followed.from.0),
            area.near.navmeshes.get(followed.to.0),
        ) else {
            continue;
        };
        let (Ok(from_triangle), Ok(to_triangle)) =
            (u16::try_from(followed.from.1), u16::try_from(followed.to.1))
        else {
            continue;
        };
        let kind = records
            .iter()
            .find(|record| record.navmesh == from.id)
            .and_then(|record| {
                record
                    .door_entries()
                    .into_iter()
                    .find(|(triangle, _, door)| {
                        *triangle == from_triangle && *door == followed.door
                    })
                    .map(|(_, kind, _)| kind)
            });
        let both = records.iter().any(|record| record.navmesh == from.id)
            && records.iter().any(|record| record.navmesh == to.id);
        let Some(kind) = kind.filter(|_| both) else {
            tracing::info!(door = %followed.door, "door triangle not moved with its door");
            continue;
        };
        for record in &mut records {
            if record.navmesh == from.id {
                record
                    .doors_out
                    .push((from_triangle, followed.door.clone()));
            }
            if record.navmesh == to.id {
                record.doors_in.push(AddedDoor {
                    triangle: to_triangle,
                    kind,
                    door: followed.door.clone(),
                });
            }
        }
    }
    let paths = summary(place, &area, &repair, WalkwayReach::default());
    Some((records, paths))
}

/// A whole number of game units as a float.
#[allow(clippy::cast_precision_loss)]
fn as_f32(value: i32) -> f32 {
    // Coordinates of the games are far below 2^24.
    value as f32
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod pairing_tests {
    use std::collections::BTreeSet;

    use mallet_analysis::navmesh_repair::RepairedNavmesh;
    use mallet_core::facts::objects::Place;

    use super::*;

    fn shape(number: u32, doors: u32) -> NavmeshShape {
        NavmeshShape {
            id: RecordId::new("synthetic.esp", number),
            plugin: "synthetic.esp".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("synthetic.esp", 1),
            },
            place_name: None,
            vertices: Vec::new(),
            triangles: Vec::new(),
            edges: Vec::new(),
            doors: (0..doors)
                .map(|door| (door, RecordId::new("synthetic.esp", 0x900 + door)))
                .collect(),
        }
    }

    fn repaired(navmesh: usize, number: u32) -> RepairedNavmesh {
        RepairedNavmesh {
            navmesh,
            after: shape(number, 0),
            removed: BTreeSet::new(),
            added: Vec::new(),
            water: BTreeSet::new(),
            moved: BTreeSet::new(),
            blocked: BTreeSet::new(),
        }
    }

    #[test]
    fn a_mesh_without_a_version_before_it_shifts_the_pairing_of_no_other() {
        let near = NearHidden {
            navmeshes: vec![shape(1, 2), shape(2, 1)],
            ..NearHidden::default()
        };
        // The first mesh of the repair has no version before it (index 7).
        let repair = PathsRepair {
            navmeshes: vec![repaired(7, 10), repaired(1, 20), repaired(0, 30)],
            ..PathsRepair::default()
        };
        let copies = copies_with_doors(&repair, &near);
        assert_eq!(copies.len(), 3);
        assert!(copies.first().is_some_and(Option::is_none));
        let pairs = repaired_pairs(&repair, &near, &copies);
        let seen: Vec<(u32, u32, usize)> = pairs
            .iter()
            .map(|pair| {
                (
                    pair.before.id.local_id,
                    pair.after.id.local_id,
                    pair.after.doors.len(),
                )
            })
            .collect();
        // Each copy carries the doors of its own version before it.
        assert_eq!(seen, [(2, 20, 1), (1, 30, 2)]);
    }
}
