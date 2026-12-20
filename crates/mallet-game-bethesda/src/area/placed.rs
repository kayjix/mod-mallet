//! Where every object of the setup stands, counted by base object and cell
//! (package 6), so that an object can be found by its editor ID and an
//! asset can say where it is used without the places being opened first.
//!
//! Every plugin is read once, streamed: the base objects with a model, then
//! each placed object with its base, its cell and nothing else. Later
//! plugins replace earlier versions of the same object, as in the game. The
//! result keeps only counts, so it stays small next to the plugins.
//!
//! The count differs from what the map draws in two ways: an object that
//! an enable parent switches off is counted (only objects switched off in
//! their own record are left out), and a base whose model is reduced is
//! not. Deleted objects and deleted bases are left out, as on the map.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;

use mallet_core::grid::cell_of;
use mallet_core::placed::{ModelPlaces, ObjectHit, PlaceCount};
use mallet_core::report::SpotLocation;
use mallet_formats_bethesda::plugin::{self, PluginHeader, Record, group_type};

use super::{AreaReader, MODEL_TYPES, is_reduced_model, spelt_name};
use crate::cells::CHILDREN;
use crate::records::{FLAG_DELETED, FLAG_INITIALLY_DISABLED, editor_id, floats, model_path};

/// A record by the plugin that defines it (a number from [`Names`]) and its
/// number there.
type Key = u64;

fn key_of(plugin: u16, local_id: u32) -> Key {
    (u64::from(plugin) << 32) | u64::from(local_id)
}

/// How many places of one object are kept for a hit.
const HIT_PLACES: usize = 8;

/// A cell, by the records that name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Cell {
    Inside(Key),
    Outside { world: Key, x: i32, y: i32 },
}

/// The names of plugins, in lower case, as small numbers.
#[derive(Debug, Default)]
struct Names {
    ids: HashMap<String, u16>,
}

impl Names {
    fn id(&mut self, name: &str) -> u16 {
        let lower = name.to_ascii_lowercase();
        if let Some(id) = self.ids.get(&lower) {
            return *id;
        }
        let id = u16::try_from(self.ids.len()).unwrap_or(u16::MAX);
        self.ids.insert(lower, id);
        id
    }
}

/// What the plugins say about a base object with a model.
#[derive(Debug, Clone)]
struct BaseRecord {
    editor_id: Option<String>,
    name: Option<String>,
    model: String,
    plugin: String,
}

/// A base object that is placed somewhere.
#[derive(Debug, Clone)]
struct Placed {
    editor_id: String,
    name: Option<String>,
    model: String,
    plugin: String,
    count: u32,
    /// The cells it stands in, the ones with most of it first.
    places: Vec<(Cell, u32)>,
}

/// Every base object of the setup that is placed, with where.
#[derive(Debug, Default)]
pub struct PlacedIndex {
    objects: Vec<Placed>,
    /// The objects of each model, by their place in `objects`.
    by_model: HashMap<String, Vec<usize>>,
    /// The editor IDs of cells.
    cells: HashMap<Key, String>,
    /// The internal names of worldspaces.
    worlds: HashMap<Key, String>,
}

/// The keys a plugin's form IDs refer to: its masters, then itself.
struct Table(Vec<u16>);

impl Table {
    fn of(header: &PluginHeader, own: &str, names: &mut Names) -> Self {
        let mut keys: Vec<u16> = header.masters.iter().map(|name| names.id(name)).collect();
        keys.push(names.id(own));
        Self(keys)
    }

    /// The key of `form_id`; `None` for the null form ID.
    fn key(&self, form_id: u32) -> Option<Key> {
        if form_id == 0 {
            return None;
        }
        let index = usize::try_from(form_id >> 24).unwrap_or(usize::MAX);
        let plugin = self.0.get(index).or_else(|| self.0.last())?;
        Some(key_of(*plugin, form_id & 0x00FF_FFFF))
    }
}

impl AreaReader {
    /// The active plugins by name and file, as the 3D views read them.
    pub fn plugin_files(&self) -> Vec<(String, std::path::PathBuf)> {
        self.plugins.clone()
    }

    /// Reads every active plugin for where objects stand: see
    /// [`PlacedIndex::read`].
    pub fn placed_index(&self) -> PlacedIndex {
        PlacedIndex::read(&self.plugins)
    }
}

impl PlacedIndex {
    /// Reads `plugins` (name and file, in load order) for where objects
    /// stand. This reads all placed objects of the setup, which takes a
    /// while; keep the result. Mallet's own plugins of moves are left out.
    pub fn read(plugins: &[(String, std::path::PathBuf)]) -> Self {
        let plugins: Vec<&(String, std::path::PathBuf)> = plugins
            .iter()
            .filter(|(name, _)| !crate::swap::is_moves_plugin(name))
            .collect();
        let mut names = Names::default();
        let bases = read_bases(&plugins, &mut names);
        let mut refs: HashMap<Key, (Key, Cell)> = HashMap::new();
        let mut cells: HashMap<Key, String> = HashMap::new();
        let mut worlds: HashMap<Key, String> = HashMap::new();
        let mut parents: HashMap<Key, Key> = HashMap::new();
        let request = plugin::Request {
            flat: &[],
            nested: &[*b"WRLD", *b"CELL"],
            nested_records: &[*b"WRLD", *b"CELL", *b"REFR"],
            nested_overrides: &[],
        };
        for (name, path) in plugins {
            let Ok(file) = File::open(path) else {
                continue;
            };
            let mut table: Option<Table> = None;
            let _ = plugin::read_request_each(
                &mut BufReader::new(file),
                &request,
                &|_| true,
                &mut |header, record| {
                    let table = table.get_or_insert_with(|| Table::of(header, name, &mut names));
                    match &record.signature {
                        b"REFR" => note_reference(&record, table, &bases, &mut refs),
                        b"CELL" => {
                            if let (Some(key), Some(name)) =
                                (table.key(record.form_id), editor_id(&record))
                            {
                                cells.insert(key, name);
                            }
                        }
                        b"WRLD" => {
                            let Some(key) = table.key(record.form_id) else {
                                return;
                            };
                            if let Some(name) = editor_id(&record) {
                                worlds.insert(key, name);
                            }
                            if let Some(parent) = land_parent(&record, table) {
                                parents.insert(key, parent);
                            }
                        }
                        _ => {}
                    }
                },
            );
        }
        build(&bases, &refs, cells, worlds, &parents)
    }
}

/// The world whose land the world `record` uses, if any.
fn land_parent(record: &Record, table: &Table) -> Option<Key> {
    let flags = u16::from_le_bytes(record.first(b"PNAM")?.get(..2)?.try_into().ok()?);
    let parent = u32::from_le_bytes(record.first(b"WNAM")?.get(..4)?.try_into().ok()?);
    if flags & 0x01 == 0 {
        return None;
    }
    table.key(parent)
}

/// The base objects with a model that can be seen, in the versions the game
/// uses, with their editor IDs. Unlike [`AreaReader::base`], models that
/// stand in for others (reduced ones) are left out.
fn read_bases(
    plugins: &[&(String, std::path::PathBuf)],
    names: &mut Names,
) -> HashMap<Key, BaseRecord> {
    let mut bases: HashMap<Key, BaseRecord> = HashMap::new();
    for (plugin_name, path) in plugins.iter().map(|each| (&each.0, &each.1)) {
        let Ok(file) = File::open(path) else {
            continue;
        };
        let Ok(read) = plugin::read(&mut BufReader::new(file), &MODEL_TYPES) else {
            continue;
        };
        let table = Table::of(&read.header, plugin_name, names);
        for record in &read.records {
            let Some(key) = table.key(record.form_id) else {
                continue;
            };
            if record.flags & FLAG_DELETED != 0 {
                // A deleted base is gone, whatever an earlier plugin gave it.
                bases.remove(&key);
                continue;
            }
            let model = model_path(record).filter(|model| {
                std::path::Path::new(model)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
                    && !model.contains("marker")
                    && !is_reduced_model(model)
            });
            let Some(model) = model else {
                bases.remove(&key);
                continue;
            };
            let known = bases.get(&key);
            let editor_id =
                editor_id(record).or_else(|| known.and_then(|known| known.editor_id.clone()));
            let shown = spelt_name(record, read.header.is_localized)
                .or_else(|| known.and_then(|known| known.name.clone()));
            bases.insert(
                key,
                BaseRecord {
                    editor_id,
                    name: shown,
                    model,
                    plugin: plugin_name.clone(),
                },
            );
        }
    }
    bases
}

/// Notes the placed object `record`, replacing an earlier version of it; an
/// object a plugin deletes or switches off, or whose base has no model to
/// see, is dropped.
fn note_reference(
    record: &Record,
    table: &Table,
    bases: &HashMap<Key, BaseRecord>,
    refs: &mut HashMap<Key, (Key, Cell)>,
) {
    let Some(id) = table.key(record.form_id) else {
        return;
    };
    refs.remove(&id);
    if record.flags & (FLAG_DELETED | FLAG_INITIALLY_DISABLED) != 0 {
        return;
    }
    let base = record
        .first(b"NAME")
        .and_then(|field| field.get(..4))
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .and_then(|form_id| table.key(form_id))
        .filter(|base| bases.contains_key(base));
    let at = record
        .first(b"DATA")
        .and_then(|field| field.get(..8))
        .map(floats)
        .and_then(|position| match position.as_slice() {
            [x, y] if x.is_finite() && y.is_finite() => Some((*x, *y)),
            _ => None,
        });
    let (Some(base), Some((x, y))) = (base, at) else {
        return;
    };
    let outside = record
        .groups
        .iter()
        .find(|group| group.group_type == group_type::WORLD_CHILDREN)
        .and_then(|group| table.key(group.label));
    let inside = record
        .groups
        .iter()
        .find(|group| CHILDREN.contains(&group.group_type))
        .and_then(|group| table.key(group.label));
    let cell = match (outside, inside) {
        (Some(world), _) => Cell::Outside {
            world,
            x: cell_of(x),
            y: cell_of(y),
        },
        (None, Some(cell)) => Cell::Inside(cell),
        (None, None) => return,
    };
    refs.insert(id, (base, cell));
}

/// The index of what `refs` place, with the cells and worlds named.
fn build(
    bases: &HashMap<Key, BaseRecord>,
    refs: &HashMap<Key, (Key, Cell)>,
    cells: HashMap<Key, String>,
    worlds: HashMap<Key, String>,
    parents: &HashMap<Key, Key>,
) -> PlacedIndex {
    // A city stands on the land of its host: its cells are the host's.
    let host = |world: Key| {
        let mut at = world;
        for _ in 0..4 {
            match parents.get(&at) {
                Some(parent) => at = *parent,
                None => break,
            }
        }
        at
    };
    let mut counts: HashMap<(Key, Cell), u32> = HashMap::new();
    for (base, cell) in refs.values() {
        let cell = match *cell {
            Cell::Outside { world, x, y } => {
                let world = host(world);
                if !worlds.contains_key(&world) {
                    continue;
                }
                Cell::Outside { world, x, y }
            }
            Cell::Inside(key) => {
                if !cells.contains_key(&key) {
                    continue;
                }
                Cell::Inside(key)
            }
        };
        *counts.entry((*base, cell)).or_default() += 1;
    }
    let mut by_base: HashMap<Key, Vec<(Cell, u32)>> = HashMap::new();
    for ((base, cell), count) in counts {
        by_base.entry(base).or_default().push((cell, count));
    }
    let mut objects: Vec<Placed> = Vec::new();
    for (key, mut places) in by_base {
        let Some(record) = bases.get(&key) else {
            continue;
        };
        let Some(editor_id) = record.editor_id.clone() else {
            continue;
        };
        most_first(&mut places);
        objects.push(Placed {
            editor_id,
            name: record.name.clone(),
            model: record.model.clone(),
            plugin: record.plugin.clone(),
            count: places.iter().map(|(_, count)| count).sum(),
            places,
        });
    }
    objects.sort_by_key(|object| object.editor_id.to_ascii_lowercase());
    let mut by_model: HashMap<String, Vec<usize>> = HashMap::new();
    for (at, object) in objects.iter().enumerate() {
        by_model.entry(object.model.clone()).or_default().push(at);
    }
    PlacedIndex {
        objects,
        by_model,
        cells,
        worlds,
    }
}

/// Puts the cells with the most objects first; equal counts by the cell.
fn most_first(places: &mut [(Cell, u32)]) {
    places.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
}

impl PlacedIndex {
    /// How many base objects are placed somewhere.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Whether nothing is placed.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    fn location(&self, cell: Cell) -> Option<SpotLocation> {
        match cell {
            Cell::Inside(key) => Some(SpotLocation::Interior {
                cell: self.cells.get(&key)?.clone(),
            }),
            Cell::Outside { world, x, y } => Some(SpotLocation::Exterior {
                world: self.worlds.get(&world)?.clone(),
                x,
                y,
            }),
        }
    }

    fn counts(&self, places: &[(Cell, u32)], limit: usize) -> Vec<PlaceCount> {
        places
            .iter()
            .filter_map(|(cell, count)| {
                Some(PlaceCount {
                    place: self.location(*cell)?,
                    count: *count,
                })
            })
            .take(limit)
            .collect()
    }

    /// The placed objects whose editor ID or name holds every word of
    /// `query` (case does not matter), the best matches first: an exact
    /// name, then one that starts with the word, then the rest by length.
    /// At most `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<ObjectHit> {
        let words: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        if words.iter().map(String::len).sum::<usize>() < 2 {
            return Vec::new();
        }
        let mut found: Vec<(u32, &Placed)> = Vec::new();
        for object in &self.objects {
            let id = object.editor_id.to_lowercase();
            let name = object.name.as_deref().unwrap_or_default().to_lowercase();
            let mut score = 0;
            let mut matches = true;
            for word in &words {
                let word = word.as_str();
                score += if id == word || name == word {
                    0
                } else if id.starts_with(word) || name.starts_with(word) {
                    1
                } else if id.contains(word) || name.contains(word) {
                    2
                } else {
                    matches = false;
                    break;
                };
            }
            if matches {
                found.push((score, object));
            }
        }
        found.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.editor_id.len().cmp(&b.1.editor_id.len()))
                .then_with(|| a.1.editor_id.cmp(&b.1.editor_id))
        });
        found
            .into_iter()
            .take(limit)
            .map(|(_, object)| ObjectHit {
                editor_id: object.editor_id.clone(),
                name: object.name.clone(),
                model: object.model.clone(),
                plugin: object.plugin.clone(),
                count: object.count,
                place_count: u32::try_from(object.places.len()).unwrap_or(u32::MAX),
                places: self.counts(&object.places, HIT_PLACES),
            })
            .collect()
    }

    /// The cells where objects use any of `models` (paths below the data
    /// directory, in any case), the ones with most first, at most `limit`.
    pub fn places_of_models(&self, models: &[String], limit: usize) -> ModelPlaces {
        let mut sums: HashMap<Cell, u32> = HashMap::new();
        for model in models {
            let model = model.replace('\\', "/").to_ascii_lowercase();
            let model = if model.starts_with("meshes/") {
                model
            } else {
                format!("meshes/{model}")
            };
            for at in self.by_model.get(&model).into_iter().flatten() {
                for (cell, count) in self.objects.get(*at).iter().flat_map(|o| &o.places) {
                    *sums.entry(*cell).or_default() += count;
                }
            }
        }
        let mut places: Vec<(Cell, u32)> = sums.into_iter().collect();
        most_first(&mut places);
        let place_count = u32::try_from(places.len()).unwrap_or(u32::MAX);
        ModelPlaces {
            place_count,
            places: self.counts(&places, limit),
        }
    }
}

#[cfg(test)]
mod tests {
    use mallet_formats_bethesda::fixture::{self, RecordSpec};

    use super::*;

    fn base(form_id: u32, editor_id: &str, name: Option<&str>, model: &str) -> Vec<u8> {
        let mut spec = RecordSpec::new(*b"STAT", form_id)
            .with(*b"EDID", fixture::zstring(editor_id))
            .with(*b"MODL", fixture::zstring(model));
        if let Some(name) = name {
            spec = spec.with(*b"FULL", fixture::zstring(name));
        }
        fixture::record(&spec)
    }

    fn world() -> RecordSpec {
        RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"))
    }

    fn cell(form_id: u32) -> RecordSpec {
        RecordSpec::new(*b"CELL", form_id).with(*b"XCLC", fixture::cell_grid(0, 0))
    }

    fn room(form_id: u32, name: &str) -> RecordSpec {
        RecordSpec::new(*b"CELL", form_id).with(*b"EDID", fixture::zstring(name))
    }

    fn at(form_id: u32, base: u32, x: f32, y: f32) -> RecordSpec {
        fixture::reference(form_id, base, [x, y, 0.0], [0.0; 3], None)
    }

    fn game() -> Vec<u8> {
        let bases = [
            base(
                0x901,
                "WRTorchHolder01",
                Some("Torch Holder"),
                "architecture\\whiterun\\holder.nif",
            ),
            base(0x902, "RockCliff03", None, "landscape\\rock03.nif"),
            base(0x903, "NeverPlaced", None, "clutter\\never.nif"),
            base(0x904, "XMarkerHeading", None, "marker_heading.nif"),
        ]
        .concat();
        fixture::plugin_with_raw_groups(
            &[],
            0,
            &[
                fixture::group(*b"STAT", 0, &bases),
                fixture::worldspace(
                    &world(),
                    &[(
                        cell(0x200),
                        vec![
                            at(0x210, 0x902, 100.0, 100.0),
                            at(0x211, 0x902, 200.0, 100.0),
                            at(0x212, 0x902, 4200.0, 100.0),
                            at(0x213, 0x904, 4200.0, 100.0),
                        ],
                    )],
                ),
                fixture::interior_cells(&[(
                    room(0x300, "WhiterunBreezehome"),
                    vec![at(0x310, 0x901, 10.0, 10.0), at(0x311, 0x901, 20.0, 10.0)],
                )]),
            ],
        )
    }

    fn index(plugins: &[(&str, Vec<u8>)]) -> PlacedIndex {
        let (_folder, plugins) = crate::test_support::plugin_files(plugins);
        AreaReader {
            plugins,
            ..AreaReader::default()
        }
        .placed_index()
    }

    #[test]
    fn an_object_is_found_by_its_editor_id_or_its_name_with_where_it_stands() {
        let index = index(&[("Skyrim.esm", game())]);
        let hits = index.search("torchholder", 10);
        assert_eq!(hits.len(), 1);
        let hit = hits.first().unwrap();
        assert_eq!(hit.editor_id, "WRTorchHolder01");
        assert_eq!(hit.count, 2);
        assert_eq!(
            hit.places,
            [PlaceCount {
                place: SpotLocation::Interior {
                    cell: "WhiterunBreezehome".to_owned()
                },
                count: 2
            }]
        );
        // The name players see finds it as well, word by word.
        assert_eq!(index.search("holder torch", 10).len(), 1);
        let rock = index.search("cliff", 10);
        assert_eq!(rock.first().unwrap().count, 3);
        assert_eq!(rock.first().unwrap().place_count, 2);
        // What is placed nowhere, or has no model to see, is not found.
        assert_eq!(index.search("neverplaced", 10).len(), 0);
        assert_eq!(index.search("heading", 10).len(), 0);
        assert_eq!(index.search("r", 10).len(), 0);
    }

    #[test]
    fn the_cells_of_a_model_are_counted_most_first() {
        let index = index(&[("Skyrim.esm", game())]);
        let found = index.places_of_models(&["Meshes\\Landscape\\Rock03.nif".to_owned()], 10);
        assert_eq!(found.place_count, 2);
        assert_eq!(
            found.places,
            [
                PlaceCount {
                    place: SpotLocation::Exterior {
                        world: "Tamriel".to_owned(),
                        x: 0,
                        y: 0
                    },
                    count: 2
                },
                PlaceCount {
                    place: SpotLocation::Exterior {
                        world: "Tamriel".to_owned(),
                        x: 1,
                        y: 0
                    },
                    count: 1
                },
            ]
        );
        // A path without the folder of meshes is the same model.
        let again = index.places_of_models(&["architecture/whiterun/holder.nif".to_owned()], 10);
        assert_eq!(again.place_count, 1);
        let none = index.places_of_models(&["nothing.nif".to_owned()], 10);
        assert_eq!(none.places.len(), 0);
    }

    #[test]
    fn a_later_plugin_replaces_what_an_earlier_one_placed() {
        // A mod deletes one rock and moves another to the next cell.
        let mut deleted = at(0x210, 0x902, 100.0, 100.0);
        deleted.flags = FLAG_DELETED;
        let mod_plugin = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(
                &world(),
                &[(cell(0x200), vec![deleted, at(0x211, 0x902, 8200.0, 100.0)])],
            )],
        );
        let index = index(&[("Skyrim.esm", game()), ("Mod.esp", mod_plugin)]);
        let found = index.places_of_models(&["meshes/landscape/rock03.nif".to_owned()], 10);
        let cells: Vec<(i32, u32)> = found
            .places
            .iter()
            .filter_map(|each| match &each.place {
                SpotLocation::Exterior { x, .. } => Some((*x, each.count)),
                SpotLocation::Interior { .. } => None,
            })
            .collect();
        assert_eq!(cells, [(1, 1), (2, 1)]);
    }

    #[test]
    fn a_setup_without_plugins_has_nothing_placed() {
        let index = index(&[("Empty.esp", fixture::plugin(&[], 0, &[]))]);
        assert_eq!(index.len(), 0);
        assert_eq!(index.len(), 0);
        assert_eq!(index.search("anything", 5).len(), 0);
    }

    #[test]
    fn a_city_on_its_hosts_land_counts_for_the_host() {
        let city = RecordSpec::new(*b"WRLD", 0x50)
            .with(*b"EDID", fixture::zstring("TownWorld"))
            .with(*b"PNAM", 1u16.to_le_bytes().to_vec())
            .with(*b"WNAM", 0x3Cu32.to_le_bytes().to_vec());
        let plugin = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[
                fixture::group(
                    *b"STAT",
                    0,
                    &base(0x901, "TownHouse01", None, "architecture\\house.nif"),
                ),
                fixture::worldspace(&world(), &[(cell(0x200), vec![])]),
                fixture::worldspace(&city, &[(cell(0x300), vec![at(0x310, 0x901, 50.0, 50.0)])]),
            ],
        );
        let found = index(&[("Skyrim.esm", plugin)]).search("townhouse", 5);
        assert_eq!(
            found.first().unwrap().places.first().unwrap().place,
            SpotLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 0,
                y: 0
            }
        );
    }

    proptest::proptest! {
        #[test]
        fn a_reference_with_any_fields_never_panics(
            name in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..8),
            data in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..40),
            flags in proptest::prelude::any::<u32>(),
            form_id in proptest::prelude::any::<u32>(),
        ) {
            let record = Record {
                signature: *b"REFR",
                form_id,
                flags,
                subrecords: vec![
                    plugin::Subrecord { signature: *b"NAME", data: name },
                    plugin::Subrecord { signature: *b"DATA", data },
                ],
                groups: Vec::new(),
            };
            let table = Table(vec![0, 1]);
            let mut refs = HashMap::new();
            note_reference(&record, &table, &HashMap::new(), &mut refs);
            proptest::prop_assert!(refs.is_empty());
        }
    }

    #[test]
    fn a_plugin_that_is_not_one_is_skipped() {
        let index = index(&[("Broken.esp", vec![1, 2, 3, 4])]);
        assert_eq!(index.len(), 0);
    }
}
