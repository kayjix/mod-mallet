//! The things no cut of the paths may come close to, read alongside the
//! navigation meshes of chosen cells ("Mallet your world", the user's
//! decision 3): nothing is cut within 256 game units of an activator, of
//! where a placed character starts, or of a marker.
//!
//! What hangs on a triangle of the paths, beyond the doors, beds, idle
//! markers and map markers that [`crate::destinations`] already reads as
//! destinations, and why each is read:
//!
//! - **Placed activators** (`REFR` of an `ACTI` or a `TACT`): levers,
//!   buttons, switches, and the trigger boxes that scripts and quests fire
//!   on. A trigger box carries its size in `XPRM`, which is read as half the
//!   box so that the protection reaches around it, not only its middle.
//! - **Where placed characters start** (`ACHR`): the game puts a character
//!   at its position when its cell loads and sends it back there; it enters
//!   and leaves its house over the paths there.
//! - **Markers** (`REFR` of a base whose model is a marker, such as the X
//!   marker and heading markers): AI packages travel to them, use them as
//!   places to stand and scripts move characters to them. A base with
//!   "spawn" in its model or name is a spawn marker, where creatures appear.
//!   Map markers are left out: they are destinations already.
//!
//! - **What a door or an anchor is linked to** (`XLKR`): a door, an
//!   activator, a character or a marker may name another placed object as
//!   its linked reference, and scripts and packages use that one as the
//!   place to go to (an X marker a door's guard walks to, a marker an
//!   activator moves the player to). Whatever such a link names is a
//!   marker, whatever its base is.
//! - **Enable parents** (`XESP`): an object that its parent switches on or
//!   off is on at times, wherever the game starts it. An anchor that is
//!   switched off at the start and has an enable parent stays an anchor:
//!   its parent turns it on, so a cut near it would land on a thing the
//!   game does use. One that is switched off at the start with no parent
//!   is only turned on by a script, which no data names, and stays left
//!   out as before.
//!
//! Packages that name a target by reference (`PACK`, `PTDA`) are not read:
//! it would take a pass over every package of every plugin, much more than
//! the passes above, so a marker only a package names stays unprotected
//! unless a door or an anchor links to it (`docs/src/features/paths.md`).
//!
//! This is additive: nothing here changes what [`crate::destinations`]
//! reads, and nothing that reach, relay or route treat as a destination.
//! Nothing is written. Later plugins replace earlier ones' versions, and a
//! version that deletes an object or switches it off at the start takes it
//! away.

use std::collections::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{PlacedAnchor, PlacedAnchorKind};
use mallet_core::facts::objects::Place;
use mallet_core::grid::whole;
use mallet_formats_bethesda::plugin::{Record, Signature};

use crate::records::{
    FLAG_DELETED, FLAG_INITIALLY_DISABLED, MAX_COORDINATE, editor_id, floats, model_path, record_id,
};

/// The base records that can make a placed object an anchor.
pub(crate) const BASES: [Signature; 3] = [*b"ACTI", *b"TACT", *b"STAT"];

/// The placed records: objects, and characters whose position is where they
/// start.
pub(crate) const PLACED: [Signature; 2] = [*b"REFR", *b"ACHR"];

/// What a base object makes of what is placed from it.
type Base = PlacedAnchorKind;

/// One placed object, in the last version read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Placed {
    plugin: String,
    base: Option<RecordId>,
    kind: Option<PlacedAnchorKind>,
    place: Place,
    position: [i32; 3],
    extent: [i32; 3],
    map_marker: bool,
}

/// What one placed object, in the last version read, is linked to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Links {
    /// What it is placed from.
    base: Option<RecordId>,
    /// Whether it is a placed character.
    character: bool,
    /// The objects its linked references (`XLKR`) name.
    targets: Vec<RecordId>,
}

/// Collects base objects and placed objects in load order, and makes
/// anchors of them once every plugin is read.
#[derive(Debug, Default)]
pub(crate) struct Collector {
    bases: HashMap<RecordId, Option<Base>>,
    /// The door bases that are not deleted.
    doors: HashSet<RecordId>,
    placed: HashMap<RecordId, Option<Placed>>,
    /// The linked references of the objects that are on at the start, by
    /// the object, wherever it stands.
    links: HashMap<RecordId, Links>,
}

impl Collector {
    /// Takes in a base record of one of the [`BASES`] types.
    pub(crate) fn base(&mut self, record: &Record, masters: &[String], plugin_name: &str) {
        let id = record_id(record.form_id, masters, plugin_name);
        if &record.signature == b"DOOR" {
            // Only what a door links to matters, not the door itself.
            if record.flags & FLAG_DELETED == 0 {
                self.doors.insert(id);
            } else {
                self.doors.remove(&id);
            }
            return;
        }
        let kind = (record.flags & FLAG_DELETED == 0)
            .then(|| base_kind(record))
            .flatten();
        self.bases.insert(id, kind);
    }

    /// Takes in a placed object (`REFR` or `ACHR`) in `place`, if `keep`
    /// accepts where it stands. A version that deletes or switches off an
    /// object known so far, or moves it away, takes it away.
    pub(crate) fn placed(
        &mut self,
        record: &Record,
        masters: &[String],
        plugin_name: &str,
        place: Place,
        keep: impl Fn([f32; 3]) -> bool,
    ) {
        let id = record_id(record.form_id, masters, plugin_name);
        // Switched off at the start counts only where an enable parent can
        // switch it on.
        let on = record.flags & FLAG_DELETED == 0
            && (record.flags & FLAG_INITIALLY_DISABLED == 0 || record.first(b"XESP").is_some());
        match on.then(|| links_of(record, masters, plugin_name)).flatten() {
            Some(links) => {
                self.links.insert(id.clone(), links);
            }
            None => {
                self.links.remove(&id);
            }
        }
        let found = placed(record, masters, plugin_name, place)
            .filter(|_| on)
            .filter(|(_, at)| keep(*at));
        match found {
            Some((placed, _)) => {
                self.placed.insert(id, Some(placed));
            }
            None => {
                if let Some(known) = self.placed.get_mut(&id) {
                    *known = None;
                }
            }
        }
    }

    /// The anchors among what was read, sorted by identity.
    pub(crate) fn finish(self) -> Vec<PlacedAnchor> {
        let base_kind_of = |base: &Option<RecordId>| {
            base.as_ref()
                .and_then(|base| self.bases.get(base).copied().flatten())
        };
        // What the doors and the anchors link to.
        let linked: HashSet<&RecordId> = self
            .links
            .values()
            .filter(|links| {
                links.character
                    || links
                        .base
                        .as_ref()
                        .is_some_and(|base| self.doors.contains(base))
                    || base_kind_of(&links.base).is_some()
            })
            .flat_map(|links| &links.targets)
            .collect();
        let mut found: Vec<PlacedAnchor> = self
            .placed
            .iter()
            .filter_map(|(id, placed)| {
                let placed = placed.clone()?;
                if placed.map_marker {
                    return None;
                }
                let kind = placed
                    .kind
                    .or_else(|| base_kind_of(&placed.base))
                    .or_else(|| linked.contains(id).then_some(PlacedAnchorKind::Marker))?;
                let id = id.clone();
                Some(PlacedAnchor {
                    id,
                    plugin: placed.plugin,
                    kind,
                    place: placed.place,
                    position: placed.position,
                    extent: placed.extent,
                })
            })
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }
}

/// The linked references (`XLKR`) of a placed object; `None` if it has
/// none. Since Skyrim a field holds a keyword, then the object; before, the
/// object alone.
fn links_of(record: &Record, masters: &[String], plugin_name: &str) -> Option<Links> {
    let targets: Vec<RecordId> = record
        .subrecords
        .iter()
        .filter(|field| &field.signature == b"XLKR")
        .filter_map(|field| {
            let at = if field.data.len() >= 8 { 4 } else { 0 };
            let bytes = field.data.get(at..at + 4)?;
            Some(record_id(
                u32::from_le_bytes(bytes.try_into().ok()?),
                masters,
                plugin_name,
            ))
        })
        .collect();
    if targets.is_empty() {
        return None;
    }
    let base = record
        .first(b"NAME")
        .and_then(|name| name.get(..4))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .map(|base| record_id(base, masters, plugin_name));
    Some(Links {
        base,
        character: &record.signature == b"ACHR",
        targets,
    })
}

/// What a base record makes of its placed objects, if it makes an anchor
/// of them: an activator, or a marker.
fn base_kind(record: &Record) -> Option<Base> {
    let model = model_path(record);
    let named = editor_id(record).map(|name| name.to_ascii_lowercase());
    let marker = model
        .as_deref()
        .is_some_and(|model| model.contains("marker"));
    let spawn = marker
        && (model
            .as_deref()
            .is_some_and(|model| model.contains("spawn"))
            || named.as_deref().is_some_and(|name| name.contains("spawn")));
    match &record.signature {
        // A map marker is a destination, a north marker points nowhere.
        b"STAT"
            if model.as_deref().is_some_and(|model| {
                model.contains("mapmarker") || model.contains("northmarker")
            }) =>
        {
            None
        }
        b"STAT" => marker.then_some(if spawn {
            PlacedAnchorKind::SpawnMarker
        } else {
            PlacedAnchorKind::Marker
        }),
        b"ACTI" | b"TACT" => Some(if spawn {
            PlacedAnchorKind::SpawnMarker
        } else if marker {
            PlacedAnchorKind::Marker
        } else {
            PlacedAnchorKind::Activator
        }),
        _ => None,
    }
}

/// A placed object as a version writes it, with where it stands in game
/// units; `None` if it names nothing or stands nowhere.
fn placed(
    record: &Record,
    masters: &[String],
    plugin_name: &str,
    place: Place,
) -> Option<(Placed, [f32; 3])> {
    let data = floats(record.first(b"DATA")?.get(..12)?);
    let [x, y, z] = data.as_slice() else {
        return None;
    };
    let at = [*x, *y, *z];
    if at
        .iter()
        .any(|value| !value.is_finite() || value.abs() > MAX_COORDINATE)
    {
        return None;
    }
    let character = &record.signature == b"ACHR";
    let base = record
        .first(b"NAME")
        .and_then(|name| name.get(..4))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .map(|base| record_id(base, masters, plugin_name));
    if !character && base.is_none() {
        return None;
    }
    Some((
        Placed {
            plugin: plugin_name.to_owned(),
            base,
            kind: character.then_some(PlacedAnchorKind::NpcStart),
            place,
            position: at.map(whole),
            extent: extent_of(record),
            map_marker: record.first(b"XMRK").is_some(),
        },
        at,
    ))
}

/// Half the size of the box a placed object triggers on (`XPRM`), scaled by
/// `XSCL`; `[0; 3]` where it has none or the numbers are not sane.
fn extent_of(record: &Record) -> [i32; 3] {
    let Some(primitive) = record.first(b"XPRM").and_then(|data| data.get(..12)) else {
        return [0; 3];
    };
    let scale = record
        .first(b"XSCL")
        .and_then(|data| data.get(..4))
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .map_or(1.0, f32::from_le_bytes);
    let scale = if scale.is_finite() && scale > 0.0 && scale <= 100.0 {
        scale
    } else {
        1.0
    };
    let mut extent = [0; 3];
    for (slot, value) in extent.iter_mut().zip(floats(primitive)) {
        let size = value.abs() * scale;
        *slot = if size.is_finite() && size <= MAX_COORDINATE {
            whole(size)
        } else {
            0
        };
    }
    extent
}

#[cfg(test)]
mod tests {
    use mallet_formats_bethesda::plugin::Subrecord;
    use proptest::prelude::*;

    use super::*;

    fn record(signature: Signature, form_id: u32, fields: Vec<(&[u8; 4], Vec<u8>)>) -> Record {
        Record {
            signature,
            form_id,
            flags: 0,
            subrecords: fields
                .into_iter()
                .map(|(signature, data)| Subrecord {
                    signature: *signature,
                    data,
                })
                .collect(),
            groups: Vec::new(),
        }
    }

    fn position(x: f32, y: f32, z: f32) -> Vec<u8> {
        [x, y, z, 0.0, 0.0, 0.0]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    fn reference(
        signature: Signature,
        form_id: u32,
        base: u32,
        extra: Vec<(&[u8; 4], Vec<u8>)>,
    ) -> Record {
        let mut fields = vec![
            (b"NAME", base.to_le_bytes().to_vec()),
            (b"DATA", position(100.0, 200.0, 10.0)),
        ];
        fields.extend(extra);
        record(signature, form_id, fields)
    }

    fn world() -> Place {
        Place::Exterior {
            worldspace: RecordId {
                plugin: "main.esm".to_owned(),
                local_id: 0x3C,
            },
        }
    }

    fn collected(bases: &[Record], placed: &[Record]) -> Vec<PlacedAnchor> {
        let masters: Vec<String> = Vec::new();
        let mut collector = Collector::default();
        for base in bases {
            collector.base(base, &masters, "Main.esm");
        }
        for one in placed {
            collector.placed(one, &masters, "Main.esm", world(), |_| true);
        }
        collector.finish()
    }

    fn model(path: &str) -> Vec<u8> {
        let mut bytes = path.as_bytes().to_vec();
        bytes.push(0);
        bytes
    }

    fn floats_of(values: [f32; 3]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    #[test]
    fn activators_characters_and_markers_are_anchors() {
        let bases = [
            record(
                *b"ACTI",
                0x10,
                vec![(b"MODL", model("Activators\\Lever.nif"))],
            ),
            record(
                *b"STAT",
                0x11,
                vec![(b"MODL", model("Markers\\XMarker.nif"))],
            ),
            record(
                *b"STAT",
                0x12,
                vec![
                    (b"EDID", b"CreatureSpawn\0".to_vec()),
                    (b"MODL", model("Markers\\Marker_Creature.nif")),
                ],
            ),
            // A rock and a map marker are no anchors.
            record(*b"STAT", 0x13, vec![(b"MODL", model("Rocks\\Rock.nif"))]),
            record(
                *b"STAT",
                0x14,
                vec![(b"MODL", model("Markers\\MapMarker.nif"))],
            ),
        ];
        let placed = [
            reference(*b"REFR", 0x100, 0x10, Vec::new()),
            reference(*b"REFR", 0x101, 0x11, Vec::new()),
            reference(*b"REFR", 0x102, 0x12, Vec::new()),
            reference(*b"REFR", 0x103, 0x13, Vec::new()),
            reference(*b"REFR", 0x104, 0x14, vec![(b"XMRK", Vec::new())]),
            reference(*b"ACHR", 0x105, 0x99, Vec::new()),
        ];
        let kinds: Vec<(u32, PlacedAnchorKind)> = collected(&bases, &placed)
            .iter()
            .map(|anchor| (anchor.id.local_id, anchor.kind))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (0x100, PlacedAnchorKind::Activator),
                (0x101, PlacedAnchorKind::Marker),
                (0x102, PlacedAnchorKind::SpawnMarker),
                (0x105, PlacedAnchorKind::NpcStart),
            ]
        );
    }

    #[test]
    fn a_trigger_box_carries_half_its_size_scaled() {
        let bases = [record(*b"ACTI", 0x10, Vec::new())];
        let mut size = floats_of([300.0, 100.0, 50.0]);
        size.extend([0u8; 20]);
        let placed = [reference(
            *b"REFR",
            0x100,
            0x10,
            vec![(b"XPRM", size), (b"XSCL", 2.0f32.to_le_bytes().to_vec())],
        )];
        let found = collected(&bases, &placed);
        assert_eq!(
            found.first().map(|anchor| (anchor.position, anchor.extent)),
            Some(([100, 200, 10], [600, 200, 100]))
        );
        // Without a box, none.
        let plain = [reference(*b"REFR", 0x100, 0x10, Vec::new())];
        assert_eq!(
            collected(&bases, &plain)
                .first()
                .map(|anchor| anchor.extent),
            Some([0; 3])
        );
    }

    #[test]
    fn a_later_version_that_deletes_or_moves_away_takes_it_away() {
        let masters: Vec<String> = Vec::new();
        let mut collector = Collector::default();
        collector.base(&record(*b"ACTI", 0x10, Vec::new()), &masters, "Main.esm");
        let lever = reference(*b"REFR", 0x100, 0x10, Vec::new());
        let mut deleted = lever.clone();
        deleted.flags = FLAG_DELETED;
        collector.placed(&lever, &masters, "Main.esm", world(), |_| true);
        collector.placed(&deleted, &masters, "Main.esm", world(), |_| true);
        let character = reference(*b"ACHR", 0x101, 0x99, Vec::new());
        collector.placed(&character, &masters, "Main.esm", world(), |_| true);
        collector.placed(&character, &masters, "Main.esm", world(), |at| {
            at[0] > 500.0
        });
        let mut off = reference(*b"ACHR", 0x102, 0x99, Vec::new());
        off.flags = FLAG_INITIALLY_DISABLED;
        collector.placed(&off, &masters, "Main.esm", world(), |_| true);
        assert_eq!(collector.finish(), Vec::new());
    }

    fn link(keyword: u32, target: u32) -> Vec<u8> {
        [keyword, target]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }

    fn ids(found: &[PlacedAnchor]) -> Vec<(u32, PlacedAnchorKind)> {
        found
            .iter()
            .map(|anchor| (anchor.id.local_id, anchor.kind))
            .collect()
    }

    #[test]
    fn what_a_door_links_to_is_a_marker_whatever_its_base() {
        let bases = [
            record(*b"DOOR", 0x20, Vec::new()),
            record(*b"STAT", 0x13, vec![(b"MODL", model("Rocks\\Rock.nif"))]),
        ];
        let placed = [
            reference(*b"REFR", 0x100, 0x20, vec![(b"XLKR", link(0x7, 0x101))]),
            // The rock the door names, and a rock nothing names.
            reference(*b"REFR", 0x101, 0x13, Vec::new()),
            reference(*b"REFR", 0x102, 0x13, Vec::new()),
        ];
        assert_eq!(
            ids(&collected(&bases, &placed)),
            vec![(0x101, PlacedAnchorKind::Marker)]
        );
    }

    #[test]
    fn what_an_anchor_or_a_character_links_to_is_a_marker() {
        let bases = [
            record(*b"ACTI", 0x10, Vec::new()),
            record(*b"STAT", 0x13, vec![(b"MODL", model("Rocks\\Rock.nif"))]),
        ];
        let placed = [
            // An activator links to 0x101, a character to 0x102 (the
            // short form of the field: the object alone).
            reference(*b"REFR", 0x100, 0x10, vec![(b"XLKR", link(0x7, 0x101))]),
            reference(*b"REFR", 0x101, 0x13, Vec::new()),
            reference(
                *b"ACHR",
                0x105,
                0x99,
                vec![(b"XLKR", 0x102u32.to_le_bytes().to_vec())],
            ),
            reference(*b"REFR", 0x102, 0x13, Vec::new()),
            // A rock that links to a rock names nothing that counts.
            reference(*b"REFR", 0x103, 0x13, vec![(b"XLKR", link(0x7, 0x104))]),
            reference(*b"REFR", 0x104, 0x13, Vec::new()),
        ];
        assert_eq!(
            ids(&collected(&bases, &placed)),
            vec![
                (0x100, PlacedAnchorKind::Activator),
                (0x101, PlacedAnchorKind::Marker),
                (0x102, PlacedAnchorKind::Marker),
                (0x105, PlacedAnchorKind::NpcStart),
            ]
        );
    }

    #[test]
    fn a_link_of_a_deleted_or_switched_off_door_names_nothing() {
        let masters = vec!["Main.esm".to_owned()];
        let mut collector = Collector::default();
        collector.base(&record(*b"DOOR", 0x20, Vec::new()), &masters, "Main.esm");
        collector.base(
            &record(*b"STAT", 0x13, vec![(b"MODL", model("Rocks\\Rock.nif"))]),
            &masters,
            "Main.esm",
        );
        let door = reference(*b"REFR", 0x100, 0x20, vec![(b"XLKR", link(0x7, 0x101))]);
        let mut off = door.clone();
        off.flags = FLAG_INITIALLY_DISABLED;
        collector.placed(&door, &masters, "Main.esm", world(), |_| true);
        // A later version switches the door off at the start: its link goes.
        collector.placed(&off, &masters, "Mod.esp", world(), |_| true);
        collector.placed(
            &reference(*b"REFR", 0x101, 0x13, Vec::new()),
            &masters,
            "Main.esm",
            world(),
            |_| true,
        );
        assert_eq!(collector.finish(), Vec::new());
    }

    #[test]
    fn switched_off_at_the_start_stays_an_anchor_with_an_enable_parent() {
        let bases = [record(*b"ACTI", 0x10, Vec::new())];
        let mut with_parent = reference(
            *b"REFR",
            0x100,
            0x10,
            vec![(
                b"XESP",
                [0x50u32.to_le_bytes().to_vec(), vec![1, 0, 0, 0]].concat(),
            )],
        );
        with_parent.flags = FLAG_INITIALLY_DISABLED;
        let mut without = reference(*b"REFR", 0x101, 0x10, Vec::new());
        without.flags = FLAG_INITIALLY_DISABLED;
        // On at the start with a parent: an anchor as before.
        let on = reference(
            *b"REFR",
            0x102,
            0x10,
            vec![(
                b"XESP",
                [0x50u32.to_le_bytes().to_vec(), vec![0, 0, 0, 0]].concat(),
            )],
        );
        assert_eq!(
            ids(&collected(&bases, &[with_parent, without, on])),
            vec![
                (0x100, PlacedAnchorKind::Activator),
                (0x102, PlacedAnchorKind::Activator),
            ]
        );
    }

    #[test]
    fn a_base_that_a_later_plugin_deletes_makes_no_anchor() {
        let masters = vec!["Main.esm".to_owned()];
        let mut collector = Collector::default();
        collector.base(&record(*b"ACTI", 0x10, Vec::new()), &masters, "Main.esm");
        let mut gone = record(*b"ACTI", 0x10, Vec::new());
        gone.flags = FLAG_DELETED;
        collector.base(&gone, &masters, "Mod.esp");
        collector.placed(
            &reference(*b"REFR", 0x0100_0100, 0x10, Vec::new()),
            &masters,
            "Mod.esp",
            world(),
            |_| true,
        );
        assert_eq!(collector.finish(), Vec::new());
    }

    proptest! {
        #[test]
        fn never_panics(
            name in prop::collection::vec(any::<u8>(), 0..8),
            data in prop::collection::vec(any::<u8>(), 0..32),
            primitive in prop::collection::vec(any::<u8>(), 0..40),
            scale in prop::collection::vec(any::<u8>(), 0..8),
            model in prop::collection::vec(any::<u8>(), 0..16),
            character in any::<bool>(),
        ) {
            let masters = vec!["Main.esm".to_owned()];
            let mut collector = Collector::default();
            for signature in BASES.into_iter().chain([*b"DOOR"]) {
                collector.base(
                    &record(signature, 0x0100_0010, vec![(b"MODL", model.clone()), (b"EDID", model.clone())]),
                    &masters,
                    "Mod.esp",
                );
            }
            let signature = if character { *b"ACHR" } else { *b"REFR" };
            let placed = record(
                signature,
                0x0100_0100,
                vec![
                    (b"NAME", name.clone()),
                    (b"DATA", data.clone()),
                    (b"XPRM", primitive),
                    (b"XSCL", scale),
                    (b"XMRK", Vec::new()),
                    (b"XLKR", data),
                    (b"XESP", name),
                ],
            );
            collector.placed(&placed, &masters, "Mod.esp", world(), |_| true);
            let _ = collector.finish();
        }
    }
}
