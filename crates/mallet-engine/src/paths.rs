//! The plugin that carries the repaired paths (ADR 0058).
//!
//! It is written into Mod Mallet's own folder, next to the patches and the
//! moves, as an archive the mod manager installs like a downloaded mod.
//! Nothing is written into the game or the mod manager's data; installing
//! it is an action the user starts.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use mallet_core::moves::{MovedPaths, ObjectMove};
use mallet_core::path_edits::{PathEditRefusal, RefusedEdit};
use mallet_core::paths_between::PathFixRefusal;
use mallet_core::walkway_repair::{
    CreatedPaths, DoorRelink, PATHS_NAME, PathRefusal, PathRepairs, RefusedPath,
};
use mallet_game_bethesda::catalogue::string_table;
use mallet_game_bethesda::lod_library::LodLibrary;
use mallet_game_bethesda::moves::MovedAt;
use mallet_game_bethesda::navmesh_records::NavmeshRecord;
use mallet_game_bethesda::paths_plugin::PathsPlugin;
use mallet_source_vortex::link::Link;

use crate::area::reader;
use crate::{EngineError, ManagerOptions, ScanOptions};

/// The language whose string tables names are taken from first.
const NAMES_LANGUAGE: &str = "english";

/// Where the archive of the paths is written: next to the patches.
pub fn paths_file(options: &ManagerOptions) -> Option<PathBuf> {
    Some(
        Link::new(options.link_dir()?)
            .patches_dir()
            .join(format!("{PATHS_NAME}.zip")),
    )
}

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
    let carried = carried_records(scan, repairs, moved, &mut records);
    let mut refused: Vec<RefusedPath> = Vec::new();
    let mut not_relinked: Vec<DoorRelink> = Vec::new();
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
            not_relinked.extend(place.doors.iter().cloned());
            continue;
        };
        not_relinked.extend(missed);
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
    between_records(scan, repairs, &mut records, &mut refused);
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
        .and_then(|reader| Some(reader.lock().ok()?.without_paths()))
        .ok_or(EngineError::GameNotFound)?;
    let tables = LodLibrary::with_prefixes(
        game,
        &game_dir,
        scan.local_dir.as_deref(),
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
    let (built, edited, not_edited) = with_edits(scan, repairs, &records, &make_plugin)?;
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
) -> Result<(PathsPlugin, Vec<String>, Vec<RefusedEdit>), EngineError> {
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
            return Ok((make_plugin(&all)?, Vec::new(), Vec::new()));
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
            return Ok((built, edited, edits.refused));
        }
        for id in broken {
            excluded.insert(id.clone(), PathEditRefusal::NotCopied);
        }
    }
}

/// Adds the records of the repairs between mods of `repairs` (ADR 0093) to
/// `records`, each checked again on the setup as it is; those refused go to
/// `refused`. A mesh the repair over hidden objects already changes keeps
/// that repair.
fn between_records(
    scan: &ScanOptions,
    repairs: &PathRepairs,
    records: &mut BTreeMap<String, NavmeshRecord>,
    refused: &mut Vec<RefusedPath>,
) {
    for choice in &repairs.between {
        let reason = if records.contains_key(&choice.navmesh) {
            Some(PathFixRefusal::RepairedOverHidden)
        } else {
            match crate::paths_between::record_for(scan, choice) {
                Ok(record) => {
                    records.insert(choice.navmesh.clone(), record);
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
}

/// Writes the plugin that carries the repaired paths of `repairs` into the
/// setup `scan` describes, in an archive in Mod Mallet's own folder,
/// replacing the one written before. Each place is repaired with every
/// object the patch hides there, and the meshes chosen for it are kept.
/// Meshes that cannot be repaired are listed in the result; if none can,
/// nothing is written and the result's path is empty. Nothing is
/// installed: that is [`mallet_core::Action::RepairPaths`].
///
/// # Errors
///
/// If the setup or Mod Mallet's folder cannot be found, the plugin cannot
/// be made, or the archive cannot be written.
pub fn create_paths(
    scan: &ScanOptions,
    repairs: &PathRepairs,
    options: &ManagerOptions,
) -> Result<CreatedPaths, EngineError> {
    let started = std::time::Instant::now();
    let own = mallet_game_bethesda::paths_plugin::file_name();
    let BuiltPaths {
        plugin: built,
        refused,
        relinked,
        not_relinked,
        edited,
        not_edited,
        ..
    } = paths_plugin(scan, repairs, &own, &[])?;
    let repaired: Vec<String> = built.repaired.iter().map(ToString::to_string).collect();
    let Some(bytes) = built.bytes else {
        tracing::info!(
            refused = refused.len(),
            "no path could be repaired; nothing written"
        );
        return Ok(CreatedPaths {
            path: String::new(),
            navmeshes: repaired,
            masters: built.masters,
            light: built.light,
            refused,
            relinked: Vec::new(),
            not_relinked: relinked.into_iter().chain(not_relinked).collect(),
            edited: Vec::new(),
            not_edited: not_edited
                .into_iter()
                .chain(edited.into_iter().map(|id| RefusedEdit {
                    id,
                    reason: PathEditRefusal::NotCopied,
                }))
                .collect(),
        });
    };
    let archive = paths_file(options).ok_or(EngineError::ManagerNotFound)?;
    crate::patch::write_zip(&archive, &[(own, bytes)])
        .map_err(EngineError::not_written(&archive))?;
    tracing::info!(
        path = %archive.display(),
        repaired = repaired.len(),
        refused = refused.len(),
        relinked = relinked.len(),
        not_relinked = not_relinked.len(),
        edited = edited.len(),
        not_edited = not_edited.len(),
        masters = built.masters.len(),
        light = built.light,
        elapsed_ms = started.elapsed().as_millis(),
        "repaired paths written"
    );
    Ok(CreatedPaths {
        path: archive.display().to_string(),
        navmeshes: repaired,
        masters: built.masters,
        light: built.light,
        refused,
        relinked,
        not_relinked,
        edited,
        not_edited,
    })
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
