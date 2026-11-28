//! Doors the user merges into one by hand (ADR 0067): two doors picked in
//! a 3D view that the scan did not find stacked. What merging them would
//! mean is told from the doors of the last scan, which are kept in the
//! cache for that, so that the window can show it at once; the pair itself
//! is kept with the user's settings, and the next scan groups it as it
//! groups stacked doors. Only reads the setup.

use std::path::Path;

use mallet_analysis::Context;
use mallet_core::facts::doors::DoorFacts;
use mallet_core::facts::{PluginFacts, RecordId};
use mallet_core::{DoorPreview, Facts, GamePath, NoModSource, ObjectRef};
use mallet_store::Store;
use serde::{Deserialize, Serialize};

use crate::walkways::record_id;
use crate::{ScanOptions, game_cache_path, open_store};

/// Where the doors of the last scan are kept in the cache.
const NAMESPACE: &str = "last-doors";

/// The key and fingerprint they are kept under: one entry per cache file,
/// replaced by every scan.
const KEY: &str = "doors";
const FINGERPRINT: &str = "1";

/// The doors of the last scan, and the plugins' names to spell them by.
#[derive(Debug, Serialize, Deserialize)]
struct Kept {
    doors: DoorFacts,
    /// Each active plugin's file name in the spelling of the load order,
    /// with the plugins it builds on.
    plugins: Vec<(String, Vec<String>)>,
}

/// The pairs of doors the user merged, as the analysis knows doors.
pub(crate) fn pairs(merges: &[[ObjectRef; 2]]) -> Vec<[RecordId; 2]> {
    merges
        .iter()
        .map(|[a, b]| [record_id(a), record_id(b)])
        .collect()
}

/// Keeps the doors of a scan in its cache. A cache that cannot take them
/// only means that merging by hand waits for the next scan.
pub(crate) fn keep(store: &Store, facts: &Facts) {
    let kept = Kept {
        doors: DoorFacts {
            by_hand: Vec::new(),
            ..facts.doors.clone()
        },
        plugins: facts
            .plugins
            .iter()
            .map(|plugin| (plugin.name.clone(), plugin.masters.clone()))
            .collect(),
    };
    match serde_json::to_string(&kept) {
        Ok(text) => {
            if let Err(error) = store.cache_text(NAMESPACE, KEY, FINGERPRINT, &text) {
                tracing::warn!(%error, "the doors could not be kept for merging by hand");
            }
        }
        Err(error) => tracing::warn!(%error, "the doors could not be written down"),
    }
}

/// What merging the doors `a` and `b` into one would mean, with the pairs
/// of `options` already merged: the group and a plan for each door, or
/// why they cannot be merged. `None` while no scan has kept its doors in
/// the cache at `cache_path`.
pub fn door_merge(
    options: &ScanOptions,
    cache_path: &Path,
    a: &ObjectRef,
    b: &ObjectRef,
) -> Option<DoorPreview> {
    let path = game_cache_path(cache_path, options.game().ok()?);
    if !path.exists() {
        return None;
    }
    let store = open_store(&path).ok()?;
    let text = store.cached_text(NAMESPACE, KEY, FINGERPRINT).ok()??;
    let kept: Kept = serde_json::from_str(&text).ok()?;
    Some(preview(kept, &options.door_merges, a, b))
}

fn preview(kept: Kept, merged: &[[ObjectRef; 2]], a: &ObjectRef, b: &ObjectRef) -> DoorPreview {
    let facts = Facts {
        doors: DoorFacts {
            by_hand: pairs(merged),
            ..kept.doors
        },
        plugins: kept
            .plugins
            .into_iter()
            .map(|(name, masters)| PluginFacts {
                path: GamePath::new(&name),
                name,
                masters,
                npcs: Vec::new(),
            })
            .collect(),
        ..Facts::default()
    };
    let context = Context::new(&facts, &NoModSource);
    match mallet_analysis::doors::by_hand(&context, &record_id(a), &record_id(b)) {
        Ok(spot) => DoorPreview {
            spot: Some(spot),
            refused: None,
        },
        Err(refused) => DoorPreview {
            spot: None,
            refused: Some(refused),
        },
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::DoorRefusal;
    use mallet_core::facts::doors::{PlacedDoor, Teleport};
    use mallet_core::facts::objects::Place;

    use super::*;

    fn door(plugin: &str, local_id: u32, position: [i32; 3], leads_to: u32) -> PlacedDoor {
        PlacedDoor {
            id: RecordId::new(plugin, local_id),
            plugin: plugin.to_lowercase(),
            official: false,
            changed_by: Vec::new(),
            base: RecordId::new("Skyrim.esm", 0xD00),
            base_name: Some("Door".to_owned()),
            visible: true,
            bounds: Some([[-60, -10, 0], [60, 10, 200]]),
            place: Place::Exterior {
                worldspace: RecordId::new("Skyrim.esm", 0x3C),
            },
            position,
            rotation: [0; 3],
            persistent: true,
            enable_parent: None,
            teleport: Some(Teleport {
                door: RecordId::new(plugin, leads_to),
                position: [0; 3],
                rotation: [0; 3],
                flags: 0,
            }),
        }
    }

    fn object(plugin: &str, local_id: u32) -> ObjectRef {
        ObjectRef {
            plugin: plugin.to_owned(),
            local_id,
        }
    }

    /// Two mods' doors three metres apart, each leading into its own room.
    fn kept() -> Kept {
        let room = |plugin: &str, local_id: u32, leads_to: u32| {
            let mut inside = door(plugin, local_id, [0, 0, 0], leads_to);
            inside.place = Place::Interior {
                cell: RecordId::new("Skyrim.esm", 0xE00),
            };
            inside
        };
        Kept {
            doors: DoorFacts {
                doors: vec![
                    door("First.esp", 0x800, [0, 0, 0], 0x801),
                    door("Second.esp", 0x800, [0, 210, 0], 0x801),
                    room("First.esp", 0x801, 0x800),
                    room("Second.esp", 0x801, 0x800),
                ],
                ..DoorFacts::default()
            },
            plugins: vec![
                ("First.esp".to_owned(), Vec::new()),
                ("Second.esp".to_owned(), Vec::new()),
            ],
        }
    }

    #[test]
    fn the_doors_kept_after_a_scan_are_read_back() {
        let store = Store::open_in_memory().unwrap();
        let facts = Facts {
            doors: kept().doors,
            ..Facts::default()
        };
        keep(&store, &facts);
        let text = store
            .cached_text(NAMESPACE, KEY, FINGERPRINT)
            .unwrap()
            .unwrap();
        let read: Kept = serde_json::from_str(&text).unwrap();
        assert_eq!(read.doors, facts.doors);
    }

    #[test]
    fn two_doors_into_the_same_room_merge_by_hand() {
        let preview = preview(
            kept(),
            &[],
            &object("First.esp", 0x800),
            &object("Second.esp", 0x800),
        );
        assert_eq!(preview.refused, None);
        let group = preview.spot.unwrap().doors.unwrap();
        assert!(group.by_hand);
        // The plugins are spelt as the load order spells them.
        assert!(
            group
                .doors
                .iter()
                .any(|door| door.object == object("Second.esp", 0x800))
        );
        // Keeping the first door leads the second room's door to it.
        let plan = group
            .plans
            .iter()
            .find(|plan| plan.keep == object("First.esp", 0x800))
            .unwrap();
        assert_eq!(plan.hide, vec![object("Second.esp", 0x800)]);
        assert_ne!(plan.changes, []);
    }

    #[test]
    fn a_door_and_its_other_side_are_not_merged() {
        let preview = preview(
            kept(),
            &[],
            &object("First.esp", 0x800),
            &object("First.esp", 0x801),
        );
        assert_eq!(preview.refused, Some(DoorRefusal::OtherPlace));
    }
}
