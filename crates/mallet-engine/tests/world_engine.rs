//! Tests of the parallel tile engine (ADR 0124) on a made-up world: no
//! plugin is read, a reader hands out a snapshot built here.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::assert_is_empty,
    missing_docs
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use mallet_core::facts::RecordId;
use mallet_core::facts::models::{CollisionMesh, ModelMesh};
use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape, PlacedDestination};
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_core::reach::DestinationKind;
use mallet_engine::world::cache::WorldCache;
use mallet_engine::world::changed::changed_since;
use mallet_engine::world::detect::{CellDetection, CellDetector, CellInput, TriangleClass};
use mallet_engine::world::fingerprint::InputKind;
use mallet_engine::world::hash::{Hash128, Hasher128};
use mallet_engine::world::models::ModelSource;
use mallet_engine::world::pool::{Control, Cores};
use mallet_engine::world::provisional::ProvisionalDetector;
use mallet_engine::world::run::{
    Phase, RunState, WorldEvent, WorldOutcome, WorldRequest, WorldRun, WorldServices, run_world,
};
use mallet_engine::world::snapshot::{
    Cell, CellData, PlaceData, PlaceKey, WorldObject, WorldSnapshot,
};
use mallet_engine::world::source::{FixedReader, WorldScope};

fn tamriel() -> PlaceKey {
    PlaceKey::World("Tamriel".to_owned())
}

fn world_id() -> RecordId {
    RecordId::new("skyrim.esm", 0x3C)
}

/// A square mesh of two triangles in the cell, flat at `z`.
fn mesh(cell: Cell, plugin: &str, used: bool, z: i32) -> NavmeshShape {
    let (x0, y0) = (cell.0 * 4096 + 1000, cell.1 * 4096 + 1000);
    NavmeshShape {
        id: RecordId::new(
            "skyrim.esm",
            0x1000 + (cell.0 * 100 + cell.1).unsigned_abs(),
        ),
        plugin: plugin.to_owned(),
        used,
        place: Place::Exterior {
            worldspace: world_id(),
        },
        place_name: None,
        vertices: vec![
            [x0, y0, z],
            [x0 + 500, y0, z],
            [x0 + 500, y0 + 500, z],
            [x0, y0 + 500, z],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        edges: vec![
            [Beyond::Nothing, Beyond::Triangle(1), Beyond::Nothing],
            [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
        ],
        doors: Vec::new(),
    }
}

/// `mesh` with a second square beside it: four triangles in one stretch,
/// more than the audit takes for a fleck in the ground.
fn long_mesh(cell: Cell, plugin: &str, used: bool, z: i32) -> NavmeshShape {
    let mut shape = mesh(cell, plugin, used, z);
    let (x0, y0) = (cell.0 * 4096 + 1000, cell.1 * 4096 + 1000);
    shape.vertices.push([x0 + 1000, y0, z]);
    shape.vertices.push([x0 + 1000, y0 + 500, z]);
    shape.triangles.push([1, 4, 5]);
    shape.triangles.push([1, 5, 2]);
    shape.edges = vec![
        [Beyond::Nothing, Beyond::Triangle(3), Beyond::Triangle(1)],
        [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
        [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(3)],
        [Beyond::Triangle(2), Beyond::Nothing, Beyond::Triangle(0)],
    ];
    shape
}

fn ground(cell: Cell, height: i32) -> GroundCell {
    GroundCell {
        worldspace: world_id(),
        x: cell.0,
        y: cell.1,
        heights: vec![height; 33 * 33],
        water: None,
    }
}

fn object(cell: Cell, number: u32, model: Option<&str>) -> WorldObject {
    WorldObject {
        object: PlacedObject {
            id: RecordId::new("mod.esp", number),
            plugin: "mod.esp".to_owned(),
            base: RecordId::new("skyrim.esm", 0x500),
            place: Place::Exterior {
                worldspace: world_id(),
            },
            position: [cell.0 * 4096 + 1200, cell.1 * 4096 + 1200, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        },
        model: model.map(str::to_owned),
        model_identity: Hash128::default(),
        bounds: None,
        kind: None,
        passable: model.is_none(),
    }
}

fn destination(cell: Cell, number: u32) -> PlacedDestination {
    PlacedDestination {
        id: RecordId::new("mod.esp", 0x900 + number),
        plugin: "mod.esp".to_owned(),
        kind: DestinationKind::Door,
        name: None,
        spoken: false,
        place: Place::Exterior {
            worldspace: world_id(),
        },
        position: [cell.0 * 4096 + 1100, cell.1 * 4096 + 1100, 0],
        leads_to: None,
    }
}

/// A world of `size` x `size` cells from `(0, 0)`, every cell with a mesh
/// of the game and one of a mod (the mod's wins), one object, flat land.
fn world(size: i32) -> WorldSnapshot {
    let mut cells = BTreeMap::new();
    let mut scope = std::collections::BTreeSet::new();
    // One ring more, so that the cells at the edge have neighbours.
    for x in -1..=size {
        for y in -1..=size {
            let cell = (x, y);
            let inside = (0..size).contains(&x) && (0..size).contains(&y);
            let mut data = CellData {
                ground: Some(ground(cell, 0)),
                land: Hasher128::new()
                    .int(i64::from(x))
                    .int(i64::from(y))
                    .finish(),
                objects: vec![object(cell, (x * 100 + y).unsigned_abs(), None)],
                ..CellData::default()
            };
            if inside {
                data.navmeshes = vec![
                    mesh(cell, "skyrim.esm", false, 0),
                    mesh(cell, "mod.esp", true, 0),
                ];
                scope.insert(cell);
            }
            cells.insert(cell, data);
        }
    }
    let mut snapshot = WorldSnapshot {
        stamp: "stamp-1".to_owned(),
        approx_bytes: 1_000_000,
        ..WorldSnapshot::default()
    };
    snapshot.places.insert(
        tamriel(),
        PlaceData {
            cells,
            scope,
            ..PlaceData::default()
        },
    );
    snapshot
}

fn cell_mut(snapshot: &mut WorldSnapshot, cell: Cell) -> &mut CellData {
    snapshot
        .places
        .get_mut(&tamriel())
        .unwrap()
        .cells
        .get_mut(&cell)
        .unwrap()
}

struct NoModels;
impl ModelSource for NoModels {
    fn read(&self, _path: &str) -> Option<Arc<ModelMesh>> {
        None
    }
}

/// Counts what it is asked, and answers from the input alone.
struct Counting {
    version: String,
    calls: Arc<AtomicUsize>,
    stop_after: Option<(usize, Arc<Control>)>,
    panic_on: Option<Cell>,
    cells: Mutex<Vec<Cell>>,
}

impl Counting {
    fn new(version: &str) -> Self {
        Self {
            version: version.to_owned(),
            calls: Arc::new(AtomicUsize::new(0)),
            stop_after: None,
            panic_on: None,
            cells: Mutex::new(Vec::new()),
        }
    }
}

impl CellDetector for Counting {
    fn version(&self) -> &str {
        &self.version
    }

    fn detect(&self, input: &CellInput<'_>) -> CellDetection {
        let calls = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        self.cells.lock().unwrap().push(input.cell);
        if let Some((after, control)) = &self.stop_after
            && calls >= *after
        {
            control.cancel();
        }
        assert!(self.panic_on != Some(input.cell), "synthetic failure");
        // Depends on everything the engine hands over, so that a result
        // that is wrongly reused shows.
        let judged = input
            .navmeshes
            .iter()
            .filter(|shape| shape.used)
            .map(|shape| shape.triangles.len())
            .sum::<usize>()
            + 1000 * input.objects.len()
            + 100_000 * input.destinations.len()
            + 10_000_000 * usize::from(input.ground.is_some());
        CellDetection {
            judged: u32::try_from(judged).unwrap(),
            ..CellDetection::default()
        }
    }
}

fn services(
    snapshot: WorldSnapshot,
    detector: Arc<dyn CellDetector>,
    cache: Option<&Path>,
) -> WorldServices {
    WorldServices {
        reader: Box::new(FixedReader::new(snapshot)),
        models: Arc::new(NoModels),
        detector,
        cache: cache.map(|dir| WorldCache::new(dir, "skyrimse")),
    }
}

fn request(workers: u32) -> WorldRequest {
    let mut request = WorldRequest::new(WorldScope::default());
    request.cores = Cores::Exact(workers);
    request.logical_cores = Some(16);
    request.low_priority = false;
    request
}

fn run(
    snapshot: &WorldSnapshot,
    detector: &Arc<dyn CellDetector>,
    cache: Option<&Path>,
    workers: u32,
) -> WorldOutcome {
    run_world(
        services(snapshot.clone(), Arc::clone(detector), cache),
        &request(workers),
        &Arc::new(Control::new()),
        None,
    )
}

fn detector(version: &str) -> (Arc<Counting>, Arc<dyn CellDetector>) {
    let concrete = Arc::new(Counting::new(version));
    let dynamic: Arc<dyn CellDetector> = concrete.clone();
    (concrete, dynamic)
}

fn bytes(outcome: &WorldOutcome) -> String {
    let results: Vec<_> = outcome.results.iter().collect();
    serde_json::to_string(&results).unwrap()
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                out.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .display()
                        .to_string()
                        .replace('\\', "/"),
                    std::fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

// ---------------------------------------------------------------- order

#[test]
fn equal_input_gives_equal_bytes_on_any_number_of_threads() {
    let snapshot = world(9);
    let (_, one) = detector("d1");
    let (_, many) = detector("d1");
    let dir_one = tempfile::tempdir().unwrap();
    let dir_many = tempfile::tempdir().unwrap();
    let serial = run(&snapshot, &one, Some(dir_one.path()), 1);
    let parallel = run(&snapshot, &many, Some(dir_many.path()), 12);
    assert_eq!(serial.summary.cells_total, 81);
    assert_eq!(serial.results.len(), 81);
    assert_eq!(serial.summary.workers, 1);
    assert_eq!(parallel.summary.workers, 9);
    assert_eq!(bytes(&serial), bytes(&parallel));
    // The files written are the same bytes, too.
    assert_eq!(files(dir_one.path()), files(dir_many.path()));
}

#[test]
fn tiles_are_taken_in_a_fixed_order() {
    let snapshot = world(9);
    let (counting, dynamic) = detector("d1");
    let _ = run(&snapshot, &dynamic, None, 1);
    let order = counting.cells.lock().unwrap().clone();
    // One worker: tile by tile, by column and row of the tile.
    let tile = |c: &Cell| (c.0.div_euclid(4), c.1.div_euclid(4));
    let tiles: Vec<_> = order.iter().map(tile).collect();
    let mut sorted = tiles.clone();
    sorted.sort_unstable();
    assert_eq!(tiles, sorted);
    assert_eq!(order.len(), 81);
}

// ---------------------------------------------------------------- caches

#[test]
fn nothing_is_judged_again_while_the_inputs_are_the_same() {
    let snapshot = world(6);
    let dir = tempfile::tempdir().unwrap();
    let (first_detector, first) = detector("d1");
    let one = run(&snapshot, &first, Some(dir.path()), 4);
    assert_eq!(one.summary.cells_detected, 36);
    assert_eq!(first_detector.calls.load(Ordering::SeqCst), 36);

    let (second_detector, second) = detector("d1");
    let two = run(&snapshot, &second, Some(dir.path()), 4);
    assert_eq!(two.summary.cells_cached, 36);
    assert_eq!(two.summary.cells_detected, 0);
    assert_eq!(two.summary.tiles_run, 0);
    assert_eq!(second_detector.calls.load(Ordering::SeqCst), 0);
    assert_eq!(bytes(&one), bytes(&two));
}

/// Changes one input of the cell `(2, 2)` and checks which cells are judged
/// again: that cell alone, or also its neighbours for what they see.
fn judged_after(change: impl Fn(&mut WorldSnapshot), detector_version: &str) -> Vec<Cell> {
    let snapshot = world(6);
    let dir = tempfile::tempdir().unwrap();
    let (_, first) = detector("d1");
    let _ = run(&snapshot, &first, Some(dir.path()), 4);

    let mut changed = snapshot;
    change(&mut changed);
    let (again, second) = detector(detector_version);
    let outcome = run(&changed, &second, Some(dir.path()), 4);
    let mut cells = again.cells.lock().unwrap().clone();
    cells.sort_unstable();
    assert_eq!(
        usize::try_from(outcome.summary.cells_detected).unwrap(),
        cells.len()
    );
    cells
}

#[test]
fn a_changed_navmesh_version_judges_that_cell_again() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (2, 2)).navmeshes[1].vertices[2][2] += 3;
        },
        "d1",
    );
    assert_eq!(cells, vec![(2, 2)]);
}

#[test]
fn a_new_navmesh_version_judges_that_cell_again() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (2, 2))
                .navmeshes
                .push(mesh((2, 2), "other.esp", false, 5));
        },
        "d1",
    );
    assert_eq!(cells, vec![(2, 2)]);
}

#[test]
fn a_changed_object_judges_the_cell_and_its_neighbours_again() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (2, 2)).objects[0].object.position[0] += 40;
        },
        "d1",
    );
    // The detector looks at the ring around a cell, so the cells whose ring
    // holds the object are judged again, and no others.
    let expected: Vec<Cell> = (1..=3).flat_map(|x| (1..=3).map(move |y| (x, y))).collect();
    assert_eq!(cells, expected);
}

#[test]
fn changed_land_judges_the_cell_and_its_neighbours_again() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (2, 2)).land = Hash128(77);
        },
        "d1",
    );
    assert_eq!(cells.len(), 9);
    assert!(cells.contains(&(2, 2)));
}

#[test]
fn a_changed_destination_judges_that_cell_again() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (2, 2))
                .destinations
                .push(destination((2, 2), 1));
        },
        "d1",
    );
    assert_eq!(cells, vec![(2, 2)]);
}

fn anchor_in(cell: Cell, number: u32) -> mallet_core::facts::navmeshes::PlacedAnchor {
    mallet_core::facts::navmeshes::PlacedAnchor {
        id: RecordId::new("mod.esp", 0xA00 + number),
        plugin: "mod.esp".to_owned(),
        kind: mallet_core::facts::navmeshes::PlacedAnchorKind::Activator,
        place: Place::Exterior {
            worldspace: world_id(),
        },
        position: [cell.0 * 4096 + 1100, cell.1 * 4096 + 1100, 0],
        extent: [0; 3],
    }
}

#[test]
fn a_changed_anchor_judges_the_cell_and_its_neighbours_again() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (2, 2))
                .anchors
                .push(anchor_in((2, 2), 1));
        },
        "d1",
    );
    // An activator protects what lies within 256 units, across the border
    // of its cell too: the cells whose ring holds it are judged again.
    let expected: Vec<Cell> = (1..=3).flat_map(|x| (1..=3).map(move |y| (x, y))).collect();
    assert_eq!(cells, expected);
}

#[test]
fn an_anchor_in_the_ring_protects_what_lies_buried_next_to_it() {
    let mut snapshot = world(3);
    // Far under flat land in cell (1, 1), with an activator kept with the
    // cell next to it (as one standing at the border is), 100 units from
    // the mesh's corner.
    cell_mut(&mut snapshot, (1, 1)).navmeshes[1] = long_mesh((1, 1), "mod.esp", true, -300);
    let border = mallet_core::facts::navmeshes::PlacedAnchor {
        position: [4096 + 900, 4096 + 1100, -250],
        ..anchor_in((0, 1), 1)
    };
    cell_mut(&mut snapshot, (0, 1)).anchors.push(border);
    let detector: Arc<dyn CellDetector> =
        Arc::new(mallet_engine::world::audited::AuditDetector::new());
    let near = run(&snapshot, &detector, None, 2);
    let found = &near.results[&(tamriel(), (1, 1))];
    assert_eq!(found.count(TriangleClass::Buried), 4);
    assert_eq!(found.protected.len(), 1);
    // Without the activator, nothing is told.
    cell_mut(&mut snapshot, (0, 1)).anchors.clear();
    let bare = run(&snapshot, &detector, None, 2);
    assert!(bare.results[&(tamriel(), (1, 1))].protected.is_empty());
}

#[test]
fn a_changed_winner_judges_that_cell_again() {
    let cells = judged_after(
        |snapshot| {
            // The same two versions, but now the game's wins.
            let data = cell_mut(snapshot, (2, 2));
            data.navmeshes[0].used = true;
            data.navmeshes[1].used = false;
        },
        "d1",
    );
    assert_eq!(cells, vec![(2, 2)]);
}

#[test]
fn a_new_detector_version_judges_everything_again() {
    let cells = judged_after(|_| {}, "d2");
    assert_eq!(cells.len(), 36);
}

#[test]
fn a_far_change_leaves_the_cell_alone() {
    let cells = judged_after(
        |snapshot| {
            cell_mut(snapshot, (5, 5)).objects[0].object.position[1] += 9;
        },
        "d1",
    );
    assert!(!cells.contains(&(2, 2)));
    assert!(cells.contains(&(5, 5)));
}

#[test]
fn a_new_load_order_with_the_same_winners_changes_nothing() {
    let cells = judged_after(
        |snapshot| {
            // Every cell's versions listed the other way round and the
            // stamp of the plugins different: the winners are the same.
            for data in snapshot
                .places
                .get_mut(&tamriel())
                .unwrap()
                .cells
                .values_mut()
            {
                data.navmeshes.reverse();
            }
            snapshot.stamp = "stamp-2".to_owned();
        },
        "d1",
    );
    assert!(cells.is_empty());
}

#[test]
fn the_cache_can_be_ignored() {
    let snapshot = world(4);
    let dir = tempfile::tempdir().unwrap();
    let (_, first) = detector("d1");
    let _ = run(&snapshot, &first, Some(dir.path()), 2);
    let (again, second) = detector("d1");
    let mut forced = request(2);
    forced.force = true;
    let outcome = run_world(
        services(snapshot, second, Some(dir.path())),
        &forced,
        &Arc::new(Control::new()),
        None,
    );
    assert_eq!(outcome.summary.cells_detected, 16);
    assert_eq!(again.calls.load(Ordering::SeqCst), 16);
}

// ---------------------------------------------------------- stop and go

#[test]
fn a_stopped_run_keeps_what_it_did_and_the_next_goes_on() {
    let snapshot = world(8);
    let dir = tempfile::tempdir().unwrap();
    let control = Arc::new(Control::new());
    let mut stopping = Counting::new("d1");
    stopping.stop_after = Some((10, Arc::clone(&control)));
    let stopping: Arc<dyn CellDetector> = Arc::new(stopping);
    let stopped = run_world(
        services(snapshot.clone(), stopping, Some(dir.path())),
        &request(1),
        &control,
        None,
    );
    assert_eq!(stopped.summary.state, RunState::Stopped);
    assert_eq!(stopped.results.len(), 10);
    assert_eq!(stopped.summary.cells_total, 64);

    let (rest, second) = detector("d1");
    let finished = run(&snapshot, &second, Some(dir.path()), 4);
    assert_eq!(finished.summary.state, RunState::Finished);
    assert_eq!(finished.summary.cells_cached, 10);
    assert_eq!(finished.summary.cells_detected, 54);
    assert_eq!(rest.calls.load(Ordering::SeqCst), 54);
    assert_eq!(finished.results.len(), 64);

    // And the whole equals a run that was never stopped.
    let (_, whole) = detector("d1");
    let straight = run(&snapshot, &whole, None, 4);
    assert_eq!(bytes(&finished), bytes(&straight));
}

#[test]
fn a_stopped_first_run_does_not_stamp_the_place_and_counts_no_failure() {
    let dir = tempfile::tempdir().unwrap();
    let control = Arc::new(Control::new());
    let mut stopping = Counting::new("d1");
    stopping.stop_after = Some((10, Arc::clone(&control)));
    let stopping: Arc<dyn CellDetector> = Arc::new(stopping);
    let stopped = run_world(
        services(world(8), stopping, Some(dir.path())),
        &request(1),
        &control,
        None,
    );
    assert_eq!(stopped.summary.state, RunState::Stopped);
    // Cells that were not reached are not failures.
    assert_eq!(stopped.summary.cells_failed, 0);
    // The cells that were judged are kept, but the place is not marked as
    // looked at under these plugins: most of it was not.
    let cache = WorldCache::new(dir.path(), "skyrimse");
    let store = cache.load_store(&tamriel()).unwrap();
    assert!(!store.cells.is_empty());
    assert!(store.stamp.is_empty(), "{:?}", store.stamp);

    let (_, second) = detector("d1");
    let finished = run(&world(8), &second, Some(dir.path()), 1);
    assert_eq!(finished.summary.state, RunState::Finished);
    let store = cache.load_store(&tamriel()).unwrap();
    assert_eq!(store.stamp, "stamp-1");
}

#[test]
fn a_run_that_was_stopped_before_it_began_does_nothing() {
    let control = Arc::new(Control::new());
    control.cancel();
    let (counting, dynamic) = detector("d1");
    let outcome = run_world(
        services(world(4), dynamic, None),
        &request(2),
        &control,
        None,
    );
    assert_eq!(outcome.summary.state, RunState::Stopped);
    assert_eq!(counting.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn a_failing_cell_has_no_result_and_the_rest_goes_on() {
    let mut failing = Counting::new("d1");
    failing.panic_on = Some((2, 2));
    let failing: Arc<dyn CellDetector> = Arc::new(failing);
    let outcome = run(&world(4), &failing, None, 4);
    assert_eq!(outcome.summary.cells_failed, 1);
    assert_eq!(outcome.summary.state, RunState::Incomplete);
    assert_eq!(outcome.results.len(), 15);
    assert!(!outcome.results.contains_key(&(tamriel(), (2, 2))));
}

#[test]
fn the_background_run_can_be_watched() {
    let (_, dynamic) = detector("d1");
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let events = Arc::clone(&events);
        Arc::new(move |event: &WorldEvent| events.lock().unwrap().push(event.clone()))
    };
    let handle = WorldRun::start(services(world(6), dynamic, None), request(2), Some(sink));
    let outcome = handle.wait().unwrap();
    assert!(handle.is_finished());
    assert_eq!(outcome.summary.state, RunState::Finished);
    let progress = handle.progress();
    assert_eq!(progress.phase, Phase::Finished);
    assert_eq!((progress.cells_done, progress.cells_total), (36, 36));
    let events = events.lock().unwrap();
    assert!(matches!(events.last(), Some(WorldEvent::Finished(_))));
    let done: Vec<u32> = events
        .iter()
        .filter_map(|event| match event {
            WorldEvent::Progress(progress) => Some(progress.cells_done),
            WorldEvent::Finished(_) => None,
        })
        .collect();
    assert!(done.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(events.iter().any(|event| matches!(
        event,
        WorldEvent::Progress(p) if p.phase == Phase::Reading
    )));
}

#[test]
fn a_paused_background_run_waits_and_a_stopped_one_ends() {
    let (counting, dynamic) = detector("d1");
    let handle = WorldRun::start(services(world(8), dynamic, None), request(2), None);
    handle.pause();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let before = counting.calls.load(Ordering::SeqCst);
    std::thread::sleep(std::time::Duration::from_millis(150));
    // While paused at most the cells already begun finish.
    assert!(counting.calls.load(Ordering::SeqCst) <= before + 2);
    assert!(handle.progress().paused);
    handle.cancel();
    let outcome = handle.wait().unwrap();
    assert_eq!(outcome.summary.state, RunState::Stopped);
    assert!(outcome.results.len() < 64);
}

// ------------------------------------------------------------ the cap

#[test]
fn the_number_of_threads_follows_the_setting() {
    let (_, dynamic) = detector("d1");
    for (cores, logical, memory, expected) in [
        (Cores::Few, 24, None, 2),
        (Cores::Half, 24, None, 12),
        (Cores::Half, 8, None, 4),
        (Cores::All, 6, None, 6),
        // A budget of 1 MB leaves room for no worker beyond the one.
        (Cores::All, 24, Some(1), 1),
    ] {
        let mut asked = request(1);
        asked.cores = cores;
        asked.logical_cores = Some(logical);
        asked.memory_budget_megabytes = memory;
        let outcome = run_world(
            services(world(16), Arc::clone(&dynamic), None),
            &asked,
            &Arc::new(Control::new()),
            None,
        );
        assert_eq!(
            outcome.summary.workers, expected,
            "{cores:?} on {logical} cores"
        );
    }
}

// ---------------------------------------------------------- the models

struct CountingModels {
    reads: AtomicUsize,
}

impl ModelSource for CountingModels {
    fn read(&self, _path: &str) -> Option<Arc<ModelMesh>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(2));
        Some(Arc::new(ModelMesh {
            points: Vec::new(),
            triangles: Vec::new(),
            collision: Some(CollisionMesh::default()),
        }))
    }
}

#[test]
fn each_model_is_read_once_however_many_cells_and_threads_ask() {
    let mut snapshot = world(8);
    for (cell, data) in &mut snapshot.places.get_mut(&tamriel()).unwrap().cells {
        data.objects
            .push(object(*cell, 5000, Some("meshes/rock.nif")));
        data.objects
            .push(object(*cell, 5001, Some("Meshes/Rock.nif")));
        data.objects
            .push(object(*cell, 5002, Some("meshes/tree.nif")));
    }
    let models = Arc::new(CountingModels {
        reads: AtomicUsize::new(0),
    });
    let (_, dynamic) = detector("d1");
    let outcome = run_world(
        WorldServices {
            reader: Box::new(FixedReader::new(snapshot)),
            models: models.clone(),
            detector: dynamic,
            cache: None,
        },
        &request(8),
        &Arc::new(Control::new()),
        None,
    );
    assert_eq!(outcome.results.len(), 64);
    // `rock` in two spellings is one model.
    assert_eq!(models.reads.load(Ordering::SeqCst), 2);
    assert_eq!(outcome.summary.models_read, 2);
}

// ------------------------------------------------------ the changed check

#[test]
fn the_check_after_a_scan_names_the_places_that_changed() {
    let snapshot = world(6);
    let dir = tempfile::tempdir().unwrap();
    let (_, first) = detector("d1");
    let _ = run(&snapshot, &first, Some(dir.path()), 4);
    let cache = WorldCache::new(dir.path(), "skyrimse");

    // Nothing changed and the plugins are the same files: no reading.
    let mut same = FixedReader::new(snapshot.clone());
    let nothing = changed_since(&mut same, "d1", &cache);
    assert!(nothing.changed.is_empty());
    assert!(nothing.without_reading);
    assert_eq!(nothing.known, 36);
    assert_eq!(same.reads, 0);

    // A mod changed two places in two different ways.
    let mut changed = snapshot.clone();
    changed.stamp = "stamp-2".to_owned();
    cell_mut(&mut changed, (1, 1)).navmeshes[1].vertices[0][0] += 1;
    cell_mut(&mut changed, (4, 4)).land = Hash128(5);
    let mut reader = FixedReader::new(changed);
    let found = changed_since(&mut reader, "d1", &cache);
    assert!(!found.without_reading);
    assert_eq!(reader.reads, 1);
    let named: Vec<(Cell, Vec<InputKind>)> = found
        .changed
        .iter()
        .map(|place| (place.cell, place.what.clone()))
        .collect();
    assert!(named.contains(&((1, 1), vec![InputKind::Navmesh])));
    assert!(named.contains(&((4, 4), vec![InputKind::Land])));
    // The neighbours of (4, 4) see its land: they are named, for that.
    assert!(named.contains(&((3, 3), vec![InputKind::Neighbours])));
    assert_eq!(named.len(), 2 + 8);
    assert!(found.changed.iter().all(|place| !place.what.is_empty()));

    // A winner that changed is named as such.
    let mut other = snapshot.clone();
    other.stamp = "stamp-3".to_owned();
    let data = cell_mut(&mut other, (0, 0));
    data.navmeshes[0].used = true;
    data.navmeshes[1].used = false;
    let found = changed_since(&mut FixedReader::new(other), "d1", &cache);
    assert_eq!(found.changed.len(), 1);
    assert_eq!(found.changed[0].what, vec![InputKind::Winner]);

    // A new detector makes everything stale.
    let found = changed_since(&mut FixedReader::new(snapshot), "d2", &cache);
    assert_eq!(found.changed.len(), 36);
    assert!(
        found
            .changed
            .iter()
            .all(|p| p.what == vec![InputKind::Detector])
    );
}

#[test]
fn plugins_that_changed_nothing_here_are_noticed_once() {
    let snapshot = world(4);
    let dir = tempfile::tempdir().unwrap();
    let (_, first) = detector("d1");
    let _ = run(&snapshot, &first, Some(dir.path()), 2);
    let cache = WorldCache::new(dir.path(), "skyrimse");

    let mut touched = snapshot;
    touched.stamp = "stamp-9".to_owned();
    let mut reader = FixedReader::new(touched.clone());
    let once = changed_since(&mut reader, "d1", &cache);
    assert!(once.changed.is_empty());
    assert_eq!(reader.reads, 1);
    // The new stamp was kept: the next check does not read.
    let mut reader = FixedReader::new(touched);
    let again = changed_since(&mut reader, "d1", &cache);
    assert!(again.without_reading);
    assert_eq!(reader.reads, 0);
}

#[test]
fn a_check_does_not_stamp_a_place_a_stopped_run_left_partial() {
    let dir = tempfile::tempdir().unwrap();
    let control = Arc::new(Control::new());
    let mut stopping = Counting::new("d1");
    stopping.stop_after = Some((10, Arc::clone(&control)));
    let stopping: Arc<dyn CellDetector> = Arc::new(stopping);
    let stopped = run_world(
        services(world(4), stopping, Some(dir.path())),
        &request(1),
        &control,
        None,
    );
    assert_eq!(stopped.summary.state, RunState::Stopped);
    let cache = WorldCache::new(dir.path(), "skyrimse");
    assert!(!cache.load_store(&tamriel()).unwrap().complete);

    // Plugins that changed nothing here: the stored cells all agree, but only
    // they were compared, so the place is not said to be looked at whole.
    let mut touched = world(4);
    touched.stamp = "stamp-9".to_owned();
    let found = changed_since(&mut FixedReader::new(touched.clone()), "d1", &cache);
    assert!(found.changed.is_empty());
    let store = cache.load_store(&tamriel()).unwrap();
    assert!(store.stamp.is_empty(), "{:?}", store.stamp);
    let mut reader = FixedReader::new(touched);
    assert!(!changed_since(&mut reader, "d1", &cache).without_reading);
}

#[test]
fn without_any_results_there_is_nothing_to_have_changed() {
    let dir = tempfile::tempdir().unwrap();
    let cache = WorldCache::new(dir.path(), "skyrimse");
    let mut reader = FixedReader::new(world(3));
    let found = changed_since(&mut reader, "d1", &cache);
    assert_eq!(found.known, 0);
    assert!(found.changed.is_empty());
    assert_eq!(reader.reads, 0);
}

// ------------------------------------------------- the provisional detector

#[test]
fn the_provisional_detector_finds_what_lies_far_under_the_land() {
    let mut snapshot = world(3);
    {
        // A mesh far below flat land at 0.
        let data = cell_mut(&mut snapshot, (1, 1));
        data.navmeshes[1] = mesh((1, 1), "mod.esp", true, -300);
        // A mesh a little in the ground, as the game's own are.
        let data = cell_mut(&mut snapshot, (0, 0));
        data.navmeshes[1] = mesh((0, 0), "mod.esp", true, -30);
    }
    let detector: Arc<dyn CellDetector> = Arc::new(ProvisionalDetector);
    let outcome = run(&snapshot, &detector, None, 2);
    let buried = &outcome.results[&(tamriel(), (1, 1))];
    assert_eq!(buried.count(TriangleClass::Buried), 2);
    assert_eq!(buried.judged, 2);
    assert_eq!(buried.hits[0].meshes[0].triangles, vec![0, 1]);
    assert!(buried.flagged());
    let shallow = &outcome.results[&(tamriel(), (0, 0))];
    assert_eq!(shallow.count(TriangleClass::Buried), 0);
    assert!(!shallow.flagged());
    // A walkable island: one area nothing leads out of.
    assert_eq!(shallow.components, 1);
    assert_eq!(shallow.closed_components, 1);
}

// ------------------------------------------------------------- interiors

#[test]
fn an_interior_cell_is_a_tile_of_its_own() {
    let place = PlaceKey::Interior("BreezehomeMain".to_owned());
    let mut shape = mesh((0, 0), "mod.esp", true, 0);
    shape.place = Place::Interior {
        cell: RecordId::new("skyrim.esm", 0x165),
    };
    let data = CellData {
        navmeshes: vec![shape],
        objects: vec![object((0, 0), 1, None)],
        ..CellData::default()
    };
    let mut snapshot = WorldSnapshot::default();
    snapshot.places.insert(
        place,
        PlaceData {
            cells: BTreeMap::from([((0, 0), data)]),
            scope: [(0, 0)].into_iter().collect(),
            ..PlaceData::default()
        },
    );
    let (_, dynamic) = detector("d1");
    let dir = tempfile::tempdir().unwrap();
    let outcome = run(&snapshot, &dynamic, Some(dir.path()), 2);
    assert_eq!(outcome.results.len(), 1);
    // Saved under a place of its own, apart from every worldspace.
    let names: Vec<String> = files(dir.path()).keys().cloned().collect();
    assert!(names.iter().all(|name| name.contains("i-breezehomemain")));
    assert_eq!(names.len(), 2);
}

#[test]
fn the_files_stay_in_the_cache_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (_, dynamic) = detector("d1");
    let _ = run(&world(4), &dynamic, Some(dir.path()), 2);
    for name in files(dir.path()).keys() {
        assert!(name.starts_with("skyrimse/"), "{name}");
        assert!(!name.contains(".part"), "{name}");
    }
}

// -------------------------------------------------------- never panics

mod never_panics {
    use super::*;
    use proptest::prelude::*;

    fn arbitrary_mesh() -> impl Strategy<Value = NavmeshShape> {
        (
            proptest::collection::vec(any::<[i32; 3]>(), 0..8),
            proptest::collection::vec(any::<[u32; 3]>(), 0..8),
            proptest::bool::ANY,
        )
            .prop_map(|(vertices, triangles, used)| {
                let edges = triangles
                    .iter()
                    .map(|t| {
                        [
                            Beyond::Triangle(t[0]),
                            Beyond::Link {
                                navmesh: RecordId::new("x.esp", t[1]),
                                triangle: t[2],
                            },
                            Beyond::Nothing,
                        ]
                    })
                    .collect();
                NavmeshShape {
                    vertices,
                    triangles,
                    edges,
                    doors: vec![(7, RecordId::new("x.esp", 1))],
                    ..mesh((0, 0), "x.esp", used, 0)
                }
            })
    }

    proptest! {
        #[test]
        fn the_provisional_detector_never_panics(
            shapes in proptest::collection::vec(arbitrary_mesh(), 0..4),
            heights in proptest::collection::vec(any::<i32>(), 0..1200),
            positions in proptest::collection::vec(any::<[i32; 3]>(), 0..6),
        ) {
            let place = tamriel();
            let objects: Vec<WorldObject> = positions
                .iter()
                .enumerate()
                .map(|(number, position)| {
                    let mut solid = object((0, 0), u32::try_from(number).unwrap(), Some("x"));
                    solid.object.position = *position;
                    solid
                })
                .collect();
            let ground_cell = GroundCell { heights, ..ground((0, 0), 0) };
            let detector = ProvisionalDetector;
            let input = CellInput {
                place: &place,
                cell: (0, 0),
                navmeshes: &shapes,
                ground: Some(&ground_cell),
                ring_ground: Vec::new(),
                roads: mallet_analysis::navmesh_repair::Roads::default(),
                destinations: &[],
                anchors: Vec::new(),
                objects: objects
                    .iter()
                    .map(|o| mallet_engine::world::detect::SolidObject {
                        object: &o.object,
                        mesh: None,
                        bounds: None,
                        kind: None,
                        passable: false,
                        model: None,
                    })
                    .collect(),
                official: None,
            };
            let _ = detector.detect(&input);
            let found = mallet_engine::world::audited::AuditDetector::new().detect(&input);
            prop_assert!(found.hits.iter().all(|hit| hit.count > 0));
        }

        #[test]
        fn a_damaged_cache_file_is_read_as_missing(content in proptest::collection::vec(any::<u8>(), 0..300)) {
            let dir = tempfile::tempdir().unwrap();
            let cache = WorldCache::new(dir.path(), "g");
            let tile = mallet_engine::world::tiles::TileId { place: tamriel(), x: 0, y: 0 };
            let folder = dir.path().join("g").join(tamriel().file_stem());
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("tile-4-0_0.json"), &content).unwrap();
            std::fs::write(folder.join("fingerprints.json"), &content).unwrap();
            let _ = cache.load_tile(&tile, 4, "d");
            let _ = cache.load_store(&tamriel());
            let _ = cache.stored_places();
        }
    }
}

#[test]
fn a_run_of_a_part_does_not_say_the_rest_is_current() {
    let snapshot = world(6);
    let dir = tempfile::tempdir().unwrap();
    let (_, first) = detector("d1");
    let _ = run(&snapshot, &first, Some(dir.path()), 4);
    let cache = WorldCache::new(dir.path(), "skyrimse");

    // A plugin changed cell (1, 1); then only cell (4, 4) is judged again.
    let mut changed = snapshot;
    changed.stamp = "stamp-2".to_owned();
    cell_mut(&mut changed, (1, 1)).navmeshes[1].vertices[0][0] += 1;
    let (_, second) = detector("d1");
    let mut narrow = request(2);
    narrow.scope = WorldScope::cells("Tamriel", [(4, 4)]);
    let mut trimmed = changed.clone();
    if let Some(place) = trimmed.places.get_mut(&tamriel()) {
        place.scope = std::collections::BTreeSet::from([(4, 4)]);
    }
    let _ = run_world(
        services(trimmed, second, Some(dir.path())),
        &narrow,
        &Arc::new(Control::new()),
        None,
    );

    let mut reader = FixedReader::new(changed);
    let found = changed_since(&mut reader, "d1", &cache);
    assert!(!found.without_reading);
    assert!(found.changed.iter().any(|place| place.cell == (1, 1)));
}

#[test]
fn a_mesh_replaced_under_the_same_name_judges_the_cells_around_it_again() {
    let cells = judged_after(
        |snapshot| {
            let object = &mut cell_mut(snapshot, (2, 2)).objects[0];
            object.model_identity = Hash128(99);
        },
        "d1",
    );
    assert!(cells.contains(&(2, 2)));
    assert_eq!(cells.len(), 9);
}
