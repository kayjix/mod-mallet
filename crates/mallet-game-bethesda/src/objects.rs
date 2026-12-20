//! What the plugins place in the world.
//!
//! A placed object is a reference record (`REFR`) inside the groups of a
//! cell. Its `NAME` field names the base object, `DATA` holds the position
//! and the rotation as six floating-point numbers, and `XSCL` the size
//! if it is not the base object's own. A base object brings the box around
//! its model in its `OBND` field: two corners, three 16-bit numbers each.
//!
//! Whether a base object is solid follows from its model (`MODL`): trigger
//! zones have none, and markers, effects and small plants have theirs in
//! folders of their own. Pieces of landscape have theirs below a
//! `Landscape` folder.
//!
//! [`Collector`] goes through the plugins in load order, keeps the version
//! of each reference and base object that the game will use, and leaves
//! out the objects of the game itself: what the game places as shipped is
//! not a mod's doing. An object of the game that a mod moves, turns,
//! resizes or swaps for another base object is the exception: it then
//! stands where and as the mod put it, and counts as that mod's, while it
//! keeps its own record. To tell, the game's own versions of those objects
//! are read afterwards ([`Collector::add_game_versions`]). Objects of the
//! game that a mod switches off or deletes are kept apart, with how the
//! game has them.

use std::collections::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::objects::{
    BaseKind, BaseObject, Bounds, Moved, ObjectFacts, ObjectVersion, Place, PlaceName,
    PlacedObject, Placement, Pose, RemovedGameObject,
};
use mallet_formats_bethesda::plugin::{self, Plugin, Record, Signature, group_type};

use crate::game::Game;
use crate::records::{
    FLAG_DELETED, FLAG_INITIALLY_DISABLED, FLAG_PERSISTENT, editor_id, floats, model_path,
    record_id, spelt_name, whole,
};

/// The record types of base objects whose placement is compared.
pub const BASE_TYPES: [(Signature, BaseKind); 8] = [
    (*b"STAT", BaseKind::Static),
    (*b"MSTT", BaseKind::MovableStatic),
    (*b"SCOL", BaseKind::StaticCollection),
    (*b"TREE", BaseKind::Tree),
    (*b"FURN", BaseKind::Furniture),
    (*b"CONT", BaseKind::Container),
    (*b"DOOR", BaseKind::Door),
    (*b"ACTI", BaseKind::Activator),
];

/// The top-level groups that hold places and what is placed in them.
pub const PLACE_GROUPS: [Signature; 2] = [*b"CELL", *b"WRLD"];

/// The top-level group of the outside world, the one that holds the land.
pub const WORLD_GROUP: [Signature; 1] = [*b"WRLD"];

/// The records read from the place groups: placed objects, cells and
/// worldspaces for their names and positions, and the land.
pub const PLACE_RECORDS: [Signature; 4] = [*b"REFR", *b"CELL", *b"WRLD", *b"LAND"];

/// The records read from the world group of the game's own plugins: the
/// land, and the cells and worldspaces it belongs to.
pub const LAND_RECORDS: [Signature; 3] = [*b"CELL", *b"WRLD", *b"LAND"];

/// The records read from the place groups of the game's own plugins for
/// [`Collector::add_game_versions`]: placed objects, and the worldspaces
/// for their large references.
pub const GAME_VERSION_RECORDS: [Signature; 2] = [*b"REFR", *b"WRLD"];

/// An object of the game counts as moved by a mod if the mod puts it at
/// least this far, in game units, from where the game has it.
const MOVED_DISTANCE: i64 = 32;

/// ... or turns it by at least this much about one axis, in thousandths of
/// a radian (about six degrees) ...
const MOVED_TURN: i32 = 100;

/// ... or changes its size by at least this much, in thousandths.
const MOVED_SCALE: i32 = 100;

/// A full turn, in thousandths of a radian.
const FULL_TURN: i32 = 6283;

/// The record types a plugin is read for, besides characters: the base
/// objects always, the places only for plugins that are not the game's.
pub fn wanted_base_types() -> impl Iterator<Item = Signature> {
    BASE_TYPES.iter().map(|(signature, _)| *signature)
}

/// Gathers the objects of all plugins, which have to be added in load
/// order so that later versions replace earlier ones.
#[derive(Debug, Default)]
pub struct Collector {
    /// The game whose plugins are added.
    game: Game,
    bases: HashMap<RecordId, BaseObject>,
    /// `None` where the winning version deletes or switches off the object.
    placed: HashMap<RecordId, Option<PlacedObject>>,
    names: HashMap<RecordId, String>,
    /// The large references the worldspaces list.
    large: HashSet<RecordId>,
    /// Objects of the game that mods change, each mod's version in load
    /// order: the last is the one the game uses.
    game_objects: HashMap<RecordId, Vec<GameObjectChange>>,
    /// The game's own versions of those objects.
    /// By the plugin of the version, as the load order spells it.
    game_versions: HashMap<RecordId, (String, Option<PlacedObject>)>,
}

/// A mod's version of an object of the game.
#[derive(Debug)]
struct GameObjectChange {
    /// The plugin of the version, as the load order spells it.
    plugin: String,
    /// The object as that version places it; `None` where it deletes or
    /// switches it off, or does not say what or where.
    object: Option<PlacedObject>,
    /// Whether that version deletes the object.
    deleted: bool,
    /// Whether that version switches the object off.
    switched_off: bool,
}

impl Collector {
    /// A collector for the plugins of `game`.
    pub fn new(game: Game) -> Self {
        Self {
            game,
            ..Self::default()
        }
    }

    /// Takes in what `plugin`, named `plugin_name`, says about objects.
    pub fn add(&mut self, plugin_name: &str, plugin: &Plugin) {
        let masters = &plugin.header.masters;
        let official = self.game.is_official(plugin_name);
        for record in &plugin.records {
            let id = || record_id(record.form_id, masters, plugin_name);
            if let Some(kind) = base_kind(record.signature) {
                if let Some(bounds) = record.first(b"OBND").and_then(bounds) {
                    self.bases.insert(
                        id(),
                        BaseObject {
                            id: id(),
                            editor_id: editor_id(record),
                            name: spelt_name(record, plugin.header.is_localized),
                            model: model_path(record),
                            kind,
                            solid: is_solid(record),
                            natural: is_natural(record),
                            bounds,
                        },
                    );
                }
                continue;
            }
            match &record.signature {
                b"REFR" if !official => {
                    let id = id();
                    let placed = placed(plugin_name, masters, record, id.clone());
                    // Changes to the game's own objects are kept apart:
                    // they count only if they move or swap the object.
                    if self.game.is_official(&id.plugin) {
                        self.game_objects
                            .entry(id)
                            .or_default()
                            .push(GameObjectChange {
                                plugin: plugin_name.to_owned(),
                                object: placed,
                                deleted: record.flags & FLAG_DELETED != 0,
                                switched_off: record.flags & FLAG_INITIALLY_DISABLED != 0,
                            });
                    } else {
                        self.placed.insert(id, placed);
                    }
                }
                b"CELL" | b"WRLD" => {
                    if let Some(name) = editor_id(record) {
                        self.names.insert(id(), name);
                    }
                    // The game's own worldspaces are read for their large
                    // references with its versions of objects, whether or
                    // not this reading holds them.
                    if &record.signature == b"WRLD" && !official {
                        self.add_large(plugin_name, masters, record);
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether mods change objects of the game, so that the game's own
    /// versions of them have to be read with [`Self::add_game_versions`].
    pub fn wants_game_versions(&self) -> bool {
        !self.game_objects.is_empty()
    }

    /// Takes in the game's own versions of the objects that mods change,
    /// from one of the game's plugins, and the large references its
    /// worldspaces list. The game's plugins have to be added in load
    /// order, after all plugins went through [`Self::add`], and with their
    /// placed objects and worldspaces read ([`GAME_VERSION_RECORDS`]).
    ///
    /// The large references are taken here, not from [`Self::add`]: a
    /// scan that takes the game's land from the cache does not read its
    /// worldspaces there, and the objects of the game that mods move must
    /// count as large all the same.
    pub fn add_game_versions(&mut self, plugin_name: &str, plugin: &Plugin) {
        let masters = &plugin.header.masters;
        for record in &plugin.records {
            match &record.signature {
                b"REFR" => {
                    let id = record_id(record.form_id, masters, plugin_name);
                    if self.game_objects.contains_key(&id) {
                        let placed = placed(plugin_name, masters, record, id.clone());
                        self.game_versions
                            .insert(id, (plugin_name.to_owned(), placed));
                    }
                }
                b"WRLD" => self.add_large(plugin_name, masters, record),
                _ => {}
            }
        }
    }

    /// Takes in the large references a worldspace lists.
    fn add_large(&mut self, plugin_name: &str, masters: &[String], record: &Record) {
        for field in record
            .subrecords
            .iter()
            .filter(|field| &field.signature == b"RNAM")
        {
            self.large.extend(
                large_references(&field.data)
                    .into_iter()
                    .map(|form_id| record_id(form_id, masters, plugin_name)),
            );
        }
    }

    /// The objects as the game will show them, with the base objects and
    /// places they refer to.
    #[allow(clippy::too_many_lines)]
    pub fn finish(self) -> ObjectFacts {
        let mut moved: Vec<PlacedObject> = Vec::new();
        let mut removed: Vec<RemovedGameObject> = Vec::new();
        let mut unresolved: u32 = 0;
        for (id, mut changes) in self.game_objects {
            let Some((game_plugin, original)) = self.game_versions.get(&id) else {
                // The game's own version is not there to compare with.
                unresolved = unresolved.saturating_add(1);
                continue;
            };
            let versions = versions_of(game_plugin, original.as_ref(), &changes);
            // The last version that places, deletes or switches off the object
            // counts; a later one that does none of these (a record that could
            // not be read) does not undo an earlier move.
            let Some(last) = changes.iter().rposition(|change| {
                change.object.is_some() || change.deleted || change.switched_off
            }) else {
                continue;
            };
            let change = changes.swap_remove(last);
            match (change.object, original) {
                (Some(mut object), Some(original)) => {
                    let swapped = (original.base != object.base).then(|| original.base.clone());
                    if swapped.is_none() && !moves(original, &object) {
                        // Changed in other ways only: still the game's.
                        continue;
                    }
                    object.moved = Some(Moved {
                        by: object.plugin.to_lowercase(),
                        from: Some(Pose {
                            position: original.position,
                            rotation: original.rotation,
                            scale: original.scale,
                        }),
                        base: swapped,
                        versions,
                    });
                    moved.push(object);
                }
                // The game switches it off; the mod brings it in.
                (Some(mut object), None) => {
                    object.moved = Some(Moved {
                        by: object.plugin.to_lowercase(),
                        from: None,
                        base: None,
                        versions,
                    });
                    moved.push(object);
                }
                (None, Some(original)) if change.deleted || change.switched_off => {
                    removed.push(RemovedGameObject {
                        by: change.plugin.to_lowercase(),
                        deleted: change.deleted,
                        game: original.clone(),
                        versions,
                    });
                }
                (None, _) => {}
            }
        }
        let large = |mut object: PlacedObject| {
            object.large = self.large.contains(&object.id);
            object
        };
        let mut placed: Vec<PlacedObject> = self
            .placed
            .into_values()
            .flatten()
            .chain(moved)
            .filter(|object| self.bases.contains_key(&object.base))
            .map(large)
            .collect();
        placed.sort_by(|a, b| a.id.cmp(&b.id));
        let mut removed: Vec<RemovedGameObject> = removed
            .into_iter()
            .filter(|object| self.bases.contains_key(&object.game.base))
            .map(|object| RemovedGameObject {
                game: large(object.game),
                ..object
            })
            .collect();
        removed.sort_by(|a, b| a.game.id.cmp(&b.game.id));

        // The game's own bases of objects mods swapped or removed are kept,
        // and those of every earlier version, so that how the game and each
        // mod have them can be told and taken back.
        let used: HashSet<&RecordId> = placed
            .iter()
            .flat_map(|object| {
                std::iter::once(&object.base)
                    .chain(object.moved.as_ref().and_then(|moved| moved.base.as_ref()))
                    .chain(
                        object
                            .moved
                            .as_ref()
                            .map_or_default(|moved| earlier(&moved.versions)),
                    )
            })
            .chain(removed.iter().flat_map(|object| {
                std::iter::once(&object.game.base).chain(earlier(&object.versions))
            }))
            .collect();
        let mut bases: Vec<BaseObject> = self
            .bases
            .into_values()
            .filter(|base| used.contains(&base.id))
            .collect();
        bases.sort_by(|a, b| a.id.cmp(&b.id));

        let mut place_names: Vec<PlaceName> = self
            .names
            .into_iter()
            .map(|(id, editor_id)| PlaceName { id, editor_id })
            .collect();
        place_names.sort_by(|a, b| a.id.cmp(&b.id));

        ObjectFacts {
            placed,
            removed_game_objects: removed,
            bases,
            place_names,
            unresolved_game_objects: unresolved,
        }
    }
}

/// The base objects of the versions that place an object.
fn earlier(versions: &[ObjectVersion]) -> Vec<&RecordId> {
    versions
        .iter()
        .filter_map(|version| version.placed.as_ref().map(|placed| &placed.base))
        .collect()
}

/// Every version of an object of the game that mods change, in load order:
/// the game's own (`original` of `game_plugin`, `None` where the game
/// switches it off), then
/// each mod's (`changes`). A mod's version that neither places the object
/// nor takes it away says nothing and is left out.
fn versions_of(
    game_plugin: &str,
    original: Option<&PlacedObject>,
    changes: &[GameObjectChange],
) -> Vec<ObjectVersion> {
    let version = |object: &PlacedObject| ObjectVersion {
        plugin: object.plugin.clone(),
        placed: Some(Placement {
            base: object.base.clone(),
            place: object.place.clone(),
            pose: Pose {
                position: object.position,
                rotation: object.rotation,
                scale: object.scale,
            },
        }),
    };
    let game = original.map_or_else(
        || ObjectVersion {
            plugin: game_plugin.to_owned(),
            placed: None,
        },
        version,
    );
    let mods = changes.iter().filter_map(|change| match &change.object {
        Some(object) => Some(version(object)),
        None if change.deleted || change.switched_off => Some(ObjectVersion {
            plugin: change.plugin.clone(),
            placed: None,
        }),
        None => None,
    });
    std::iter::once(game).chain(mods).collect()
}

/// Whether `changed` stands noticeably elsewhere than `original`: moved,
/// turned or resized.
fn moves(original: &PlacedObject, changed: &PlacedObject) -> bool {
    let pose = |object: &PlacedObject| Pose {
        position: object.position,
        rotation: object.rotation,
        scale: object.scale,
    };
    pose_moves(&pose(original), &pose(changed)) || original.place != changed.place
}

/// Whether `changed` stands noticeably elsewhere than `original` in the
/// same place: moved, turned or resized.
pub(crate) fn pose_moves(original: &Pose, changed: &Pose) -> bool {
    let distance_squared: i64 = original
        .position
        .iter()
        .zip(changed.position)
        .map(|(a, b)| (i64::from(*a) - i64::from(b)).pow(2))
        .sum();
    let turned = original
        .rotation
        .iter()
        .zip(changed.rotation)
        .any(|(a, b)| {
            let difference = (a - b).rem_euclid(FULL_TURN);
            difference.min(FULL_TURN - difference) >= MOVED_TURN
        });
    distance_squared >= MOVED_DISTANCE * MOVED_DISTANCE
        || turned
        || (original.scale - changed.scale).abs() >= MOVED_SCALE
}

pub(crate) fn base_kind(signature: Signature) -> Option<BaseKind> {
    BASE_TYPES
        .iter()
        .find(|(base, _)| *base == signature)
        .map(|(_, kind)| *kind)
}

/// Whether the model of a base object is one that can be seen and bumped
/// into.
fn is_solid(record: &Record) -> bool {
    let Some(model) = record.first(b"MODL").map(plugin::zstring) else {
        return false;
    };
    let model = model.to_ascii_lowercase().replace('/', "\\");
    let file = model.rsplit('\\').next().unwrap_or_default();
    !(model.is_empty()
        || model.starts_with("markers\\")
        || model.contains("effects\\")
        || model.contains("plants\\")
        // Water planes can be walked and seen through.
        || model.contains("water\\")
        || file.contains("marker"))
}

/// Whether the model of a base object is a piece of landscape, or snow
/// laid over other objects: things that are set into others on purpose.
fn is_natural(record: &Record) -> bool {
    record
        .first(b"MODL")
        .map(plugin::zstring)
        .is_some_and(|model| model_is_natural(&model))
}

/// File names of models that are snow alone, laid over other objects.
const SNOW_COVERS: [&str; 5] = [
    "snowdrift",
    "snowcover",
    "snowpile",
    "snowcube",
    "snowshader",
];

/// Whether a model path is landscape or a snow cover.
///
/// Landscape is a `landscape` folder anywhere in the path. Snow covers are
/// a folder or file of drifts, covers or piles of snow, or a file that is
/// snow only (`inn01_snow_heavy_only`). A snowy variant of a building, a
/// table or the Snow Elves' ruins is not natural: it is built, and touches
/// what it stands in.
pub fn model_is_natural(model: &str) -> bool {
    let model = model.to_ascii_lowercase().replace('/', "\\");
    let mut parts: Vec<&str> = model.split('\\').filter(|part| !part.is_empty()).collect();
    let file = parts.pop().unwrap_or_default();
    let file = file.strip_suffix(".nif").unwrap_or(file);
    let snow_cover = |name: &str| SNOW_COVERS.iter().any(|cover| name.starts_with(cover));
    parts
        .iter()
        .any(|folder| *folder == "landscape" || snow_cover(folder))
        || snow_cover(file)
        || (file.contains("snow") && file.ends_with("only"))
}

/// The box in an `OBND` field.
pub(crate) fn bounds(data: &[u8]) -> Option<Bounds> {
    let values: Vec<i32> = data
        .get(..12)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i32::from(i16::from_le_bytes(*pair)))
        .collect();
    let [x1, y1, z1, x2, y2, z2] = values.as_slice() else {
        return None;
    };
    Some(Bounds {
        min: [*x1.min(x2), *y1.min(y2), *z1.min(z2)],
        max: [*x1.max(x2), *y1.max(y2), *z1.max(z2)],
    })
}

/// The object a reference places, or `None` if it is deleted, switched
/// off, or does not say what or where.
fn placed(
    plugin_name: &str,
    masters: &[String],
    record: &Record,
    id: RecordId,
) -> Option<PlacedObject> {
    if record.flags & (FLAG_DELETED | FLAG_INITIALLY_DISABLED) != 0 {
        return None;
    }
    let base = u32::from_le_bytes(record.first(b"NAME")?.get(..4)?.try_into().ok()?);
    let data = floats(record.first(b"DATA")?.get(..24)?);
    let [x, y, z, rx, ry, rz] = data.as_slice() else {
        return None;
    };
    let scale = match record.first(b"XSCL") {
        Some(field) => *floats(field.get(..4)?).first()?,
        None => 1.0,
    };
    Some(PlacedObject {
        id,
        plugin: plugin_name.to_owned(),
        base: record_id(base, masters, plugin_name),
        place: place(plugin_name, masters, record)?,
        position: [whole(*x)?, whole(*y)?, whole(*z)?],
        rotation: [
            whole(rx * 1000.0)?,
            whole(ry * 1000.0)?,
            whole(rz * 1000.0)?,
        ],
        scale: whole(scale * 1000.0)?,
        persistent: record.flags & FLAG_PERSISTENT != 0
            || record
                .groups
                .iter()
                .any(|group| group.group_type == group_type::CELL_PERSISTENT_CHILDREN),
        large: false,
        moved: None,
    })
}

/// The references listed in an `RNAM` field of a worldspace: a cell
/// position, a count, then for each reference its form ID and position.
fn large_references(data: &[u8]) -> Vec<u32> {
    let Some(count) = data
        .get(4..8)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
    else {
        return Vec::new();
    };
    data.get(8..)
        .unwrap_or_default()
        .as_chunks::<8>()
        .0
        .iter()
        .take(usize::try_from(count).unwrap_or(usize::MAX))
        .filter_map(|entry| entry.get(..4)?.try_into().ok().map(u32::from_le_bytes))
        .collect()
}

/// The cell or worldspace a reference lies in, from the groups around it.
pub(crate) fn place(plugin_name: &str, masters: &[String], record: &Record) -> Option<Place> {
    let label = |wanted: u32| {
        record
            .groups
            .iter()
            .find(|group| group.group_type == wanted)
            .map(|group| record_id(group.label, masters, plugin_name))
    };
    match label(group_type::WORLD_CHILDREN) {
        Some(worldspace) => Some(Place::Exterior { worldspace }),
        None => label(group_type::CELL_CHILDREN).map(|cell| Place::Interior { cell }),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use mallet_formats_bethesda::fixture::{self, RecordSpec};
    use mallet_formats_bethesda::plugin::Request;
    use proptest::prelude::*;

    use super::*;

    const HOUSE: u32 = 0x0001_0001;

    fn house() -> RecordSpec {
        let mut obnd = Vec::new();
        for value in [-100i16, -200, 0, 100, 200, 300] {
            obnd.extend(value.to_le_bytes());
        }
        RecordSpec::new(*b"STAT", HOUSE)
            .with(*b"EDID", fixture::zstring("House"))
            .with(*b"OBND", obnd)
            .with(*b"MODL", fixture::zstring(r"Architecture\House.nif"))
    }

    fn read(data: &[u8]) -> Plugin {
        let flat: Vec<Signature> = wanted_base_types().collect();
        plugin::read_request(
            &mut Cursor::new(data),
            &Request {
                flat: &flat,
                nested: &PLACE_GROUPS,
                nested_records: &PLACE_RECORDS,
                nested_overrides: &[],
            },
        )
        .unwrap()
    }

    /// The game with a house, and a mod that places it twice: once in a
    /// room and once outside, turned and enlarged.
    fn setup() -> Collector {
        let game = fixture::plugin(&[], 1, &[(*b"STAT", vec![house()])]);
        let room = RecordSpec::new(*b"CELL", 0x0100_0010).with(*b"EDID", fixture::zstring("Room"));
        let world = RecordSpec::new(*b"WRLD", 0x0000_003C).with(*b"EDID", fixture::zstring("Land"));
        let outside = RecordSpec::new(*b"CELL", 0x0100_0011);
        let a_mod = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::interior_cells(&[(
                    room,
                    vec![fixture::reference(
                        0x0100_0020,
                        HOUSE,
                        [10.4, 20.6, -5.0],
                        [0.0; 3],
                        None,
                    )],
                )]),
                fixture::worldspace(
                    &world,
                    &[(
                        outside,
                        vec![fixture::reference(
                            0x0100_0021,
                            HOUSE,
                            [4096.0, -8192.0, 100.0],
                            [0.0, 0.0, std::f32::consts::FRAC_PI_2],
                            Some(2.0),
                        )],
                    )],
                ),
            ],
        );
        let mut collector = Collector::default();
        collector.add("Skyrim.esm", &read(&game));
        collector.add("Village.esp", &read(&a_mod));
        collector
    }

    #[test]
    fn placed_objects_are_read_with_their_place_and_base() {
        let facts = setup().finish();

        let [room, outside] = facts.placed.as_slice() else {
            panic!("expected two objects, got {:?}", facts.placed);
        };
        assert_eq!(room.id, RecordId::new("village.esp", 0x20));
        assert_eq!(room.plugin, "Village.esp");
        assert_eq!(room.base, RecordId::new("skyrim.esm", 0x01_0001));
        assert_eq!(
            room.place,
            Place::Interior {
                cell: RecordId::new("village.esp", 0x10)
            }
        );
        assert_eq!(room.position, [10, 21, -5]);
        assert_eq!(room.scale, 1000);

        assert_eq!(
            outside.place,
            Place::Exterior {
                worldspace: RecordId::new("skyrim.esm", 0x3C)
            }
        );
        assert_eq!(outside.position, [4096, -8192, 100]);
        assert_eq!(outside.rotation, [0, 0, 1571]);
        assert_eq!(outside.scale, 2000);
    }

    #[test]
    fn base_objects_bring_their_bounds_and_places_their_names() {
        let facts = setup().finish();
        let [base] = facts.bases.as_slice() else {
            panic!("expected one base object, got {:?}", facts.bases);
        };
        assert_eq!(base.editor_id.as_deref(), Some("House"));
        assert_eq!(base.kind, BaseKind::Static);
        assert!(base.solid);
        assert!(!base.natural);
        assert_eq!(
            base.bounds,
            Bounds {
                min: [-100, -200, 0],
                max: [100, 200, 300]
            }
        );
        let names: Vec<_> = facts
            .place_names
            .iter()
            .map(|name| name.editor_id.as_str())
            .collect();
        assert_eq!(names, ["Land", "Room"]);
    }

    #[test]
    fn landscape_and_snow_covers_are_natural_but_snowy_buildings_are_not() {
        for natural in [
            r"Landscape\Rocks\RockCliff01.nif",
            r"DLC01\Landscape\Trees\TreePineForestSnow01.nif",
            r"landscape\snowdrifts\snowdriftl01.nif",
            r"Dungeons\Caves\Ice\SnowDrift\SnowDriftL01Int.nif",
            r"Architecture\Windhelm\SnowCube.nif",
            r"SomeMod\Inn01_Snow_Heavy_Only.nif",
            r"meshes/landscape/mountains/mountainslab01.nif",
        ] {
            assert!(model_is_natural(natural), "{natural}");
        }
        for built in [
            r"Architecture\Riften\RTSnowShodHouse01.nif",
            r"DLC01\Architecture\SnowElfRuins\Interior\SERuinsRmWall01.nif",
            r"Clutter\ExteriorWoodenFurniture\ExteriorWoodenTable01Snow.nif",
            r"Clutter\Stockade\StockadeScaffoldRamp01Snow.nif",
            r"Architecture\Farmhouse\FarmhouseHeavySnow01.nif",
            r"MyLandscapes\House.nif",
            r"Architecture\House.nif",
        ] {
            assert!(!model_is_natural(built), "{built}");
        }
    }

    proptest! {
        #[test]
        fn any_model_path_is_judged_without_panicking(model in ".*") {
            let _ = model_is_natural(&model);
        }
    }

    #[test]
    fn a_later_plugin_that_switches_an_object_off_removes_it() {
        let mut collector = setup();
        let mut off = fixture::reference(0x0100_0020, HOUSE, [0.0; 3], [0.0; 3], None);
        off.flags |= FLAG_INITIALLY_DISABLED;
        let patch = fixture::plugin_with_raw_groups(
            &["Skyrim.esm", "Village.esp"],
            0,
            &[fixture::interior_cells(&[(
                RecordSpec::new(*b"CELL", 0x0100_0010),
                vec![off],
            )])],
        );
        collector.add("Patch.esp", &read(&patch));

        let facts = collector.finish();
        let ids: Vec<_> = facts
            .placed
            .iter()
            .map(|object| object.id.local_id)
            .collect();
        assert_eq!(ids, [0x21]);
    }

    /// The game with a house in a room, and a mod that puts the house at
    /// `position`, turned by `rotation`. With `game_versions`, the game's
    /// own version is read afterwards, as the ingest does.
    fn game_and_mover(position: [f32; 3], rotation: [f32; 3], game_versions: bool) -> Collector {
        let game = fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&house())),
                fixture::interior_cells(&[(
                    RecordSpec::new(*b"CELL", 0x10),
                    vec![fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None)],
                )]),
            ],
        );
        let a_mod = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::interior_cells(&[(
                RecordSpec::new(*b"CELL", 0x10),
                vec![fixture::reference(0x20, HOUSE, position, rotation, None)],
            )])],
        );
        let mut collector = Collector::default();
        collector.add("Skyrim.esm", &read(&game));
        collector.add("Mover.esp", &read(&a_mod));
        if game_versions {
            assert!(collector.wants_game_versions());
            collector.add_game_versions("Skyrim.esm", &read(&game));
        }
        collector
    }

    #[test]
    fn an_object_of_the_game_that_a_mod_moves_counts_as_the_mods() {
        let placed = game_and_mover([500.0; 3], [0.0; 3], true).finish().placed;

        let [object] = placed.as_slice() else {
            panic!("expected one object, got {placed:?}");
        };
        assert_eq!(object.id, RecordId::new("skyrim.esm", 0x20));
        assert_eq!(object.position, [500; 3]);
        let moved = object.moved.as_ref().unwrap();
        assert_eq!(moved.by, "mover.esp");
        assert_eq!(moved.from.map(|pose| pose.position), Some([0; 3]));
        assert_eq!(object.owner(), "mover.esp");
    }

    #[test]
    fn an_object_of_the_game_that_a_mod_turns_counts_as_the_mods() {
        let turned = [0.0, 0.0, std::f32::consts::FRAC_PI_2];
        let placed = game_and_mover([0.0; 3], turned, true).finish().placed;
        assert_eq!(placed.len(), 1);
    }

    #[test]
    fn an_object_of_the_game_that_a_mod_only_nudges_is_left_out() {
        let placed = game_and_mover([10.0, -10.0, 5.0], [0.0, 0.0, 0.05], true)
            .finish()
            .placed;
        assert_eq!(placed, Vec::new());
    }

    #[test]
    fn without_the_games_own_versions_changes_to_its_objects_are_left_out() {
        let facts = game_and_mover([500.0; 3], [0.0; 3], false).finish();
        assert_eq!(facts.placed, Vec::new());
        // Not silently: the change is counted as one nobody could judge.
        assert_eq!(facts.unresolved_game_objects, 1);
    }

    /// A wooden bridge of a mod's own, with another model than the house.
    const BRIDGE: u32 = 0x0100_0002;

    fn bridge() -> RecordSpec {
        let mut obnd = Vec::new();
        for value in [-300i16, -50, 0, 300, 50, 100] {
            obnd.extend(value.to_le_bytes());
        }
        RecordSpec::new(*b"STAT", BRIDGE)
            .with(*b"EDID", fixture::zstring("WoodBridge"))
            .with(*b"OBND", obnd)
            .with(*b"MODL", fixture::zstring(r"Architecture\WoodBridge.nif"))
    }

    /// The game with a house in a room, and a mod that changes it with
    /// `reference` and brings a wooden bridge of its own. The game's own
    /// versions are read afterwards, as the ingest does.
    fn game_and_changer(reference: RecordSpec) -> ObjectFacts {
        let game = fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&house())),
                fixture::interior_cells(&[(
                    RecordSpec::new(*b"CELL", 0x10),
                    vec![fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None)],
                )]),
            ],
        );
        let a_mod = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&bridge())),
                fixture::interior_cells(&[(RecordSpec::new(*b"CELL", 0x10), vec![reference])]),
            ],
        );
        let mut collector = Collector::default();
        collector.add("Skyrim.esm", &read(&game));
        collector.add("Changer.esp", &read(&a_mod));
        collector.add_game_versions("Skyrim.esm", &read(&game));
        collector.finish()
    }

    #[test]
    fn every_version_of_a_changed_object_of_the_game_is_kept_in_load_order() {
        // A fix moves the game's house a little; a later mod switches it
        // off; the last swaps it for its own bridge.
        let game = fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&house())),
                fixture::interior_cells(&[(
                    RecordSpec::new(*b"CELL", 0x10),
                    vec![fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None)],
                )]),
            ],
        );
        let in_cell = |reference: RecordSpec| {
            fixture::plugin_with_raw_groups(
                &["Skyrim.esm"],
                0,
                &[
                    fixture::group(*b"STAT", 0, &fixture::record(&bridge())),
                    fixture::interior_cells(&[(RecordSpec::new(*b"CELL", 0x10), vec![reference])]),
                ],
            )
        };
        let fix = in_cell(fixture::reference(
            0x20,
            HOUSE,
            [8.0, 0.0, 0.0],
            [0.0; 3],
            None,
        ));
        let mut off = fixture::reference(0x20, HOUSE, [8.0, 0.0, 0.0], [0.0; 3], None);
        off.flags |= FLAG_INITIALLY_DISABLED;
        let switcher = in_cell(off);
        let swapper = in_cell(fixture::reference(
            0x20,
            BRIDGE,
            [8.0, 0.0, 0.0],
            [0.0; 3],
            None,
        ));
        let mut collector = Collector::default();
        collector.add("Skyrim.esm", &read(&game));
        collector.add("Fix.esp", &read(&fix));
        collector.add("Switcher.esp", &read(&switcher));
        collector.add("Swapper.esp", &read(&swapper));
        collector.add_game_versions("Skyrim.esm", &read(&game));
        let facts = collector.finish();

        let [object] = facts.placed.as_slice() else {
            panic!("expected one object, got {:?}", facts.placed);
        };
        let versions = &object.moved.as_ref().unwrap().versions;
        let plugins: Vec<&str> = versions
            .iter()
            .map(|version| version.plugin.as_str())
            .collect();
        assert_eq!(
            plugins,
            ["Skyrim.esm", "Fix.esp", "Switcher.esp", "Swapper.esp"]
        );
        let fixed = versions[1].placed.as_ref().unwrap();
        assert_eq!(fixed.base, RecordId::new("skyrim.esm", HOUSE));
        assert_eq!(fixed.pose.position, [8, 0, 0]);
        assert_eq!(versions[2].placed, None);
        // Without the two later mods the game would use the fix's version.
        let without = ObjectVersion::without(versions, &|plugin| {
            plugin == "switcher.esp" || plugin == "swapper.esp"
        });
        assert_eq!(
            without.map(|version| version.plugin.as_str()),
            Some("Fix.esp")
        );
    }

    #[test]
    fn a_later_version_that_cannot_be_read_does_not_undo_an_earlier_move() {
        let game = fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&house())),
                fixture::interior_cells(&[(
                    RecordSpec::new(*b"CELL", 0x10),
                    vec![fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None)],
                )]),
            ],
        );
        let in_cell = |reference: RecordSpec| {
            fixture::plugin_with_raw_groups(
                &["Skyrim.esm"],
                0,
                &[fixture::interior_cells(&[(
                    RecordSpec::new(*b"CELL", 0x10),
                    vec![reference],
                )])],
            )
        };
        let mover = in_cell(fixture::reference(0x20, HOUSE, [500.0; 3], [0.0; 3], None));
        let mut broken = fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None);
        broken
            .subrecords
            .retain(|(signature, _)| signature != b"DATA");
        let mut collector = Collector::default();
        collector.add("Skyrim.esm", &read(&game));
        collector.add("Mover.esp", &read(&mover));
        collector.add("Broken.esp", &read(&in_cell(broken)));
        collector.add_game_versions("Skyrim.esm", &read(&game));
        let placed = collector.finish().placed;
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].position, [500, 500, 500]);
    }

    #[test]
    fn an_object_of_the_game_whose_base_a_mod_swaps_counts_as_the_mods() {
        // Lux Via makes the game's stone bridge wooden where it stands.
        let facts = game_and_changer(fixture::reference(0x20, BRIDGE, [0.0; 3], [0.0; 3], None));

        let [object] = facts.placed.as_slice() else {
            panic!("expected one object, got {:?}", facts.placed);
        };
        assert_eq!(object.id, RecordId::new("skyrim.esm", 0x20));
        assert_eq!(object.base, RecordId::new("changer.esp", 2));
        assert_eq!(object.owner(), "changer.esp");
        let moved = object.moved.as_ref().unwrap();
        assert_eq!(moved.base, Some(RecordId::new("skyrim.esm", HOUSE)));
        assert_eq!(moved.from.map(|pose| pose.position), Some([0; 3]));
        // The game's base is kept, so that how the game has it can be told.
        let bases: Vec<_> = facts.bases.iter().map(|base| base.id.local_id).collect();
        assert_eq!(bases, [2, HOUSE]);
    }

    #[test]
    fn an_object_of_the_game_that_a_mod_switches_off_is_kept_apart() {
        let mut off = fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None);
        off.flags |= FLAG_INITIALLY_DISABLED;
        let facts = game_and_changer(off);

        assert_eq!(facts.placed, Vec::new());
        let [removed] = facts.removed_game_objects.as_slice() else {
            panic!("expected one object, got {:?}", facts.removed_game_objects);
        };
        assert_eq!(removed.by, "changer.esp");
        assert!(!removed.deleted);
        assert_eq!(removed.game.id, RecordId::new("skyrim.esm", 0x20));
        assert_eq!(removed.game.base, RecordId::new("skyrim.esm", HOUSE));
        assert_eq!(removed.game.position, [0; 3]);
    }

    #[test]
    fn a_large_object_of_the_game_stays_large_when_its_land_came_from_the_cache() {
        // The worldspace lists the game's house as a large reference.
        let mut rnam = Vec::new();
        rnam.extend(0i16.to_le_bytes());
        rnam.extend(0i16.to_le_bytes());
        rnam.extend(1u32.to_le_bytes());
        rnam.extend(0x20u32.to_le_bytes());
        rnam.extend([0; 4]);
        let world = RecordSpec::new(*b"WRLD", 0x3C)
            .with(*b"EDID", fixture::zstring("Land"))
            .with(*b"RNAM", rnam);
        let game = fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&house())),
                fixture::worldspace(
                    &world,
                    &[(
                        RecordSpec::new(*b"CELL", 0x11),
                        vec![fixture::reference(0x20, HOUSE, [0.0; 3], [0.0; 3], None)],
                    )],
                ),
            ],
        );
        let a_mod = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(
                &RecordSpec::new(*b"WRLD", 0x3C),
                &[(
                    RecordSpec::new(*b"CELL", 0x11),
                    vec![fixture::reference(0x20, HOUSE, [900.0; 3], [0.0; 3], None)],
                )],
            )],
        );
        // With the land cached, the game's plugin is read for its base
        // objects only; a fresh scan reads its worldspaces too. Either
        // way the moved house is large.
        let bases_only: Vec<Signature> = wanted_base_types().collect();
        let only_bases = plugin::read_request(
            &mut Cursor::new(&game),
            &Request {
                flat: &bases_only,
                nested: &[],
                nested_records: &[],
                nested_overrides: &[],
            },
        )
        .unwrap();
        for first_reading in [only_bases, read(&game)] {
            let mut collector = Collector::default();
            collector.add("Skyrim.esm", &first_reading);
            collector.add("Mover.esp", &read(&a_mod));
            collector.add_game_versions("Skyrim.esm", &read(&game));
            let facts = collector.finish();
            let [object] = facts.placed.as_slice() else {
                panic!("expected one object, got {:?}", facts.placed);
            };
            assert!(object.large);
        }
    }

    #[test]
    fn a_full_turn_is_no_turn() {
        let object = |rotation| PlacedObject {
            id: RecordId::new("skyrim.esm", 1),
            plugin: "Skyrim.esm".to_owned(),
            base: RecordId::new("skyrim.esm", HOUSE),
            place: Place::Interior {
                cell: RecordId::new("skyrim.esm", 0x10),
            },
            position: [0; 3],
            rotation,
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        assert!(!moves(&object([0, 0, 10]), &object([0, 0, 6280])));
        assert!(moves(&object([0, 0, 0]), &object([0, 0, 3141])));
    }

    #[test]
    fn large_references_are_read_from_their_list() {
        let mut data = Vec::new();
        data.extend(3i16.to_le_bytes());
        data.extend((-2i16).to_le_bytes());
        data.extend(2u32.to_le_bytes());
        for form_id in [0x0100_0810u32, 0x0100_0811] {
            data.extend(form_id.to_le_bytes());
            data.extend([0; 4]);
        }
        assert_eq!(large_references(&data), [0x0100_0810, 0x0100_0811]);
        assert_eq!(large_references(&[1, 2]), Vec::<u32>::new());
    }

    #[test]
    fn markers_triggers_effects_and_plants_are_not_solid() {
        let with_model = |model: Option<&str>| {
            let mut record = Record {
                signature: *b"STAT",
                form_id: 1,
                flags: 0,
                subrecords: Vec::new(),
                groups: Vec::new(),
            };
            if let Some(model) = model {
                record.subrecords.push(plugin::Subrecord {
                    signature: *b"MODL",
                    data: fixture::zstring(model),
                });
            }
            is_solid(&record)
        };
        assert!(with_model(Some(r"Architecture\Whiterun\WRHouse01.nif")));
        assert!(with_model(Some("Landscape/Trees/TreeAspen01.nif")));
        assert!(!with_model(None));
        assert!(!with_model(Some(r"Markers\Marker_DragonLanding.nif")));
        assert!(!with_model(Some(r"Furniture\SmelterMarker.nif")));
        assert!(!with_model(Some(r"Effects\FXfireWithEmbers01.nif")));
        assert!(!with_model(Some(r"CreationClub\Effects\Fishing.nif")));
        assert!(!with_model(Some(r"Landscape\Plants\Thicket01.nif")));
    }

    #[test]
    fn a_reference_without_position_or_with_nonsense_is_skipped() {
        let record = Record {
            signature: *b"REFR",
            form_id: 0x0100_0001,
            flags: 0,
            subrecords: Vec::new(),
            groups: Vec::new(),
        };
        assert_eq!(
            placed("A.esp", &[], &record, RecordId::new("a.esp", 1)),
            None
        );
        assert_eq!(whole(f32::NAN), None);
        assert_eq!(whole(1.0e9), None);
        assert_eq!(whole(-2.5), Some(-3));
    }

    proptest! {
        #[test]
        fn never_panics_on_arbitrary_fields(
            name in proptest::collection::vec(any::<u8>(), 0..8),
            data in proptest::collection::vec(any::<u8>(), 0..32),
            scale in proptest::collection::vec(any::<u8>(), 0..6),
            obnd in proptest::collection::vec(any::<u8>(), 0..14),
        ) {
            let subrecord = |signature: Signature, data: Vec<u8>| {
                mallet_formats_bethesda::plugin::Subrecord { signature, data }
            };
            let record = Record {
                signature: *b"REFR",
                form_id: 0x0100_0001,
                flags: 0,
                subrecords: vec![
                    subrecord(*b"NAME", name),
                    subrecord(*b"DATA", data),
                    subrecord(*b"XSCL", scale),
                ],
                groups: Vec::new(),
            };
            let _ = placed("A.esp", &[], &record, RecordId::new("a.esp", 1));
            let _ = bounds(&obnd);
            let _ = large_references(&obnd);
        }
    }
}
