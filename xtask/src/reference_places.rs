//! `cargo xtask reference-places`: a local safety net for the 3D views.
//!
//! Reads the Skyrim Special Edition setup of the machine it runs on, as a
//! place up close reads it, at a few reference places, and sums up what
//! would be drawn there. The first run keeps the summary as the baseline;
//! later runs print what changed against it. Real data never goes into the
//! repository: everything is kept under `%LOCALAPPDATA%\mod-mallet\dev\`.
//! See `docs/src/contributing/reference-places.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use mallet_core::facts::RecordId;
use mallet_core::grid::cell_of;
use mallet_formats_bethesda::plugin;
use mallet_game_bethesda::Game;
use mallet_game_bethesda::area::{AreaObject, AreaReader, is_reduced_model};
use serde::{Deserialize, Serialize};

/// How far around a place is read, in game units in each direction: one
/// and a half cells, as the views read a place the camera is close to.
const RADIUS: f32 = 1.5 * CELL;

/// One cell's side, in game units.
const CELL: f32 = 4096.0;

/// How close two objects with the same model stand to count as one spot,
/// in game units along each axis.
const SAME_SPOT: f32 = 16.0;

/// How many entries of a list are printed before the rest is counted.
const SHOWN: usize = 12;

/// A place looked at: its name, the world asked for and the point.
struct Reference {
    name: &'static str,
    world: &'static str,
    centre: [f32; 2],
}

/// The reference places: where regressions of the 3D views showed on a
/// real setup. The points are where the game's own plugins put them.
const PLACES: [Reference; 7] = [
    Reference {
        name: "Windhelm, Candlehearth Hall",
        world: "Tamriel",
        centre: [134_700.0, 37_000.0],
    },
    Reference {
        name: "Whiterun, Breezehome",
        world: "Tamriel",
        centre: [21_950.0, -8_150.0],
    },
    Reference {
        name: "Whiterun, stables and gate",
        world: "Tamriel",
        centre: [19_100.0, -9_050.0],
    },
    Reference {
        name: "Heljarchen and Nightgate Inn",
        world: "Tamriel",
        centre: [74_000.0, 46_800.0],
    },
    Reference {
        name: "Heljarchen Hall",
        world: "Tamriel",
        centre: [31_440.0, 38_620.0],
    },
    Reference {
        name: "Sky Haven Temple",
        world: "KarthspireRedoubtWorld",
        centre: [130_400.0, -2_040.0],
    },
    Reference {
        name: "Honningbrew Meadery",
        world: "Tamriel",
        centre: [30_930.0, -17_710.0],
    },
];

/// What would be drawn at one place.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Summary {
    name: String,
    /// Objects with a model drawn there.
    objects: usize,
    /// How many of them stand in each worldspace, by editor ID.
    by_world: BTreeMap<String, usize>,
    /// How many of them each plugin's version is, by plugin.
    by_plugin: BTreeMap<String, usize>,
    /// Objects drawn with a reduced model of the level of detail, each as
    /// `model (plugin, world)`. Up close there should be none where a city
    /// stands.
    reduced: Vec<String>,
    /// Spots where two or more objects with the same model stand, each as
    /// `model @ x y z: worlds`.
    duplicates: Vec<String>,
    /// Spots of [`Summary::duplicates`] whose objects lie in different
    /// worldspaces: a city drawn twice.
    across_worlds: usize,
    /// Blocks of the game's level of detail that reach into the square,
    /// by level: `objects` and `land` counts. Inside the square they are
    /// cut once the models are there (ADR 0101).
    lod_blocks: BTreeMap<String, usize>,
    /// Objects there that the user's decisions move, as `plugin:id`.
    moved: Vec<String>,
    /// Outside cells with land read for the fine ground.
    land_cells: usize,
}

/// Runs the command: sums up every reference place and compares the
/// summaries with the baseline. With `accept`, the summaries become the
/// new baseline. Fails if the setup cannot be found, or if a summary
/// differs from the baseline and `accept` is not given.
pub(crate) fn run(game_dir: Option<PathBuf>, accept: bool) -> Result<()> {
    let game = Game::default();
    let game_dir = match game_dir {
        Some(dir) => dir,
        None => {
            mallet_game_bethesda::locate::game_dir(game)
                .context("Skyrim Special Edition was not found; pass --game-dir")?
                .0
        }
    };
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir.clone()),
        ..mallet_engine::ScanOptions::default()
    };
    let moved = decided_moves();
    let mut reader = AreaReader::open(game, &game_dir, None);
    let mut names = WorldNames::default();
    let mut summaries = Vec::new();
    for place in &PLACES {
        let started = std::time::Instant::now();
        let summary = summarize(place, &mut reader, &mut names, &options, &moved);
        println!(
            "{}: {} objects ({} s)",
            place.name,
            summary.objects,
            started.elapsed().as_secs()
        );
        summaries.push(summary);
    }
    let folder = dev_folder()?;
    std::fs::create_dir_all(&folder)
        .with_context(|| format!("{} could not be made", folder.display()))?;
    let last = folder.join("reference-places-last.json");
    write(&last, &summaries)?;
    let report = folder.join("reference-places-last.txt");
    std::fs::write(&report, text(&summaries))
        .with_context(|| format!("{} could not be written", report.display()))?;
    println!("\nSummary: {}", report.display());

    let baseline = folder.join("reference-places-baseline.json");
    let before: Option<Vec<Summary>> = std::fs::read_to_string(&baseline)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    match before {
        None => {
            write(&baseline, &summaries)?;
            println!("No baseline yet; this run is kept as the baseline.");
            Ok(())
        }
        Some(_) if accept => {
            write(&baseline, &summaries)?;
            println!("This run is kept as the new baseline.");
            Ok(())
        }
        Some(before) => {
            let changes = compare(&before, &summaries);
            if changes.is_empty() {
                println!("Same as the baseline.");
                return Ok(());
            }
            println!("\nChanged against the baseline ({}):", baseline.display());
            for line in &changes {
                println!("{line}");
            }
            anyhow::bail!(
                "the reference places differ from the baseline; if every change is intended, run `cargo xtask reference-places --accept`"
            )
        }
    }
}

/// Where the summaries are kept: `mod-mallet\dev` in the local application
/// data, outside every repository.
fn dev_folder() -> Result<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .context("no folder for local application data is known")?;
    Ok(local.join("mod-mallet").join("dev"))
}

fn write(path: &Path, summaries: &[Summary]) -> Result<()> {
    let text = serde_json::to_string_pretty(summaries)?;
    std::fs::write(path, text).with_context(|| format!("{} could not be written", path.display()))
}

/// What would be drawn at `place`.
fn summarize(
    place: &Reference,
    reader: &mut AreaReader,
    names: &mut WorldNames,
    options: &mallet_engine::ScanOptions,
    moved: &BTreeSet<String>,
) -> Summary {
    let placed = reader.objects(place.world, place.centre, RADIUS);
    let land_cells = reader.land(place.world, place.centre, RADIUS).len();
    // As the engine sends them: only objects whose base has a model.
    let drawn: Vec<(AreaObject, String)> = placed
        .into_iter()
        .filter_map(|object| {
            let model = reader.base(&object.base)?.model.clone();
            Some((object, model))
        })
        .collect();
    let mut summary = Summary {
        name: place.name.to_owned(),
        objects: drawn.len(),
        land_cells,
        ..Summary::default()
    };
    let mut world_of: HashMap<RecordId, String> = HashMap::new();
    for (object, model) in &drawn {
        let world = match &object.world {
            Some(id) => world_of
                .entry(id.clone())
                .or_insert_with(|| names.name(reader, id))
                .clone(),
            None => String::new(),
        };
        *summary.by_world.entry(world.clone()).or_default() += 1;
        *summary.by_plugin.entry(object.plugin.clone()).or_default() += 1;
        if is_reduced_model(model) {
            summary
                .reduced
                .push(format!("{model} ({}, {world})", object.plugin));
        }
        let key = format!("{}:{:X}", object.id.plugin, object.id.local_id);
        if moved.contains(&key) {
            summary.moved.push(key);
        }
    }
    summary.reduced.sort();
    summary.moved.sort();
    let (duplicates, across) = duplicates(&drawn, &world_of);
    summary.duplicates = duplicates;
    summary.across_worlds = across;
    summary.lod_blocks = lod_blocks(options, place);
    summary
}

/// The spots where objects with the same model stand, and how many of
/// them lie in more than one worldspace.
fn duplicates(
    drawn: &[(AreaObject, String)],
    world_of: &HashMap<RecordId, String>,
) -> (Vec<String>, usize) {
    let mut by_model: BTreeMap<&str, Vec<&AreaObject>> = BTreeMap::new();
    for (object, model) in drawn {
        by_model.entry(model.as_str()).or_default().push(object);
    }
    let mut spots = Vec::new();
    let mut across = 0;
    for (model, objects) in by_model {
        let mut taken = vec![false; objects.len()];
        for (index, object) in objects.iter().enumerate() {
            if taken.get(index).copied().unwrap_or(true) {
                continue;
            }
            let same: Vec<usize> = objects
                .iter()
                .enumerate()
                .filter(|(_, other)| {
                    other
                        .position
                        .iter()
                        .zip(object.position)
                        .all(|(a, b)| (a - b).abs() <= SAME_SPOT)
                })
                .map(|(other, _)| other)
                .collect();
            if same.len() < 2 {
                continue;
            }
            let mut worlds = BTreeSet::new();
            for &other in &same {
                if let Some(flag) = taken.get_mut(other) {
                    *flag = true;
                }
                let world = objects
                    .get(other)
                    .and_then(|object| object.world.as_ref())
                    .and_then(|world| world_of.get(world))
                    .cloned()
                    .unwrap_or_default();
                worlds.insert(world);
            }
            if worlds.len() > 1 {
                across += 1;
            }
            let [x, y, z] = object.position;
            spots.push(format!(
                "{model} @ {x:.0} {y:.0} {z:.0}: {} objects in {}",
                same.len(),
                worlds.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    spots.sort();
    (spots, across)
}

/// The blocks of level of detail of the place's world that reach into the
/// square read, counted by level and by what they hold.
fn lod_blocks(options: &mallet_engine::ScanOptions, place: &Reference) -> BTreeMap<String, usize> {
    let [x, y] = place.centre;
    let west = i64::from(cell_of(x - RADIUS));
    let east = i64::from(cell_of(x + RADIUS));
    let south = i64::from(cell_of(y - RADIUS));
    let north = i64::from(cell_of(y + RADIUS));
    let mut blocks = BTreeMap::new();
    for tile in mallet_engine::lod_tiles(options, place.world).tiles {
        let size = i64::from(tile.level);
        let (x, y) = (i64::from(tile.x), i64::from(tile.y));
        let reaches = x <= east && x + size > west && y <= north && y + size > south;
        if !reaches {
            continue;
        }
        if tile.objects {
            *blocks
                .entry(format!("{:02} objects", tile.level))
                .or_default() += 1;
        }
        if tile.terrain {
            *blocks.entry(format!("{:02} land", tile.level)).or_default() += 1;
        }
    }
    blocks
}

/// The objects the user's decisions move (ADR 0060), as `plugin:id` with
/// the number in hexadecimal: every `move:` decision of a patch that is
/// switched on, not unticked. Empty if there are no settings.
fn decided_moves() -> BTreeSet<String> {
    let Some(path) = mallet_engine::default_settings_path() else {
        return BTreeSet::new();
    };
    let Ok(settings) = mallet_engine::load_settings(&path) else {
        return BTreeSet::new();
    };
    let Some(book) = settings.patch_book else {
        return BTreeSet::new();
    };
    book.patches
        .iter()
        .filter(|patch| !patch.off)
        .flat_map(|patch| {
            patch
                .decisions
                .iter()
                .filter(|(key, value)| value.is_some() && !patch.unticked.contains(key))
                .filter_map(|(key, _)| {
                    let (plugin, id) = key.strip_prefix("move:")?.rsplit_once('|')?;
                    let id: u32 = id.parse().ok()?;
                    Some(format!("{}:{id:X}", plugin.to_lowercase()))
                })
        })
        .collect()
}

/// The editor IDs of worldspaces, read from the plugin that defines each.
#[derive(Default)]
struct WorldNames {
    known: HashMap<RecordId, String>,
}

impl WorldNames {
    /// The editor ID of the worldspace `id`, or `plugin:id` if it cannot
    /// be read.
    fn name(&mut self, reader: &AreaReader, id: &RecordId) -> String {
        if let Some(name) = self.known.get(id) {
            return name.clone();
        }
        let fallback = format!("{}:{:X}", id.plugin, id.local_id);
        let name = reader
            .without_own()
            .into_iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&id.plugin))
            .and_then(|(_, path)| world_editor_id(&path, id.local_id))
            .unwrap_or(fallback);
        self.known.insert(id.clone(), name.clone());
        name
    }
}

/// The editor ID of the worldspace numbered `local_id` that the plugin at
/// `path` defines itself.
fn world_editor_id(path: &Path, local_id: u32) -> Option<String> {
    let file = File::open(path).ok()?;
    let read = plugin::read(&mut BufReader::new(file), &[*b"WRLD"]).ok()?;
    let own = u32::try_from(read.header.masters.len()).ok()?;
    read.records
        .iter()
        .filter(|record| &record.signature == b"WRLD")
        .find(|record| record.form_id & 0x00FF_FFFF == local_id && record.form_id >> 24 == own)
        .and_then(|record| record.first(b"EDID"))
        .map(|field| {
            String::from_utf8_lossy(field)
                .trim_end_matches('\0')
                .to_owned()
        })
}

/// The summaries as text, one block per place.
fn text(summaries: &[Summary]) -> String {
    let mut out: Vec<String> = Vec::new();
    for summary in summaries {
        out.push(format!("## {}", summary.name));
        out.push(format!(
            "objects {}, land cells {}",
            summary.objects, summary.land_cells
        ));
        out.push(format!("by world: {}", counts(&summary.by_world)));
        out.push(format!("by plugin: {}", counts(&summary.by_plugin)));
        out.push(format!(
            "level of detail reaching in: {}",
            counts(&summary.lod_blocks)
        ));
        list(&mut out, "reduced models drawn", &summary.reduced);
        out.push(format!(
            "same model at the same spot: {} spots, {} across worlds",
            summary.duplicates.len(),
            summary.across_worlds
        ));
        out.extend(
            summary
                .duplicates
                .iter()
                .take(SHOWN)
                .map(|line| format!("  {line}")),
        );
        list(&mut out, "moved by decisions", &summary.moved);
        out.push(String::new());
    }
    out.join("\n")
}

fn counts(counts: &BTreeMap<String, usize>) -> String {
    if counts.is_empty() {
        return "none".to_owned();
    }
    let mut sorted: Vec<(&String, &usize)> = counts.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let shown: Vec<String> = sorted
        .iter()
        .take(SHOWN)
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    let rest: usize = sorted.iter().skip(SHOWN).map(|(_, count)| **count).sum();
    if rest == 0 {
        shown.join(", ")
    } else {
        format!(
            "{}, {} more in {} others",
            shown.join(", "),
            rest,
            sorted.len() - SHOWN
        )
    }
}

fn list(out: &mut Vec<String>, title: &str, items: &[String]) {
    out.push(format!("{title}: {}", items.len()));
    out.extend(items.iter().take(SHOWN).map(|item| format!("  {item}")));
    if items.len() > SHOWN {
        out.push(format!("  … {} more", items.len() - SHOWN));
    }
}

/// What changed from `before` to `now`, one line each; empty if nothing.
fn compare(before: &[Summary], now: &[Summary]) -> Vec<String> {
    let mut lines = Vec::new();
    for summary in now {
        let Some(old) = before.iter().find(|old| old.name == summary.name) else {
            lines.push(format!("{}: new place", summary.name));
            continue;
        };
        let mut changes = Vec::new();
        number(&mut changes, "objects", old.objects, summary.objects);
        number(
            &mut changes,
            "land cells",
            old.land_cells,
            summary.land_cells,
        );
        number(
            &mut changes,
            "same-spot duplicates across worlds",
            old.across_worlds,
            summary.across_worlds,
        );
        map(&mut changes, "world", &old.by_world, &summary.by_world);
        map(&mut changes, "plugin", &old.by_plugin, &summary.by_plugin);
        map(
            &mut changes,
            "level of detail",
            &old.lod_blocks,
            &summary.lod_blocks,
        );
        items(
            &mut changes,
            "reduced model",
            &old.reduced,
            &summary.reduced,
        );
        items(
            &mut changes,
            "duplicate",
            &old.duplicates,
            &summary.duplicates,
        );
        items(&mut changes, "moved", &old.moved, &summary.moved);
        if !changes.is_empty() {
            lines.push(format!("{}:", summary.name));
            lines.extend(changes.into_iter().map(|change| format!("  {change}")));
        }
    }
    for old in before {
        if !now.iter().any(|summary| summary.name == old.name) {
            lines.push(format!("{}: no longer looked at", old.name));
        }
    }
    lines
}

fn number(changes: &mut Vec<String>, what: &str, old: usize, new: usize) {
    if old != new {
        changes.push(format!("{what}: {old} -> {new}"));
    }
}

fn map(
    changes: &mut Vec<String>,
    what: &str,
    old: &BTreeMap<String, usize>,
    new: &BTreeMap<String, usize>,
) {
    let keys: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for key in keys {
        let before = old.get(key).copied().unwrap_or(0);
        let after = new.get(key).copied().unwrap_or(0);
        if before != after {
            changes.push(format!("{what} {key}: {before} -> {after}"));
        }
    }
}

fn items(changes: &mut Vec<String>, what: &str, old: &[String], new: &[String]) {
    let old: BTreeSet<&String> = old.iter().collect();
    let new: BTreeSet<&String> = new.iter().collect();
    let gone: Vec<&&String> = old.difference(&new).collect();
    let added: Vec<&&String> = new.difference(&old).collect();
    for item in added.iter().take(SHOWN) {
        changes.push(format!("+ {what}: {item}"));
    }
    if added.len() > SHOWN {
        changes.push(format!("+ {} more of {what}", added.len() - SHOWN));
    }
    for item in gone.iter().take(SHOWN) {
        changes.push(format!("- {what}: {item}"));
    }
    if gone.len() > SHOWN {
        changes.push(format!("- {} more of {what}", gone.len() - SHOWN));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(objects: usize, duplicates: &[&str]) -> Summary {
        Summary {
            name: "Town".to_owned(),
            objects,
            duplicates: duplicates.iter().map(|line| (*line).to_owned()).collect(),
            by_world: BTreeMap::from([("Tamriel".to_owned(), objects)]),
            ..Summary::default()
        }
    }

    #[test]
    fn the_same_summary_shows_no_change() {
        let before = vec![summary(10, &["a"])];
        assert_eq!(compare(&before, &before), Vec::<String>::new());
    }

    #[test]
    fn changes_are_named_one_by_one() {
        let changes = compare(&[summary(10, &["a"])], &[summary(12, &["b"])]);
        assert_eq!(
            changes,
            [
                "Town:",
                "  objects: 10 -> 12",
                "  world Tamriel: 10 -> 12",
                "  + duplicate: b",
                "  - duplicate: a",
            ]
        );
    }
}
