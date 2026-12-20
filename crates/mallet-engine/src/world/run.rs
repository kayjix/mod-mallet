//! One run of the tile engine, from the read to the results (ADR 0124).
//!
//! A run is started by the user's button and ends when its work is done or
//! stopped. Its steps:
//!
//! 1. **Read** the setup once for the whole scope, one thread.
//! 2. **Plan**: cut the cells to judge into tiles, fingerprint every cell,
//!    take the results kept for cells whose inputs are unchanged. A kept
//!    result that holds damage is trusted only if what the game alone has
//!    around the cell is as it was ([`official_side`]): that is read for
//!    those cells alone.
//! 3. **Detect**: the tiles that still have cells to judge run in parallel,
//!    each cell on its own, with the model surfaces read once and shared.
//!    A cell where damage was found is judged a second time against what the
//!    game alone has around it, read in one small batch for those cells and
//!    their ring: the game's own damage is not a mod's. Every tile's results
//!    are kept when the second look is done, a stopped run keeps what it
//!    finished.
//! 4. **Save** the fingerprints of the cells that were judged.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::cache::{KeptCell, PlaceStore, StoredCell, WorldCache, parse_cell_key};
use super::detect::{
    CellDetection, CellDetector, CellInput, OfficialInput, SolidObject, TriangleClass,
};
use super::fingerprint::{Fingerprints, official_side};
use super::hash::Hash128;
use super::models::{ModelCache, ModelSource};
use super::pool::Cores;
use super::pool::{Control, logical_cores, run_indexed, worker_count};
use super::snapshot::{Cell, CellData, OfficialLand, PlaceKey, WorldObject, WorldSnapshot};
use super::source::{WorldReader, WorldScope};
use super::tiles::{DEFAULT_TILE_SIZE, TileId, clamp_size, tile_of};
use mallet_analysis::navmesh_repair::Roads;
use mallet_core::facts::navmeshes::GroundCell;

/// Where a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Not started.
    #[default]
    Waiting,
    /// Reading the setup.
    Reading,
    /// Cutting into tiles and looking at what is kept.
    Planning,
    /// Judging cells.
    Detecting,
    /// Keeping the fingerprints.
    Saving,
    /// All work done.
    Finished,
    /// Stopped by the user before all work was done.
    Stopped,
    /// The run could not be started (no thread); nothing was done.
    Failed,
}

/// How far a run is, for the window to show: `cells_done` of `cells_total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Progress {
    /// Where the run is.
    pub phase: Phase,
    /// Whether the workers are waiting.
    pub paused: bool,
    /// The cells to judge. Known once planning is done.
    pub cells_total: u32,
    /// The cells judged so far, kept results included.
    pub cells_done: u32,
    /// Of those, the cells whose result was kept from an earlier run.
    pub cells_cached: u32,
    /// The tiles with cells still to judge when the run started.
    pub tiles_total: u32,
    /// Of those, the tiles done.
    pub tiles_done: u32,
}

/// What the window is told while a run goes on.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WorldEvent {
    /// The run moved on. Sent when the phase changes and at most a few times
    /// a second while cells are judged.
    Progress(Progress),
    /// The run ended.
    Finished(RunSummary),
}

/// Receives the events of a run, on whatever thread they happen. It must
/// return quickly.
pub type EventSink = Arc<dyn Fn(&WorldEvent) + Send + Sync>;

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum RunState {
    /// Every cell was judged or taken from the results kept.
    #[default]
    Finished,
    /// The user stopped it. What was done is kept.
    Stopped,
    /// It went through, but some cells could not be judged (they have no
    /// result; see `cells_failed`).
    Incomplete,
    /// The run did not happen: its thread could not be started.
    Failed,
}

/// What a run did, in numbers. Timings are for people to read; they are not
/// part of the results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct RunSummary {
    /// How it ended.
    pub state: RunState,
    /// The cells to judge.
    pub cells_total: u32,
    /// The cells that have a result now.
    pub cells_done: u32,
    /// Of those, taken from earlier runs.
    pub cells_cached: u32,
    /// Of those, judged now.
    pub cells_detected: u32,
    /// Cells whose detection failed; they have no result.
    pub cells_failed: u32,
    /// Tiles that had cells to judge.
    pub tiles_run: u32,
    /// Threads used.
    pub workers: u32,
    /// Models read from the game's files (each once).
    pub models_read: u32,
    /// Milliseconds spent reading the setup.
    pub read_ms: u64,
    /// Milliseconds spent judging.
    pub detect_ms: u64,
    /// Megabytes the one shared read holds, roughly.
    pub read_megabytes: u64,
    /// Milliseconds spent reading what the game alone has, in the batches
    /// for the cells with damage (also counted in the judging).
    pub official_ms: u64,
    /// How many cells those batches asked for.
    pub official_cells: u32,
    /// How many cells of the worlds in scope have paths the game uses,
    /// whether the scope chose them or not.
    pub cells_with_paths: u32,
}

/// What a run returns.
#[derive(Debug, Clone, Default)]
pub struct WorldOutcome {
    /// The result of every cell that has one, by place and cell. Equal input
    /// gives equal results, whatever the number of threads.
    pub results: BTreeMap<(PlaceKey, Cell), CellDetection>,
    /// How the run went.
    pub summary: RunSummary,
}

/// What a run is asked to do.
#[derive(Debug, Clone)]
pub struct WorldRequest {
    /// Which cells to judge.
    pub scope: WorldScope,
    /// The edge of a tile in cells.
    pub tile_size: u32,
    /// How many cores to use.
    pub cores: Cores,
    /// Most megabytes the run may use, if any. Holds the number of workers
    /// back; the one read comes first.
    pub memory_budget_megabytes: Option<u64>,
    /// Whether the workers ask for the system's lowest priority. On by
    /// default: a run must not make the game or the window stutter.
    pub low_priority: bool,
    /// Judge every cell again, whatever is kept.
    pub force: bool,
    /// The logical cores of the machine, if not to be asked of the system
    /// (for tests).
    pub logical_cores: Option<usize>,
}

impl WorldRequest {
    /// A request for `scope` with the defaults.
    #[must_use]
    pub fn new(scope: WorldScope) -> Self {
        Self {
            scope,
            tile_size: DEFAULT_TILE_SIZE,
            cores: Cores::default(),
            memory_budget_megabytes: None,
            low_priority: true,
            force: false,
            logical_cores: None,
        }
    }
}

/// What a run works with.
pub struct WorldServices {
    /// Reads the setup.
    pub reader: Box<dyn WorldReader>,
    /// Reads model surfaces.
    pub models: Arc<dyn ModelSource>,
    /// Judges cells.
    pub detector: Arc<dyn CellDetector>,
    /// Keeps results and fingerprints between runs; `None` keeps nothing.
    pub cache: Option<WorldCache>,
}

/// Tells the window how far the run is.
struct Tracker {
    state: Mutex<(Progress, Instant)>,
    sink: Option<EventSink>,
    control: Arc<Control>,
}

impl Tracker {
    fn new(sink: Option<EventSink>, control: Arc<Control>) -> Self {
        Self {
            state: Mutex::new((Progress::default(), Instant::now())),
            sink,
            control,
        }
    }

    fn get(&self) -> Progress {
        let mut progress = self
            .state
            .lock()
            .map_or_else(|_| Progress::default(), |state| state.0);
        progress.paused = self.control.is_paused();
        progress
    }

    /// Changes the progress and tells the sink: always when `always`, else
    /// at most every 100 milliseconds.
    fn change(&self, always: bool, change: impl FnOnce(&mut Progress)) {
        let (snapshot, send) = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            change(&mut state.0);
            let due = always || state.1.elapsed() >= Duration::from_millis(100);
            if due {
                state.1 = Instant::now();
            }
            (state.0, due)
        };
        if send && let Some(sink) = &self.sink {
            let mut progress = snapshot;
            progress.paused = self.control.is_paused();
            sink(&WorldEvent::Progress(progress));
        }
    }
}

/// What a damaged result is kept under when the second pass did not get to
/// judge it: no game's side ever hashes to this, so the cell is judged again
/// by the next run, and a check sees that it differs.
const NOT_JUDGED_ALONE: Hash128 = Hash128(1);

/// A cell to judge, the hash its result is kept under and the result kept
/// under it, if there is one.
type PlannedCell = (Cell, Hash128, Option<KeptCell>);

/// One tile with cells still to judge.
struct TileWork {
    tile: TileId,
    /// The cells to judge, with the hash their result will be kept under.
    misses: Vec<(Cell, Hash128)>,
    /// The results kept and still good.
    kept: BTreeMap<Cell, KeptCell>,
}

struct TileDone {
    detected: Vec<(Cell, Hash128, CellDetection)>,
}

/// The finished work of tile number `index`, if it did not fail.
fn finished_of(done: &[Option<TileDone>], index: usize) -> Option<&TileDone> {
    done.get(index)?.as_ref()
}

/// The solid at `world_object`, with the surface of its model.
fn solid_of<'a>(world_object: &'a WorldObject, models: &ModelCache) -> SolidObject<'a> {
    SolidObject {
        object: &world_object.object,
        mesh: world_object
            .model
            .as_deref()
            .and_then(|path| models.get(path)),
        bounds: world_object.bounds.as_ref(),
        kind: world_object.kind,
        passable: world_object.passable,
        model: world_object.model.as_deref(),
    }
}

/// The cells whose objects the detector looks at for `cell`: the cell and,
/// outside, its ring, in a fixed order.
fn reach(place: &PlaceKey, cell: Cell) -> impl Iterator<Item = Cell> {
    let reach = i32::from(!place.is_interior());
    (-reach..=reach).flat_map(move |dy| {
        (-reach..=reach).map(move |dx| (cell.0.saturating_add(dx), cell.1.saturating_add(dy)))
    })
}

/// The objects of the cell and its ring of neighbours, in a fixed order.
fn objects_of<'a>(
    snapshot: &'a WorldSnapshot,
    place: &PlaceKey,
    cell: Cell,
    models: &ModelCache,
) -> Vec<SolidObject<'a>> {
    let mut objects = Vec::new();
    for near in reach(place, cell) {
        let Some(neighbour) = snapshot.cell(place, near) else {
            continue;
        };
        objects.extend(
            neighbour
                .objects
                .iter()
                .map(|solid| solid_of(solid, models)),
        );
    }
    objects
}

/// The same objects as the game alone has them: what the setup has, less
/// what a mod added or changed, plus the game's own versions of those. Each
/// neighbour's objects stay sorted by their identity.
fn official_objects_of<'a>(
    snapshot: &'a WorldSnapshot,
    place: &PlaceKey,
    cell: Cell,
    models: &ModelCache,
) -> Vec<SolidObject<'a>> {
    let mut objects = Vec::new();
    for near in reach(place, cell) {
        let Some(neighbour) = snapshot.cell(place, near) else {
            continue;
        };
        let Some(official) = &neighbour.official else {
            objects.extend(
                neighbour
                    .objects
                    .iter()
                    .map(|solid| solid_of(solid, models)),
            );
            continue;
        };
        let mut here: Vec<&WorldObject> = neighbour
            .objects
            .iter()
            .filter(|solid| !official.removed.contains(&solid.object.id))
            .chain(&official.added)
            .collect();
        here.sort_by(|a, b| a.object.id.cmp(&b.object.id));
        objects.extend(here.into_iter().map(|solid| solid_of(solid, models)));
    }
    objects
}

/// The ground of the cells around `cell` (not the cell itself), in the order
/// of [`reach`], as `ground_of` gives it.
fn ring_ground_of<'a>(
    snapshot: &'a WorldSnapshot,
    place: &PlaceKey,
    cell: Cell,
    ground_of: impl Fn(&'a CellData) -> Option<&'a GroundCell>,
) -> Vec<&'a GroundCell> {
    reach(place, cell)
        .filter(|near| *near != cell)
        .filter_map(|near| snapshot.cell(place, near))
        .filter_map(ground_of)
        .collect()
}

/// Whether a result holds damage, so that what the game alone has around the
/// cell took part in it (or would have, if it was not read yet).
fn damaged(detection: &CellDetection) -> bool {
    detection.count(TriangleClass::Buried)
        + detection.count(TriangleClass::InObject)
        + detection.count(TriangleClass::Floating)
        + detection.inherited
        > 0
}

/// The cells of `cells` and their neighbours that do not have what the game
/// alone has yet, by place.
fn missing_official<'a>(
    snapshot: &WorldSnapshot,
    cells: impl IntoIterator<Item = (&'a PlaceKey, Cell)>,
) -> BTreeMap<PlaceKey, BTreeSet<Cell>> {
    let mut wanted: BTreeMap<PlaceKey, BTreeSet<Cell>> = BTreeMap::new();
    for (place, cell) in cells {
        for near in reach(place, cell) {
            // A neighbour the setup has nothing in may still hold objects of the
            // game's.
            if snapshot
                .cell(place, near)
                .is_none_or(|data| data.official.is_none())
            {
                wanted.entry(place.clone()).or_default().insert(near);
            }
        }
    }
    wanted
}

/// Reads what the game alone has for the cells of `cells` and their
/// neighbours that lack it ([`missing_official`]) into `snapshot`, and
/// counts the cells and the time in `summary`.
fn read_missing_official<'a>(
    services: &mut WorldServices,
    snapshot: &mut WorldSnapshot,
    summary: &mut RunSummary,
    cells: impl IntoIterator<Item = (&'a PlaceKey, Cell)>,
) {
    let wanted = missing_official(snapshot, cells);
    if wanted.is_empty() {
        return;
    }
    let asked = Instant::now();
    summary.official_cells = summary.official_cells.saturating_add(count_of(&wanted));
    services.reader.read_official(snapshot, &wanted);
    summary.official_ms = summary.official_ms.saturating_add(elapsed_ms(asked));
}

/// The roads of the cell and the ring of cells around it.
fn roads_of(snapshot: &WorldSnapshot, place: &PlaceKey, cell: Cell) -> Roads {
    let mut roads = Roads::new();
    for near in reach(place, cell) {
        if let Some(grid) = snapshot
            .cell(place, near)
            .and_then(|data| data.roads.as_ref())
        {
            roads.insert(near, grid.clone());
        }
    }
    roads
}

/// What the detector gets for `cell`; with `official`, the second scene too
/// where the snapshot has it.
fn input_for<'a>(
    snapshot: &'a WorldSnapshot,
    place: &'a PlaceKey,
    cell: Cell,
    models: &ModelCache,
    official: bool,
) -> Option<CellInput<'a>> {
    let data = snapshot.cell(place, cell)?;
    // What no cut may come close to, in the cell and the ring around it.
    let anchors: Vec<_> = reach(place, cell)
        .filter_map(|near| snapshot.cell(place, near))
        .flat_map(|neighbour| neighbour.anchors.iter())
        .collect();
    let official = data
        .official
        .as_ref()
        .filter(|_| official)
        .map(|official| OfficialInput {
            navmeshes: official
                .meshes
                .iter()
                .filter_map(|slot| data.navmeshes.get(*slot))
                .collect(),
            ground: match &official.land {
                OfficialLand::Same => data.ground.as_ref(),
                OfficialLand::Differs(ground) => ground.as_ref(),
            },
            ring_ground: ring_ground_of(snapshot, place, cell, |near| {
                match near.official.as_ref().map(|official| &official.land) {
                    Some(OfficialLand::Differs(ground)) => ground.as_ref(),
                    _ => near.ground.as_ref(),
                }
            }),
            objects: official_objects_of(snapshot, place, cell, models),
        });
    Some(CellInput {
        place,
        cell,
        navmeshes: &data.navmeshes,
        ground: data.ground.as_ref(),
        ring_ground: ring_ground_of(snapshot, place, cell, |near| near.ground.as_ref()),
        roads: roads_of(snapshot, place, cell),
        destinations: &data.destinations,
        anchors,
        objects: objects_of(snapshot, place, cell, models),
        official,
    })
}

/// Runs the engine to the end (or until `control` stops it), on this
/// thread and the workers it starts. Use [`WorldRun::start`] to run it in
/// the background.
pub fn run_world(
    mut services: WorldServices,
    request: &WorldRequest,
    control: &Arc<Control>,
    sink: Option<EventSink>,
) -> WorldOutcome {
    let tracker = Tracker::new(sink, Arc::clone(control));
    run_with(&mut services, request, control, &tracker)
}

/// A run that tells `tracker` how it goes.
fn run_with(
    services: &mut WorldServices,
    request: &WorldRequest,
    control: &Arc<Control>,
    tracker: &Tracker,
) -> WorldOutcome {
    let outcome = run_inner(services, request, control, tracker);
    tracker.change(true, |progress| {
        progress.phase = match outcome.summary.state {
            RunState::Finished | RunState::Incomplete => Phase::Finished,
            RunState::Stopped => Phase::Stopped,
            RunState::Failed => Phase::Failed,
        };
    });
    if let Some(sink) = &tracker.sink {
        sink(&WorldEvent::Finished(outcome.summary));
    }
    outcome
}

#[allow(clippy::too_many_lines)]
fn run_inner(
    services: &mut WorldServices,
    request: &WorldRequest,
    control: &Arc<Control>,
    tracker: &Tracker,
) -> WorldOutcome {
    let size = clamp_size(request.tile_size);
    let detector = services.detector.version().to_owned();
    let mut summary = RunSummary::default();
    let stopped = |mut outcome: WorldOutcome| {
        outcome.summary.state = RunState::Stopped;
        outcome
    };

    // 1. Read.
    tracker.change(true, |progress| progress.phase = Phase::Reading);
    if !control.checkpoint() {
        return stopped(WorldOutcome::default());
    }
    let started = Instant::now();
    let mut snapshot = services.reader.read(&request.scope);
    summary.read_ms = elapsed_ms(started);
    summary.read_megabytes = snapshot.approx_bytes / 1_048_576;
    if !control.checkpoint() {
        return stopped(WorldOutcome {
            summary,
            ..WorldOutcome::default()
        });
    }

    // 2. Plan.
    tracker.change(true, |progress| progress.phase = Phase::Planning);
    let fingerprints = Fingerprints::of(&snapshot);
    let mut tiles: BTreeMap<TileId, Vec<Cell>> = BTreeMap::new();
    for (place, data) in &snapshot.places {
        for &cell in &data.scope {
            if snapshot
                .cell(place, cell)
                .is_some_and(super::snapshot::CellData::has_navmesh)
            {
                tiles
                    .entry(tile_of(place, cell, size))
                    .or_default()
                    .push(cell);
            }
        }
    }
    let mut results: BTreeMap<(PlaceKey, Cell), CellDetection> = BTreeMap::new();
    let mut work: Vec<TileWork> = Vec::new();
    let mut effective_of: BTreeMap<(PlaceKey, Cell), Hash128> = BTreeMap::new();
    // What the game alone had around each cell whose result holds damage.
    let mut official_of: BTreeMap<(PlaceKey, Cell), Hash128> = BTreeMap::new();
    let mut cells_total = 0u32;
    // Per tile: the cells, each with the result kept under its inputs, if any.
    let mut planned: Vec<(TileId, Vec<PlannedCell>)> = Vec::new();
    for (tile, cells) in &tiles {
        let kept_all = match (&services.cache, request.force) {
            (Some(cache), false) => cache.load_tile(tile, size, &detector),
            _ => BTreeMap::new(),
        };
        let mut entries = Vec::new();
        for &cell in cells {
            cells_total += 1;
            let effective = fingerprints.effective(&tile.place, cell, &detector);
            effective_of.insert((tile.place.clone(), cell), effective);
            let found = kept_all
                .get(&cell)
                .filter(|found| found.effective == effective)
                .cloned();
            entries.push((cell, effective, found));
        }
        planned.push((tile.clone(), entries));
    }
    // A kept result that holds damage was judged against the game's side as
    // it was then. It is good while the setup's side and the game's side are
    // both as they were: the game's side is read for these cells alone.
    {
        let rechecked: Vec<(&PlaceKey, Cell)> = planned
            .iter()
            .flat_map(|(tile, entries)| {
                entries
                    .iter()
                    .filter(|(_, _, found)| found.as_ref().is_some_and(|k| damaged(&k.detection)))
                    .map(move |(cell, _, _)| (&tile.place, *cell))
            })
            .collect();
        if !rechecked.is_empty() && control.checkpoint() {
            read_missing_official(
                services,
                &mut snapshot,
                &mut summary,
                rechecked.iter().copied(),
            );
        }
    }
    for (tile, entries) in planned {
        let mut misses = Vec::new();
        let mut kept = BTreeMap::new();
        for (cell, effective, found) in entries {
            match found {
                Some(found)
                    if !damaged(&found.detection)
                        || found.official == official_side(&snapshot, &tile.place, cell) =>
                {
                    if damaged(&found.detection) {
                        official_of.insert((tile.place.clone(), cell), found.official);
                    }
                    results.insert((tile.place.clone(), cell), found.detection.clone());
                    kept.insert(cell, found);
                }
                _ => misses.push((cell, effective)),
            }
        }
        if !misses.is_empty() {
            work.push(TileWork {
                tile: tile.clone(),
                misses,
                kept,
            });
        }
    }
    let cells_cached = u32::try_from(results.len()).unwrap_or(u32::MAX);
    summary.cells_total = cells_total;
    summary.cells_with_paths = snapshot
        .places
        .values()
        .map(|place| place.with_paths)
        .fold(0u32, u32::saturating_add);
    summary.cells_cached = cells_cached;
    summary.tiles_run = u32::try_from(work.len()).unwrap_or(u32::MAX);
    tracker.change(true, |progress| {
        progress.cells_total = cells_total;
        progress.cells_cached = cells_cached;
        progress.cells_done = cells_cached;
        progress.tiles_total = summary.tiles_run;
        progress.tiles_done = 0;
        progress.phase = Phase::Detecting;
    });

    // 3. Detect.
    let logical = request.logical_cores.unwrap_or_else(logical_cores);
    let workers = worker_count(
        request.cores,
        logical,
        request.memory_budget_megabytes,
        summary.read_megabytes,
        work.len(),
    );
    summary.workers = u32::try_from(workers).unwrap_or(u32::MAX);
    let model_cache = ModelCache::new(Arc::clone(&services.models));
    let failed = AtomicU32::new(0);
    // Which tiles were begun: a tile without a result that was begun failed,
    // whatever happened to the run after it; one that was not begun was
    // only not reached.
    let begun: Vec<AtomicBool> = work.iter().map(|_| AtomicBool::new(false)).collect();
    let detect_started = Instant::now();
    let done: Vec<Option<TileDone>> = run_indexed(
        work.len(),
        workers,
        request.low_priority,
        control,
        &|index| {
            if let Some(flag) = begun.get(index) {
                flag.store(true, Ordering::SeqCst);
            }
            let Some(item) = work.get(index) else {
                return TileDone {
                    detected: Vec::new(),
                };
            };
            let mut detected = Vec::new();
            for (cell, effective) in &item.misses {
                if !control.checkpoint() {
                    break;
                }
                let found = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    input_for(&snapshot, &item.tile.place, *cell, &model_cache, false)
                        .map(|input| services.detector.detect(&input))
                }));
                match found {
                    Ok(Some(detection)) => {
                        detected.push((*cell, *effective, detection));
                        tracker.change(false, |progress| progress.cells_done += 1);
                    }
                    _ => {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            tracker.change(false, |progress| progress.tiles_done += 1);
            TileDone { detected }
        },
    );
    let mut done = done;
    // The cells where damage was found are judged again against what the game
    // alone has around them: read now, for those cells and their ring only.
    let second: Vec<(usize, Vec<usize>)> = work
        .iter()
        .zip(&done)
        .enumerate()
        .filter_map(|(index, (_, finished))| {
            let slots: Vec<usize> = finished
                .as_ref()?
                .detected
                .iter()
                .enumerate()
                .filter(|(_, (_, _, detection))| damaged(detection))
                .map(|(slot, _)| slot)
                .collect();
            (!slots.is_empty()).then_some((index, slots))
        })
        .collect();
    // Which of these cells were really judged against the game alone: a stop
    // or a failure leaves the first judgement, which lacks that scene.
    let pending: BTreeSet<(PlaceKey, Cell)> = second
        .iter()
        .filter_map(|(index, slots)| Some((work.get(*index)?, finished_of(&done, *index)?, slots)))
        .flat_map(|(item, finished, slots)| {
            slots.iter().filter_map(move |slot| {
                Some((item.tile.place.clone(), finished.detected.get(*slot)?.0))
            })
        })
        .collect();
    let mut completed: BTreeSet<(PlaceKey, Cell)> = BTreeSet::new();
    if !second.is_empty() && control.checkpoint() {
        let cells: Vec<(&PlaceKey, Cell)> = second
            .iter()
            .filter_map(|(index, slots)| {
                Some((work.get(*index)?, finished_of(&done, *index)?, slots))
            })
            .flat_map(|(item, finished, slots)| {
                slots.iter().filter_map(move |slot| {
                    Some((&item.tile.place, finished.detected.get(*slot)?.0))
                })
            })
            .collect();
        read_missing_official(services, &mut snapshot, &mut summary, cells);
        let again: Vec<Vec<(usize, Option<CellDetection>)>> = run_indexed(
            second.len(),
            workers,
            request.low_priority,
            control,
            &|number| {
                let Some((index, slots)) = second.get(number) else {
                    return Vec::new();
                };
                let (Some(item), Some(finished)) = (work.get(*index), finished_of(&done, *index))
                else {
                    return Vec::new();
                };
                let mut found = Vec::new();
                for slot in slots {
                    let Some((cell, _, _)) = finished.detected.get(*slot) else {
                        continue;
                    };
                    if !control.checkpoint() {
                        continue;
                    }
                    // Nothing to judge against where the reader had nothing.
                    if snapshot
                        .cell(&item.tile.place, *cell)
                        .is_none_or(|data| data.official.is_none())
                    {
                        found.push((*slot, None));
                        continue;
                    }
                    let detection = std::panic::catch_unwind(AssertUnwindSafe(|| {
                        input_for(&snapshot, &item.tile.place, *cell, &model_cache, true)
                            .map(|input| services.detector.detect(&input))
                    }));
                    if let Ok(detection) = detection {
                        found.push((*slot, detection));
                    }
                }
                found
            },
        )
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect();
        for ((index, _), found) in second.iter().zip(again) {
            let (Some(item), Some(Some(finished))) = (work.get(*index), done.get_mut(*index))
            else {
                continue;
            };
            for (slot, detection) in found {
                if let Some((cell, _, _)) = finished.detected.get(slot) {
                    completed.insert((item.tile.place.clone(), *cell));
                }
                if let (Some(detection), Some(entry)) = (detection, finished.detected.get_mut(slot))
                {
                    entry.2 = detection;
                }
            }
        }
    }
    // Keep what each tile has, also when the run was stopped half way.
    for (item, finished) in work.iter().zip(&done) {
        let Some(finished) = finished else {
            continue;
        };
        for (cell, _, detection) in &finished.detected {
            if damaged(detection) {
                let key = (item.tile.place.clone(), *cell);
                let alone = if pending.contains(&key) && !completed.contains(&key) {
                    NOT_JUDGED_ALONE
                } else {
                    official_side(&snapshot, &item.tile.place, *cell)
                };
                official_of.insert(key, alone);
            }
        }
        if let Some(cache) = &services.cache {
            let mut all = item.kept.clone();
            for (cell, effective, detection) in &finished.detected {
                all.insert(
                    *cell,
                    KeptCell {
                        effective: *effective,
                        detection: detection.clone(),
                        official: official_of
                            .get(&(item.tile.place.clone(), *cell))
                            .copied()
                            .unwrap_or_default(),
                    },
                );
            }
            if let Err(error) = cache.save_tile(&item.tile, size, &detector, &all) {
                tracing::warn!(%error, "a tile's results could not be kept");
            }
        }
    }
    summary.detect_ms = elapsed_ms(detect_started);
    summary.models_read = u32::try_from(model_cache.counts().0).unwrap_or(u32::MAX);
    summary.cells_failed = failed.load(Ordering::Relaxed);
    let mut judged_now: Vec<(PlaceKey, Cell)> = Vec::new();
    for ((item, finished), began) in work.iter().zip(done).zip(&begun) {
        let Some(finished) = finished else {
            // A tile without a result: either its work failed as a whole, or
            // the run was stopped before it began. A stop is no failure: its
            // cells are only not done yet. A tile that was begun and has no
            // result failed, whether or not the run was stopped after it.
            if began.load(Ordering::SeqCst) || !control.is_cancelled() {
                summary.cells_failed = summary
                    .cells_failed
                    .saturating_add(u32::try_from(item.misses.len()).unwrap_or(u32::MAX));
            }
            continue;
        };
        for (cell, _, detection) in finished.detected {
            results.insert((item.tile.place.clone(), cell), detection);
            judged_now.push((item.tile.place.clone(), cell));
        }
    }
    summary.cells_detected = u32::try_from(judged_now.len()).unwrap_or(u32::MAX);
    summary.cells_done = u32::try_from(results.len()).unwrap_or(u32::MAX);

    // 4. Save the fingerprints of the cells that have a result.
    tracker.change(true, |progress| progress.phase = Phase::Saving);
    if let Some(cache) = &services.cache {
        let mut by_place: BTreeMap<&PlaceKey, Vec<Cell>> = BTreeMap::new();
        for (place, cell) in results.keys() {
            by_place.entry(place).or_default().push(*cell);
        }
        for (place, cells) in by_place {
            let mut store = cache
                .load_store(place)
                .filter(|store| store.detector == detector)
                .unwrap_or_else(|| PlaceStore::empty(place, &detector));
            for cell in cells.iter().copied() {
                if let (Some(fingerprint), Some(effective)) = (
                    fingerprints.cell(place, cell),
                    effective_of.get(&(place.clone(), cell)),
                ) {
                    store.set(
                        cell,
                        StoredCell {
                            fingerprint: *fingerprint,
                            effective: *effective,
                            official: official_of
                                .get(&(place.clone(), cell))
                                .copied()
                                .unwrap_or_default(),
                        },
                    );
                }
            }
            // The stamp says that every cell of the place was looked at under
            // these plugins. A run that did not judge every cell it was asked
            // to (it was stopped, or a cell failed), or only a part of what is
            // kept, cannot say that: the cells without a fresh result keep
            // the stamp (and so the doubt) they had.
            // A place the snapshot does not know, or a cell without data, is
            // not covered: only a cell known to have no mesh needs no result.
            let asked_all = snapshot.places.get(place).is_some_and(|data| {
                data.scope.iter().all(|cell| {
                    cells.contains(cell)
                        || snapshot
                            .cell(place, *cell)
                            .is_some_and(|data| !data.has_navmesh())
                })
            });
            let covered = asked_all
                && store
                    .cells
                    .keys()
                    .all(|key| parse_cell_key(key).is_some_and(|cell| cells.contains(&cell)));
            store.complete = covered;
            if covered {
                store.stamp.clone_from(&snapshot.stamp);
            }
            if let Err(error) = cache.save_store(place, &store) {
                tracing::warn!(%error, "the fingerprints of a place could not be kept");
            }
        }
    }
    summary.state = if control.is_cancelled() && summary.cells_done < summary.cells_total {
        RunState::Stopped
    } else if summary.cells_failed > 0 {
        RunState::Incomplete
    } else {
        RunState::Finished
    };
    tracker.change(true, |progress| progress.cells_done = summary.cells_done);
    WorldOutcome { results, summary }
}

/// How many cells `wanted` names in all.
fn count_of(wanted: &BTreeMap<PlaceKey, BTreeSet<Cell>>) -> u32 {
    let all: usize = wanted.values().map(BTreeSet::len).sum();
    u32::try_from(all).unwrap_or(u32::MAX)
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// How long a run will take, roughly, in seconds, for `cells` cells to
/// judge on `threads` threads. From the measurements of 2026-12-18 (one
/// read of about a second plus four milliseconds a cell, judging 44
/// milliseconds a cell, and a speed-up that stops at about three times with
/// the system's allocator).
#[must_use]
pub fn estimate_seconds(cells: u32, threads: usize) -> u32 {
    let cells = f64::from(cells);
    let speed_up = match threads {
        0 | 1 => 1.0,
        2 => 1.3,
        3..=5 => 2.2,
        6..=11 => 3.0,
        _ => 3.1,
    };
    let seconds = 1.0 + cells * 0.004 + cells * 0.044 / speed_up;
    // The estimate is a few seconds to a few minutes, far below u32.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rounded = seconds.ceil() as u32;
    rounded
}

/// A run in the background: the window starts it, watches its progress and
/// may pause, resume or stop it. Dropping the handle does not stop the run.
pub struct WorldRun {
    control: Arc<Control>,
    tracker: Arc<Tracker>,
    thread: Mutex<Option<JoinHandle<WorldOutcome>>>,
}

impl WorldRun {
    /// Starts a run on a thread of its own and returns at once. `sink`, if
    /// any, is told of every step.
    #[must_use]
    pub fn start(services: WorldServices, request: WorldRequest, sink: Option<EventSink>) -> Self {
        let control = Arc::new(Control::new());
        let tracker = Arc::new(Tracker::new(sink, Arc::clone(&control)));
        let thread = {
            let control = Arc::clone(&control);
            let tracker = Arc::clone(&tracker);
            std::thread::Builder::new()
                .name("mallet-world".to_owned())
                .spawn(move || {
                    if request.low_priority {
                        let _ = thread_priority::set_current_thread_priority(
                            thread_priority::ThreadPriority::Min,
                        );
                    }
                    let mut services = services;
                    run_with(&mut services, &request, &control, &tracker)
                })
                .ok()
        };
        if thread.is_none() {
            // The run did not happen. Say so, so that the window does not
            // wait for a run that never starts.
            let summary = RunSummary {
                state: RunState::Failed,
                ..RunSummary::default()
            };
            tracker.change(true, |progress| progress.phase = Phase::Failed);
            if let Some(sink) = &tracker.sink {
                sink(&WorldEvent::Finished(summary));
            }
        }
        Self {
            control,
            tracker,
            thread: Mutex::new(thread),
        }
    }

    /// How far the run is.
    #[must_use]
    pub fn progress(&self) -> Progress {
        self.tracker.get()
    }

    /// Stops the run after the cells being judged. What was done is kept.
    pub fn cancel(&self) {
        self.control.cancel();
    }

    /// Makes the workers wait before their next cell.
    pub fn pause(&self) {
        self.control.pause();
    }

    /// Lets the workers go on.
    pub fn resume(&self) {
        self.control.resume();
    }

    /// Whether the run has ended.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.thread.lock().map_or(true, |thread| {
            thread.as_ref().is_none_or(JoinHandle::is_finished)
        })
    }

    /// Waits for the run to end and returns what it found. `None` if the
    /// results were taken before or the run's thread failed.
    #[must_use]
    pub fn wait(&self) -> Option<WorldOutcome> {
        let handle = self.thread.lock().ok()?.take()?;
        handle.join().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_estimate_grows_with_cells_and_shrinks_with_threads() {
        assert!(estimate_seconds(1680, 12) < estimate_seconds(1680, 2));
        assert!(estimate_seconds(100, 12) < estimate_seconds(1680, 12));
        assert!(estimate_seconds(0, 1) >= 1);
        // The measured job: 1,680 cells on 12 threads took about 24 s
        // without the read; the estimate is of that order.
        let seconds = estimate_seconds(1680, 12);
        assert!((20..=45).contains(&seconds), "{seconds}");
    }
}
