//! The module "Mallet your world" as the window drives it (ADR 0124): one
//! run at a time, started by the user's button, paused, stopped, and read
//! while it goes on or after it ended.
//!
//! A run has two parts. First the tile engine judges the cells of the scope
//! in parallel ([`crate::world`]); then each place that was found, and each
//! place the scan knew something at, is checked for what can be done
//! there ([`crate::world_check`]), one after the other, with the same stop
//! and pause switches. Nothing here writes: the repairs are written by the
//! patch, when the user chose them and wrote it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use mallet_core::paths_between::{PathFix, PathLocation, PathStack};
use mallet_core::paths_world::{OverrideClass, WorldCheck, place_key};
use mallet_core::world_module::{
    WorldCores, WorldCoverage, WorldEstimate, WorldGroup, WorldPhase, WorldPlace, WorldProgress,
    WorldResults, WorldRunRequest, WorldScopeChoice, WorldStyle,
};

use crate::ScanOptions;
use crate::world::audited::AuditDetector;
use crate::world::cache::WorldCache;
use crate::world::changed::changed_since;
use crate::world::detect::{CellDetection, CellDetector, TriangleClass};
use crate::world::pool::{Control, Cores, logical_cores, worker_count};
use crate::world::run::{
    RunSummary, WorldEvent, WorldRequest, WorldServices, estimate_seconds, run_world,
};
use crate::world::setup::SetupReader;
use crate::world::snapshot::{Cell, PlaceKey};
use crate::world::source::{CellChoice, WorldScope};

/// The cells of the main world that have paths, from the census of the
/// reference setup (5,647 cells of Tamriel). The estimate of a run of the
/// whole world; the real number is told by the run.
const WHOLE_CELLS: u32 = 5_647;

/// What a run of the places mods touched looks at when nothing is known
/// yet: the guess of the concept (about 400 cells).
const TOUCHED_GUESS: u32 = 400;

/// The main world, the one the whole-world scope covers in milestone 1.
const MAIN_WORLD: &str = "Tamriel";

/// Most places a run checks one by one; the checks take seconds each.
const MOST_CHECKED: usize = 400;

/// Seconds a check of one place takes on average (measured: 1.2 to 1.75).
const SECONDS_PER_CHECK: f64 = 1.5;

/// What laying ground anew adds to a check of the thorough style, on average:
/// a region is worked out in a few seconds where a cut leaves ground bare, and
/// at most places it does not.
const SECONDS_PER_RELAY: f64 = 2.0;

/// Why a run could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    /// A run is going on.
    Running,
    /// The game or its folder is not known.
    UnknownSetup,
    /// The system gave no thread for the run.
    NoThread,
}

impl std::fmt::Display for StartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Running => "a run is going on",
            Self::UnknownSetup => "the setup is not known",
            Self::NoThread => "the system gave no thread for the run",
        })
    }
}

impl std::error::Error for StartError {}

/// Frees the module when a run ends, however it ends: a run that panicked
/// must not leave the module "going on" for the rest of the session.
struct Free(WorldModule);

impl Drop for Free {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        if state.running {
            state.running = false;
            state.control = None;
            state.results.progress.paused = false;
            state.results.progress.phase = WorldPhase::Stopped;
        }
    }
}

#[derive(Default)]
struct State {
    control: Option<Arc<Control>>,
    results: WorldResults,
    checks: BTreeMap<String, WorldCheck>,
    running: bool,
}

/// The module's state: the run, its progress and what it found. One per
/// app; cheap to clone, the clones share it.
#[derive(Clone, Default)]
pub struct WorldModule {
    state: Arc<Mutex<State>>,
}

/// Tells the window how far a run is.
pub type ProgressSink = Arc<dyn Fn(&WorldProgress) + Send + Sync>;

fn cores_of(cores: WorldCores) -> Cores {
    match cores {
        WorldCores::Few => Cores::Few,
        WorldCores::Half => Cores::Half,
        WorldCores::All => Cores::All,
    }
}

/// The scope of the tile engine a request means.
fn scope_of(request: &WorldRunRequest) -> WorldScope {
    let mut scope = WorldScope::default();
    match &request.scope {
        WorldScopeChoice::Touched => {
            scope.places.insert(
                PlaceKey::World(MAIN_WORLD.to_owned()),
                CellChoice::TouchedByMods,
            );
            add_known(&mut scope, &request.known);
        }
        WorldScopeChoice::Whole => {
            scope.places.insert(
                PlaceKey::World(MAIN_WORLD.to_owned()),
                CellChoice::WithNavmesh,
            );
            add_known(&mut scope, &request.known);
        }
        WorldScopeChoice::Area { location, radius } => {
            let radius = i32::try_from((*radius).clamp(1, 8)).unwrap_or(1);
            match location {
                PathLocation::Exterior { world, x, y } => {
                    let cells: Vec<Cell> = (x.saturating_sub(radius)..=x.saturating_add(radius))
                        .flat_map(|column| {
                            (y.saturating_sub(radius)..=y.saturating_add(radius))
                                .map(move |row| (column, row))
                        })
                        .collect();
                    scope.places.insert(
                        PlaceKey::World(world.clone()),
                        CellChoice::Cells(cells.into_iter().collect()),
                    );
                }
                PathLocation::Interior { cell } => {
                    scope.places.insert(
                        PlaceKey::Interior(cell.clone()),
                        CellChoice::Cells(std::iter::once((0, 0)).collect()),
                    );
                }
            }
        }
    }
    scope
}

/// Adds the places the scan knew something at: the cells outside of the
/// main world and the interiors, which the scope of the main world does not
/// cover. Cells of the main world are covered by its scope already.
fn add_known(scope: &mut WorldScope, known: &[PathLocation]) {
    for location in known {
        match location {
            PathLocation::Exterior { world, x, y } if !world.eq_ignore_ascii_case(MAIN_WORLD) => {
                let place = PlaceKey::World(world.clone());
                match scope.places.get_mut(&place) {
                    Some(CellChoice::Cells(cells)) => {
                        cells.insert((*x, *y));
                    }
                    _ => {
                        scope.places.insert(
                            place,
                            CellChoice::Cells(std::iter::once((*x, *y)).collect()),
                        );
                    }
                }
            }
            PathLocation::Interior { cell } => {
                scope.places.insert(
                    PlaceKey::Interior(cell.clone()),
                    CellChoice::Cells(std::iter::once((0, 0)).collect()),
                );
            }
            PathLocation::Exterior { .. } => {}
        }
    }
}

/// The number of checks a run really does: never more than it checks at most.
fn most_checked(checks: u32) -> u32 {
    checks.min(u32::try_from(MOST_CHECKED).unwrap_or(u32::MAX))
}

/// What a run of `request` is expected to cost, before it starts. Reads
/// nothing of the setup.
#[must_use]
pub fn world_estimate(request: &WorldRunRequest) -> WorldEstimate {
    let known_extra = u32::try_from(request.known.len()).unwrap_or(u32::MAX);
    let (cells, checks, known) = match &request.scope {
        WorldScopeChoice::Whole => (
            WHOLE_CELLS,
            most_checked(WHOLE_CELLS / 60 + known_extra),
            true,
        ),
        WorldScopeChoice::Area { radius, .. } => {
            let side = radius.clamp(&1, &8).saturating_mul(2).saturating_add(1);
            let cells = side.saturating_mul(side);
            (cells, most_checked(cells / 10), true)
        }
        WorldScopeChoice::Touched => (
            TOUCHED_GUESS.saturating_add(known_extra),
            most_checked(known_extra.saturating_add(TOUCHED_GUESS / 10)),
            false,
        ),
    };
    let threads = worker_count(
        cores_of(request.cores),
        logical_cores(),
        None,
        0,
        usize::try_from(cells).unwrap_or(usize::MAX),
    );
    let detecting = estimate_seconds(cells, threads);
    let each = match request.style {
        WorldStyle::Minimal => SECONDS_PER_CHECK,
        WorldStyle::Thorough => SECONDS_PER_CHECK + SECONDS_PER_RELAY,
    };
    // The checks are one after the other; the rounding up is deliberate.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let checking = (f64::from(checks) * each).ceil() as u32;
    WorldEstimate {
        cells,
        threads: u32::try_from(threads).unwrap_or(u32::MAX),
        seconds: detecting.saturating_add(checking),
        known,
    }
}

/// The places of the setup that changed since they were last looked at,
/// by the files kept of earlier runs. Reads the plugins only where their
/// stamp differs; `None` if the setup is not known.
#[must_use]
pub fn world_changed(options: &ScanOptions) -> Option<u32> {
    let mut reader = SetupReader::new(options)?;
    let cache = WorldCache::new(&WorldCache::default_root()?, options.game_id());
    let found = changed_since(&mut reader, AuditDetector::new().version(), &cache);
    Some(u32::try_from(found.changed.len()).unwrap_or(u32::MAX))
}

impl WorldModule {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Starts a run on a thread of its own and returns at once.
    ///
    /// # Errors
    ///
    /// If a run is going on, the setup is not known or the style is not
    /// built.
    pub fn start(
        &self,
        options: &ScanOptions,
        request: WorldRunRequest,
        sink: ProgressSink,
    ) -> Result<(), StartError> {
        let mut state = self.lock();
        if state.running {
            return Err(StartError::Running);
        }
        let (reader, models) = SetupReader::for_options(options).ok_or(StartError::UnknownSetup)?;
        let cache =
            WorldCache::default_root().map(|root| WorldCache::new(&root, options.game_id()));
        let control = Arc::new(Control::new());
        state.control = Some(Arc::clone(&control));
        state.results = WorldResults::default();
        state.checks.clear();
        state.running = true;
        drop(state);

        let module = self.clone();
        let options = options.clone();
        let spawned = std::thread::Builder::new()
            .name("mallet-world-module".to_owned())
            .spawn(move || {
                let _ = thread_priority::set_current_thread_priority(
                    thread_priority::ThreadPriority::Min,
                );
                let services = WorldServices {
                    reader: Box::new(reader),
                    models,
                    detector: Arc::new(AuditDetector::new()),
                    cache,
                };
                // Whatever happens in the run, even a panic, the module is free again.
                let _free = Free(module.clone());
                module.run(&options, services, &request, &control, &sink);
            });
        if spawned.is_err() {
            let mut state = self.lock();
            state.running = false;
            state.control = None;
            return Err(StartError::NoThread);
        }
        Ok(())
    }

    fn publish(&self, sink: &ProgressSink, change: impl FnOnce(&mut WorldProgress)) {
        let progress = {
            let mut state = self.lock();
            change(&mut state.results.progress);
            state.results.progress
        };
        sink(&progress);
    }

    fn run(
        &self,
        options: &ScanOptions,
        services: WorldServices,
        request: &WorldRunRequest,
        control: &Arc<Control>,
        sink: &ProgressSink,
    ) {
        self.publish(sink, |progress| {
            *progress = WorldProgress {
                phase: WorldPhase::Reading,
                ..WorldProgress::default()
            };
        });
        let mut engine = WorldRequest::new(scope_of(request));
        engine.cores = cores_of(request.cores);
        let events = {
            let module = self.clone();
            let sink = Arc::clone(sink);
            let control = Arc::clone(control);
            Arc::new(move |event: &WorldEvent| {
                if let WorldEvent::Progress(progress) = event {
                    module.publish(&sink, |shown| {
                        shown.phase = WorldPhase::Looking;
                        shown.paused = control.is_paused();
                        shown.done = progress.cells_done;
                        shown.total = progress.cells_total;
                    });
                }
            })
        };
        let outcome = run_world(services, &engine, control, Some(events));
        let failed = outcome.summary.cells_failed;
        let coverage = coverage_of(&outcome.results, &outcome.summary, request);
        self.lock().results.coverage = coverage;
        let mut candidates = candidates_of(&outcome.results, &request.known);
        let skipped =
            u32::try_from(candidates.len().saturating_sub(MOST_CHECKED)).unwrap_or(u32::MAX);
        candidates.truncate(MOST_CHECKED);
        let total = u32::try_from(candidates.len()).unwrap_or(u32::MAX);
        self.publish(sink, |progress| {
            progress.phase = WorldPhase::Checking;
            progress.done = 0;
            progress.total = total;
        });
        let mut places: Vec<WorldPlace> = Vec::new();
        for (index, candidate) in candidates.iter().enumerate() {
            if !control.checkpoint() {
                break;
            }
            self.publish(sink, |progress| {
                progress.paused = false;
                progress.done = u32::try_from(index).unwrap_or(u32::MAX);
            });
            if let Some((place, check)) =
                check_place(options, candidate, &request.stacks, request.style)
            {
                let mut state = self.lock();
                state.checks.insert(place.key.clone(), check);
                places.push(place);
                state.results.places.clone_from(&places);
                state.results.failed = failed;
            }
        }
        let stopped = control.is_cancelled();
        places.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| a.name.cmp(&b.name)));
        let found = u32::try_from(
            places
                .iter()
                .filter(|place| place.group == WorldGroup::Repairable)
                .count(),
        )
        .unwrap_or(u32::MAX);
        {
            let mut state = self.lock();
            state.results.places = places;
            state.results.failed = failed;
            state.results.skipped = skipped;
            state.running = false;
            state.control = None;
        }
        self.publish(sink, |progress| {
            progress.phase = if stopped {
                WorldPhase::Stopped
            } else {
                WorldPhase::Finished
            };
            progress.paused = false;
            progress.done = total;
            progress.found = found;
        });
    }

    /// Stops the run after the cell or place being worked on. What was
    /// done is kept.
    pub fn cancel(&self) {
        if let Some(control) = self.lock().control.clone() {
            control.cancel();
        }
    }

    /// Makes the run wait before its next cell or place.
    pub fn pause(&self) {
        if let Some(control) = self.lock().control.clone() {
            control.pause();
        }
    }

    /// Lets a paused run go on.
    pub fn resume(&self) {
        if let Some(control) = self.lock().control.clone() {
            control.resume();
        }
    }

    /// How far the run is and what it found so far.
    #[must_use]
    pub fn results(&self) -> WorldResults {
        let state = self.lock();
        let mut results = state.results.clone();
        if let Some(control) = &state.control {
            results.progress.paused = control.is_paused();
        }
        results
    }

    /// What the run found at the place with `key`, with the triangles to
    /// draw; `None` if the run did not look at it.
    #[must_use]
    pub fn place(&self, key: &str) -> Option<WorldCheck> {
        self.lock().checks.get(key).cloned()
    }
}

/// The places to check after the cells were judged: those with something
/// flagged, then those the scan knew something at, each once.
fn candidates_of(
    results: &BTreeMap<(PlaceKey, Cell), CellDetection>,
    known: &[PathLocation],
) -> Vec<(PathLocation, Option<CellDetection>)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut found = Vec::new();
    for ((place, cell), detection) in results {
        if !detection.flagged() {
            continue;
        }
        let location = match place {
            PlaceKey::World(world) => PathLocation::Exterior {
                world: world.clone(),
                x: cell.0,
                y: cell.1,
            },
            PlaceKey::Interior(name) => PathLocation::Interior { cell: name.clone() },
        };
        if seen.insert(place_key(&location)) {
            found.push((location, Some(detection.clone())));
        }
    }
    for location in known {
        if seen.insert(place_key(location)) {
            let detection = results_for(results, location);
            found.push((location.clone(), detection));
        }
    }
    found
}

/// What a run covered and what it did not: the counts of its results, for
/// the window to show beside what it repaired.
fn coverage_of(
    results: &BTreeMap<(PlaceKey, Cell), CellDetection>,
    summary: &RunSummary,
    request: &WorldRunRequest,
) -> WorldCoverage {
    let add = |total: &mut u32, value: u32| *total = total.saturating_add(value);
    let mut coverage = WorldCoverage {
        cells: u32::try_from(results.len()).unwrap_or(u32::MAX),
        cells_with_paths: summary.cells_with_paths,
        whole: matches!(request.scope, WorldScopeChoice::Whole),
        ..WorldCoverage::default()
    };
    for detection in results.values() {
        add(&mut coverage.triangles, detection.judged);
        add(&mut coverage.buried, detection.count(TriangleClass::Buried));
        add(
            &mut coverage.floating,
            detection.count(TriangleClass::Floating),
        );
        add(
            &mut coverage.inside,
            detection.count(TriangleClass::InObject),
        );
        add(
            &mut coverage.unread,
            detection.count(TriangleClass::NotJudged),
        );
        add(&mut coverage.islands, detection.closed_components);
        add(&mut coverage.slits, detection.slits);
        add(&mut coverage.game_own, detection.inherited);
        for hit in &detection.protected {
            add(&mut coverage.protected, hit.count);
        }
    }
    coverage
}

/// The detection of the cell `location` names, if the run judged it.
fn results_for(
    results: &BTreeMap<(PlaceKey, Cell), CellDetection>,
    location: &PathLocation,
) -> Option<CellDetection> {
    let (place, cell) = match location {
        PathLocation::Exterior { world, x, y } => (PlaceKey::World(world.clone()), (*x, *y)),
        PathLocation::Interior { cell } => (PlaceKey::Interior(cell.clone()), (0, 0)),
    };
    results.get(&(place, cell)).cloned()
}

/// Checks one place and tells what became of it; `None` where the place
/// has nothing to say (nothing found, nothing to graft).
fn check_place(
    options: &ScanOptions,
    candidate: &(PathLocation, Option<CellDetection>),
    stacks: &[PathStack],
    style: WorldStyle,
) -> Option<(WorldPlace, WorldCheck)> {
    let (location, detection) = candidate;
    let count = |class: TriangleClass| detection.as_ref().map_or(0, |found| found.count(class));
    let (inside, not_judged) = (
        count(TriangleClass::InObject),
        count(TriangleClass::NotJudged),
    );
    let name = match location {
        PathLocation::Exterior { world, x, y } => format!("{world} {x},{y}"),
        PathLocation::Interior { cell } => cell.clone(),
    };
    let Some(check) = crate::world_check_in(options, location, stacks, style) else {
        // The place could not be read: it is told, and nothing is cut.
        let place = WorldPlace {
            location: location.clone(),
            key: place_key(location),
            name,
            group: WorldGroup::NotJudged,
            buried: count(TriangleClass::Buried),
            dissolved: 0,
            inside,
            not_judged: not_judged.max(1),
            protected: 0,
            slits: 0,
            floating: 0,
            graft_refusal: None,
            grafted: 0,
            displaced: false,
            relay: false,
            fingerprint: String::new(),
        };
        let unread = WorldCheck {
            location: location.clone(),
            fingerprint: String::new(),
            provenance: mallet_core::paths_world::PlaceProvenance {
                location: location.clone(),
                placed: Vec::new(),
                meshes: Vec::new(),
                stacks: Vec::new(),
                case: mallet_core::paths_world::PlaceCase::Neither,
            },
            buried: Vec::new(),
            grafts: Vec::new(),
            slits: mallet_core::paths_world::SlitCount::default(),
            relay: None,
            choice: None,
        };
        return Some((place, unread));
    };
    Some((place_of(location, name, inside, not_judged, &check)?, check))
}

/// What a check says of a place, as the list shows it; `None` where there
/// is nothing at all to tell.
fn place_of(
    location: &PathLocation,
    name: String,
    inside: u32,
    not_judged: u32,
    check: &WorldCheck,
) -> Option<WorldPlace> {
    let sum = |pick: fn(&mallet_core::paths_world::BuriedCount) -> u32| -> u32 {
        check
            .buried
            .iter()
            .map(pick)
            .fold(0u32, u32::saturating_add)
    };
    let floating = sum(|count| count.floating);
    let buried = sum(|count| count.buried);
    // What hangs in the air is judged like what lies buried.
    let damaged = buried.saturating_add(floating);
    // Under the land, but what stands near them could not all be read, or
    // the proof that a cut costs no place could not be made: not judged.
    let not_judged = not_judged
        .saturating_add(sum(|count| count.uncertain))
        .saturating_add(sum(|count| count.unproved));
    let dissolved = sum(|count| count.dissolved);
    let left = sum(|count| count.carried.saturating_add(count.protected));
    let needed = sum(|count| count.needed);
    let protected = sum(|count| count.protected);
    let grafted = u32::try_from(
        check
            .grafts
            .iter()
            .filter(|graft| matches!(graft.fix, PathFix::Graft { .. }))
            .count(),
    )
    .unwrap_or(u32::MAX);
    let graft_refusal = check.grafts.iter().find_map(|graft| match &graft.fix {
        PathFix::Refused { reason } => Some(reason.clone()),
        _ => None,
    });
    let refused = graft_refusal.is_some();
    let displaced = check
        .provenance
        .meshes
        .iter()
        .any(|mesh| mesh.class == Some(OverrideClass::Preventive));
    let slits = check.slits.closed;
    let nothing =
        damaged == 0 && inside == 0 && not_judged == 0 && !displaced && !refused && slits == 0;
    if nothing {
        return None;
    }
    Some(WorldPlace {
        location: location.clone(),
        key: place_key(location),
        name,
        group: WorldGroup::decide(
            check.choice.is_some(),
            damaged,
            left,
            needed,
            inside,
            not_judged,
            refused,
        ),
        buried,
        dissolved,
        inside,
        not_judged,
        protected,
        slits,
        floating,
        grafted,
        graft_refusal,
        displaced,
        relay: check.choice.as_ref().is_some_and(|choice| {
            choice
                .steps
                .iter()
                .any(|step| matches!(step, mallet_core::paths_world::WorldStep::Relay { .. }))
        }),
        fingerprint: check.fingerprint.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mallet_core::paths_world::{BuriedCount, PlaceCase, PlaceProvenance};

    fn request(scope: WorldScopeChoice) -> WorldRunRequest {
        WorldRunRequest {
            scope,
            style: WorldStyle::Minimal,
            cores: WorldCores::Half,
            known: Vec::new(),
            stacks: Vec::new(),
        }
    }

    fn here() -> PathLocation {
        PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 42,
            y: -23,
        }
    }

    fn check_with(buried: BuriedCount, choice: bool) -> WorldCheck {
        WorldCheck {
            location: here(),
            fingerprint: "f".to_owned(),
            provenance: PlaceProvenance {
                location: here(),
                placed: Vec::new(),
                meshes: Vec::new(),
                stacks: Vec::new(),
                case: PlaceCase::Neither,
            },
            buried: vec![buried],
            grafts: Vec::new(),
            slits: mallet_core::paths_world::SlitCount::default(),
            relay: None,
            choice: choice.then(|| mallet_core::paths_world::WorldChoice {
                location: here(),
                fingerprint: "f".to_owned(),
                steps: vec![mallet_core::paths_world::WorldStep::Dissolve],
            }),
        }
    }

    #[test]
    fn the_estimate_shrinks_with_cores_and_grows_with_the_scope() {
        let mut few = request(WorldScopeChoice::Whole);
        few.cores = WorldCores::Few;
        let mut all = request(WorldScopeChoice::Whole);
        all.cores = WorldCores::All;
        assert!(world_estimate(&all).seconds <= world_estimate(&few).seconds);
        let area = request(WorldScopeChoice::Area {
            location: here(),
            radius: 2,
        });
        assert_eq!(world_estimate(&area).cells, 25);
        assert!(world_estimate(&area).seconds < world_estimate(&few).seconds);
        assert!(!world_estimate(&request(WorldScopeChoice::Touched)).known);
    }

    #[test]
    fn a_whole_world_run_covers_the_main_world_and_the_known_places_beyond_it() {
        let mut asked = request(WorldScopeChoice::Whole);
        asked.known = vec![
            PathLocation::Exterior {
                world: "Solstheim".to_owned(),
                x: 1,
                y: 2,
            },
            PathLocation::Interior {
                cell: "Dragonsreach".to_owned(),
            },
        ];
        let scope = scope_of(&asked);
        assert_eq!(scope.places.len(), 3);
        assert_eq!(
            scope.places.get(&PlaceKey::World("Tamriel".to_owned())),
            Some(&CellChoice::WithNavmesh)
        );
    }

    #[test]
    fn an_area_is_a_square_of_cells() {
        let scope = scope_of(&request(WorldScopeChoice::Area {
            location: here(),
            radius: 1,
        }));
        let Some(CellChoice::Cells(cells)) = scope.places.get(&PlaceKey::World("Tamriel".into()))
        else {
            panic!("no cells");
        };
        assert_eq!(cells.len(), 9);
        assert!(cells.contains(&(42, -23)));
    }

    #[test]
    fn a_place_with_a_dissolving_choice_is_repairable() {
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            buried: 8,
            dissolved: 8,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(buried, true));
        assert_eq!(place.map(|p| p.group), Some(WorldGroup::Repairable));
    }

    #[test]
    fn a_place_whose_buried_triangles_are_all_carried_is_left_on_purpose() {
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            buried: 5,
            carried: 3,
            protected: 2,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(buried, false));
        assert_eq!(place.map(|p| p.group), Some(WorldGroup::Intentional));
    }

    #[test]
    fn a_place_with_paths_in_the_air_is_repairable_and_counts_them_apart() {
        let air = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 40,
            floating: 7,
            dissolved: 7,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(air, true)).unwrap();
        assert_eq!(place.group, WorldGroup::Repairable);
        assert_eq!((place.buried, place.floating, place.dissolved), (0, 7, 7));
    }

    #[test]
    fn paths_in_the_air_that_something_hangs_on_are_left_on_purpose() {
        let air = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 40,
            floating: 3,
            protected: 3,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(air, false)).unwrap();
        assert_eq!(place.group, WorldGroup::Intentional);
    }

    #[test]
    fn the_coverage_counts_what_the_run_found_and_what_it_left_out() {
        use crate::world::detect::{ClassHit, ProtectedHit};
        let hit = |class, count| ClassHit {
            class,
            count,
            meshes: Vec::new(),
        };
        let one = CellDetection {
            judged: 400,
            hits: vec![
                hit(TriangleClass::Buried, 8),
                hit(TriangleClass::Floating, 7),
                hit(TriangleClass::NotJudged, 3),
            ],
            closed_components: 2,
            inherited: 5,
            protected: vec![ProtectedHit {
                reason: mallet_core::paths_world::ProtectedReason::Door,
                count: 4,
            }],
            slits: 1,
            ..CellDetection::default()
        };
        let two = CellDetection {
            judged: 100,
            ..CellDetection::default()
        };
        let results = BTreeMap::from([
            ((PlaceKey::World("Tamriel".to_owned()), (1, 1)), one),
            ((PlaceKey::World("Tamriel".to_owned()), (1, 2)), two),
        ]);
        let summary = RunSummary {
            cells_with_paths: 5654,
            ..RunSummary::default()
        };
        let coverage = coverage_of(&results, &summary, &request(WorldScopeChoice::Touched));
        assert_eq!((coverage.cells, coverage.cells_with_paths), (2, 5654));
        assert_eq!(coverage.triangles, 500);
        assert_eq!(
            (coverage.buried, coverage.floating, coverage.unread),
            (8, 7, 3)
        );
        assert_eq!((coverage.islands, coverage.game_own), (2, 5));
        assert_eq!((coverage.protected, coverage.slits), (4, 1));
        assert!(!coverage.whole);
        let whole = coverage_of(&results, &summary, &request(WorldScopeChoice::Whole));
        assert!(whole.whole);
    }

    #[test]
    fn an_override_that_really_changes_the_paths_is_listed_as_not_repairable_with_its_reason() {
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            ..BuriedCount::default()
        };
        let mut check = check_with(buried, false);
        check.grafts.push(mallet_core::paths_world::WorldGraft {
            navmesh: "skyrim.esm:1000".to_owned(),
            class: OverrideClass::OwnPaths,
            fix: PathFix::Refused {
                reason: mallet_core::paths_between::PathFixRefusal::OverrideChangesPaths,
            },
            removed: Vec::new(),
            added: Vec::new(),
        });
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check).unwrap();
        assert_eq!(place.group, WorldGroup::Unrepairable);
        assert_eq!(
            place.graft_refusal,
            Some(mallet_core::paths_between::PathFixRefusal::OverrideChangesPaths)
        );
    }

    #[test]
    fn the_thorough_style_takes_longer_and_marks_the_place_it_lays_anew() {
        let minimal = request(WorldScopeChoice::Whole);
        let mut thorough = request(WorldScopeChoice::Whole);
        thorough.style = WorldStyle::Thorough;
        assert!(world_estimate(&thorough).seconds > world_estimate(&minimal).seconds);
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            buried: 8,
            dissolved: 8,
            ..BuriedCount::default()
        };
        let mut check = check_with(buried, true);
        let plain = place_of(&here(), "x".to_owned(), 0, 0, &check).unwrap();
        assert!(!plain.relay);
        if let Some(choice) = check.choice.as_mut() {
            choice
                .steps
                .push(mallet_core::paths_world::WorldStep::Relay {
                    within: [0, 0, 100, 100],
                });
        }
        let laid = place_of(&here(), "x".to_owned(), 0, 0, &check).unwrap();
        assert!(laid.relay);
        assert_eq!(laid.group, WorldGroup::Repairable);
    }

    #[test]
    fn triangles_held_back_because_objects_were_not_read_are_not_judged() {
        // What stands near them could not all be read: nothing is cut for a guess.
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            uncertain: 6,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(buried, false)).unwrap();
        assert_eq!(place.not_judged, 6);
        assert_eq!(place.group, WorldGroup::NotJudged);
    }

    #[test]
    fn triangles_whose_cut_could_not_be_proved_are_not_judged_and_not_needed() {
        // The proof that a cut costs no place could not be made: that is
        // told as not judged, never as "the paths need them".
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            buried: 6,
            unproved: 6,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(buried, false)).unwrap();
        assert_eq!(place.not_judged, 6);
        assert_eq!(place.group, WorldGroup::NotJudged);
        // Needed ones make the place one that cannot be repaired.
        let needed = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            buried: 6,
            needed: 6,
            ..BuriedCount::default()
        };
        let place = place_of(&here(), "x".to_owned(), 0, 0, &check_with(needed, false)).unwrap();
        assert_eq!(place.not_judged, 0);
        assert_eq!(place.group, WorldGroup::Unrepairable);
    }

    #[test]
    fn a_place_with_nothing_to_tell_is_not_listed() {
        let buried = BuriedCount {
            navmesh: "a".to_owned(),
            triangles: 100,
            ..BuriedCount::default()
        };
        assert!(place_of(&here(), "x".to_owned(), 0, 0, &check_with(buried, false)).is_none());
    }

    #[test]
    fn the_candidates_are_the_flagged_cells_then_the_known_places_once_each() {
        let mut results = BTreeMap::new();
        let mut flagged = CellDetection::default();
        flagged.hits.push(crate::world::detect::ClassHit {
            class: TriangleClass::Buried,
            count: 3,
            meshes: Vec::new(),
        });
        results.insert((PlaceKey::World("Tamriel".to_owned()), (42, -23)), flagged);
        results.insert(
            (PlaceKey::World("Tamriel".to_owned()), (1, 1)),
            CellDetection::default(),
        );
        let found = candidates_of(
            &results,
            &[here(), PathLocation::Interior { cell: "A".into() }],
        );
        assert_eq!(found.len(), 2);
        assert!(found.first().is_some_and(|(place, _)| *place == here()));
    }

    #[test]
    fn a_run_that_panics_frees_the_module() {
        let module = WorldModule::default();
        {
            let mut state = module.lock();
            state.running = true;
            state.control = Some(Arc::new(Control::new()));
        }
        let inner = module.clone();
        let ended = std::thread::spawn(move || {
            let _free = Free(inner);
            // A deliberate panic stands for a bug in the run.
            std::panic::resume_unwind(Box::new("the run broke"));
        })
        .join();
        assert!(ended.is_err());
        assert!(!module.lock().running);
        assert!(module.lock().control.is_none());
        assert_eq!(module.results().progress.phase, WorldPhase::Stopped);
    }

    #[test]
    fn the_estimate_counts_no_more_checks_than_a_run_does() {
        let mut many = request(WorldScopeChoice::Touched);
        many.known = (0..2_000)
            .map(|x| PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x,
                y: 0,
            })
            .collect();
        let estimate = world_estimate(&many);
        // At most 400 checks of 1.5 seconds each, plus the cells.
        assert!(estimate.seconds <= 400 * 2 + estimate_seconds(estimate.cells, 1));
    }

    #[test]
    fn candidates_beyond_the_most_checked_are_all_listed_for_the_run_to_count() {
        let known: Vec<PathLocation> = (0..450)
            .map(|x| PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x,
                y: 0,
            })
            .collect();
        let found = candidates_of(&BTreeMap::new(), &known);
        assert_eq!(found.len(), 450);
    }
}
