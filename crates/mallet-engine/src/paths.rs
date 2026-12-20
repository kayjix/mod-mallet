//! The plugin that carries the repaired paths (ADR 0058), written into a
//! patch's archive as its plugin of paths (ADR 0070). Nothing is written
//! into the game or the mod manager's data.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::navmeshes::NavmeshShape;
use mallet_core::moves::{MovedPaths, ObjectMove};
use mallet_core::path_edits::{PathEditRefusal, RefusedEdit};
use mallet_core::paths_between::{PathFixChoice, PathFixRefusal};
use mallet_core::repair_proof::RepairKind;
use mallet_core::walkway_repair::{DoorRelink, PathRefusal, PathRepairs, RefusedPath};
use mallet_game_bethesda::catalogue::string_table;
use mallet_game_bethesda::lod_library::LodLibrary;
use mallet_game_bethesda::moves::MovedAt;
use mallet_game_bethesda::navmesh_records::NavmeshRecord;
use mallet_game_bethesda::paths_plugin::PathsPlugin;

use crate::area::reader;
use crate::{EngineError, ScanOptions};

/// The language whose string tables names are taken from first.
const NAMES_LANGUAGE: &str = "english";

/// Builds the plugin, named `own`, that carries the repaired paths of
/// `repairs` into the setup `scan` describes, from the versions of the
/// meshes other than Mod Mallet's own repairs. Each place is repaired with
/// every object hidden there; the meshes chosen for it are kept, or, for a
/// place repaired by itself (ADR 0070), every mesh whose path the game uses
/// runs over a hidden object. The door triangles of each place are
/// re-attached to their kept doors in the same copies (ADR 0088). Also
/// returns the meshes that cannot be repaired, and why, and which
/// re-attachments are made and which not.
///
/// # Errors
///
/// If the setup cannot be found or the plugin cannot be made.
// The repairs of every kind in the order they are combined.
#[allow(clippy::too_many_lines)]
pub(crate) fn paths_plugin(
    scan: &ScanOptions,
    repairs: &PathRepairs,
    own: &str,
    moved: &[(ObjectMove, MovedAt)],
) -> Result<BuiltPaths, EngineError> {
    let game = scan.game()?;
    let (game_dir, _) = scan.located_game_dir().ok_or(EngineError::GameNotFound)?;

    // The records of every place, each mesh once: first those the moves
    // change, with the paths over what the patch hides there repaired in
    // the same copies (ADR 0096).
    let mut records: BTreeMap<String, NavmeshRecord> = BTreeMap::new();
    let mut origins: Vec<Origin> = Vec::new();
    let carried = carried_records(scan, repairs, moved, &mut records, &mut origins);
    let mut refused: Vec<RefusedPath> = Vec::new();
    let mut not_relinked: Vec<DoorRelink> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    for place in repairs.places.iter().filter(|place| place.wanted()) {
        let centre = place.centre.map(|[x, y]| [as_f32(x), as_f32(y)]);
        // A place repaired by itself takes every mesh that needs it there.
        let chosen: std::collections::BTreeSet<String> = place.navmeshes.iter().cloned().collect();
        let Some((found, missed)) = crate::walkways::repaired_navmeshes(
            scan,
            &place.place,
            centre,
            &repairs.hidden,
            (!place.every).then_some(&chosen),
            &place.doors,
        ) else {
            // Not read is not "nothing to repair": the place is refused
            // with that reason and told as a repair that is not proven.
            tracing::warn!(
                place = place.place,
                "place could not be read: its paths over hidden objects are not repaired"
            );
            not_relinked.extend(place.doors.iter().cloned());
            refused.extend(place.not_read());
            if !unread.contains(&place.place) {
                unread.push(place.place.clone());
            }
            continue;
        };
        not_relinked.extend(missed);
        origins.push(Origin {
            kind: RepairKind::OverHidden,
            key: place.place.clone(),
            planned: Vec::new(),
            meshes: found
                .iter()
                .map(|record| record.navmesh.to_string())
                .collect(),
            at: vec![(place.place.clone(), centre)],
        });
        for record in found {
            match records.entry(record.navmesh.to_string()) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(record);
                }
                // Two places may reach the same mesh: the door triangles
                // either re-attaches are kept.
                std::collections::btree_map::Entry::Occupied(mut slot) => {
                    let known = slot.get_mut();
                    for relink in record.relinked {
                        if !known.relinked.contains(&relink) {
                            known.relinked.push(relink);
                        }
                    }
                }
            }
        }
    }
    let planned = between_records(scan, repairs, &mut records, &mut refused);
    // What the places of "Mallet your world" only cut out of a mesh: a region
    // laid anew that writes the same mesh makes the cut in its version.
    let mut cuts = crate::path_world::WorldCuts::default();
    crate::path_world::add_world_records(
        scan,
        repairs,
        &mut records,
        &mut refused,
        &mut origins,
        &mut cuts,
    );
    built_records(
        scan,
        (repairs, &cuts.by_mesh),
        own,
        &moved
            .iter()
            .map(|(each, _)| each.clone())
            .collect::<Vec<_>>(),
        &mut records,
        &mut refused,
        &mut origins,
    );
    crate::path_world::settle_waiting(cuts, &mut refused, &mut origins);
    for place in &repairs.places {
        for navmesh in &place.navmeshes {
            if !records.contains_key(navmesh)
                && !refused.iter().any(|known| &known.navmesh == navmesh)
            {
                refused.push(RefusedPath {
                    navmesh: navmesh.clone(),
                    reason: PathRefusal::NothingToRepair,
                });
            }
        }
    }

    let plugins = reader(scan)
        .and_then(|reader| Some(reader.lock().ok()?.without_own()))
        .ok_or(EngineError::GameNotFound)?;
    let view = crate::managers::GameView::of(scan);
    let local_dir = view.local_dir(scan);
    let tables = LodLibrary::with_prefixes_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
        &["strings/".to_owned()],
    );
    let read: RefCell<HashMap<String, HashMap<u32, String>>> = RefCell::new(HashMap::new());
    let names = |plugin: &str, id: u32| -> Option<String> {
        let key = plugin.to_ascii_lowercase();
        let mut read = read.borrow_mut();
        read.entry(key)
            .or_insert_with(|| string_table(&tables, plugin, NAMES_LANGUAGE))
            .get(&id)
            .cloned()
    };
    let make_plugin = |all: &[NavmeshRecord]| {
        mallet_game_bethesda::paths_plugin::build(game, &plugins, all, &names, own)
            .map_err(|error| EngineError::PathsNotWritten(error.to_string()))
    };
    let (built, edited, not_edited, edit_records) =
        with_edits(scan, repairs, &records, &make_plugin)?;
    for edit in &edited {
        let Some(made) = edit_records.made.iter().find(|(id, _)| id == edit) else {
            continue;
        };
        let at = repairs
            .edits
            .iter()
            .find(|each| &each.id == edit)
            .map(|each| each.location.place_and_centre())
            .map(|(place, centre)| {
                (
                    place.to_owned(),
                    centre.map(|[x, y]| [as_f32(x), as_f32(y)]),
                )
            });
        origins.push(Origin {
            kind: RepairKind::Edit,
            key: edit.clone(),
            planned: Vec::new(),
            meshes: made.1.iter().cloned().collect(),
            at: at.into_iter().collect(),
        });
    }
    let written: Vec<NavmeshRecord> = records
        .values()
        .chain(&edit_records.records)
        .cloned()
        .collect();
    for refused in &not_edited {
        tracing::info!(id = refused.id, reason = ?refused.reason, "edit of the paths not made");
    }
    refused.extend(built.refused.iter().map(|(navmesh, reason)| RefusedPath {
        navmesh: navmesh.to_string(),
        reason: reason.clone(),
    }));
    // What was asked for and is in the plugin, and what not.
    let refused_meshes: std::collections::BTreeSet<String> = built
        .refused
        .iter()
        .map(|(navmesh, _)| navmesh.to_string())
        .collect();
    let mut relinked: Vec<DoorRelink> = Vec::new();
    for relink in repairs.places.iter().flat_map(|place| &place.doors) {
        let navmesh = crate::walkways::record_id(&relink.navmesh).to_string();
        if not_relinked.contains(relink) || relinked.contains(relink) {
            continue;
        }
        // Counted only where the copy written makes it: a mesh the moves
        // took may have lost or carried away the entry (ADR 0096).
        let written = records
            .get(&navmesh)
            .is_some_and(|record| crate::walkways::makes(record, relink));
        if refused_meshes.contains(&navmesh) || !written {
            not_relinked.push(relink.clone());
        } else {
            relinked.push(relink.clone());
        }
    }
    not_relinked.dedup();
    Ok(BuiltPaths {
        plugin: built,
        refused,
        relinked,
        not_relinked,
        edited,
        not_edited,
        carried,
        planned,
        origins,
        records: written,
        unread,
    })
}

/// Builds the plugin of `records` with the edits by hand of `repairs` (ADR
/// 0098), which come last: a mesh another repair of the patch writes is not
/// edited, and an edit whose meshes the plugin cannot carry is left out
/// whole and the rest made again without it. Returns the plugin, the edits
/// it carries and those it does not.
fn with_edits(
    scan: &ScanOptions,
    repairs: &PathRepairs,
    records: &BTreeMap<String, NavmeshRecord>,
    make_plugin: &dyn Fn(&[NavmeshRecord]) -> Result<PathsPlugin, EngineError>,
) -> Result<
    (
        PathsPlugin,
        Vec<String>,
        Vec<RefusedEdit>,
        crate::path_edits::EditRecords,
    ),
    EngineError,
> {
    let taken: BTreeSet<String> = records
        .keys()
        .map(|navmesh| {
            crate::paths_between::navmesh_id(navmesh)
                .map_or_else(|| navmesh.clone(), |id| id.to_string())
        })
        .collect();
    let mut excluded: BTreeMap<String, PathEditRefusal> = BTreeMap::new();
    loop {
        let mut all: Vec<NavmeshRecord> = records.values().cloned().collect();
        if repairs.edits.is_empty() {
            let none = crate::path_edits::EditRecords {
                records: Vec::new(),
                made: Vec::new(),
                refused: Vec::new(),
            };
            return Ok((make_plugin(&all)?, Vec::new(), Vec::new(), none));
        }
        let edits = crate::path_edits::edit_records(scan, &repairs.edits, &taken, &excluded);
        all.extend(edits.records.iter().cloned());
        let built = make_plugin(&all)?;
        let left_out: BTreeSet<String> = built
            .refused
            .iter()
            .map(|(navmesh, _)| navmesh.to_string())
            .collect();
        let broken: Vec<&String> = edits
            .made
            .iter()
            .filter(|(_, meshes)| meshes.iter().any(|navmesh| left_out.contains(navmesh)))
            .map(|(id, _)| id)
            .collect();
        if broken.is_empty() {
            let edited = edits.made.iter().map(|(id, _)| id.clone()).collect();
            let refused = edits.refused.clone();
            return Ok((built, edited, refused, edits));
        }
        for id in broken {
            excluded.insert(id.clone(), PathEditRefusal::NotCopied);
        }
    }
}

/// Adds the records of the repairs between mods of `repairs` (ADR 0093) to
/// `records`, each checked again on the setup as it is; those refused go to
/// `refused`. A mesh the repair over hidden objects already changes keeps
/// that repair. Returns each repair made with its meshes as planned, to
/// read back.
fn between_records(
    scan: &ScanOptions,
    repairs: &PathRepairs,
    records: &mut BTreeMap<String, NavmeshRecord>,
    refused: &mut Vec<RefusedPath>,
) -> Vec<(PathFixChoice, Vec<NavmeshShape>)> {
    let mut planned = Vec::new();
    // A mesh is taken under the name its choice gives or its record's.
    let taken = |records: &BTreeMap<String, NavmeshRecord>, navmesh: &str| {
        let id = crate::paths_between::navmesh_id(navmesh).map(|id| id.to_string());
        records.contains_key(navmesh)
            || id.is_some_and(|id| {
                records
                    .values()
                    .any(|record| record.navmesh.to_string() == id)
            })
    };
    for choice in &repairs.between {
        let id = crate::paths_between::navmesh_id(&choice.navmesh)
            .map_or_else(|| choice.navmesh.clone(), |id| id.to_string());
        let reason = if taken(records, &choice.navmesh) {
            Some(PathFixRefusal::RepairedOverHidden)
        } else {
            match crate::paths_between::record_for(scan, choice) {
                // A graft, or doors attached to neighbouring meshes, change
                // other meshes too: none may be one another repair of the
                // patch writes.
                Ok(found)
                    if found
                        .iter()
                        .filter(|(record, _)| record.navmesh.to_string() != id)
                        .any(|(record, _)| taken(records, &record.navmesh.to_string())) =>
                {
                    Some(PathFixRefusal::NeighbourTaken)
                }
                Ok(found) => {
                    let mut shapes = Vec::new();
                    for (record, shape) in found {
                        // The mesh under the name its choice gives, the
                        // others under their own.
                        let key = if record.navmesh.to_string() == id {
                            choice.navmesh.clone()
                        } else {
                            record.navmesh.to_string()
                        };
                        records.insert(key, record);
                        shapes.push(shape);
                    }
                    planned.push((choice.clone(), shapes));
                    None
                }
                Err(reason) => Some(reason),
            }
        };
        if let Some(reason) = reason {
            tracing::info!(
                navmesh = choice.navmesh,
                ?reason,
                "path between mods not repaired"
            );
            refused.push(RefusedPath {
                navmesh: choice.navmesh.clone(),
                reason: PathRefusal::Between { reason },
            });
        }
    }
    planned
}

/// Adds the records of the paths to build of `repairs` (ADR 0118) to
/// `records`, each built again on the setup as it is; a build that changes
/// a mesh another repair of the patch already writes is refused whole, and
/// those refused go to `refused`, named by their key.
fn built_records(
    scan: &ScanOptions,
    (repairs, cuts): (
        &PathRepairs,
        &BTreeMap<String, std::collections::BTreeSet<u32>>,
    ),
    own: &str,
    moves: &[mallet_core::moves::ObjectMove],
    records: &mut BTreeMap<String, NavmeshRecord>,
    refused: &mut Vec<RefusedPath>,
    origins: &mut Vec<Origin>,
) {
    use mallet_core::path_build::PathBuildRefusal;
    // The regions the places of "Mallet your world" ask for come after those the
    // patch lays itself.
    let asked = crate::path_world::relay_builds(repairs, refused);
    for build in repairs.builds.iter().chain(&asked) {
        // Only a region laid anew takes the cuts of a place into its meshes.
        let none = BTreeMap::new();
        let reason = match crate::path_build::build_records(
            scan,
            build,
            own,
            Some((&repairs.hidden, moves)),
            if build.relay.is_some() { cuts } else { &none },
        ) {
            Ok(found)
                if found.0.iter().any(|record| {
                    let id = record.navmesh.to_string();
                    let taken = records.contains_key(&id)
                        || records
                            .values()
                            .any(|known| known.navmesh.to_string() == id);
                    // A region laid anew takes the world as the patch leaves
                    // it: it replaces the repair over what the patch hides and
                    // the carried paths of the meshes it writes, and it made
                    // the cut of buried triangles a place asks for in its own
                    // version of the mesh.
                    let replaceable = build.relay.is_some()
                        && origins.iter().any(|origin| {
                            (matches!(origin.kind, RepairKind::OverHidden | RepairKind::Carried)
                                || (origin.kind == RepairKind::World && cuts.contains_key(&id)))
                                && origin.meshes.contains(&id)
                        });
                    taken && !replaceable
                }) =>
            {
                Some(PathBuildRefusal::MeshTaken)
            }
            Ok((mut found, planned)) => {
                if build.relay.is_some() {
                    replace_earlier(&mut found, &planned, records, origins);
                }
                let (place, centre) = build.location.place_and_centre();
                origins.push(Origin {
                    kind: if build.relay.is_some() {
                        RepairKind::Relay
                    } else {
                        RepairKind::Build
                    },
                    key: build.key(),
                    planned,
                    meshes: found
                        .iter()
                        .map(|record| record.navmesh.to_string())
                        .collect(),
                    at: vec![(
                        place.to_owned(),
                        centre.map(|[x, y]| [as_f32(x), as_f32(y)]),
                    )],
                });
                for record in found {
                    records.insert(record.navmesh.to_string(), record);
                }
                None
            }
            Err(reason) => Some(reason),
        };
        if let Some(reason) = reason {
            tracing::info!(build = build.key(), ?reason, "paths not built");
            refused.push(RefusedPath {
                navmesh: build.key(),
                reason: PathRefusal::Build { reason },
            });
        }
    }
}

/// Takes out of `records` and `origins` the repairs over hidden objects and
/// the carried paths of the meshes `found` writes, which a region laid anew
/// replaces: what they re-attached to merged doors goes into the new copies.
/// A place of "Mallet your world" that cut buried triangles out of such a
/// mesh keeps it: the region made that cut in its version, `planned`, which
/// is what the place is proved against from now on.
fn replace_earlier(
    found: &mut [NavmeshRecord],
    planned: &[mallet_core::facts::navmeshes::NavmeshShape],
    records: &mut BTreeMap<String, NavmeshRecord>,
    origins: &mut Vec<Origin>,
) {
    for record in found.iter_mut() {
        let id = record.navmesh.to_string();
        let keys: Vec<String> = records
            .iter()
            .filter(|(key, known)| **key == id || known.navmesh.to_string() == id)
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            if let Some(old) = records.remove(&key) {
                for relink in old.relinked {
                    if !record.relinked.contains(&relink) {
                        record.relinked.push(relink);
                    }
                }
            }
        }
        for origin in origins.iter_mut() {
            if origin.kind == RepairKind::World {
                if let Some(plan) = planned.iter().find(|shape| shape.id.to_string() == id) {
                    for known in &mut origin.planned {
                        if known.id.to_string() == id {
                            *known = plan.clone();
                        }
                    }
                }
                continue;
            }
            origin.meshes.retain(|mesh| *mesh != id);
        }
    }
    origins.retain(|origin| {
        !origin.meshes.is_empty()
            || !matches!(origin.kind, RepairKind::OverHidden | RepairKind::Carried)
    });
}

/// The plugin of paths as built, with what it leaves out.
pub(crate) struct BuiltPaths {
    /// The plugin.
    pub(crate) plugin: mallet_game_bethesda::paths_plugin::PathsPlugin,
    /// The meshes chosen that it does not repair, and why.
    pub(crate) refused: Vec<RefusedPath>,
    /// The door triangles it re-attaches to kept doors (ADR 0088).
    pub(crate) relinked: Vec<DoorRelink>,
    /// Those it was asked to re-attach and does not.
    pub(crate) not_relinked: Vec<DoorRelink>,
    /// The edits by hand it carries (ADR 0098), by id.
    pub(crate) edited: Vec<String>,
    /// Those it was asked to carry and does not, and why.
    pub(crate) not_edited: Vec<RefusedEdit>,
    /// What it does to the paths on moved objects, by group of moves
    /// (ADR 0096).
    pub(crate) carried: Vec<MovedPaths>,
    /// The repairs between mods it was asked for and makes, each with its
    /// meshes as planned, to read back (the plugin may still refuse one).
    pub(crate) planned: Vec<(PathFixChoice, Vec<NavmeshShape>)>,
    /// The repairs of the other kinds it carries, with the meshes each
    /// writes, to read back.
    pub(crate) origins: Vec<Origin>,
    /// Every record the plugin is built from, to tell what each mesh is
    /// planned to be.
    pub(crate) records: Vec<NavmeshRecord>,
    /// The places whose paths over hidden objects were asked for and could
    /// not be read: nothing of them is in the plugin, and the read-back
    /// says so ([`crate::paths_proof::unread_place`]).
    pub(crate) unread: Vec<String>,
}

/// One repair of a kind other than between mods, as the plugin carries it.
pub(crate) struct Origin {
    /// Which kind it is.
    pub(crate) kind: RepairKind,
    /// What names it.
    pub(crate) key: String,
    /// The meshes it writes, by identity.
    pub(crate) meshes: Vec<String>,
    /// The meshes as the repair plans them, where it plans them itself (paths
    /// built or laid anew): what the read-back proof compares the written
    /// plugin with. Empty for the other kinds.
    pub(crate) planned: Vec<mallet_core::facts::navmeshes::NavmeshShape>,
    /// Where it lies: the worldspace and a point near, or the interior
    /// cell by its editor ID.
    pub(crate) at: Vec<(String, Option<[f32; 2]>)>,
}

/// A whole number of game units as a float.
#[allow(clippy::cast_precision_loss)]
fn as_f32(value: i32) -> f32 {
    // Coordinates of the games are far below 2^24.
    value as f32
}

/// Adds the records of the meshes that the moves of `moved` change to
/// `records`, with the paths over what `repairs` hides there repaired in the
/// same copies (ADR 0096), and returns what they do, by group of moves.
fn carried_records(
    scan: &ScanOptions,
    repairs: &PathRepairs,
    moved: &[(ObjectMove, MovedAt)],
    records: &mut BTreeMap<String, NavmeshRecord>,
    origins: &mut Vec<Origin>,
) -> Vec<MovedPaths> {
    let mut carried = Vec::new();
    for (place, centre, group) in move_groups(moved) {
        let Some((found, paths)) =
            crate::carry::carried_records(scan, &place, centre, &group, &repairs.hidden)
        else {
            continue;
        };
        tracing::info!(
            place,
            moves = group.len(),
            carried = paths.carried,
            joined = paths.joined,
            open = paths.open,
            blocked = paths.blocked,
            laid = paths.laid,
            doors_followed = paths.doors_followed,
            records = found.len(),
            "paths carried along with moves"
        );
        origins.push(Origin {
            kind: RepairKind::Carried,
            key: place.clone(),
            planned: Vec::new(),
            meshes: found
                .iter()
                .map(|record| record.navmesh.to_string())
                .collect(),
            at: vec![(place.clone(), centre)],
        });
        for record in found {
            records.entry(record.navmesh.to_string()).or_insert(record);
        }
        carried.push(paths);
    }
    carried
}

/// How far apart moves outside may stand and still be worked out
/// together, in game units: half the distance around them that is read.
const MOVES_TOGETHER: f32 = crate::walkways::SEARCH_RADIUS / 2.0;

/// The moves by where they are worked out: their place, outside a point
/// near them (where the first of a group stood), and the moves. Moves
/// whose place is not known are left out.
fn move_groups(
    written: &[(ObjectMove, MovedAt)],
) -> Vec<(String, Option<[f32; 2]>, Vec<ObjectMove>)> {
    let mut groups: Vec<(String, Option<[f32; 2]>, Vec<ObjectMove>)> = Vec::new();
    for (each, at) in written {
        let Some(place) = &at.place else {
            continue;
        };
        let centre = (!at.interior).then(|| [as_f32(each.from[0]), as_f32(each.from[1])]);
        let together = groups.iter_mut().find(|(known, near, _)| {
            known.eq_ignore_ascii_case(place)
                && match (near, centre) {
                    (Some([x, y]), Some([cx, cy])) => {
                        (x - cx).abs() <= MOVES_TOGETHER && (y - cy).abs() <= MOVES_TOGETHER
                    }
                    (None, None) => true,
                    _ => false,
                }
        });
        match together {
            Some((_, _, group)) => group.push(each.clone()),
            None => groups.push((place.clone(), centre, vec![each.clone()])),
        }
    }
    groups
}
