//! Measurements for "Mallet your world" (concept v2, section 8, "Messungen
//! zuerst"), read only: how long detecting problems in a cell takes and what
//! it is made of, whether the readers can be shared between threads, how much
//! memory a cell, a tile and the shared caches take, whether reading plugins
//! in the scan can run in parallel, and how many cells have a navigation
//! mesh. The numbers and how they were taken are in
//! `docs/src/features/paths.md` ("Measurements for the world-wide cleanup").
//!
//! Nothing is written into the game, a mod or a mod manager. The scan test
//! works on a copy of the cache (`PROBE_CACHE`, a file you copied), never on
//! the app's own. The options are the app's settings, read only.
//!
//! Run each part alone, in release mode, on a quiet machine (the timings of
//! one part are spoilt by anything heavy running beside it):
//!
//! ```text
//! cargo test -p mallet-engine --release --test world_probe <part> -- --ignored --nocapture --exact <part>
//! ```
//!
//! The parts: `census_of_cells` (how many cells have a navmesh, which a mod
//! touches), `shareable` (Send and Sync of the types), `cells` (detection per
//! cell, phase by phase, one thread), `tiles` (tile size, readers per
//! thread, a region by tile size and thread count), `scaling` (what limits
//! the threads: arithmetic, allocation, plugin passes, readers, compute),
//! `batch` (one big read against many small), `engine` (one read for the
//! world, then tiles in parallel from memory: the design the numbers
//! recommend), `cells_parallel`, `scan_parts` (steps of a scan, plugin
//! reading in parallel), `solids_index` (the in-object test at tile sizes 2,
//! 4, 6 and 8, asked of every solid and asked of the solids near the spot,
//! in one process, interleaved).
//!
//! Added with the protection anchors: `anchors` (how many activators, start
//! points and markers Tamriel has, what reading them costs, which places a
//! run flags and what a cut now leaves alone, `PROBE_MAX`) and
//! `anchors_at_named_places` (Riften Stables and the stacked places).
//!
//! Environment: `PROBE_CACHE` (copy of `cache.sqlite`), `PROBE_THREADS`
//! (comma separated, default `1,2,6,12,24`), `PROBE_GEN=0` leaves the
//! generator out of `cells`, `PROBE_K` (tile edge of `engine`, default 4),
//! `PROBE_ALL=1` (`engine` over every Tamriel cell with a navmesh, not only
//! those a mod touches), `PROBE_SCAN_ROUNDS` (scans of `scan_parts`, 1).
//!
//! `mimalloc` is the global allocator of the two shells (ADR 0125), but not
//! of this test binary: the numbers of this probe are those of the system
//! allocator. To compare the two, add `mimalloc` as a dev-dependency of this
//! crate and these two lines to this file, and remove them again after:
//!
//! ```text
//! #[global_allocator]
//! static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::pedantic,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    missing_docs,
    unreachable_pub,
    dead_code,
    clippy::type_complexity,
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::items_after_statements,
    clippy::manual_let_else
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::BufReader;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use mallet_analysis::navmesh_repair::{self, Region};
use mallet_analysis::reachability;
use mallet_analysis::walkways::{Carried, Hidden, Solids};
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{
    Beyond, GroundCell, NavmeshShape, NearHidden, PlacedDestination,
};
use mallet_core::facts::objects::{Bounds, Place, PlacedObject};
use mallet_formats_bethesda::plugin::{self, Request, group_type};
use mallet_game_bethesda::Game;
use mallet_game_bethesda::area::{AreaObject, AreaReader};
use mallet_game_bethesda::lod_library::LodLibrary;
use mallet_game_bethesda::walkways::Around;

// ---------------------------------------------------------------- helpers

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn timed<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let started = Instant::now();
    let out = work();
    (out, ms(started.elapsed()))
}

fn threads_to_try() -> Vec<usize> {
    std::env::var("PROBE_THREADS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect()
        })
        .unwrap_or_else(|| vec![1, 2, 6, 12, 24])
}

/// Working set, peak working set and private bytes of this process in MB,
/// asked of Windows by a child process (no unsafe code here).
fn memory() -> (f64, f64, f64) {
    let pid = std::process::id();
    let script = format!(
        "$p=Get-Process -Id {pid}; \"$($p.WorkingSet64) $($p.PeakWorkingSet64) $($p.PrivateMemorySize64)\""
    );
    let Ok(out) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
    else {
        return (0.0, 0.0, 0.0);
    };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let numbers: Vec<f64> = text
        .split_whitespace()
        .filter_map(|part| part.parse::<f64>().ok())
        .map(|bytes| bytes / 1_048_576.0)
        .collect();
    (
        numbers.first().copied().unwrap_or(0.0),
        numbers.get(1).copied().unwrap_or(0.0),
        numbers.get(2).copied().unwrap_or(0.0),
    )
}

fn stats(values: &mut [f64]) -> String {
    if values.is_empty() {
        return "-".to_owned();
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = values.len();
    let mean = values.iter().sum::<f64>() / n as f64;
    format!(
        "mean {mean:.1} median {:.1} p90 {:.1} max {:.1} (n={n})",
        values[n / 2],
        values[(n * 9 / 10).min(n - 1)],
        values[n - 1]
    )
}

struct Setup {
    game: Game,
    game_dir: PathBuf,
    plugins: Vec<(String, PathBuf)>,
    options: mallet_engine::ScanOptions,
}

fn setup() -> Setup {
    let game = Game::default();
    // The settings of the app (read only), so that the options are the app's.
    let mut options = mallet_engine::default_settings_path()
        .and_then(|path| mallet_engine::load_settings(&path).ok())
        .map(|settings| settings.scan_options())
        .unwrap_or_default();
    let game_dir = options
        .game_dir
        .clone()
        .unwrap_or_else(|| mallet_game_bethesda::locate::game_dir(game).unwrap().0);
    options.game_dir = Some(game_dir.clone());
    let plugins = mallet_game_bethesda::ingest::active_plugin_files_in(
        game,
        &game_dir,
        options.local_dir.as_deref(),
        &mallet_game_bethesda::ingest::VirtualData::default(),
    );
    Setup {
        game,
        game_dir,
        plugins,
        options,
    }
}

fn cache_copy() -> PathBuf {
    PathBuf::from(std::env::var("PROBE_CACHE").expect("PROBE_CACHE: a copy of cache.sqlite"))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Spot {
    Out(String, i32, i32),
    In(String),
}

impl Spot {
    fn label(&self) -> String {
        match self {
            Spot::Out(world, x, y) => format!("{world} {x},{y}"),
            Spot::In(cell) => format!("in:{cell}"),
        }
    }
}

// ----------------------------------------------------- 1. census (item 5)

const LAND: u8 = 1;
const NAVM: u8 = 2;
const OBJ: u8 = 4;

#[derive(Default)]
struct Census {
    plugins: usize,
    mods: usize,
    navm_records: usize,
    navm_deleted: usize,
    /// Exterior cells with a navigation mesh, by world, and the plugins that have one.
    navm_ext: BTreeMap<(String, i32, i32), BTreeSet<String>>,
    /// Interior cells with a navigation mesh.
    navm_int: BTreeMap<String, BTreeSet<String>>,
    /// What non-official plugins touch: exterior.
    touched_ext: BTreeMap<(String, i32, i32), u8>,
    touched_int: BTreeMap<String, u8>,
    land_ext: BTreeSet<(String, i32, i32)>,
    /// Placed objects of mods: cell, base, whether the mod placed it new.
    refs: Vec<((String, i32, i32), RecordId, bool)>,
    seconds: f64,
}

fn edid(record: &plugin::Record) -> Option<String> {
    let data = record.first(b"EDID")?;
    let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
    Some(String::from_utf8_lossy(&data[..end]).into_owned())
}

fn key_of(form: u32, masters: &[String], own: &str) -> String {
    let (origin, local) = plugin::resolve_form_id(form, masters, own);
    format!("{}:{local:06x}", origin.to_ascii_lowercase())
}

fn census(setup: &Setup) -> Census {
    let started = Instant::now();
    let mut out = Census {
        plugins: setup.plugins.len(),
        ..Census::default()
    };
    let mut worlds: HashMap<String, String> = HashMap::new();
    for (name, path) in &setup.plugins {
        let official = setup.game.is_official(name);
        if !official {
            out.mods += 1;
        }
        let nested_records: &[plugin::Signature] = if official {
            &[*b"WRLD", *b"CELL", *b"LAND", *b"NAVM"]
        } else {
            &[*b"WRLD", *b"CELL", *b"LAND", *b"NAVM", *b"REFR", *b"ACHR"]
        };
        let request = Request {
            flat: &[],
            nested: &[*b"WRLD", *b"CELL"],
            nested_records,
            nested_overrides: &[],
        };
        let Ok(file) = File::open(path) else { continue };
        let Ok(read) = plugin::read_request_where(&mut BufReader::new(file), &request, &|_| true)
        else {
            continue;
        };
        let masters = &read.header.masters;
        // Cell form key -> (world name, position) for exterior, (None, None) for interior.
        let mut cells: HashMap<String, (Option<String>, Option<(i32, i32)>)> = HashMap::new();
        let world_of =
            |record: &plugin::Record, worlds: &HashMap<String, String>| -> Option<String> {
                let group = record
                    .groups
                    .iter()
                    .find(|group| group.group_type == group_type::WORLD_CHILDREN)?;
                worlds.get(&key_of(group.label, masters, name)).cloned()
            };
        for record in &read.records {
            match &record.signature {
                b"WRLD" => {
                    if let Some(id) = edid(record) {
                        worlds.insert(key_of(record.form_id, masters, name), id);
                    }
                }
                b"CELL" => {
                    let position = record.first(b"XCLC").and_then(|data| {
                        Some((
                            i32::from_le_bytes(data.get(0..4)?.try_into().ok()?),
                            i32::from_le_bytes(data.get(4..8)?.try_into().ok()?),
                        ))
                    });
                    let world = world_of(record, &worlds);
                    cells.insert(key_of(record.form_id, masters, name), (world, position));
                }
                b"LAND" | b"NAVM" | b"REFR" | b"ACHR" => {
                    let signature = record.signature;
                    let deleted = record.flags & 0x20 != 0;
                    let kind = match &signature {
                        b"LAND" => LAND,
                        b"NAVM" => NAVM,
                        _ => OBJ,
                    };
                    if signature == *b"NAVM" {
                        if deleted {
                            out.navm_deleted += 1;
                            continue;
                        }
                        out.navm_records += 1;
                    }
                    if signature == *b"REFR" || signature == *b"ACHR" {
                        // By where it stands; interior by its cell.
                        if let Some(world) = world_of(record, &worlds) {
                            let Some(data) = record.first(b"DATA") else {
                                continue;
                            };
                            let (Some(x), Some(y)) = (
                                data.get(0..4)
                                    .and_then(|b| b.try_into().ok())
                                    .map(f32::from_le_bytes),
                                data.get(4..8)
                                    .and_then(|b| b.try_into().ok())
                                    .map(f32::from_le_bytes),
                            ) else {
                                continue;
                            };
                            if !x.is_finite()
                                || !y.is_finite()
                                || x.abs() > 1.0e7
                                || y.abs() > 1.0e7
                            {
                                continue;
                            }
                            let cell = ((x / 4096.0).floor() as i32, (y / 4096.0).floor() as i32);
                            if let Some(name_field) = record
                                .first(b"NAME")
                                .and_then(|d| d.get(0..4))
                                .and_then(|b| <[u8; 4]>::try_from(b).ok())
                            {
                                let base = u32::from_le_bytes(name_field);
                                let (origin, local) = plugin::resolve_form_id(base, masters, name);
                                let new = (record.form_id >> 24) as usize == masters.len();
                                out.refs.push((
                                    (world.clone(), cell.0, cell.1),
                                    RecordId::new(origin, local),
                                    new,
                                ));
                            }
                            *out.touched_ext.entry((world, cell.0, cell.1)).or_default() |= kind;
                        } else if let Some(group) = record
                            .groups
                            .iter()
                            .find(|group| group.group_type == group_type::CELL_CHILDREN)
                        {
                            *out.touched_int
                                .entry(key_of(group.label, masters, name))
                                .or_default() |= kind;
                        }
                        continue;
                    }
                    let Some(group) = record
                        .groups
                        .iter()
                        .find(|group| group.group_type == group_type::CELL_CHILDREN)
                    else {
                        continue;
                    };
                    let id = key_of(group.label, masters, name);
                    let Some((world, position)) = cells.get(&id) else {
                        continue;
                    };
                    match (world, position) {
                        (Some(world), Some((x, y))) => {
                            let key = (world.clone(), *x, *y);
                            if signature == *b"NAVM" {
                                out.navm_ext
                                    .entry(key.clone())
                                    .or_default()
                                    .insert(name.clone());
                            } else {
                                out.land_ext.insert(key.clone());
                            }
                            if !official {
                                *out.touched_ext.entry(key).or_default() |= kind;
                            }
                        }
                        (None, _) => {
                            if signature == *b"NAVM" {
                                out.navm_int
                                    .entry(id.clone())
                                    .or_default()
                                    .insert(name.clone());
                            }
                            if !official {
                                *out.touched_int.entry(id).or_default() |= kind;
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    out.seconds = started.elapsed().as_secs_f64();
    out
}

fn print_census(census: &Census) {
    println!(
        "CENSUS read {} plugins ({} mods) in {:.1} s",
        census.plugins, census.mods, census.seconds
    );
    println!(
        "NAVM records, every version, not deleted: {} (deleted ones skipped: {})",
        census.navm_records, census.navm_deleted
    );
    let mut by_world: BTreeMap<&str, usize> = BTreeMap::new();
    for (world, _, _) in census.navm_ext.keys() {
        *by_world.entry(world.as_str()).or_default() += 1;
    }
    println!(
        "exterior cells with a navmesh: {} in {} worldspaces",
        census.navm_ext.len(),
        by_world.len()
    );
    let mut worlds: Vec<_> = by_world.iter().collect();
    worlds.sort_by(|a, b| b.1.cmp(a.1));
    for (world, count) in worlds.iter().take(14) {
        let touched = census
            .navm_ext
            .keys()
            .filter(|key| key.0 == **world && census.touched_ext.contains_key(*key))
            .count();
        let navm_mod = census
            .navm_ext
            .iter()
            .filter(|(key, who)| key.0 == **world && who.iter().any(|name| !is_official_name(name)))
            .count();
        println!(
            "  {world}: {count} cells with a navmesh, {touched} touched by a mod (any), {navm_mod} with a mod's own navmesh version"
        );
    }
    println!(
        "interior cells with a navmesh: {} ({} touched by a mod, {} have a mod's navmesh version)",
        census.navm_int.len(),
        census
            .navm_int
            .keys()
            .filter(|key| census.touched_int.contains_key(*key))
            .count(),
        census
            .navm_int
            .values()
            .filter(|who| who.iter().any(|name| !is_official_name(name)))
            .count()
    );
    let tamriel = |key: &&(String, i32, i32)| key.0.eq_ignore_ascii_case("Tamriel");
    let with_navm: Vec<&(String, i32, i32)> = census
        .navm_ext
        .keys()
        .filter(tamriel)
        .filter(|key| census.touched_ext.contains_key(*key))
        .collect();
    let by_kind = |bit: u8| {
        census
            .navm_ext
            .keys()
            .filter(tamriel)
            .filter(|key| {
                census
                    .touched_ext
                    .get(*key)
                    .is_some_and(|kind| kind & bit != 0)
            })
            .count()
    };
    println!(
        "Tamriel: cells with navmesh touched by a mod: {} (by objects {}, by LAND {}, by a navmesh version {})",
        with_navm.len(),
        by_kind(OBJ),
        by_kind(LAND),
        by_kind(NAVM)
    );
    println!(
        "Tamriel: all cells touched by a mod (with or without navmesh): {}",
        census.touched_ext.keys().filter(tamriel).count()
    );
    println!(
        "all worldspaces: cells with navmesh touched by a mod: {}",
        census
            .navm_ext
            .keys()
            .filter(|key| census.touched_ext.contains_key(*key))
            .count()
    );
}

fn is_official_name(name: &str) -> bool {
    Game::default().is_official(name)
}

#[test]
#[ignore = "reads the real setup"]
fn census_of_cells() {
    let setup = setup();
    // Twice: the first fills the file cache of the system.
    let first = census(&setup);
    println!(
        "first pass {:.1} s (file cache cold or warm as it was)",
        first.seconds
    );
    let census = census_run(&setup);
    print_census(&census);
    let _ = print_tiers(&setup, &census);
    let (work, peak, private) = memory();
    println!("memory now: working set {work:.0} MB, peak {peak:.0} MB, private {private:.0} MB");
}

fn census_run(setup: &Setup) -> Census {
    census(setup)
}

// ------------------------------------------------ 2. what can be shared

macro_rules! thread_traits {
    ($($t:ty),* $(,)?) => {{
        let mut rows: Vec<(String, bool, bool)> = Vec::new();
        $({
            trait NoSend { fn is_send(&self) -> bool { false } fn is_sync(&self) -> bool { false } }
            impl<T> NoSend for T {}
            struct W<T>(PhantomData<T>);
            #[allow(dead_code)]
            impl<T: Send> W<T> { fn is_send(&self) -> bool { true } }
            #[allow(dead_code)]
            impl<T: Sync> W<T> { fn is_sync(&self) -> bool { true } }
            let w = W::<$t>(PhantomData);
            rows.push((stringify!($t).to_owned(), w.is_send(), w.is_sync()));
        })*
        rows
    }};
}

#[test]
#[ignore = "prints what can be shared"]
fn shareable() {
    let rows = thread_traits!(
        AreaReader,
        LodLibrary,
        Around,
        AreaObject,
        ModelMesh,
        NavmeshShape,
        NearHidden,
        GroundCell,
        PlacedDestination,
        PlacedObject,
        Solids,
        Hidden<'static>,
        mallet_core::Facts,
        mallet_core::Progress<'static>,
        mallet_core::ScanReport,
        mallet_analysis::Context<'static>,
        mallet_store::Store,
        mallet_engine::ScanOptions,
        std::cell::OnceCell<u8>,
        std::rc::Rc<u8>,
    );
    println!("TYPE | Send | Sync");
    for (name, send, sync) in rows {
        println!("{name} | {send} | {sync}");
    }
}

// ---------------------------------------------- shared model cache

struct Models {
    library: LodLibrary,
    cache: RwLock<HashMap<String, Option<Arc<ModelMesh>>>>,
    cold_ns: AtomicU64,
    cold_n: AtomicUsize,
    hits: AtomicUsize,
}

impl Models {
    fn new(setup: &Setup) -> (Self, f64) {
        let (library, took) = timed(|| {
            LodLibrary::with_prefixes(setup.game, &setup.game_dir, None, &["meshes/".to_owned()])
        });
        (
            Self {
                library,
                cache: RwLock::new(HashMap::new()),
                cold_ns: AtomicU64::new(0),
                cold_n: AtomicUsize::new(0),
                hits: AtomicUsize::new(0),
            },
            took,
        )
    }

    fn get(&self, path: &str) -> Option<Arc<ModelMesh>> {
        if let Some(found) = self.cache.read().unwrap().get(path) {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return found.clone();
        }
        let started = Instant::now();
        let mesh = self
            .library
            .read(path)
            .and_then(|bytes| mallet_game_bethesda::models::model_mesh(&bytes))
            .map(Arc::new);
        self.cold_ns
            .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
        self.cold_n.fetch_add(1, Ordering::Relaxed);
        self.cache
            .write()
            .unwrap()
            .insert(path.to_owned(), mesh.clone());
        mesh
    }

    fn clear(&self) {
        self.cache.write().unwrap().clear();
        self.cold_ns.store(0, Ordering::Relaxed);
        self.cold_n.store(0, Ordering::Relaxed);
        self.hits.store(0, Ordering::Relaxed);
    }

    /// Bytes of the cache: points and triangles, drawn and collision.
    fn bytes(&self) -> (usize, usize, usize) {
        let cache = self.cache.read().unwrap();
        let (mut bytes, mut read, mut with_collision) = (0, 0, 0);
        for mesh in cache.values().flatten() {
            read += 1;
            bytes += mesh.points.len() * 12 + mesh.triangles.len() * 12;
            if let Some(collision) = &mesh.collision {
                with_collision += 1;
                bytes += collision.points.len() * 12 + collision.triangles.len() * 12;
            }
        }
        let _ = read;
        (cache.len(), bytes, with_collision)
    }
}

// ------------------------------------------------------ detection

#[derive(Default, Clone)]
struct Times {
    objects_land: f64,
    navm: f64,
    bases_models: f64,
    solids: f64,
    detect: f64,
    reach: f64,
    generator: f64,
    whole_today: f64,
}

impl Times {
    fn total(&self) -> f64 {
        self.objects_land
            + self.navm
            + self.bases_models
            + self.solids
            + self.detect
            + self.reach
            + self.generator
    }
}

#[derive(Default, Clone)]
struct Outcome {
    label: String,
    times: Times,
    objects: usize,
    solid_objects: usize,
    models: usize,
    shapes: usize,
    triangles: usize,
    buried: usize,
    shallow: usize,
    in_object: usize,
    components: usize,
    closed_components: usize,
    destinations: usize,
    reach_checked: usize,
    est_bytes_read: usize,
    est_bytes_solids: usize,
    has_navmesh: bool,
}

fn placed_object(object: &AreaObject, cell: Option<&RecordId>) -> Option<PlacedObject> {
    let place = match (&object.world, cell) {
        (Some(world), _) => Place::Exterior {
            worldspace: world.clone(),
        },
        (None, Some(cell)) => Place::Interior { cell: cell.clone() },
        (None, None) => return None,
    };
    let whole = |value: f32| value.round() as i32;
    Some(PlacedObject {
        id: object.id.clone(),
        plugin: object.plugin.clone(),
        base: object.base.clone(),
        place,
        position: object.position.map(whole),
        rotation: object.rotation.map(|angle| whole(angle * 1000.0)),
        scale: whole(object.scale * 1000.0),
        persistent: false,
        large: false,
        moved: None,
    })
}

fn land_z(ground: &[GroundCell], x: f64, y: f64) -> Option<f64> {
    let (cx, cy) = ((x / 4096.0).floor() as i32, (y / 4096.0).floor() as i32);
    let cell = ground.iter().find(|cell| cell.x == cx && cell.y == cy)?;
    if cell.heights.len() < 33 * 33 {
        return None;
    }
    let fx = ((x - f64::from(cx) * 4096.0) / 128.0).clamp(0.0, 32.0);
    let fy = ((y - f64::from(cy) * 4096.0) / 128.0).clamp(0.0, 32.0);
    let (ix, iy) = ((fx.floor() as usize).min(31), (fy.floor() as usize).min(31));
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let h = |row: usize, col: usize| f64::from(cell.heights[row * 33 + col]);
    let south = h(iy, ix) * (1.0 - tx) + h(iy, ix + 1) * tx;
    let north = h(iy + 1, ix) * (1.0 - tx) + h(iy + 1, ix + 1) * tx;
    Some(south * (1.0 - ty) + north * ty)
}

/// What to look at: the navigation meshes of the `owned` cells (west,
/// south, east, north, inclusive) judged against the objects of those and
/// `halo` more cells around; or an interior cell.
struct Job<'a> {
    world: Option<&'a str>,
    interior: Option<&'a str>,
    owned: (i32, i32, i32, i32),
    halo: i32,
}

#[derive(Clone)]
struct Loaded {
    out: Outcome,
    t: Times,
    near: NearHidden,
    destinations: Vec<PlacedDestination>,
    prepared: Vec<(
        PlacedObject,
        Option<Arc<ModelMesh>>,
        Option<Bounds>,
        Option<mallet_core::facts::objects::BaseKind>,
        bool,
    )>,
    placed_len: usize,
}

fn detect(
    objects_reader: &mut AreaReader,
    nav_reader: Option<&AreaReader>,
    models: &Models,
    job: &Job<'_>,
    with_generator: bool,
) -> Outcome {
    compute(
        load(objects_reader, nav_reader, models, job),
        job,
        with_generator,
    )
}

/// The reading half: objects, land, navigation meshes, bases and models.
fn load(
    objects_reader: &mut AreaReader,
    nav_reader: Option<&AreaReader>,
    models: &Models,
    job: &Job<'_>,
) -> Loaded {
    let mut out = Outcome::default();
    let mut t = Times::default();
    let (west, south, east, north) = job.owned;

    // 1. The objects and the land of the cells and their halo, one pass.
    let ((placed, cell), took) = timed(|| {
        if let Some(world) = job.world {
            let (w, s, e, n) = (
                west - job.halo,
                south - job.halo,
                east + job.halo,
                north + job.halo,
            );
            let centre = [((w + e + 1) as f32) * 2048.0, ((s + n + 1) as f32) * 2048.0];
            let radius = ((e - w + 1).max(n - s + 1) as f32) * 2048.0 - 1.0;
            let objects = objects_reader.objects(world, centre, radius);
            let _land = objects_reader.land(world, centre, radius);
            (objects, None)
        } else {
            let name = job.interior.unwrap();
            let cell = objects_reader.interior_cell(name);
            (objects_reader.interior(name), cell)
        }
    });
    t.objects_land = took;
    out.objects = placed.len();

    // 2. The navigation meshes (every version), the land and the places
    //    characters walk to, of the owned cells.
    let mut around = Around::default();
    if let Some(world) = job.world {
        let cells = around.worlds.entry(world.to_owned()).or_default();
        for x in west..=east {
            for y in south..=north {
                cells.insert((x, y));
            }
        }
    } else if let Some(cell) = &cell {
        around.interiors.insert(cell.clone());
    }
    let ((near, destinations), took) = timed(|| {
        let reader: &AreaReader = nav_reader.unwrap_or(&*objects_reader);
        reader.navmeshes_with_destinations(&around)
    });
    t.navm = took;
    out.destinations = destinations.len();

    // 3. The bases of the objects and the models of the solid ones.
    let (prepared, took) = timed(|| {
        let mut prepared: Vec<(
            PlacedObject,
            Option<Arc<ModelMesh>>,
            Option<Bounds>,
            Option<_>,
            bool,
        )> = Vec::new();
        for object in &placed {
            let Some(base) = objects_reader.base(&object.base).cloned() else {
                continue;
            };
            let Some(placed) = placed_object(object, cell.as_ref()) else {
                continue;
            };
            let mesh = if base.passable || base.model.is_empty() {
                None
            } else {
                models.get(&base.model)
            };
            prepared.push((placed, mesh, base.bounds, base.kind, base.passable));
        }
        prepared
    });
    t.bases_models = took;
    out.solid_objects = prepared.iter().filter(|p| !p.4).count();
    out.models = prepared
        .iter()
        .filter_map(|p| p.1.as_ref().map(Arc::as_ptr))
        .collect::<BTreeSet<_>>()
        .len();

    Loaded {
        placed_len: placed.len(),
        out,
        t,
        near,
        destinations,
        prepared,
    }
}

/// The computing half: solids, detection, reachability, generator.
fn compute(loaded: Loaded, job: &Job<'_>, with_generator: bool) -> Outcome {
    let Loaded {
        mut out,
        mut t,
        near,
        destinations,
        prepared,
        placed_len,
    } = loaded;
    let (west, south, east, north) = job.owned;
    // 4. The solid surfaces of the objects (collision, moved to where they stand).
    let hidden: Vec<Hidden<'_>> = prepared
        .iter()
        .filter(|p| !p.4)
        .map(|(object, mesh, bounds, kind, _)| Hidden {
            object,
            mesh: mesh.as_deref(),
            bounds: bounds.as_ref(),
            kind: *kind,
        })
        .collect();
    let (solids, took) = timed(|| Solids::of(&hidden));
    t.solids = took;
    out.est_bytes_solids = hidden
        .iter()
        .filter_map(|h| h.mesh.and_then(|m| m.collision.as_ref()))
        .map(|c| c.triangles.len() * 72)
        .sum();

    // 5. Detection: buried, in an object, islands. Only the versions the game uses.
    let used: Vec<usize> = near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, _)| index)
        .collect();
    out.has_navmesh = !used.is_empty();
    out.shapes = used.len();
    let ((flagged, components, closed), took) = timed(|| {
        let mut flagged: Vec<Carried> = Vec::new();
        let mut offsets: Vec<usize> = Vec::new();
        let mut total = 0usize;
        for &index in &used {
            offsets.push(total);
            total += near.navmeshes[index].triangles.len();
        }
        let mut parent: Vec<usize> = (0..total).collect();
        fn find(parent: &mut [usize], mut a: usize) -> usize {
            while parent[a] != a {
                parent[a] = parent[parent[a]];
                a = parent[a];
            }
            a
        }
        let by_id: HashMap<&RecordId, usize> = used
            .iter()
            .enumerate()
            .map(|(slot, &index)| (&near.navmeshes[index].id, slot))
            .collect();
        let mut leaves = vec![false; total];
        for (slot, &index) in used.iter().enumerate() {
            let shape = &near.navmeshes[index];
            let mut triangles: Vec<u32> = Vec::new();
            for (number, corners) in shape.triangles.iter().enumerate() {
                let at = |c: u32| shape.vertices.get(c as usize).copied();
                let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2]))
                else {
                    continue;
                };
                let points = [a, b, c].map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
                let centre = [
                    (points[0][0] + points[1][0] + points[2][0]) / 3.0,
                    (points[0][1] + points[1][1] + points[2][1]) / 3.0,
                    (points[0][2] + points[1][2] + points[2][2]) / 3.0,
                ];
                let mut flag = false;
                if matches!(shape.place, Place::Exterior { .. }) {
                    let below: Vec<Option<f64>> = points
                        .iter()
                        .chain(std::iter::once(&centre))
                        .map(|p| land_z(&near.ground, p[0], p[1]).map(|land| land - p[2]))
                        .collect();
                    if below.iter().all(|d| d.is_some_and(|d| d > 64.0)) {
                        out.buried += 1;
                        flag = true;
                    } else if below.iter().all(|d| d.is_some_and(|d| d > 16.0)) {
                        out.shallow += 1;
                    }
                }
                if !flag
                    && (if UNINDEXED.load(Ordering::Relaxed) {
                        solids.hold_triangle_unindexed(points)
                    } else {
                        solids.hold_triangle(points)
                    })
                {
                    out.in_object += 1;
                    flag = true;
                }
                if flag {
                    triangles.push(number as u32);
                }
                // Islands: join over edges.
                let me = offsets[slot] + number;
                for edge in &shape.edges[number] {
                    match edge {
                        Beyond::Triangle(other) => {
                            let a = find(&mut parent, me);
                            let b = find(&mut parent, offsets[slot] + *other as usize);
                            if offsets[slot] + (*other as usize) < total {
                                parent[a] = b;
                            }
                        }
                        Beyond::Link { navmesh, triangle } => match by_id.get(navmesh) {
                            Some(&other_slot) => {
                                let other = offsets[other_slot] + *triangle as usize;
                                if other < total {
                                    let a = find(&mut parent, me);
                                    let b = find(&mut parent, other);
                                    parent[a] = b;
                                }
                            }
                            None => leaves[me] = true,
                        },
                        Beyond::Nothing => {}
                    }
                }
                if shape.doors.iter().any(|(t, _)| *t as usize == number) {
                    leaves[me] = true;
                }
            }
            if !triangles.is_empty() {
                flagged.push(Carried {
                    hidden: 0,
                    navmesh: index,
                    triangles,
                });
            }
        }
        let mut roots: BTreeMap<usize, bool> = BTreeMap::new();
        for me in 0..total {
            let root = find(&mut parent, me);
            *roots.entry(root).or_default() |= leaves[me];
        }
        let closed = roots.values().filter(|leaves| !**leaves).count();
        (flagged, roots.len(), closed)
    });
    t.detect = took;
    out.components = components;
    out.closed_components = closed;
    out.triangles = used
        .iter()
        .map(|&i| near.navmeshes[i].triangles.len())
        .sum();

    // 6. Reachability: what cutting the flagged triangles (or, with none, three
    //    in the middle of the biggest mesh, so that the graph is built) does to
    //    the ways to the destinations.
    let ((), took) = timed(|| {
        let mut carried = flagged.clone();
        if carried.is_empty()
            && let Some(&index) = used
                .iter()
                .max_by_key(|&&i| near.navmeshes[i].triangles.len())
        {
            let len = near.navmeshes[index].triangles.len() as u32;
            if len > 8 {
                carried.push(Carried {
                    hidden: 0,
                    navmesh: index,
                    triangles: vec![len / 2, len / 2 + 1, len / 2 + 2],
                });
            }
        }
        let before: Vec<NavmeshShape> = near
            .navmeshes
            .iter()
            .filter(|shape| shape.used)
            .cloned()
            .collect();
        let after = reachability::cut(&near.navmeshes, &carried);
        let reach = reachability::reachability(&before, &after, &destinations);
        out.reach_checked = reach.checked;
    });
    t.reach = took;

    // 7. The generator (a whole cell laid anew), only where a check would use it.
    if with_generator
        && let (Some(world), Some(first)) = (job.world, used.first())
        && job.owned.0 == job.owned.2
    {
        let place = near.navmeshes[*first].place.clone();
        let region = Region {
            min: [f64::from(west) * 4096.0, f64::from(south) * 4096.0],
            max: [f64::from(east + 1) * 4096.0, f64::from(north + 1) * 4096.0],
        };
        let _ = world;
        let ((), took) = timed(|| {
            let built = navmesh_repair::relay(&near, &place, &region, &hidden, &[], &destinations);
            std::hint::black_box(&built);
        });
        t.generator = took;
    }

    out.est_bytes_read = near
        .navmeshes
        .iter()
        .map(|s| {
            s.vertices.len() * 12
                + s.triangles.len() * 12
                + s.edges.len() * std::mem::size_of::<[Beyond; 3]>()
                + s.doors.len() * 48
        })
        .sum::<usize>()
        + near
            .ground
            .iter()
            .map(|g| g.heights.len() * 4)
            .sum::<usize>()
        + placed_len * (std::mem::size_of::<AreaObject>() + 64)
        + destinations.len() * (std::mem::size_of::<PlacedDestination>() + 64);
    out.times = t;
    out
}

fn print_header() {
    println!(
        "{:<26} {:>5} {:>5} {:>4} {:>6} {:>3} | {:>4} {:>4} {:>4} {:>3}/{:<3} | {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} | {:>7} {:>7}",
        "place",
        "objs",
        "solid",
        "mdl",
        "tris",
        "msh",
        "bury",
        "shal",
        "inob",
        "isl",
        "clo",
        "rd o+l",
        "rd nav",
        "bs+mdl",
        "solids",
        "detect",
        "reach",
        "gen",
        "SUM",
        "today"
    );
}

fn print_row(o: &Outcome) {
    println!(
        "{:<26} {:>5} {:>5} {:>4} {:>6} {:>3} | {:>4} {:>4} {:>4} {:>3}/{:<3} | {:>7.0} {:>7.0} {:>7.0} {:>7.0} {:>7.0} {:>7.0} {:>7.0} | {:>7.0} {:>7.0}",
        o.label,
        o.objects,
        o.solid_objects,
        o.models,
        o.triangles,
        o.shapes,
        o.buried,
        o.shallow,
        o.in_object,
        o.components,
        o.closed_components,
        o.times.objects_land,
        o.times.navm,
        o.times.bases_models,
        o.times.solids,
        o.times.detect,
        o.times.reach,
        o.times.generator,
        o.times.total(),
        o.times.whole_today
    );
}

fn print_summary(title: &str, rows: &[Outcome]) {
    let rows: Vec<&Outcome> = rows.iter().filter(|o| o.has_navmesh).collect();
    let col = |f: &dyn Fn(&Outcome) -> f64| -> Vec<f64> { rows.iter().map(|o| f(o)).collect() };
    println!("SUMMARY {title}, ms per cell, cells with a navmesh only:");
    println!(
        "  read objects+land (3x3 cells): {}",
        stats(&mut col(&|o| o.times.objects_land))
    );
    println!(
        "  read navmesh versions+LAND+destinations: {}",
        stats(&mut col(&|o| o.times.navm))
    );
    println!(
        "  bases + models (collision) : {}",
        stats(&mut col(&|o| o.times.bases_models))
    );
    println!(
        "  build solids               : {}",
        stats(&mut col(&|o| o.times.solids))
    );
    println!(
        "  detect (buried/in object/islands): {}",
        stats(&mut col(&|o| o.times.detect))
    );
    println!(
        "  reachability               : {}",
        stats(&mut col(&|o| o.times.reach))
    );
    println!(
        "  generator (relay of the cell): {}",
        stats(&mut col(&|o| o.times.generator))
    );
    println!(
        "  sum without generator      : {}",
        stats(&mut col(&|o| o.times.total() - o.times.generator))
    );
}

// ------------------------------------------------------ the cells

fn spots(setup: &Setup, census: &Census) -> Vec<Spot> {
    let mut spots: Vec<Spot> = vec![
        Spot::Out("Tamriel".to_owned(), 42, -23),
        Spot::Out("Tamriel".to_owned(), 8, -3),
    ];
    let report = mallet_engine::last_report(&setup.options, &cache_copy())
        .unwrap()
        .expect("a stored report in the copy of the cache");
    for stack in &report.path_stacks {
        let spot = match &stack.location {
            mallet_core::paths_between::PathLocation::Exterior { world, x, y } => {
                Spot::Out(world.clone(), *x, *y)
            }
            mallet_core::paths_between::PathLocation::Interior { cell } => Spot::In(cell.clone()),
        };
        if !spots.contains(&spot) {
            spots.push(spot);
        }
    }
    println!(
        "stacked places in the stored report: {} ({} listed after de-duplication)",
        report.path_stacks.len(),
        spots.len() - 2
    );
    // Fill up with cells of Tamriel that a mod touches and that have a navmesh,
    // spread evenly over the sorted list, to about 24 places.
    let candidates: Vec<&(String, i32, i32)> = census
        .navm_ext
        .keys()
        .filter(|key| key.0 == "Tamriel" && census.touched_ext.contains_key(*key))
        .collect();
    let want = 24usize.saturating_sub(spots.len()).max(6);
    for index in 0..want {
        let key = candidates[(index * candidates.len() / want + candidates.len() / (2 * want))
            .min(candidates.len() - 1)];
        let spot = Spot::Out(key.0.clone(), key.1, key.2);
        if !spots.contains(&spot) {
            spots.push(spot);
        }
    }
    spots
}

fn job_of(spot: &Spot) -> Job<'_> {
    match spot {
        Spot::Out(world, x, y) => Job {
            world: Some(world),
            interior: None,
            owned: (*x, *y, *x, *y),
            halo: 1,
        },
        Spot::In(cell) => Job {
            world: None,
            interior: Some(cell),
            owned: (0, 0, 0, 0),
            halo: 0,
        },
    }
}

fn open_reader(setup: &Setup) -> AreaReader {
    AreaReader::open(
        setup.game,
        &setup.game_dir,
        setup.options.local_dir.as_deref(),
    )
}

/// Reads what every reader reads once (the base objects of every plugin).
fn warm(reader: &mut AreaReader) {
    let _ = reader.base(&RecordId::new("skyrim.esm", 0x3c));
}

fn path_build_of(setup: &Setup, spot: &Spot) -> f64 {
    let Spot::Out(world, x, y) = spot else {
        return 0.0;
    };
    let (cx, cy) = (x * 4096 + 2048, y * 4096 + 2048);
    let build = mallet_core::path_build::PathBuild {
        location: mallet_core::paths_between::PathLocation::Exterior {
            world: world.clone(),
            x: *x,
            y: *y,
        },
        plugin: String::new(),
        objects: Vec::new(),
        relay: Some(mallet_core::path_build::PathRelay {
            hidden: Vec::new(),
            moves: Vec::new(),
            within: Some([cx - 2048, cy - 2048, cx + 2048, cy + 2048]),
        }),
    };
    timed(|| mallet_engine::path_build(&setup.options, &build)).1
}

#[test]
#[ignore = "reads the real setup"]
fn cells() {
    let setup = setup();
    let census = census(&setup);
    let spots = spots(&setup, &census);
    println!(
        "{} places: {:?}",
        spots.len(),
        spots.iter().map(Spot::label).collect::<Vec<_>>()
    );

    let (mem0, _, priv0) = memory();
    let (mut reader, took) = timed(|| open_reader(&setup));
    println!("AreaReader::open {took:.0} ms");
    let (_, took) = timed(|| warm(&mut reader));
    println!("first base lookup (reads the base objects of every plugin) {took:.0} ms");
    let (_, took) = timed(|| reader.ancestry().clone());
    println!("ancestry (header of every plugin) {took:.0} ms");
    let ((models, library_ms), _) = timed(|| Models::new(&setup));
    println!("LodLibrary::with_prefixes(meshes/) {library_ms:.0} ms");
    let (mem1, _, priv1) = memory();
    println!(
        "memory after reader + library: working set {mem0:.0} -> {mem1:.0} MB, private {priv0:.0} -> {priv1:.0} MB"
    );

    let generator = std::env::var("PROBE_GEN").map_or(true, |v| v != "0");
    // "today": the whole check the app runs now for a cell (reading, models,
    // generator, quality); its own reader is global, so ask once untimed.
    if let Some(first) = spots.iter().find(|s| matches!(s, Spot::Out(..))) {
        let (_, took) = timed(|| path_build_of(&setup, first));
        println!("path_build, first call (opens its own global reader) {took:.0} ms");
    }

    println!("\nPASS 1: model cache cold, plugin files warm in the file cache, one thread");
    print_header();
    let mut rows1: Vec<Outcome> = Vec::new();
    for spot in &spots {
        let mut row = detect(&mut reader, None, &models, &job_of(spot), generator);
        row.label = spot.label();
        row.times.whole_today = path_build_of(&setup, spot);
        print_row(&row);
        rows1.push(row);
    }
    print_summary("pass 1 (cold model cache)", &rows1);
    let (entries, bytes, with_collision) = models.bytes();
    println!(
        "model cache after pass 1: {entries} paths asked, {with_collision} with a collision, {:.1} MB of points and triangles; {} read cold in {:.0} ms ({:.2} ms each), {} hits",
        bytes as f64 / 1_048_576.0,
        models.cold_n.load(Ordering::Relaxed),
        models.cold_ns.load(Ordering::Relaxed) as f64 / 1e6,
        models.cold_ns.load(Ordering::Relaxed) as f64
            / 1e6
            / models.cold_n.load(Ordering::Relaxed).max(1) as f64,
        models.hits.load(Ordering::Relaxed),
    );

    println!("\nPASS 2: model cache warm, one thread");
    print_header();
    let mut rows2: Vec<Outcome> = Vec::new();
    for spot in &spots {
        let mut row = detect(&mut reader, None, &models, &job_of(spot), generator);
        row.label = spot.label();
        print_row(&row);
        rows2.push(row);
    }
    print_summary("pass 2 (warm model cache)", &rows2);
    let bytes_of = |f: &dyn Fn(&Outcome) -> usize| -> Vec<f64> {
        rows2
            .iter()
            .filter(|o| o.has_navmesh)
            .map(|o| f(o) as f64 / 1_048_576.0)
            .collect()
    };
    println!(
        "MEMORY per cell (estimate from sizes, MB): read data {}; solids built from collision {}",
        stats(&mut bytes_of(&|o| o.est_bytes_read)),
        stats(&mut bytes_of(&|o| o.est_bytes_solids))
    );
    let (mem2, peak2, priv2) = memory();
    println!(
        "memory at the end: working set {mem2:.0} MB, peak {peak2:.0} MB, private {priv2:.0} MB"
    );

    // The same cells with the same readers, now one pass over all of them
    // that have to be read from several threads: see `tiles`.
}

// ------------------------------------------------------ tiles, threads

fn run_tiles(
    setup: &Setup,
    readers: &mut [AreaReader],
    nav: &AreaReader,
    models: &Models,
    world: &str,
    tiles: &[(i32, i32)],
    k: i32,
    halo: i32,
    threads: usize,
) -> (f64, f64, Vec<Outcome>) {
    let _ = setup;
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Outcome>> = Mutex::new(Vec::new());
    let started = Instant::now();
    std::thread::scope(|scope| {
        for reader in readers.iter_mut().take(threads) {
            let (next, results) = (&next, &results);
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(x, y)) = tiles.get(index) else {
                        break;
                    };
                    let job = Job {
                        world: Some(world),
                        interior: None,
                        owned: (x, y, x + k - 1, y + k - 1),
                        halo,
                    };
                    let mut out = detect(reader, Some(nav), models, &job, false);
                    out.label = format!("{x},{y}");
                    results.lock().unwrap().push(out);
                }
            });
        }
    });
    let wall = ms(started.elapsed());
    let results = results.into_inner().unwrap();
    let sum: f64 = results.iter().map(|o| o.times.total()).sum();
    (wall, sum, results)
}

fn fill_models_parallel(models: &Models, paths: &[String], threads: usize) -> f64 {
    let next = AtomicUsize::new(0);
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = paths.get(index) else { break };
                    let _ = models.get(path);
                }
            });
        }
    });
    ms(started.elapsed())
}

#[test]
#[ignore = "reads the real setup"]
fn tiles() {
    let setup = setup();
    let threads = threads_to_try();
    let max_threads = threads.iter().copied().max().unwrap_or(1);
    let (mut reader, _) = timed(|| open_reader(&setup));
    warm(&mut reader);
    let (models, _) = Models::new(&setup);

    // --- serial cost of a tile by size: where does the time go as it grows?
    println!(
        "TILE SIZE (serial, one thread, halo 1 cell for objects; models warm after a first pass)"
    );
    print_header();
    for (name, (ax, ay)) in [("Riften", (42, -23)), ("Whiterun", (6, -2))] {
        for k in [1, 2, 4, 6, 8, 12] {
            let (x0, y0) = (ax - k / 2, ay - k / 2);
            let job = Job {
                world: Some("Tamriel"),
                interior: None,
                owned: (x0, y0, x0 + k - 1, y0 + k - 1),
                halo: 1,
            };
            let _cold = detect(&mut reader, None, &models, &job, false);
            let mut row = detect(&mut reader, None, &models, &job, false);
            row.label = format!("{name} {k}x{k} (read {}x{})", k + 2, k + 2);
            print_row(&row);
            println!(
                "      -> per owned cell: total {:.0} ms, read objects {:.0} ms, read navmesh {:.0} ms, detect+reach {:.0} ms; estimate of memory {:.1} MB read + {:.1} MB solids",
                row.times.total() / f64::from(k * k),
                row.times.objects_land / f64::from(k * k),
                row.times.navm / f64::from(k * k),
                (row.times.detect + row.times.reach) / f64::from(k * k),
                row.est_bytes_read as f64 / 1_048_576.0,
                row.est_bytes_solids as f64 / 1_048_576.0,
            );
        }
    }

    // --- readers per thread: what one more worker costs in memory.
    let (before, _, priv_before) = memory();
    let mut readers: Vec<AreaReader> = Vec::new();
    let (_, took) = timed(|| {
        for _ in 0..max_threads {
            let mut r = open_reader(&setup);
            warm(&mut r);
            readers.push(r);
        }
    });
    let (after, peak, priv_after) = memory();
    println!(
        "\n{max_threads} readers opened and warmed (base objects of every plugin each): {took:.0} ms in total; working set {before:.0} -> {after:.0} MB, private {priv_before:.0} -> {priv_after:.0} MB (about {:.0} MB each), peak {peak:.0} MB",
        (priv_after - priv_before) / max_threads as f64
    );

    // --- a region of tiles, cold models, then warm, for several tile sizes and thread counts.
    let nav = open_reader(&setup);
    let (region_x, region_y, region_size) = (0, -24, 24);
    for k in [4, 6, 8] {
        let tiles: Vec<(i32, i32)> = (0..region_size / k)
            .flat_map(|i| (0..region_size / k).map(move |j| (region_x + i * k, region_y + j * k)))
            .collect();
        models.clear();
        let (wall, sum, rows) = run_tiles(
            &setup,
            &mut readers,
            &nav,
            &models,
            "Tamriel",
            &tiles,
            k,
            1,
            max_threads,
        );
        let (_, bytes, with_collision) = models.bytes();
        println!(
            "\nREGION {region_size}x{region_size} cells as {} tiles of {k}x{k} (+1 halo), {max_threads} threads, models COLD: wall {wall:.0} ms, sum of task times {sum:.0} ms; models read cold {} in {:.0} ms of thread time ({with_collision} with collision, {:.1} MB)",
            tiles.len(),
            models.cold_n.load(Ordering::Relaxed),
            models.cold_ns.load(Ordering::Relaxed) as f64 / 1e6,
            bytes as f64 / 1_048_576.0,
        );
        let owned_with_mesh: usize = rows.iter().map(|o| o.shapes).sum();
        println!(
            "  triangles {} in {} meshes, buried {} shallow {} in-object {}, islands {} (closed {})",
            rows.iter().map(|o| o.triangles).sum::<usize>(),
            owned_with_mesh,
            rows.iter().map(|o| o.buried).sum::<usize>(),
            rows.iter().map(|o| o.shallow).sum::<usize>(),
            rows.iter().map(|o| o.in_object).sum::<usize>(),
            rows.iter().map(|o| o.components).sum::<usize>(),
            rows.iter().map(|o| o.closed_components).sum::<usize>(),
        );
        if k == 4 {
            // The models, filled serially and in parallel, from nothing.
            let mut paths: Vec<String> = models.cache.read().unwrap().keys().cloned().collect();
            paths.sort();
            for t in &threads {
                models.clear();
                let wall = fill_models_parallel(&models, &paths, *t);
                println!(
                    "  fill of {} models (cold cache) on {t} threads: {wall:.0} ms",
                    paths.len()
                );
            }
        }
        // Warm runs.
        let mut base = 0.0;
        for t in &threads {
            let (wall, sum, _) = run_tiles(
                &setup,
                &mut readers,
                &nav,
                &models,
                "Tamriel",
                &tiles,
                k,
                1,
                *t,
            );
            if *t == 1 {
                base = wall;
            }
            let speed = if base > 0.0 { base / wall } else { 0.0 };
            let (_, peak, private) = memory();
            println!(
                "  tiles {k}x{k}, {t:>2} threads, models warm: wall {wall:>8.0} ms, sum of task times {sum:>8.0} ms, speed-up {speed:.2}x (efficiency {:.0} %), per owned cell {:.1} ms wall; peak working set so far {peak:.0} MB, private {private:.0} MB",
                100.0 * speed / *t as f64,
                wall / f64::from(region_size * region_size),
            );
        }
    }
}

/// The same job, many single cells in parallel (what a cell-wise engine would do).
#[test]
#[ignore = "reads the real setup"]
fn cells_parallel() {
    let setup = setup();
    let census = census(&setup);
    let spots: Vec<Spot> = spots(&setup, &census)
        .into_iter()
        .filter(|s| matches!(s, Spot::Out(..)))
        .collect();
    let threads = threads_to_try();
    let max_threads = threads.iter().copied().max().unwrap_or(1);
    let (models, _) = Models::new(&setup);
    let mut readers: Vec<AreaReader> = (0..max_threads)
        .map(|_| {
            let mut r = open_reader(&setup);
            warm(&mut r);
            r
        })
        .collect();
    let nav = open_reader(&setup);
    let tiles: Vec<(i32, i32)> = spots
        .iter()
        .filter_map(|s| {
            if let Spot::Out(_, x, y) = s {
                Some((*x, *y))
            } else {
                None
            }
        })
        .collect();
    // Cold fill, then warm runs.
    let (wall, sum, _) = run_tiles(
        &setup,
        &mut readers,
        &nav,
        &models,
        "Tamriel",
        &tiles,
        1,
        1,
        max_threads,
    );
    println!(
        "CELLS: {} single cells, models cold, {max_threads} threads: wall {wall:.0} ms, sum {sum:.0} ms",
        tiles.len()
    );
    let mut base = 0.0;
    for t in &threads {
        let (wall, sum, _) = run_tiles(
            &setup,
            &mut readers,
            &nav,
            &models,
            "Tamriel",
            &tiles,
            1,
            1,
            *t,
        );
        if *t == 1 {
            base = wall;
        }
        println!(
            "  {t:>2} threads, models warm: wall {wall:>8.0} ms, sum of task times {sum:>8.0} ms, speed-up {:.2}x (efficiency {:.0} %), {:.0} ms wall per cell",
            base / wall,
            100.0 * base / wall / *t as f64,
            wall / tiles.len() as f64
        );
    }
}

// ------------------------------------------------------ the scan

#[test]
#[ignore = "reads the real setup; works on a copy of the cache"]
fn scan_parts() {
    let setup = setup();
    // 1. Where the time goes in a scan, step by step (a warm cache copy).
    let steps: Mutex<Vec<(Instant, mallet_core::ScanProgress)>> = Mutex::new(Vec::new());
    let sink = |progress: mallet_core::ScanProgress| {
        steps.lock().unwrap().push((Instant::now(), progress));
    };
    let _ = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(std::io::stdout)
        .try_init();
    let rounds: usize = std::env::var("PROBE_SCAN_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    for round in 1..=rounds {
        steps.lock().unwrap().clear();
        let progress = mallet_core::Progress::to(&sink);
        let started = Instant::now();
        let report =
            mallet_engine::scan_and_store_with_progress(&setup.options, &cache_copy(), &progress)
                .expect("scan");
        let total = ms(started.elapsed());
        println!(
            "SCAN round {round}: total {:.1} s, {} findings",
            total / 1000.0,
            report.findings.len()
        );
        let steps = steps.lock().unwrap();
        let mut last: Option<(mallet_core::ScanStep, Instant)> = None;
        let mut seen: Vec<(mallet_core::ScanStep, f64)> = Vec::new();
        for (at, progress) in steps.iter() {
            if last.map(|(step, _)| step) != Some(progress.step) {
                if let Some((step, from)) = last {
                    seen.push((step, ms(at.duration_since(from))));
                }
                last = Some((progress.step, *at));
            }
        }
        if let Some((step, from)) = last {
            seen.push((
                step,
                ms(started.elapsed()) - ms(from.duration_since(started)),
            ));
        }
        for (step, took) in seen {
            println!("  step {step:?}: {:.1} s", took / 1000.0);
        }
    }

    // 2. The reading of plugins in the step "Plugins": what one plugin's read
    //    costs, and what it gives in parallel (the real step also feeds
    //    collectors one plugin after the other, in load order).
    let official = |name: &str| setup.game.is_official(name);
    let flat: Vec<plugin::Signature> = std::iter::once(mallet_game_bethesda::npc::NPC)
        .chain(mallet_game_bethesda::objects::wanted_base_types())
        .collect();
    let places: Vec<plugin::Signature> = mallet_game_bethesda::objects::PLACE_RECORDS
        .into_iter()
        .chain(mallet_game_bethesda::navmeshes::RECORDS)
        .collect();
    let read_one = |name: &str, path: &Path| -> (usize, usize) {
        // As the scan does: a mod fully, the game's own plugin without cells (the cache has its land).
        let request = Request {
            flat: &flat,
            nested: if official(name) {
                &[]
            } else {
                &mallet_game_bethesda::objects::PLACE_GROUPS
            },
            nested_records: &places,
            nested_overrides: &[],
        };
        let Ok(file) = File::open(path) else {
            return (0, 0);
        };
        match plugin::read_request(&mut BufReader::new(file), &request) {
            Ok(read) => (1, read.records.len()),
            Err(_) => (0, 0),
        }
    };
    let (serial, sum_records) = {
        let started = Instant::now();
        let mut records = 0;
        let mut each: Vec<(f64, String)> = Vec::new();
        for (name, path) in &setup.plugins {
            let one = Instant::now();
            records += read_one(name, path).1;
            each.push((ms(one.elapsed()), name.clone()));
        }
        each.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        println!(
            "PLUGIN READ serial: {} plugins, {} records kept, {:.1} s; slowest: {}",
            setup.plugins.len(),
            records,
            started.elapsed().as_secs_f64(),
            each.iter()
                .take(6)
                .map(|(t, n)| format!("{n} {t:.0} ms"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        (ms(started.elapsed()), records)
    };
    for t in threads_to_try() {
        let next = AtomicUsize::new(0);
        let total = AtomicUsize::new(0);
        let started = Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..t {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some((name, path)) = setup.plugins.get(index) else {
                            break;
                        };
                        total.fetch_add(read_one(name, path).1, Ordering::Relaxed);
                    }
                });
            }
        });
        let wall = ms(started.elapsed());
        println!(
            "PLUGIN READ {t:>2} threads: {wall:.0} ms, speed-up {:.2}x, records {} (serial {sum_records})",
            serial / wall,
            total.load(Ordering::Relaxed)
        );
    }
}

/// Which cells with a navigation mesh a mod really touches: by a navmesh
/// version, by land, by a solid object (a base that is not an item, plant or
/// light and has a model), by a solid object it placed new.
fn print_tiers(setup: &Setup, census: &Census) -> BTreeSet<(String, i32, i32)> {
    let mut reader = open_reader(setup);
    warm(&mut reader);
    let mut solid: HashMap<RecordId, Option<mallet_core::facts::objects::BaseKind>> =
        HashMap::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut solid_cells: BTreeSet<(String, i32, i32)> = BTreeSet::new();
    let mut new_solid_cells: BTreeSet<(String, i32, i32)> = BTreeSet::new();
    let mut box_cells: BTreeSet<(String, i32, i32)> = BTreeSet::new();
    for (cell, base, new) in &census.refs {
        let verdict = *solid.entry(base.clone()).or_insert_with(|| {
            reader
                .base(base)
                .filter(|b| !b.passable && !b.model.is_empty())
                .map(|b| {
                    b.kind
                        .unwrap_or(mallet_core::facts::objects::BaseKind::Static)
                })
        });
        if let Some(kind) = verdict {
            solid_cells.insert(cell.clone());
            if *new {
                new_solid_cells.insert(cell.clone());
                *kinds.entry(format!("{kind:?}")).or_default() += 1;
            }
            if kind.box_is_solid() {
                box_cells.insert(cell.clone());
            }
        }
    }
    let tam = |cell: &&(String, i32, i32)| cell.0 == "Tamriel";
    let with_navm = |set: &BTreeSet<(String, i32, i32)>| {
        set.iter()
            .filter(tam)
            .filter(|cell| census.navm_ext.contains_key(*cell))
            .count()
    };
    let navm_mod: BTreeSet<_> = census
        .navm_ext
        .iter()
        .filter(|(_, who)| who.iter().any(|n| !is_official_name(n)))
        .map(|(c, _)| c.clone())
        .collect();
    let land_mod: BTreeSet<_> = census
        .touched_ext
        .iter()
        .filter(|(_, kind)| **kind & LAND != 0)
        .map(|(c, _)| c.clone())
        .collect();
    println!(
        "TIERS (Tamriel cells with a navmesh): mod navmesh version {}; mod land {}; solid object (any, placed or moved) {}; solid object a mod placed NEW {}; of the solid ones with a box-solid kind (static, furniture, container, door, activator) {}",
        with_navm(&navm_mod),
        with_navm(&land_mod),
        with_navm(&solid_cells),
        with_navm(&new_solid_cells),
        with_navm(&box_cells),
    );
    let union: BTreeSet<_> = navm_mod
        .iter()
        .chain(&land_mod)
        .chain(&new_solid_cells)
        .cloned()
        .collect();
    println!(
        "TIERS union of (mod navmesh, mod land, new solid object): Tamriel {} cells; all worldspaces {}",
        with_navm(&union),
        union
            .iter()
            .filter(|c| census.navm_ext.contains_key(*c))
            .count()
    );
    let narrow: BTreeSet<_> = navm_mod.iter().chain(&land_mod).cloned().collect();
    println!(
        "TIERS narrow union (mod navmesh or mod land): Tamriel {} cells; all worldspaces {}",
        with_navm(&narrow),
        narrow
            .iter()
            .filter(|c| census.navm_ext.contains_key(*c))
            .count()
    );
    println!("new solid objects by kind: {kinds:?}");
    println!("distinct bases looked at: {}", solid.len());
    union
        .into_iter()
        .filter(|c| census.navm_ext.contains_key(c))
        .collect()
}

// ------------------------------------------------------ what limits the threads

fn block_holds(group: plugin::GroupLabel, cells: &BTreeSet<(i32, i32)>) -> bool {
    let size = match group.group_type {
        group_type::EXTERIOR_BLOCK => 32,
        group_type::EXTERIOR_SUB_BLOCK => 8,
        _ => return true,
    };
    let [y0, y1, x0, x1] = group.label.to_le_bytes();
    let x = i32::from(i16::from_le_bytes([x0, x1]));
    let y = i32::from(i16::from_le_bytes([y0, y1]));
    cells
        .iter()
        .any(|(cx, cy)| cx.div_euclid(size) == x && cy.div_euclid(size) == y)
}

/// Runs `work(index)` for `count` indices on `threads` threads; the wall time in ms.
fn on_threads(threads: usize, count: usize, work: &(dyn Fn(usize) + Sync)) -> f64 {
    let next = AtomicUsize::new(0);
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= count {
                        break;
                    }
                    work(index);
                }
            });
        }
    });
    ms(started.elapsed())
}

fn report(name: &str, rows: &[(usize, f64)]) {
    let base = rows.first().map_or(1.0, |r| r.1);
    let line: Vec<String> = rows
        .iter()
        .map(|(t, wall)| format!("{t}t {wall:.0} ms ({:.2}x)", base / wall))
        .collect();
    println!("  {name}: {}", line.join(" | "));
}

#[test]
#[ignore = "reads the real setup"]
fn scaling() {
    let setup = setup();
    let threads = threads_to_try();
    let max_threads = threads.iter().copied().max().unwrap_or(1);
    println!(
        "SCALING of single parts, same work on 1, 2, 6, 12, 24 threads (speed-up against one thread)"
    );

    // S0: the machine itself.
    let spin = |_: usize| {
        let mut x = 1.0f64;
        for i in 0..40_000_000u64 {
            x = (x + i as f64).sqrt() + 1.0;
        }
        std::hint::black_box(x);
    };
    let rows: Vec<(usize, f64)> = threads
        .iter()
        .map(|&t| (t, on_threads(t, 48, &spin)))
        .collect();
    report(
        "S0 pure arithmetic, 48 jobs (the machine's own scaling)",
        &rows,
    );
    let alloc = |_: usize| {
        let mut total = 0usize;
        for round in 0..200 {
            let mut v: Vec<[f64; 3]> = Vec::new();
            for i in 0..20_000 {
                v.push([i as f64, round as f64, 0.0]);
            }
            total += v.len();
            let strings: Vec<String> = (0..2000).map(|i| format!("item {i}")).collect();
            total += strings.len();
        }
        std::hint::black_box(total);
    };
    let rows: Vec<(usize, f64)> = threads
        .iter()
        .map(|&t| (t, on_threads(t, 48, &alloc)))
        .collect();
    report("S0b allocation heavy (vectors and strings), 48 jobs", &rows);

    // The tiles: 16 of 6x6 over the 24x24 region.
    let k = 6;
    let tiles: Vec<(i32, i32)> = (0..4)
        .flat_map(|i| (0..4).map(move |j| (i * k, -24 + j * k)))
        .collect();
    let around_of = |&(x, y): &(i32, i32)| {
        let mut around = Around::default();
        let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
        for cx in x..x + k {
            for cy in y..y + k {
                cells.insert((cx, cy));
            }
        }
        around
    };

    // S1: the plugin pass of the navmesh read, by file and from bytes in memory.
    let total_bytes: u64 = setup
        .plugins
        .iter()
        .filter_map(|(_, p)| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    let (in_memory, took) = timed(|| {
        setup
            .plugins
            .iter()
            .map(|(_, p)| std::fs::read(p).unwrap_or_default())
            .collect::<Vec<Vec<u8>>>()
    });
    println!(
        "  plugin files: {} plugins, {:.0} MB in total; reading them all into memory takes {took:.0} ms",
        setup.plugins.len(),
        total_bytes as f64 / 1_048_576.0
    );
    let pass = |index: usize, memory: bool| {
        let around = around_of(&tiles[index % tiles.len()]);
        let all: BTreeSet<(i32, i32)> = around.worlds.values().flatten().copied().collect();
        let descend = |group: plugin::GroupLabel| block_holds(group, &all);
        let request = Request {
            flat: &[],
            nested: &[*b"WRLD"],
            nested_records: &[*b"WRLD", *b"CELL", *b"NAVM", *b"LAND", *b"REFR"],
            nested_overrides: &[],
        };
        let mut kept = 0usize;
        for (slot, (_, path)) in setup.plugins.iter().enumerate() {
            let read = if memory {
                plugin::read_request_where(
                    &mut std::io::Cursor::new(&in_memory[slot]),
                    &request,
                    &descend,
                )
            } else if let Ok(file) = File::open(path) {
                plugin::read_request_where(&mut BufReader::new(file), &request, &descend)
            } else {
                continue;
            };
            kept += read.map_or(0, |plugin| plugin.records.len());
        }
        std::hint::black_box(kept);
    };
    let rows: Vec<(usize, f64)> = threads
        .iter()
        .map(|&t| (t, on_threads(t, 16, &|i| pass(i, false))))
        .collect();
    report(
        "S1 plugin pass over 379 plugins, from files (16 tiles of 6x6)",
        &rows,
    );
    let rows: Vec<(usize, f64)> = threads
        .iter()
        .map(|&t| (t, on_threads(t, 16, &|i| pass(i, true))))
        .collect();
    report("S1b the same pass from bytes held in memory", &rows);

    // S2: the real navmesh read, one shared reader.
    let nav = open_reader(&setup);
    let rows: Vec<(usize, f64)> = threads
        .iter()
        .map(|&t| {
            (
                t,
                on_threads(t, 16, &|i| {
                    let near = nav.navmeshes_with_destinations(&around_of(&tiles[i]));
                    std::hint::black_box(near.0.navmeshes.len());
                }),
            )
        })
        .collect();
    report(
        "S2 AreaReader::navmeshes_with_destinations, one shared &AreaReader (16 tiles of 6x6)",
        &rows,
    );

    // S3: the real objects read, one reader per worker.
    let mut readers: Vec<AreaReader> = (0..max_threads)
        .map(|_| {
            let mut r = open_reader(&setup);
            warm(&mut r);
            r
        })
        .collect();
    let mut rows3 = Vec::new();
    for &t in &threads {
        let next = AtomicUsize::new(0);
        let started = Instant::now();
        std::thread::scope(|scope| {
            for reader in readers.iter_mut().take(t) {
                let next = &next;
                let tiles = &tiles;
                scope.spawn(move || {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(x, y)) = tiles.get(i) else { break };
                        let centre = [((2 * x + k) as f32) * 2048.0, ((2 * y + k) as f32) * 2048.0];
                        let radius = ((k + 2) as f32) * 2048.0 - 1.0;
                        let objects = reader.objects("Tamriel", centre, radius);
                        let land = reader.land("Tamriel", centre, radius);
                        std::hint::black_box((objects.len(), land.len()));
                    }
                });
            }
        });
        rows3.push((t, ms(started.elapsed())));
    }
    report(
        "S3 AreaReader::objects + land, one reader per worker (16 tiles of 6x6, halo 1)",
        &rows3,
    );

    // S4: the computing half alone, on tiles loaded before.
    let (models, _) = Models::new(&setup);
    let mut loader = open_reader(&setup);
    warm(&mut loader);
    let jobs: Vec<Job<'_>> = tiles
        .iter()
        .map(|&(x, y)| Job {
            world: Some("Tamriel"),
            interior: None,
            owned: (x, y, x + k - 1, y + k - 1),
            halo: 1,
        })
        .collect();
    let _ = jobs
        .iter()
        .map(|j| load(&mut loader, None, &models, j))
        .count();
    let loaded: Vec<Loaded> = jobs
        .iter()
        .map(|j| load(&mut loader, None, &models, j))
        .collect();
    println!("  loaded {} tiles for the compute test", loaded.len());
    let mut rows4 = Vec::new();
    for &t in &threads {
        let copies: Vec<Mutex<Option<Loaded>>> =
            loaded.iter().map(|l| Mutex::new(Some(l.clone()))).collect();
        let wall = on_threads(t, copies.len(), &|i| {
            let item = copies[i].lock().unwrap().take().unwrap();
            std::hint::black_box(compute(item, &jobs[i], false).times.total());
        });
        rows4.push((t, wall));
    }
    report(
        "S4 solids + detect + reachability on loaded tiles (16 tiles of 6x6)",
        &rows4,
    );
    let (work, peak, private) = memory();
    println!("  memory: working set {work:.0} MB, peak {peak:.0} MB, private {private:.0} MB");
}

// ------------------------------------------------------ one big read instead of many small

#[test]
#[ignore = "reads the real setup"]
fn batch() {
    let setup = setup();
    let threads = threads_to_try();
    println!("BATCH: what one pass over the plugins costs for a few cells and for many");

    // B1/B2: the parse of one tile's pass, plugin by plugin, serial and over plugins in parallel.
    let k = 6;
    let all: BTreeSet<(i32, i32)> = (0..k)
        .flat_map(|x| (0..k).map(move |y| (x, -24 + y)))
        .collect();
    let request = Request {
        flat: &[],
        nested: &[*b"WRLD"],
        nested_records: &[*b"WRLD", *b"CELL", *b"NAVM", *b"LAND", *b"REFR"],
        nested_overrides: &[],
    };
    let parse = |slot: usize| -> usize {
        let descend = |group: plugin::GroupLabel| block_holds(group, &all);
        let Ok(file) = File::open(&setup.plugins[slot].1) else {
            return 0;
        };
        plugin::read_request_where(&mut BufReader::new(file), &request, &descend)
            .map_or(0, |read| read.records.len())
    };
    let _ = (0..setup.plugins.len()).map(parse).sum::<usize>();
    let mut each: Vec<(f64, usize, String)> = Vec::new();
    let started = Instant::now();
    for slot in 0..setup.plugins.len() {
        let (n, took) = timed(|| parse(slot));
        each.push((took, n, setup.plugins[slot].0.clone()));
    }
    let serial = ms(started.elapsed());
    each.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    println!(
        "  B1 parse of one 6x6 tile over {} plugins, serial: {serial:.0} ms; slowest: {}",
        setup.plugins.len(),
        each.iter()
            .take(8)
            .map(|(t, n, name)| format!("{name} {t:.0} ms ({n} records)"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let big: f64 = each.iter().take(3).map(|e| e.0).sum();
    println!(
        "  the three slowest plugins are {:.0} % of it",
        100.0 * big / each.iter().map(|e| e.0).sum::<f64>()
    );
    let rows: Vec<(usize, f64)> = threads
        .iter()
        .map(|&t| {
            (
                t,
                on_threads(t, setup.plugins.len(), &|slot| {
                    std::hint::black_box(parse(slot));
                }),
            )
        })
        .collect();
    report("B2 the same parse, the plugins spread over threads", &rows);

    // B3: the real readers, one big call for many cells.
    let mut reader = open_reader(&setup);
    warm(&mut reader);
    let nav = open_reader(&setup);
    for side in [6, 12, 24, 48, 120] {
        let (x0, y0) = (-side / 2, -side / 2);
        let centre = [
            ((2 * x0 + side) as f32) * 2048.0,
            ((2 * y0 + side) as f32) * 2048.0,
        ];
        let radius = (side as f32) * 2048.0 - 1.0;
        let (before, _, priv_before) = memory();
        let ((objects, land), t_objects) = timed(|| {
            let objects = reader.objects("Tamriel", centre, radius);
            let land = reader.land("Tamriel", centre, radius);
            (objects.len(), land.len())
        });
        let mut around = Around::default();
        let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
        for x in x0..x0 + side {
            for y in y0..y0 + side {
                cells.insert((x, y));
            }
        }
        let ((meshes, tris, destinations), t_nav) = timed(|| {
            let (near, destinations) = nav.navmeshes_with_destinations(&around);
            (
                near.navmeshes.len(),
                near.navmeshes
                    .iter()
                    .map(|s| s.triangles.len())
                    .sum::<usize>(),
                destinations.len(),
            )
        });
        let (after, peak, priv_after) = memory();
        println!(
            "  B3 one call for {side}x{side} cells: objects+land {t_objects:.0} ms ({objects} objects, {land} land cells), navmeshes {t_nav:.0} ms ({meshes} versions, {tris} triangles, {destinations} destinations); per cell {:.2} ms; working set {before:.0} -> {after:.0} MB, private {priv_before:.0} -> {priv_after:.0} MB, peak {peak:.0} MB",
            (t_objects + t_nav) / f64::from(side * side)
        );
    }
}

// ------------------------------------------------------ the whole thing, as it would be built

struct Prepared {
    object: PlacedObject,
    model: Option<String>,
    bounds: Option<Bounds>,
    kind: Option<mallet_core::facts::objects::BaseKind>,
    passable: bool,
}

fn cell_of_point(x: f64, y: f64) -> (i32, i32) {
    ((x / 4096.0).floor() as i32, (y / 4096.0).floor() as i32)
}

/// One read for the whole world, then tiles computed in parallel from memory.
#[test]
#[ignore = "reads the real setup"]
fn engine() {
    let setup = setup();
    let threads = threads_to_try();
    let k: i32 = std::env::var("PROBE_K")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let census = census(&setup);
    let all_cells = std::env::var("PROBE_ALL").is_ok();
    let touched: BTreeSet<(i32, i32)> = print_tiers(&setup, &census)
        .into_iter()
        .filter(|c| c.0 == "Tamriel")
        .map(|c| (c.1, c.2))
        .collect();
    let tamriel: Vec<&(String, i32, i32)> = census
        .navm_ext
        .keys()
        .filter(|c| c.0 == "Tamriel")
        .collect();
    let touched: BTreeSet<(i32, i32)> = if all_cells {
        tamriel.iter().map(|c| (c.1, c.2)).collect()
    } else {
        touched
    };
    let (min_x, max_x) = (
        tamriel.iter().map(|c| c.1).min().unwrap(),
        tamriel.iter().map(|c| c.1).max().unwrap(),
    );
    let (min_y, max_y) = (
        tamriel.iter().map(|c| c.2).min().unwrap(),
        tamriel.iter().map(|c| c.2).max().unwrap(),
    );
    println!(
        "ENGINE: Tamriel cells with a navmesh span x {min_x}..{max_x}, y {min_y}..{max_y}; job = {} touched cells, tiles of {k}x{k} cells",
        touched.len()
    );

    // 1. One read for the whole world (serial).
    let (mem0, _, priv0) = memory();
    let mut reader = open_reader(&setup);
    warm(&mut reader);
    let nav = open_reader(&setup);
    let side = (max_x - min_x + 1).max(max_y - min_y + 1) + 2;
    let (x0, y0) = (min_x - 1, min_y - 1);
    let centre = [
        ((2 * x0 + side) as f32) * 2048.0,
        ((2 * y0 + side) as f32) * 2048.0,
    ];
    let radius = (side as f32) * 2048.0 - 1.0;
    let (placed, t_objects) = timed(|| {
        let objects = reader.objects("Tamriel", centre, radius);
        let _land = reader.land("Tamriel", centre, radius);
        objects
    });
    let mut around = Around::default();
    let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
    for c in &tamriel {
        cells.insert((c.1, c.2));
    }
    let ((near, destinations), t_nav) = timed(|| nav.navmeshes_with_destinations(&around));
    let (prepared, t_prep) = timed(|| {
        let mut out: Vec<((i32, i32), Prepared)> = Vec::new();
        for object in &placed {
            let Some(base) = reader.base(&object.base).cloned() else {
                continue;
            };
            let Some(po) = placed_object(object, None) else {
                continue;
            };
            let cell = cell_of_point(f64::from(object.position[0]), f64::from(object.position[1]));
            out.push((
                cell,
                Prepared {
                    object: po,
                    model: (!base.passable && !base.model.is_empty()).then(|| base.model.clone()),
                    bounds: base.bounds,
                    kind: base.kind,
                    passable: base.passable,
                },
            ));
        }
        out
    });
    let (mem1, peak1, priv1) = memory();
    println!(
        "  ONE READ for Tamriel: objects+land {t_objects:.0} ms ({} objects), navmeshes {t_nav:.0} ms ({} versions, {} triangles), bases {t_prep:.0} ms; memory working set {mem0:.0} -> {mem1:.0} MB, private {priv0:.0} -> {priv1:.0} MB, peak {peak1:.0} MB",
        placed.len(),
        near.navmeshes.len(),
        near.navmeshes
            .iter()
            .map(|s| s.triangles.len())
            .sum::<usize>()
    );
    drop(placed);

    // 2. Index by cell.
    let mut by_cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, (cell, _)) in prepared.iter().enumerate() {
        by_cell.entry(*cell).or_default().push(index);
    }
    let mut shapes_by_cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, shape) in near.navmeshes.iter().enumerate() {
        if let Some(v) = shape.vertices.first() {
            shapes_by_cell
                .entry(cell_of_point(f64::from(v[0]), f64::from(v[1])))
                .or_default()
                .push(index);
        }
    }
    let ground_by_cell: HashMap<(i32, i32), usize> = near
        .ground
        .iter()
        .enumerate()
        .map(|(index, g)| ((g.x, g.y), index))
        .collect();
    let mut dest_by_cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, d) in destinations.iter().enumerate() {
        dest_by_cell
            .entry(cell_of_point(
                f64::from(d.position[0]),
                f64::from(d.position[1]),
            ))
            .or_default()
            .push(index);
    }
    let models_wanted: Vec<String> = prepared
        .iter()
        .filter_map(|(_, p)| p.model.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    // 3. The tiles of the job.
    let tile_of = |c: (i32, i32)| (c.0.div_euclid(k) * k, c.1.div_euclid(k) * k);
    let tiles: Vec<(i32, i32)> = touched
        .iter()
        .map(|c| tile_of(*c))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    println!(
        "  {} distinct models of solid objects in Tamriel; {} tiles hold the {} touched cells",
        models_wanted.len(),
        tiles.len(),
        touched.len()
    );

    let (models, t_lib) = Models::new(&setup);
    println!("  model library found in {t_lib:.0} ms");
    let tile_job = |(x, y): (i32, i32)| Job {
        world: Some("Tamriel"),
        interior: None,
        owned: (x, y, x + k - 1, y + k - 1),
        halo: 1,
    };
    let slice = |(x, y): (i32, i32), models: &Models| -> Loaded {
        let mut near_tile = NearHidden::default();
        let mut destinations_tile: Vec<PlacedDestination> = Vec::new();
        for cx in x..x + k {
            for cy in y..y + k {
                for &i in shapes_by_cell.get(&(cx, cy)).into_iter().flatten() {
                    near_tile.navmeshes.push(near.navmeshes[i].clone());
                }
                if let Some(&g) = ground_by_cell.get(&(cx, cy)) {
                    near_tile.ground.push(near.ground[g].clone());
                }
                for &i in dest_by_cell.get(&(cx, cy)).into_iter().flatten() {
                    destinations_tile.push(destinations[i].clone());
                }
            }
        }
        let mut objects = Vec::new();
        for cx in x - 1..x + k + 1 {
            for cy in y - 1..y + k + 1 {
                for &i in by_cell.get(&(cx, cy)).into_iter().flatten() {
                    let p = &prepared[i].1;
                    let mesh = p.model.as_ref().and_then(|m| models.get(m));
                    objects.push((p.object.clone(), mesh, p.bounds, p.kind, p.passable));
                }
            }
        }
        Loaded {
            out: Outcome::default(),
            t: Times::default(),
            placed_len: objects.len(),
            near: near_tile,
            destinations: destinations_tile,
            prepared: objects,
        }
    };

    // 4. Fill the model cache and run the tiles, for each number of threads, cold models each time.
    let mut base_total = 0.0;
    for &t in &threads {
        models.clear();
        let fill = fill_models_parallel(&models, &models_wanted, t);
        let triangles = AtomicUsize::new(0);
        let flagged = AtomicUsize::new(0);
        let sum_task = AtomicU64::new(0);
        let wall = on_threads(t, tiles.len(), &|i| {
            let started = Instant::now();
            let loaded = slice(tiles[i], &models);
            let out = compute(loaded, &tile_job(tiles[i]), false);
            triangles.fetch_add(out.triangles, Ordering::Relaxed);
            flagged.fetch_add(out.buried + out.in_object, Ordering::Relaxed);
            sum_task.fetch_add(started.elapsed().as_micros() as u64, Ordering::Relaxed);
        });
        let (_, bytes, with_collision) = models.bytes();
        let total = fill + wall;
        if t == threads[0] {
            base_total = total;
        }
        let (_, peak, private) = memory();
        println!(
            "  {t:>2} threads: model fill {fill:.0} ms ({} models, {with_collision} with collision, {:.0} MB) + {} tiles {wall:.0} ms (sum of task times {:.0} ms) = {total:.0} ms, speed-up of fill+tiles {:.2}x; triangles {} judged, {} flagged (buried or in object); peak working set {peak:.0} MB, private {private:.0} MB",
            models_wanted.len(),
            bytes as f64 / 1_048_576.0,
            tiles.len(),
            sum_task.load(Ordering::Relaxed) as f64 / 1000.0,
            base_total / total,
            triangles.load(Ordering::Relaxed),
            flagged.load(Ordering::Relaxed),
        );
    }
    println!(
        "  END TO END (one read {:.0} ms serial + fill + tiles): see lines above; add {:.0} ms for the read",
        t_objects + t_nav + t_prep,
        t_objects + t_nav + t_prep
    );
}

// ------------------------------------------------ the in-object test

/// Asks every solid in turn, as the in-object test did before it had a
/// grid, instead of the grid (for `solids_index`).
static UNINDEXED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

/// Detection cost per owned cell at tile sizes 2, 4, 6 and 8, with the
/// in-object test asked of every solid in turn (old) and of the solids near
/// the spot (the grid, new), in the same process, interleaved, repeated; the
/// median of the rounds. One thread, so that the numbers are the work and not
/// the scheduling. Environment: `PROBE_BOX` (`west,south,east,north` cells,
/// default `-6,-14,14,10`), `PROBE_SIZES` (default `2,4,6,8`), `PROBE_ROUNDS`
/// (default 5), `PROBE_OFFICIAL=1` (the game's plugins alone).
#[test]
#[ignore = "reads the real setup"]
fn solids_index() {
    let setup = setup();
    let rounds: usize = std::env::var("PROBE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let sizes: Vec<i32> = std::env::var("PROBE_SIZES")
        .unwrap_or_else(|_| "2,4,6,8".to_owned())
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let bounds: Vec<i32> = std::env::var("PROBE_BOX")
        .unwrap_or_else(|_| "-6,-14,14,10".to_owned())
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let (bw, bs, be, bn) = (bounds[0], bounds[1], bounds[2], bounds[3]);
    let mut reader = open_reader(&setup);
    if std::env::var("PROBE_OFFICIAL").is_ok() {
        reader = reader.official_only();
    }
    warm(&mut reader);
    let nav = if std::env::var("PROBE_OFFICIAL").is_ok() {
        open_reader(&setup).official_only()
    } else {
        open_reader(&setup)
    };
    let side = (be - bw + 1).max(bn - bs + 1) + 4;
    let (x0, y0) = (bw - 2, bs - 2);
    let centre = [
        ((2 * x0 + side) as f32) * 2048.0,
        ((2 * y0 + side) as f32) * 2048.0,
    ];
    let radius = (side as f32) * 2048.0 - 1.0;
    let (placed, t_objects) = timed(|| {
        let objects = reader.objects("Tamriel", centre, radius);
        let _land = reader.land("Tamriel", centre, radius);
        objects
    });
    let mut around = Around::default();
    let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
    for x in bw..=be {
        for y in bs..=bn {
            cells.insert((x, y));
        }
    }
    let ((near, _destinations), t_nav) = timed(|| nav.navmeshes_with_destinations(&around));
    let mut prepared: Vec<((i32, i32), Prepared)> = Vec::new();
    for object in &placed {
        let Some(base) = reader.base(&object.base).cloned() else {
            continue;
        };
        let Some(po) = placed_object(object, None) else {
            continue;
        };
        prepared.push((
            cell_of_point(f64::from(object.position[0]), f64::from(object.position[1])),
            Prepared {
                object: po,
                model: (!base.passable && !base.model.is_empty()).then(|| base.model.clone()),
                bounds: base.bounds,
                kind: base.kind,
                passable: base.passable,
            },
        ));
    }
    let mut by_cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, (cell, _)) in prepared.iter().enumerate() {
        by_cell.entry(*cell).or_default().push(index);
    }
    let mut shapes_by_cell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, shape) in near.navmeshes.iter().enumerate() {
        if let Some(v) = shape.vertices.first() {
            shapes_by_cell
                .entry(cell_of_point(f64::from(v[0]), f64::from(v[1])))
                .or_default()
                .push(index);
        }
    }
    let ground_by_cell: HashMap<(i32, i32), usize> = near
        .ground
        .iter()
        .enumerate()
        .map(|(index, g)| ((g.x, g.y), index))
        .collect();
    let (models, _) = Models::new(&setup);
    let wanted: BTreeSet<String> = prepared
        .iter()
        .filter_map(|(_, p)| p.model.clone())
        .collect();
    let (_, t_models) = timed(|| {
        for path in &wanted {
            let _ = models.get(path);
        }
    });
    println!(
        "SOLIDS INDEX: box {bw},{bs}..{be},{bn}: {} objects ({} models read in {t_models:.0} ms), {} meshes with paths; read {t_objects:.0} + {t_nav:.0} ms",
        placed.len(),
        wanted.len(),
        shapes_by_cell.values().filter(|v| !v.is_empty()).count()
    );
    drop(placed);

    for &k in &sizes {
        let tile_of = |c: (i32, i32)| (c.0.div_euclid(k) * k, c.1.div_euclid(k) * k);
        let tiles: Vec<(i32, i32)> = shapes_by_cell
            .keys()
            .filter(|c| (bw..=be).contains(&c.0) && (bs..=bn).contains(&c.1))
            .map(|c| tile_of(*c))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let owned_cells: usize = shapes_by_cell
            .keys()
            .filter(|c| (bw..=be).contains(&c.0) && (bs..=bn).contains(&c.1))
            .count();
        let slice = |(x, y): (i32, i32)| -> Loaded {
            let mut near_tile = NearHidden::default();
            for cx in x..x + k {
                for cy in y..y + k {
                    for &i in shapes_by_cell.get(&(cx, cy)).into_iter().flatten() {
                        near_tile.navmeshes.push(near.navmeshes[i].clone());
                    }
                    if let Some(&g) = ground_by_cell.get(&(cx, cy)) {
                        near_tile.ground.push(near.ground[g].clone());
                    }
                }
            }
            let mut objects = Vec::new();
            for cx in x - 1..x + k + 1 {
                for cy in y - 1..y + k + 1 {
                    for &i in by_cell.get(&(cx, cy)).into_iter().flatten() {
                        let p = &prepared[i].1;
                        let mesh = p.model.as_ref().and_then(|m| models.get(m));
                        objects.push((p.object.clone(), mesh, p.bounds, p.kind, p.passable));
                    }
                }
            }
            Loaded {
                out: Outcome::default(),
                t: Times::default(),
                placed_len: objects.len(),
                near: near_tile,
                destinations: Vec::new(),
                prepared: objects,
            }
        };
        let slices: Vec<Loaded> = tiles.iter().map(|tile| slice(*tile)).collect();
        let pass = |unindexed: bool| -> (f64, f64, usize, usize) {
            UNINDEXED.store(unindexed, Ordering::Relaxed);
            let (mut build, mut detect, mut in_object, mut buried) = (0.0, 0.0, 0, 0);
            for (loaded, tile) in slices.iter().zip(&tiles) {
                let job = Job {
                    world: Some("Tamriel"),
                    interior: None,
                    owned: (tile.0, tile.1, tile.0 + k - 1, tile.1 + k - 1),
                    halo: 1,
                };
                let out = compute(loaded.clone(), &job, false);
                build += out.times.solids;
                detect += out.times.detect;
                in_object += out.in_object;
                buried += out.buried;
            }
            (build, detect, in_object, buried)
        };
        // One warm-up pass of each.
        let _ = pass(true);
        let _ = pass(false);
        let (mut old_build, mut old_detect, mut new_build, mut new_detect) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut found = (0, 0);
        for _ in 0..rounds {
            let old = pass(true);
            let new = pass(false);
            assert_eq!(
                (old.2, old.3),
                (new.2, new.3),
                "the grid must not change an answer"
            );
            found = (new.2, new.3);
            old_build.push(old.0);
            old_detect.push(old.1);
            new_build.push(new.0);
            new_detect.push(new.1);
        }
        let per = |total: f64| total / owned_cells.max(1) as f64;
        let (ob, od, nb, nd) = (
            median(&mut old_build),
            median(&mut old_detect),
            median(&mut new_build),
            median(&mut new_detect),
        );
        println!(
            "  tile {k}x{k}: {} tiles, {owned_cells} owned cells with paths ({} in object, {} buried): per owned cell, medians of {rounds} rounds: old detect {:.2} ms + solids {:.2} ms = {:.2} ms; new detect {:.2} ms + solids {:.2} ms = {:.2} ms; detect {:.1}x faster",
            tiles.len(),
            found.0,
            found.1,
            per(od),
            per(ob),
            per(od + ob),
            per(nd),
            per(nb),
            per(nd + nb),
            od / nd.max(1e-9)
        );
    }
    UNINDEXED.store(false, Ordering::Relaxed);
}

// ------------------------------------------------ the game alone

/// What the second scene costs: the one batch read of the official plugins
/// (meshes, land, objects, their bases) beside the setup's own read of
/// every Tamriel cell with a mesh, each timed alone and the whole read of
/// the engine's reader (`SetupReader`, which does both) in the end.
/// Environment: `PROBE_ROUNDS` (reads of each, default 3).
#[test]
#[ignore = "reads the real setup"]
fn official_read() {
    use mallet_engine::world::setup::SetupReader;
    use mallet_engine::world::snapshot::PlaceKey;
    use mallet_engine::world::source::{CellChoice, WorldReader, WorldScope};
    let setup = setup();
    let rounds: usize = std::env::var("PROBE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let centre = [0.0f32, 0.0];
    let radius = 202.0f32 * 2048.0;
    let mut around = Around::default();
    let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
    for x in -100..100 {
        for y in -100..100 {
            cells.insert((x, y));
        }
    }
    let (mut mine, mut theirs) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        let mut all = open_reader(&setup);
        let nav_all = open_reader(&setup);
        let mut game = open_reader(&setup).official_only();
        let nav_game = open_reader(&setup).official_only();
        let (_, t_all) = timed(|| {
            warm(&mut all);
            let near = nav_all.navmeshes_with_destinations(&around);
            let objects = all.objects("Tamriel", centre, radius);
            let land = all.land("Tamriel", centre, radius);
            let mut n = 0usize;
            for object in &objects {
                n += usize::from(all.base(&object.base).is_some());
            }
            std::hint::black_box((&near, objects.len(), land.len(), n));
        });
        let (_, t_game) = timed(|| {
            warm(&mut game);
            let near = nav_game.navmeshes_with_destinations(&around);
            let objects = game.objects("Tamriel", centre, radius);
            let land = game.land("Tamriel", centre, radius);
            let mut n = 0usize;
            for object in &objects {
                n += usize::from(game.base(&object.base).is_some());
            }
            std::hint::black_box((&near, objects.len(), land.len(), n));
        });
        println!(
            "  round {round}: the setup's own read {t_all:.0} ms, the game alone {t_game:.0} ms"
        );
        if round == 0 {
            // Where the time of each goes: bases, meshes, objects, land.
            for (name, official) in [("the setup", false), ("the game alone", true)] {
                let mut reader = open_reader(&setup);
                let mut nav = open_reader(&setup);
                if official {
                    reader = reader.official_only();
                    nav = nav.official_only();
                }
                let (_, t_bases) = timed(|| warm(&mut reader));
                let (_, t_nav) = timed(|| nav.navmeshes_with_destinations(&around));
                let (objects, t_objects) = timed(|| reader.objects("Tamriel", centre, radius));
                let (land, t_land) = timed(|| reader.land("Tamriel", centre, radius));
                let (_, t_each) = timed(|| {
                    objects
                        .iter()
                        .filter(|object| reader.base(&object.base).is_some())
                        .count()
                });
                println!(
                    "    {name}: bases {t_bases:.0} ms, meshes {t_nav:.0} ms, {} objects {t_objects:.0} ms, {} land cells {t_land:.0} ms, a base for each object {t_each:.0} ms",
                    objects.len(),
                    land.len()
                );
            }
        }
        mine.push(t_all);
        theirs.push(t_game);
    }
    println!(
        "OFFICIAL READ (Tamriel, every cell): setup {:.0} ms, game alone {:.0} ms (median of {rounds}), the game alone is {:.1} % of the setup's read",
        median(&mut mine.clone()),
        median(&mut theirs.clone()),
        100.0 * median(&mut theirs.clone()) / median(&mut mine.clone())
    );
    // The engine's reader, which does both and sorts the second into cells.
    let options = setup.options.clone();
    let mut reader = SetupReader::new(&options).unwrap();
    let mut scope = WorldScope::default();
    scope.places.insert(
        PlaceKey::World("Tamriel".to_owned()),
        CellChoice::TouchedByMods,
    );
    let (snapshot, took) = timed(|| reader.read(&scope));
    let place = &snapshot.places[&PlaceKey::World("Tamriel".to_owned())];
    let with_official = place
        .cells
        .values()
        .filter(|cell| cell.official.is_some())
        .count();
    let deltas: usize = place
        .cells
        .values()
        .filter_map(|cell| cell.official.as_ref())
        .map(|official| official.removed.len() + official.added.len())
        .sum();
    let differing: usize = place
        .cells
        .values()
        .filter_map(|cell| cell.official.as_ref())
        .filter(|official| official.land != mallet_engine::world::snapshot::OfficialLand::Same)
        .count();
    println!(
        "SETUP READER (touched Tamriel cells, both worlds): {took:.0} ms, {} cells, {} judged, {with_official} with the game alone, {deltas} objects differ in all, land differs in {differing} cells, about {} MB",
        place.cells.len(),
        place.scope.len(),
        snapshot.approx_bytes / 1_048_576
    );
}

// ------------------------------------------------------------------ anchors

/// What the protection anchors (activators, where characters start,
/// markers) do on the real setup, read only: how many there are in Tamriel
/// and by kind, what reading them costs on top of the destinations, and, for
/// the places a run of "Mallet your world" over the cells mods touch finds
/// something at, how many triangles a cut now leaves alone for each reason
/// and how many places lose every cut to an anchor.
///
/// Environment: `PROBE_MAX` (most places checked, 400), `PROBE_ALL=1` (every
/// Tamriel cell with a navigation mesh, not only those a mod touches).
#[test]
#[ignore = "reads the real setup"]
fn anchors() {
    use mallet_core::paths_between::PathLocation;
    use mallet_core::paths_world::ProtectedReason;
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::pool::Cores;
    use mallet_engine::world::run::{WorldRequest, WorldServices, run_world};
    use mallet_engine::world::snapshot::PlaceKey;
    use mallet_engine::world::source::{CellChoice, WorldScope};

    let setup = setup();
    let census = census(&setup);
    let tamriel: Vec<&(String, i32, i32)> = census
        .navm_ext
        .keys()
        .filter(|c| c.0 == "Tamriel")
        .collect();
    let mut around = Around::default();
    let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
    for c in &tamriel {
        cells.insert((c.1, c.2));
    }
    println!("ANCHORS: {} Tamriel cells with a navmesh", tamriel.len());

    // 1. What reading them costs, and how many there are.
    let reader = open_reader(&setup);
    let ((_, destinations), t_plain) = timed(|| reader.navmeshes_with_destinations(&around));
    let ((_, _, anchors), t_anchored) = timed(|| reader.navmeshes_anchored(&around));
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    let mut boxes = 0usize;
    let mut widest = 0i32;
    for anchor in &anchors {
        *by_kind.entry(format!("{:?}", anchor.kind)).or_default() += 1;
        if anchor.extent != [0; 3] {
            boxes += 1;
            widest = widest.max(anchor.extent[0].max(anchor.extent[1]));
        }
    }
    println!(
        "  read: destinations only {t_plain:.0} ms ({} destinations); with anchors {t_anchored:.0} ms",
        destinations.len()
    );
    println!(
        "  anchors in Tamriel: {} ({by_kind:?}); {boxes} carry a trigger box, widest half-size {widest}",
        anchors.len()
    );

    // 2. The run: which cells the audit flags, and what it protects.
    let all = std::env::var("PROBE_ALL").is_ok();
    let mut scope = WorldScope::default();
    scope.places.insert(
        PlaceKey::World("Tamriel".to_owned()),
        if all {
            CellChoice::WithNavmesh
        } else {
            CellChoice::TouchedByMods
        },
    );
    let (reader, models) = mallet_engine::world::setup::SetupReader::for_options(&setup.options)
        .expect("the setup is known");
    let mut request = WorldRequest::new(scope);
    request.cores = Cores::Half;
    let (outcome, t_run) = timed(|| {
        run_world(
            WorldServices {
                reader: Box::new(reader),
                models,
                detector: Arc::new(AuditDetector::new()),
                cache: None,
            },
            &request,
            &Arc::new(mallet_engine::world::pool::Control::new()),
            None,
        )
    });
    let flagged: Vec<(&(PlaceKey, (i32, i32)), &_)> = outcome
        .results
        .iter()
        .filter(|(_, found)| found.flagged())
        .collect();
    let mut told: BTreeMap<ProtectedReason, u32> = BTreeMap::new();
    for (_, found) in &flagged {
        for hit in &found.protected {
            *told.entry(hit.reason).or_default() += hit.count;
        }
    }
    println!(
        "  run over {} cells: {t_run:.0} ms; flagged {}; detections told protected by reason: {told:?}",
        outcome.results.len(),
        flagged.len()
    );

    // 3. The checks: what the cuts lose to the anchors.
    let max: usize = std::env::var("PROBE_MAX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let (mut checked, mut repairable_now, mut lost_all, mut lost_some, mut lost_triangles) =
        (0usize, 0usize, 0usize, 0usize, 0u32);
    let mut dissolved_total = 0u32;
    let mut by_reason: BTreeMap<ProtectedReason, u32> = BTreeMap::new();
    let mut lost_places: Vec<String> = Vec::new();
    for ((place, cell), _) in flagged.iter().take(max) {
        let PlaceKey::World(world) = place else {
            continue;
        };
        let location = PathLocation::Exterior {
            world: world.clone(),
            x: cell.0,
            y: cell.1,
        };
        let Some(check) = mallet_engine::world_check(&setup.options, &location, &[]) else {
            continue;
        };
        checked += 1;
        let dissolved: u32 = check.buried.iter().map(|count| count.dissolved).sum();
        // Triangles whose strongest reason is one of the new anchors would
        // have been cut candidates before.
        let lost: u32 = check
            .buried
            .iter()
            .flat_map(|count| &count.protected_by)
            .filter(|told| {
                matches!(
                    told.reason,
                    ProtectedReason::Activator
                        | ProtectedReason::NpcStart
                        | ProtectedReason::Marker
                )
            })
            .map(|told| told.triangles)
            .sum();
        for count in &check.buried {
            for told in &count.protected_by {
                *by_reason.entry(told.reason).or_default() += told.triangles;
            }
        }
        dissolved_total += dissolved;
        lost_triangles += lost;
        if check.choice.is_some() {
            repairable_now += 1;
        }
        let has_graft = check.choice.as_ref().is_some_and(|choice| {
            choice
                .steps
                .iter()
                .any(|step| !matches!(step, mallet_core::paths_world::WorldStep::Dissolve))
        });
        if lost > 0 {
            if dissolved == 0 && !has_graft {
                lost_all += 1;
                lost_places.push(format!("{world} {},{}", cell.0, cell.1));
            } else {
                lost_some += 1;
            }
        }
    }
    println!(
        "  checked {checked} places: {repairable_now} repairable now, {dissolved_total} triangles dissolved; \
         {lost_triangles} triangles left alone only because of an anchor; \
         {lost_all} places lose every cut to anchors (and have no graft), {lost_some} lose some"
    );
    println!("  all triangles left alone by reason: {by_reason:?}");
    println!("  places that lose every cut: {lost_places:?}");
}

/// What the anchors change at the places the round-12 notes name: Riften
/// Stables and the 12 stacked places. Read only.
#[test]
#[ignore = "reads the real setup"]
fn anchors_at_named_places() {
    use mallet_core::paths_between::PathLocation;
    let setup = setup();
    let places = [
        ("Tamriel", 42, -23, "Riften Stables"),
        ("Tamriel", -7, -15, "Moon and Star"),
        ("Tamriel", -45, 9, "rkung-zel"),
        ("Tamriel", -12, -18, "Legacy of the Dragonborn"),
        ("Tamriel", -19, 6, "Legacy of the Dragonborn"),
        ("Tamriel", -19, -15, "HammetDungeon02"),
        ("Tamriel", -7, 23, "stacked"),
        ("Tamriel", 10, -24, "stacked"),
        ("Tamriel", 9, -25, "stacked"),
        ("Tamriel", 44, -14, "stacked, 408 buried"),
        ("Tamriel", 19, -17, "JK's Rift Retreat"),
        ("Tamriel", 2, -27, "BSHeartland"),
        ("DLC2SolstheimWorld", 5, 8, "Raven Rock"),
    ];
    let reader = open_reader(&setup);
    for (world, x, y, name) in places {
        let mut around = Around::default();
        around
            .worlds
            .entry(world.to_owned())
            .or_default()
            .insert((x, y));
        let (_, _, anchors) = reader.navmeshes_anchored(&around);
        let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
        for anchor in &anchors {
            *by_kind.entry(format!("{:?}", anchor.kind)).or_default() += 1;
        }
        let location = PathLocation::Exterior {
            world: world.to_owned(),
            x,
            y,
        };
        let Some(check) = mallet_engine::world_check(&setup.options, &location, &[]) else {
            println!("{name} ({world} {x},{y}): not read");
            continue;
        };
        let buried: u32 = check.buried.iter().map(|c| c.buried).sum();
        let protected: u32 = check.buried.iter().map(|c| c.protected).sum();
        let dissolved: u32 = check.buried.iter().map(|c| c.dissolved).sum();
        let told: Vec<_> = check
            .buried
            .iter()
            .flat_map(|c| c.protected_by.iter().map(|t| (t.reason, t.triangles)))
            .collect();
        println!(
            "{name} ({world} {x},{y}): {} anchors {by_kind:?}; buried {buried}, left alone {protected} {told:?}, dissolved {dissolved}; grafts {}; choice {}",
            anchors.len(),
            check.grafts.len(),
            check.choice.is_some()
        );
    }
}

// ------------------------------------------------------------ follow-ups

/// A run over Tamriel (the cells mods touch, or every cell with `PROBE_ALL`)
/// without any cache, printed as lines to compare between two builds: the
/// time of the read and of the judging, and every cell flagged with its
/// classes. Read only.
///
/// Environment: `PROBE_ALL=1`, `PROBE_THREADS` (first number, default 12).
#[test]
#[ignore = "reads the real setup"]
fn followup_run() {
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::detect::TriangleClass;
    use mallet_engine::world::run::{WorldRequest, WorldServices, run_world};
    use mallet_engine::world::snapshot::PlaceKey;
    use mallet_engine::world::source::{CellChoice, WorldScope};
    let setup = setup();
    let all = std::env::var("PROBE_ALL").is_ok();
    let mut scope = WorldScope::default();
    scope.places.insert(
        PlaceKey::World("Tamriel".to_owned()),
        if all {
            CellChoice::WithNavmesh
        } else {
            CellChoice::TouchedByMods
        },
    );
    let (reader, models) = mallet_engine::world::setup::SetupReader::for_options(&setup.options)
        .expect("the setup is known");
    let mut request = WorldRequest::new(scope);
    request.cores = mallet_engine::world::pool::Cores::Exact(
        std::env::var("PROBE_THREADS")
            .ok()
            .and_then(|v| v.split(',').next().and_then(|n| n.parse().ok()))
            .unwrap_or(12),
    );
    let (outcome, total) = timed(|| {
        run_world(
            WorldServices {
                reader: Box::new(reader),
                models,
                detector: Arc::new(AuditDetector::new()),
                cache: None,
            },
            &request,
            &Arc::new(mallet_engine::world::pool::Control::new()),
            None,
        )
    });
    println!(
        "FOLLOWUP_TIMES total {total:.0} ms, read {} ms, detect {} ms, cells {} done {}, game alone {} ms for {} cells",
        outcome.summary.read_ms,
        outcome.summary.detect_ms,
        outcome.summary.cells_total,
        outcome.summary.cells_done,
        outcome.summary.official_ms,
        outcome.summary.official_cells
    );
    let mut flagged = 0usize;
    for ((place, cell), found) in &outcome.results {
        if !found.flagged() {
            continue;
        }
        flagged += 1;
        println!(
            "FLAGGED {} {},{} buried={} inside={} notjudged={} inherited={} protected={:?}",
            place.name(),
            cell.0,
            cell.1,
            found.count(TriangleClass::Buried),
            found.count(TriangleClass::InObject),
            found.count(TriangleClass::NotJudged),
            found.inherited,
            found.protected
        );
    }
    println!("FOLLOWUP_FLAGGED {flagged} of {}", outcome.results.len());
}

/// How many anchors Tamriel has, by kind, and what reading them costs.
/// Read only.
#[test]
#[ignore = "reads the real setup"]
fn followup_anchors() {
    let setup = setup();
    let census = census(&setup);
    let mut around = Around::default();
    let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
    for c in census.navm_ext.keys().filter(|c| c.0 == "Tamriel") {
        cells.insert((c.1, c.2));
    }
    let counted = cells.len();
    let reader = open_reader(&setup);
    let ((_, _, anchors), took) = timed(|| reader.navmeshes_anchored(&around));
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for anchor in &anchors {
        *by_kind.entry(format!("{:?}", anchor.kind)).or_default() += 1;
    }
    println!(
        "FOLLOWUP_ANCHORS {counted} cells, {} anchors in {took:.0} ms: {by_kind:?}",
        anchors.len()
    );
}

/// The time of the game's side: the setup reader's read of the cells mods
/// touch, then the batch read for the ring of the cells given in
/// `PROBE_CELLS` (`x,y;x,y;...`, default some stacked places), each timed.
/// Read only; not in the build before the batch read existed.
#[test]
#[ignore = "reads the real setup"]
fn followup_official_batch() {
    use mallet_engine::world::setup::SetupReader;
    use mallet_engine::world::snapshot::PlaceKey;
    use mallet_engine::world::source::{CellChoice, WorldReader, WorldScope};
    let setup = setup();
    let mut reader = SetupReader::new(&setup.options).unwrap();
    let mut scope = WorldScope::default();
    let place = PlaceKey::World("Tamriel".to_owned());
    scope
        .places
        .insert(place.clone(), CellChoice::TouchedByMods);
    let (mut snapshot, took) = timed(|| reader.read(&scope));
    let data = &snapshot.places[&place];
    println!(
        "FOLLOWUP_READ {took:.0} ms, {} cells, {} judged",
        data.cells.len(),
        data.scope.len()
    );
    let given: Vec<(i32, i32)> = std::env::var("PROBE_CELLS")
        .unwrap_or_else(|_| "42,-23;44,-14;-7,-15;10,-24;9,-25;19,-17;2,-27".to_owned())
        .split(';')
        .filter_map(|pair| {
            let (x, y) = pair.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect();
    let mut wanted = BTreeSet::new();
    for (x, y) in &given {
        for dx in -1..=1 {
            for dy in -1..=1 {
                wanted.insert((x + dx, y + dy));
            }
        }
    }
    let wanted_all = BTreeMap::from([(place.clone(), wanted.clone())]);
    let ((), batch) = timed(|| {
        mallet_engine::world::source::WorldReader::read_official(
            &mut reader,
            &mut snapshot,
            &wanted_all,
        )
    });
    println!(
        "FOLLOWUP_BATCH {} wanted cells of {} named: {batch:.0} ms",
        wanted.len(),
        given.len()
    );
}

/// The two ways of giving the engine the game's side must give the same
/// bytes on the real setup: the game alone read for every cell up front (as
/// before the batch) against the engine's own batch for the cells with
/// damage. Also times both reads. Read only.
#[test]
#[ignore = "reads the real setup"]
fn followup_equivalence() {
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::pool::Cores;
    use mallet_engine::world::run::{WorldRequest, WorldServices, run_world};
    use mallet_engine::world::setup::SetupReader;
    use mallet_engine::world::snapshot::PlaceKey;
    use mallet_engine::world::source::{CellChoice, FixedReader, WorldReader, WorldScope};
    let setup = setup();
    let place = PlaceKey::World("Tamriel".to_owned());
    let mut scope = WorldScope::default();
    scope
        .places
        .insert(place.clone(), CellChoice::TouchedByMods);
    let (mut reader, models) = SetupReader::for_options(&setup.options).unwrap();
    let (mut everywhere, t_read) = timed(|| reader.read(&scope));
    let all: BTreeSet<(i32, i32)> = everywhere.places[&place].cells.keys().copied().collect();
    let ((), t_all) = timed(|| {
        reader.read_official(
            &mut everywhere,
            &BTreeMap::from([(place.clone(), all.clone())]),
        )
    });
    println!(
        "EQUIV read {t_read:.0} ms, the game alone for all {} cells {t_all:.0} ms",
        all.len()
    );
    let run = |reader: Box<dyn WorldReader>| {
        let mut request = WorldRequest::new(scope.clone());
        request.cores = Cores::Exact(12);
        run_world(
            WorldServices {
                reader,
                models: Arc::clone(&models),
                detector: Arc::new(AuditDetector::new()),
                cache: None,
            },
            &request,
            &Arc::new(mallet_engine::world::pool::Control::new()),
            None,
        )
    };
    let (first, t_first) = timed(|| run(Box::new(FixedReader::new(everywhere))));
    let (second, t_second) = timed(|| {
        run(Box::new(
            SetupReader::new(&setup.options).expect("the setup is known"),
        ))
    });
    let bytes = |outcome: &mallet_engine::world::run::WorldOutcome| {
        serde_json::to_string(&outcome.results.iter().collect::<Vec<_>>()).unwrap()
    };
    println!(
        "EQUIV every cell up front {t_first:.0} ms ({} cells), the batch {t_second:.0} ms ({} cells, game alone {} ms for {} cells)",
        first.results.len(),
        second.results.len(),
        second.summary.official_ms,
        second.summary.official_cells
    );
    println!(
        "EQUIV identical bytes: {} ({} bytes)",
        bytes(&first) == bytes(&second),
        bytes(&first).len()
    );
    assert_eq!(bytes(&first), bytes(&second));
}

/// What stands behind each cell of `PROBE_CELLS` (`x,y;x,y;...`) that the
/// audit flags: the versions of its meshes and who wrote them, whether a mod
/// changed the land, the solid objects of mods in the cell and its ring, the
/// models among them that could not be read, and what the audit found.
/// Read only; for sorting the flagged cells into real damage, edge cells,
/// ruin shells and the rest.
#[test]
#[ignore = "reads the real setup"]
fn followup_cells() {
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::detect::TriangleClass;
    use mallet_engine::world::pool::Cores;
    use mallet_engine::world::run::{WorldRequest, WorldServices, run_world};
    use mallet_engine::world::setup::SetupReader;
    use mallet_engine::world::snapshot::{OfficialLand, PlaceKey};
    use mallet_engine::world::source::{FixedReader, WorldReader, WorldScope};
    let setup = setup();
    let cells: Vec<(i32, i32)> = std::env::var("PROBE_CELLS")
        .unwrap_or_default()
        .split(';')
        .filter_map(|pair| {
            let (x, y) = pair.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect();
    let place = PlaceKey::World("Tamriel".to_owned());
    let (mut reader, models) = SetupReader::for_options(&setup.options).unwrap();
    let scope = WorldScope::cells("Tamriel", cells.iter().copied());
    let mut snapshot = reader.read(&scope);
    let mut wanted = BTreeSet::new();
    for (x, y) in &cells {
        for dx in -1..=1 {
            for dy in -1..=1 {
                wanted.insert((x + dx, y + dy));
            }
        }
    }
    reader.read_official(&mut snapshot, &BTreeMap::from([(place.clone(), wanted)]));
    let mut request = WorldRequest::new(scope);
    request.cores = Cores::Exact(4);
    let outcome = run_world(
        WorldServices {
            reader: Box::new(FixedReader::new(snapshot.clone())),
            models: Arc::clone(&models),
            detector: Arc::new(AuditDetector::new()),
            cache: None,
        },
        &request,
        &Arc::new(mallet_engine::world::pool::Control::new()),
        None,
    );
    for cell in &cells {
        let Some(data) = snapshot.cell(&place, *cell) else {
            println!("CELL {},{}: not read", cell.0, cell.1);
            continue;
        };
        let meshes: Vec<String> = data
            .navmeshes
            .iter()
            .map(|m| {
                format!(
                    "{}{}:{}({} tri)",
                    m.plugin,
                    if m.used { "*" } else { "" },
                    m.id.local_id,
                    m.triangles.len()
                )
            })
            .collect();
        let land = match data.official.as_ref().map(|o| &o.land) {
            Some(OfficialLand::Same) => "land as the game's".to_owned(),
            Some(OfficialLand::Differs(Some(_))) => "a mod changed the land".to_owned(),
            Some(OfficialLand::Differs(None)) => "a mod added the land".to_owned(),
            None => "land not compared".to_owned(),
        };
        let mut unread: BTreeMap<String, usize> = BTreeMap::new();
        let mut modded: BTreeMap<String, usize> = BTreeMap::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                let Some(near) = snapshot.cell(&place, (cell.0 + dx, cell.1 + dy)) else {
                    continue;
                };
                for object in &near.objects {
                    let Some(model) = &object.model else {
                        continue;
                    };
                    if models.read(model).is_none() {
                        *unread
                            .entry(format!("{model} ({})", object.object.plugin))
                            .or_default() += 1;
                    }
                    if !is_official_name(&object.object.plugin) {
                        *modded.entry(object.object.plugin.clone()).or_default() += 1;
                    }
                }
            }
        }
        // The solid things mods placed in the cell itself, by model.
        let mut own: BTreeMap<String, usize> = BTreeMap::new();
        for object in &data.objects {
            if let Some(model) = &object.model
                && !is_official_name(&object.object.plugin)
            {
                *own.entry(format!("{model} ({})", object.object.plugin))
                    .or_default() += 1;
            }
        }
        let own: Vec<(String, usize)> = {
            let mut list: Vec<(String, usize)> = own.into_iter().collect();
            list.sort_by_key(|entry| std::cmp::Reverse(entry.1));
            list.truncate(10);
            list
        };
        // Where the objects with a model named in PROBE_MODEL stand (any owner).
        if let Ok(wanted) = std::env::var("PROBE_MODEL") {
            for object in (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| (cell.0 + dx, cell.1 + dy)))
                .filter_map(|near| snapshot.cell(&place, near))
                .flat_map(|near| near.objects.iter())
            {
                if object
                    .model
                    .as_deref()
                    .is_some_and(|model| model.contains(&wanted))
                {
                    println!(
                        "OBJECT {},{}: {} {} at {:?} turned {:?} scale {} bounds {:?} kind {:?}",
                        cell.0,
                        cell.1,
                        object.model.as_deref().unwrap_or(""),
                        object.object.plugin,
                        object.object.position,
                        object.object.rotation,
                        object.object.scale,
                        object.bounds,
                        object.kind
                    );
                }
            }
            if let Some(ground) = &data.ground {
                println!(
                    "LAND {},{}: heights from {:?} to {:?}",
                    cell.0,
                    cell.1,
                    ground.heights.iter().min(),
                    ground.heights.iter().max()
                );
            }
        }
        let found = outcome.results.get(&(place.clone(), *cell));
        let (buried, inside, not_judged) = found.map_or((0, 0, 0), |f| {
            (
                f.count(TriangleClass::Buried),
                f.count(TriangleClass::InObject),
                f.count(TriangleClass::NotJudged),
            )
        });
        let hit_meshes: Vec<String> = found
            .into_iter()
            .flat_map(|f| &f.hits)
            .flat_map(|hit| {
                hit.meshes.iter().map(move |m| {
                    format!(
                        "{:?} {} {} x{}",
                        hit.class,
                        m.navmesh,
                        m.plugin,
                        m.triangles.len()
                    )
                })
            })
            .collect();
        println!(
            "CELL {},{}: buried {buried} inside {inside} not judged {not_judged}; meshes {meshes:?}; {land}; mods' solid things near {modded:?}; unread models near {unread:?}; hits {hit_meshes:?}; solid things of mods in the cell {own:?}",
            cell.0, cell.1
        );
    }
}

/// The corners and the map frame of Tamriel as the game's own plugin gives
/// them, to tell edge cells. Read only.
#[test]
#[ignore = "reads the real setup"]
fn followup_bounds() {
    let setup = setup();
    let (name, path) = setup.plugins.first().expect("a plugin").clone();
    let request = Request {
        flat: &[],
        nested: &[*b"WRLD"],
        nested_records: &[*b"WRLD"],
        nested_overrides: &[],
    };
    let file = File::open(&path).unwrap();
    let read = plugin::read_request_where(&mut BufReader::new(file), &request, &|_| false).unwrap();
    for record in &read.records {
        if &record.signature != b"WRLD" || edid(record).as_deref() != Some("Tamriel") {
            continue;
        }
        let float = |data: &[u8], at: usize| {
            data.get(at..at + 4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        };
        for signature in [b"NAM0", b"NAM9"] {
            if let Some(data) = record.first(signature) {
                println!(
                    "BOUNDS {} {}: {:?} {:?} in cells {:?} {:?}",
                    name,
                    String::from_utf8_lossy(signature),
                    float(data, 0),
                    float(data, 4),
                    float(data, 0).map(|v| (v / 4096.0).floor()),
                    float(data, 4).map(|v| (v / 4096.0).floor()),
                );
            }
        }
        if let Some(data) = record.first(b"MNAM") {
            let int = |at: usize| {
                data.get(at..at + 2)
                    .map(|b| i16::from_le_bytes(b.try_into().unwrap()))
            };
            println!(
                "BOUNDS MNAM usable {:?} x {:?}, north-west cell {:?},{:?}, south-east cell {:?},{:?}",
                data.get(0..4)
                    .map(|b| i32::from_le_bytes(b.try_into().unwrap())),
                data.get(4..8)
                    .map(|b| i32::from_le_bytes(b.try_into().unwrap())),
                int(8),
                int(10),
                int(12),
                int(14)
            );
        }
    }
}
