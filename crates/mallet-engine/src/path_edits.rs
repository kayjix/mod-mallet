//! Edits of the paths that the user makes by hand (ADR 0098): checked one
//! at a time for the window, and turned into the records the plugin of
//! paths carries together with the other repairs. Only reads; the plugin
//! is written by [`crate::paths`].

use std::collections::{BTreeMap, BTreeSet};

use mallet_analysis::path_edits::{Applied, Editor, corners_of};
use mallet_analysis::reachability;
use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::path_edits::{
    EditedDoor, PathDoor, PathDoors, PathEdit, PathEditCheck, PathEditRefusal, RefusedEdit,
    sort_edits,
};
use mallet_core::paths_between::PathLocation;
use mallet_core::reach::ReachChange;
use mallet_core::walkway_repair::PathRepairs;
use mallet_game_bethesda::navmesh_records::{AddedDoor, NavmeshRecord, Repaired};
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;

/// How many cells apart, in either direction, an earlier edit may lie
/// from the one asked about to be made before it: its cells around then
/// touch those read.
const EARLIER_WITHIN: i32 = 2;

/// The meshes and places read for some edits.
struct Read {
    near: NearHidden,
    destinations: Vec<PlacedDestination>,
    /// By mesh of `near`, the triangles the plugins flag as water.
    swimming: Vec<std::collections::BTreeSet<u32>>,
    around: Around,
}

/// Reads the cells of `locations` and, outside, those around them: every
/// version of every mesh but Mod Mallet's own plugins of paths, and the
/// places characters walk to. `None` if the setup or a cell cannot be
/// read.
fn read(options: &ScanOptions, locations: &[&PathLocation]) -> Option<Read> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut around = Around::default();
    for location in locations {
        match location {
            PathLocation::Exterior { world, x, y } => {
                let cells = around.worlds.entry(world.clone()).or_default();
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                    }
                }
            }
            PathLocation::Interior { cell } => {
                around.interiors.insert(reader.interior_cell(cell)?);
            }
        }
    }
    let (near, destinations, swimming) = reader.navmeshes_to_repair_swimming(&around);
    Some(Read {
        near,
        destinations,
        swimming,
        around,
    })
}

/// Whether an edit at `other` is made before one at `location` when the
/// latter is checked.
fn near_to(location: &PathLocation, other: &PathLocation) -> bool {
    match (location, other) {
        (
            PathLocation::Exterior { world, x, y },
            PathLocation::Exterior {
                world: other_world,
                x: other_x,
                y: other_y,
            },
        ) => {
            world.eq_ignore_ascii_case(other_world)
                && x.abs_diff(*other_x) <= EARLIER_WITHIN.unsigned_abs()
                && y.abs_diff(*other_y) <= EARLIER_WITHIN.unsigned_abs()
        }
        (PathLocation::Interior { cell }, PathLocation::Interior { cell: other }) => {
            cell.eq_ignore_ascii_case(other)
        }
        _ => false,
    }
}

/// What the edit `edit` of the paths would do, or why it is refused, after
/// the `earlier` edits of the same patch near it (ADR 0098): the triangles
/// it takes out and lays, the doors it concerns and where characters get
/// to before and after. `None` if the setup cannot be read.
pub fn path_edit(
    options: &ScanOptions,
    edit: &PathEdit,
    earlier: &[PathEdit],
) -> Option<PathEditCheck> {
    let started = std::time::Instant::now();
    let writes = options
        .game()
        .is_ok_and(|game| mallet_game_bethesda::moves::plugin_format(game).is_some());
    let mut before_it: Vec<PathEdit> = earlier
        .iter()
        .filter(|other| other.id != edit.id && near_to(&edit.location, &other.location))
        .cloned()
        .collect();
    sort_edits(&mut before_it);
    let locations: Vec<&PathLocation> = std::iter::once(&edit.location)
        .chain(before_it.iter().map(|other| &other.location))
        .collect();
    let read = read(options, &locations)?;
    let mut editor = Editor::new(&read.near, &read.destinations).with_swimming(&read.swimming);
    let (made, earlier_refused) = apply_earlier(&mut editor, &before_it);
    let before = editor.used_shapes();
    let mut check = match editor.apply(edit) {
        Err(reason) => refused(edit.clone(), reason),
        Ok(applied) => described(&read, &editor, &before, &applied),
    };
    if check.refused.is_none() {
        if !writes {
            check = refused(check.edit, PathEditRefusal::UnsupportedGame);
        } else if let Err(reason) = writable(options, &made, &check.edit) {
            check = refused(check.edit, reason);
        }
    }
    // After the refusals above: `refused` starts from an empty check, and
    // the earlier edits left out stay part of the answer.
    check.earlier_refused = earlier_refused;
    tracing::info!(
        id = edit.id,
        refused = ?check.refused,
        removed = check.removed.len(),
        added = check.added.len(),
        doors = check.doors.len(),
        lost = check.lost.len(),
        gained = check.gained.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "checked an edit of the paths"
    );
    Some(check)
}

/// Makes the `earlier` edits in `editor`, in order: those made, as they
/// were made, and those refused with the reason, so that an edit left out
/// is told and not silently missing from what the asked edit builds on.
fn apply_earlier(
    editor: &mut Editor<'_>,
    earlier: &[PathEdit],
) -> (Vec<PathEdit>, Vec<RefusedEdit>) {
    let mut made = Vec::new();
    let mut refused_edits = Vec::new();
    for other in earlier {
        match editor.apply(other) {
            Ok(applied) => made.push(applied.edit),
            Err(reason) => refused_edits.push(RefusedEdit {
                id: other.id.clone(),
                reason,
            }),
        }
    }
    (made, refused_edits)
}

/// A check that says `edit` is refused for `reason`.
fn refused(edit: PathEdit, reason: PathEditRefusal) -> PathEditCheck {
    PathEditCheck {
        edit,
        refused: Some(reason),
        navmeshes: Vec::new(),
        removed: Vec::new(),
        added: Vec::new(),
        door_triangles: Vec::new(),
        doors: Vec::new(),
        lost: Vec::new(),
        gained: Vec::new(),
        earlier_refused: Vec::new(),
    }
}

/// What `applied` did, the paths `before` it and as `editor` leaves them.
fn described(
    read: &Read,
    editor: &Editor<'_>,
    before: &[NavmeshShape],
    applied: &Applied,
) -> PathEditCheck {
    let after = editor.used_shapes();
    let corners = |list: &[(usize, u32)]| -> Vec<[[i32; 3]; 3]> {
        list.iter()
            .filter_map(|(mesh, triangle)| corners_of(editor.shape(*mesh)?, *triangle))
            .collect()
    };
    let doors = applied
        .doors
        .iter()
        .map(|door| {
            let through = |shapes: &[NavmeshShape]| {
                let check = reachability::door_check(shapes, &read.destinations, door);
                check.reached && check.through
            };
            EditedDoor {
                door: object(door),
                name: read
                    .destinations
                    .iter()
                    .find(|destination| destination.id == *door)
                    .and_then(|destination| destination.name.clone()),
                before: through(before),
                after: through(&after),
            }
        })
        .collect();
    let (place, inside) = applied.edit.location.place_and_centre();
    let inside = inside.is_none();
    let cell =
        |destination: &PlacedDestination| crate::reach::cell_name(place, inside, destination);
    let lost = crate::reach::changes_of(
        &reachability::reachability(before, &after, &read.destinations),
        &read.destinations,
        &BTreeMap::new(),
        cell,
    );
    // What the edit gains is what undoing it would lose.
    let gained = crate::reach::changes_of(
        &reachability::reachability(&after, before, &read.destinations),
        &read.destinations,
        &BTreeMap::new(),
        cell,
    )
    .into_iter()
    .map(|change| ReachChange {
        before: change.after,
        after: change.before,
        ..change
    })
    .collect();
    PathEditCheck {
        edit: applied.edit.clone(),
        refused: None,
        navmeshes: applied
            .touched
            .iter()
            .filter_map(|index| Some(read.near.navmeshes.get(*index)?.id.to_string()))
            .collect(),
        removed: corners(&applied.removed),
        added: corners(&applied.added),
        door_triangles: corners(&applied.door_triangles),
        doors,
        lost,
        gained,
        earlier_refused: Vec::new(),
    }
}

/// Whether `edit`, made after `earlier`, goes into a plugin of paths: the
/// records of the meshes it changes and the copies of their cells and
/// worldspaces can be written.
fn writable(
    options: &ScanOptions,
    earlier: &[PathEdit],
    edit: &PathEdit,
) -> Result<(), PathEditRefusal> {
    let repairs = PathRepairs {
        edits: earlier
            .iter()
            .chain(std::iter::once(edit))
            .cloned()
            .collect(),
        ..PathRepairs::default()
    };
    let built = crate::paths::paths_plugin(options, &repairs, "Mod Mallet - Check.esp", &[])
        .map_err(|_| PathEditRefusal::NotCopied)?;
    if built.plugin.bytes.is_some() && built.edited.contains(&edit.id) {
        return Ok(());
    }
    Err(built
        .not_edited
        .into_iter()
        .find(|refused| refused.id == edit.id)
        .map_or(PathEditRefusal::NotCopied, |refused| refused.reason))
}

/// The records the `edits` write into the plugin of paths, in the order
/// they were made, and those that are refused. An edit that changes a mesh
/// in `taken` (another repair of the patch writes it) is refused, as are
/// those in `excluded`, with the reason given there.
pub(crate) struct EditRecords {
    /// The records of the meshes the edits change.
    pub(crate) records: Vec<NavmeshRecord>,
    /// The edits made, by id, with the meshes each changes.
    pub(crate) made: Vec<(String, BTreeSet<String>)>,
    /// The edits refused.
    pub(crate) refused: Vec<RefusedEdit>,
}

/// See [`EditRecords`].
pub(crate) fn edit_records(
    options: &ScanOptions,
    edits: &[PathEdit],
    taken: &BTreeSet<String>,
    excluded: &BTreeMap<String, PathEditRefusal>,
) -> EditRecords {
    let mut edits = edits.to_vec();
    sort_edits(&mut edits);
    let refuse_all = |reason: PathEditRefusal| EditRecords {
        records: Vec::new(),
        made: Vec::new(),
        refused: edits
            .iter()
            .map(|edit| RefusedEdit {
                id: edit.id.clone(),
                reason: excluded.get(&edit.id).cloned().unwrap_or(reason.clone()),
            })
            .collect(),
    };
    if edits.is_empty() {
        return refuse_all(PathEditRefusal::NotRead);
    }
    let locations: Vec<&PathLocation> = edits.iter().map(|edit| &edit.location).collect();
    let Some(read) = read(options, &locations) else {
        return refuse_all(PathEditRefusal::NotRead);
    };
    let Some(reader) = reader(options) else {
        return refuse_all(PathEditRefusal::NotRead);
    };
    // Meshes whose records cannot be built: the edits that change them
    // are left out, and the rest made again without them.
    let mut excluded = excluded.clone();
    loop {
        let mut editor = Editor::new(&read.near, &read.destinations).with_swimming(&read.swimming);
        let mut made: Vec<(String, BTreeSet<String>)> = Vec::new();
        let mut refused: Vec<RefusedEdit> = Vec::new();
        for edit in &edits {
            if let Some(reason) = excluded.get(&edit.id) {
                refused.push(RefusedEdit {
                    id: edit.id.clone(),
                    reason: reason.clone(),
                });
                continue;
            }
            let names = |applied: &Applied| -> BTreeSet<String> {
                applied
                    .touched
                    .iter()
                    .filter_map(|index| Some(read.near.navmeshes.get(*index)?.id.to_string()))
                    .collect()
            };
            let accept = |applied: &Applied| match names(applied)
                .into_iter()
                .find(|navmesh| taken.contains(navmesh))
            {
                Some(navmesh) => Err(PathEditRefusal::OtherRepair { navmesh }),
                None => Ok(()),
            };
            match editor.apply_with(edit, &accept) {
                Ok(applied) => made.push((edit.id.clone(), names(&applied))),
                Err(reason) => refused.push(RefusedEdit {
                    id: edit.id.clone(),
                    reason,
                }),
            }
        }
        let records = records_of(&reader, &read, &editor);
        let written: BTreeSet<String> = records
            .iter()
            .map(|record| record.navmesh.to_string())
            .collect();
        let missing: Vec<String> = made
            .iter()
            .filter(|(_, meshes)| meshes.iter().any(|navmesh| !written.contains(navmesh)))
            .map(|(id, _)| id.clone())
            .collect();
        if missing.is_empty() {
            return EditRecords {
                records,
                made,
                refused,
            };
        }
        for id in missing {
            excluded.insert(id, PathEditRefusal::NotCopied);
        }
    }
}

/// The records of the meshes `editor` changed, copies of the versions the
/// game uses with the edits made, and the doors attached.
fn records_of(
    reader: &std::sync::Arc<std::sync::Mutex<mallet_game_bethesda::area::AreaReader>>,
    read: &Read,
    editor: &Editor<'_>,
) -> Vec<NavmeshRecord> {
    let repaired: Vec<Repaired<'_>> = editor
        .edited()
        .iter()
        .filter_map(|(index, mesh)| {
            Some(Repaired {
                before: read.near.navmeshes.get(*index)?,
                after: &mesh.after,
                removed: &mesh.removed,
                water: &mesh.water,
            })
        })
        .collect();
    if repaired.is_empty() {
        return Vec::new();
    }
    let Ok(reader) = reader.lock() else {
        return Vec::new();
    };
    let mut records = reader.navmesh_records(&read.around, &repaired);
    drop(reader);
    let doors: BTreeMap<&RecordId, &Vec<(u32, RecordId)>> = editor
        .edited()
        .iter()
        .filter_map(|(index, mesh)| Some((&read.near.navmeshes.get(*index)?.id, &mesh.doors_in)))
        .collect();
    let mut complete = Vec::with_capacity(records.len());
    for mut record in records.drain(..) {
        let added = doors
            .get(&record.navmesh)
            .map_or(&[][..], |added| added.as_slice());
        let kind = record.door_kind();
        let mut fits = true;
        for (triangle, door) in added {
            let Ok(triangle) = u16::try_from(*triangle) else {
                fits = false;
                continue;
            };
            record.doors_in.push(AddedDoor {
                triangle,
                kind,
                door: door.clone(),
            });
        }
        if fits {
            complete.push(record);
        }
    }
    complete
}

/// The doors placed at `location` and around it, and whether the paths the
/// game uses lead through each (ADR 0098), for the tools that attach a door
/// or lead a strip to one. `None` if the setup cannot be read.
pub fn path_doors(options: &ScanOptions, location: &PathLocation) -> Option<PathDoors> {
    let read = read(options, &[location])?;
    let named: BTreeSet<&RecordId> = read
        .near
        .navmeshes
        .iter()
        .filter(|shape| shape.used)
        .flat_map(|shape| shape.doors.iter().map(|(_, door)| door))
        .collect();
    let doors = read
        .destinations
        .iter()
        .filter(|destination| destination.kind == mallet_core::reach::DestinationKind::Door)
        .map(|destination| PathDoor {
            door: object(&destination.id),
            name: destination.name.clone(),
            spoken: destination.spoken,
            position: destination.position,
            connected: named.contains(&destination.id),
        })
        .collect();
    Some(PathDoors { doors })
}

/// A record as the window names objects.
fn object(id: &RecordId) -> ObjectRef {
    ObjectRef {
        plugin: id.plugin.clone(),
        local_id: id.local_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mallet_core::path_edits::PathTool;

    #[test]
    fn an_earlier_edit_that_cannot_be_made_is_told_with_its_id() {
        let near = NearHidden::default();
        let mut editor = Editor::new(&near, &[]);
        let edit = |id: &str| PathEdit {
            id: id.to_owned(),
            order: 1,
            location: PathLocation::Interior {
                cell: "SyntheticCell".to_owned(),
            },
            // No triangles: an edit that is always refused.
            tool: PathTool::Block {
                triangles: Vec::new(),
            },
        };
        let (made, refused) = apply_earlier(&mut editor, &[edit("a"), edit("b")]);
        assert_eq!(made, Vec::<PathEdit>::new());
        let ids: Vec<&str> = refused.iter().map(|each| each.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        // Nothing earlier: nothing refused.
        assert_eq!(apply_earlier(&mut editor, &[]), (Vec::new(), Vec::new()));
    }

    #[test]
    fn earlier_edits_near_the_one_asked_about_are_made_first() {
        let at = |x: i32, y: i32| PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x,
            y,
        };
        assert!(near_to(&at(0, 0), &at(2, -2)));
        assert!(!near_to(&at(0, 0), &at(3, 0)));
        assert!(!near_to(
            &at(0, 0),
            &PathLocation::Exterior {
                world: "Solstheim".to_owned(),
                x: 0,
                y: 0
            }
        ));
        let inside = |cell: &str| PathLocation::Interior {
            cell: cell.to_owned(),
        };
        assert!(near_to(
            &inside("RiftenRatway01"),
            &inside("riftenratway01")
        ));
        assert!(!near_to(&inside("RiftenRatway01"), &at(0, 0)));
    }
}
