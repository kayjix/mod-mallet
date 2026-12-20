//! Tests of the second scene of the tile engine: the cell as the game alone
//! has it (the official plugins, no mod). Damage the game's own version of a
//! mesh has too is not a mod's and is left out of what the audit reports.
//! A made-up world: no plugin is read.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::type_complexity,
    missing_docs
)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_engine::world::audited::AuditDetector;
use mallet_engine::world::detect::{
    CellDetection, CellDetector, CellInput, ClassHit, TriangleClass,
};
use mallet_engine::world::fingerprint::Fingerprints;
use mallet_engine::world::hash::Hasher128;
use mallet_engine::world::models::ModelSource;
use mallet_engine::world::pool::{Control, Cores};
use mallet_engine::world::run::{WorldOutcome, WorldRequest, WorldServices, run_world};
use mallet_engine::world::snapshot::{
    Cell, CellData, OfficialCell, OfficialLand, PlaceData, PlaceKey, WorldObject, WorldSnapshot,
};
use mallet_engine::world::source::{FixedReader, WorldReader, WorldScope};

fn tamriel() -> PlaceKey {
    PlaceKey::World("Tamriel".to_owned())
}

fn world_id() -> RecordId {
    RecordId::new("skyrim.esm", 0x3C)
}

/// A strip of twelve triangles in the cell on flat land at 0: the first
/// triangles stand on it, the last `buried` of them lie 300 under it. The
/// `plugin` wrote this version; `extra` more triangles lie under the land.
fn mesh(cell: Cell, plugin: &str, used: bool, buried: usize) -> NavmeshShape {
    let (x0, y0) = (cell.0 * 4096 + 500, cell.1 * 4096 + 500);
    let total = 12usize;
    let mut vertices = Vec::new();
    for column in 0..=(total / 2 + 1) {
        let at = x0 + i32::try_from(column).unwrap() * 100;
        for row in 0..2 {
            // Corners 2 + i belong to triangle i; the last `buried`
            // triangles need every corner of theirs deep.
            let number = column * 2 + row;
            let deep = buried > 0 && number >= total - buried;
            vertices.push([at, y0 + row as i32 * 100, if deep { -300 } else { 0 }]);
        }
    }
    let triangles: Vec<[u32; 3]> = (0..total)
        .map(|number| {
            let a = u32::try_from(number).unwrap();
            if number % 2 == 0 {
                [a, a + 1, a + 2]
            } else {
                [a, a + 2, a + 1]
            }
        })
        .collect();
    let edges = (0..total)
        .map(|number| {
            let beside = |other: usize| {
                if other < total {
                    Beyond::Triangle(u32::try_from(other).unwrap())
                } else {
                    Beyond::Nothing
                }
            };
            [
                if number > 0 {
                    beside(number - 1)
                } else {
                    Beyond::Nothing
                },
                beside(number + 1),
                Beyond::Nothing,
            ]
        })
        .collect();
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
        vertices,
        triangles,
        edges,
        doors: Vec::new(),
    }
}

/// The same strip as [`mesh`] without damage on land at 0, with its first
/// corners lifted 300 units: laid over land that was later raised to 300,
/// the last four triangles lie in it.
fn stepped(cell: Cell, plugin: &str, used: bool) -> NavmeshShape {
    let mut shape = mesh(cell, plugin, used, 0);
    for vertex in shape.vertices.iter_mut().take(8) {
        vertex[2] = 300;
    }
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

fn object(cell: Cell, number: u32, owner: &str) -> WorldObject {
    WorldObject {
        object: PlacedObject {
            id: RecordId::new("skyrim.esm", number),
            plugin: owner.to_owned(),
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
        model: None,
        model_identity: mallet_engine::world::hash::Hash128::default(),
        bounds: None,
        kind: None,
        passable: true,
    }
}

/// A world of `size` x `size` cells from `(0, 0)`: in every one the game's
/// mesh (with `official_buried` triangles under the land) and a mod's mesh
/// that wins (with `mod_buried`), flat land, and the game's version of the
/// cell, which is the same world.
fn world(size: i32, official_buried: usize, mod_buried: usize) -> WorldSnapshot {
    let mut cells = BTreeMap::new();
    let mut scope = BTreeSet::new();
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
                objects: vec![object(cell, (x * 100 + y).unsigned_abs(), "skyrim.esm")],
                ..CellData::default()
            };
            if inside {
                data.navmeshes = vec![
                    mesh(cell, "skyrim.esm", false, official_buried),
                    mesh(cell, "mod.esp", true, mod_buried),
                ];
                scope.insert(cell);
            }
            data.official = Some(OfficialCell {
                meshes: if inside { vec![0] } else { Vec::new() },
                ..OfficialCell::default()
            });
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

fn run_with(
    snapshot: &WorldSnapshot,
    detector: Arc<dyn CellDetector>,
    workers: u32,
) -> WorldOutcome {
    let mut request = WorldRequest::new(WorldScope::default());
    request.cores = Cores::Exact(workers);
    request.logical_cores = Some(16);
    request.low_priority = false;
    run_world(
        WorldServices {
            reader: Box::new(FixedReader::new(snapshot.clone())),
            models: Arc::new(NoModels),
            detector,
            cache: None,
        },
        &request,
        &Arc::new(Control::new()),
        None,
    )
}

fn audit(snapshot: &WorldSnapshot, workers: u32) -> WorldOutcome {
    run_with(snapshot, Arc::new(AuditDetector::new()), workers)
}

fn found(outcome: &WorldOutcome, cell: Cell) -> &CellDetection {
    outcome.results.get(&(tamriel(), cell)).unwrap()
}

#[test]
fn damage_the_game_has_too_is_not_blamed_on_a_mod() {
    // The mod's mesh is the game's and has the same six buried triangles.
    let snapshot = world(3, 6, 6);
    let outcome = audit(&snapshot, 2);
    for cell in &snapshot.places[&tamriel()].scope {
        let result = found(&outcome, *cell);
        assert!(!result.flagged(), "{cell:?}");
        assert_eq!(result.count(TriangleClass::Buried), 0);
        assert_eq!(result.inherited, 6, "{cell:?}");
    }
}

#[test]
fn without_the_game_alone_the_same_damage_is_flagged() {
    let mut snapshot = world(3, 6, 6);
    for cell in snapshot
        .places
        .get_mut(&tamriel())
        .unwrap()
        .cells
        .values_mut()
    {
        cell.official = None;
    }
    let outcome = audit(&snapshot, 2);
    let result = found(&outcome, (1, 1));
    assert!(result.flagged());
    assert_eq!(result.count(TriangleClass::Buried), 6);
    assert_eq!(result.inherited, 0);
}

#[test]
fn only_what_a_mod_added_is_flagged() {
    // The game's mesh has four buried triangles, the mod's eight: the four
    // the game has are the game's.
    let snapshot = world(3, 4, 8);
    let outcome = audit(&snapshot, 2);
    let result = found(&outcome, (1, 1));
    assert_eq!(result.count(TriangleClass::Buried), 4);
    assert_eq!(result.inherited, 4);
    assert!(result.flagged());
}

#[test]
fn a_mod_that_raises_the_land_is_blamed_where_the_game_had_no_damage() {
    // The game's mesh is healthy on the game's land, the mod's land lies
    // 300 units over the same mesh.
    let mut snapshot = world(3, 0, 0);
    {
        let cell = cell_mut(&mut snapshot, (1, 1));
        cell.navmeshes = vec![
            stepped((1, 1), "skyrim.esm", false),
            stepped((1, 1), "mod.esp", true),
        ];
        cell.ground = Some(ground((1, 1), 300));
        cell.official.as_mut().unwrap().land = OfficialLand::Differs(Some(ground((1, 1), 0)));
    }
    let outcome = audit(&snapshot, 1);
    let result = found(&outcome, (1, 1));
    assert!(result.flagged());
    assert!(result.count(TriangleClass::Buried) > 0);
    assert_eq!(result.inherited, 0);
    // A neighbour whose land the mod left alone is healthy.
    assert!(!found(&outcome, (0, 0)).flagged());
}

#[test]
fn a_mesh_a_mod_made_has_no_game_version_to_inherit_from() {
    let mut snapshot = world(3, 6, 6);
    {
        let cell = cell_mut(&mut snapshot, (1, 1));
        // Only the mod's mesh exists.
        cell.navmeshes = vec![mesh((1, 1), "mod.esp", true, 6)];
        cell.official.as_mut().unwrap().meshes = Vec::new();
    }
    let outcome = audit(&snapshot, 1);
    let result = found(&outcome, (1, 1));
    assert_eq!(result.count(TriangleClass::Buried), 6);
    assert_eq!(result.inherited, 0);
}

#[test]
fn the_game_alone_changes_the_fingerprint_of_a_cell_and_its_neighbours() {
    let base = world(3, 6, 6);
    let before = Fingerprints::of(&base);
    let effective = |snapshot: &WorldSnapshot, cell: Cell| {
        Fingerprints::of(snapshot).effective(&tamriel(), cell, "audit-4")
    };
    // The game's land under the cell differs.
    let mut land = base.clone();
    cell_mut(&mut land, (1, 1)).official.as_mut().unwrap().land =
        OfficialLand::Differs(Some(ground((1, 1), 50)));
    assert_ne!(effective(&base, (1, 1)), effective(&land, (1, 1)));
    // ... and the neighbour's result depends on it, too.
    assert_ne!(effective(&base, (0, 1)), effective(&land, (0, 1)));
    assert_eq!(effective(&base, (5, 5)), effective(&land, (5, 5)));
    // An object a mod changed here.
    let mut moved = base.clone();
    cell_mut(&mut moved, (1, 1))
        .official
        .as_mut()
        .unwrap()
        .added = vec![object((1, 1), 77, "skyrim.esm")];
    assert_ne!(effective(&base, (1, 1)), effective(&moved, (1, 1)));
    assert_ne!(effective(&base, (2, 2)), effective(&moved, (2, 2)));
    // Which version of a mesh the game alone uses.
    let mut winner = base.clone();
    cell_mut(&mut winner, (1, 1))
        .official
        .as_mut()
        .unwrap()
        .meshes = vec![1];
    assert_ne!(
        before.cell(&tamriel(), (1, 1)).unwrap().winners,
        Fingerprints::of(&winner)
            .cell(&tamriel(), (1, 1))
            .unwrap()
            .winners
    );
}

/// Remembers what the second scene held.
#[derive(Default)]
struct Spy {
    seen: Mutex<BTreeMap<Cell, (usize, usize, Option<i32>, usize)>>,
}

impl CellDetector for Spy {
    fn version(&self) -> &'static str {
        "spy"
    }

    fn detect(&self, input: &CellInput<'_>) -> CellDetection {
        if let Some(official) = &input.official {
            self.seen.lock().unwrap().insert(
                input.cell,
                (
                    official.navmeshes.len(),
                    official.objects.len(),
                    official.ground.and_then(|g| g.heights.first().copied()),
                    input.objects.len(),
                ),
            );
        }
        // Damage found: the engine then looks at the game's side too.
        CellDetection {
            hits: vec![ClassHit {
                class: TriangleClass::Buried,
                count: 1,
                meshes: Vec::new(),
            }],
            ..CellDetection::default()
        }
    }
}

#[test]
fn the_second_scene_has_the_games_objects_land_and_meshes() {
    let mut snapshot = world(3, 0, 0);
    // A mod moved the object of the cell (1, 1) away to the cell (0, 1) and
    // added a new one in (1, 1): the game has the first in (1, 1) and none
    // in (0, 1).
    let moved_id = RecordId::new("skyrim.esm", 101);
    let game_version = snapshot.places[&tamriel()].cells[&(1, 1)].objects[0].clone();
    {
        let own = cell_mut(&mut snapshot, (1, 1));
        own.objects = vec![object((1, 1), 900, "mod.esp")];
        let official = own.official.as_mut().unwrap();
        official.removed = vec![RecordId::new("skyrim.esm", 900)];
        official.added = vec![game_version];
        official.land = OfficialLand::Differs(Some(ground((1, 1), 77)));
    }
    {
        let near = cell_mut(&mut snapshot, (0, 1));
        let mut moved = object((0, 1), 101, "mod.esp");
        moved.object.id = moved_id.clone();
        near.objects.push(moved);
        near.official.as_mut().unwrap().removed = vec![moved_id];
    }
    let spy = Arc::new(Spy::default());
    let _ = run_with(&snapshot, spy.clone(), 1);
    let seen = spy.seen.lock().unwrap();
    let (meshes, objects, land, setups) = seen[&(1, 1)];
    assert_eq!(meshes, 1);
    // The ring of (1, 1) in the game: its 9 cells with one object each (the
    // game's own in the middle, not the mod's new one, and not the one the
    // mod moved into (0, 1)); in the setup: one more at (0, 1).
    assert_eq!(objects, 9);
    assert_eq!(setups, 10);
    assert_eq!(land, Some(77));
    // A cell the mod left alone sees the setup's own land.
    assert_eq!(seen[&(2, 2)].2, Some(0));
}

#[test]
fn the_audit_with_the_game_alone_gives_the_same_bytes_on_any_number_of_threads() {
    // A world with all the cases: inherited damage, new damage, a raised
    // land, a mesh a mod made.
    let mut snapshot = world(6, 5, 5);
    {
        let cell = cell_mut(&mut snapshot, (1, 1));
        cell.navmeshes = vec![
            mesh((1, 1), "skyrim.esm", false, 4),
            mesh((1, 1), "mod.esp", true, 8),
        ];
    }
    {
        let cell = cell_mut(&mut snapshot, (2, 3));
        cell.navmeshes = vec![
            stepped((2, 3), "skyrim.esm", false),
            stepped((2, 3), "mod.esp", true),
        ];
        cell.ground = Some(ground((2, 3), 300));
        cell.official.as_mut().unwrap().land = OfficialLand::Differs(Some(ground((2, 3), 0)));
    }
    {
        let cell = cell_mut(&mut snapshot, (4, 4));
        cell.navmeshes = vec![mesh((4, 4), "mod.esp", true, 7)];
        cell.official.as_mut().unwrap().meshes = Vec::new();
    }
    let serial = audit(&snapshot, 1);
    let parallel = audit(&snapshot, 4);
    assert_eq!(serial.summary.workers, 1);
    assert_eq!(parallel.summary.workers, 4);
    assert_eq!(serial.results.len(), 36);
    let bytes = |outcome: &WorldOutcome| {
        serde_json::to_string(&outcome.results.iter().collect::<Vec<_>>()).unwrap()
    };
    assert_eq!(bytes(&serial), bytes(&parallel));
    // The cases came out as they should.
    assert_eq!(found(&serial, (0, 0)).inherited, 5);
    assert!(!found(&serial, (0, 0)).flagged());
    assert_eq!(found(&serial, (1, 1)).count(TriangleClass::Buried), 4);
    assert!(found(&serial, (2, 3)).flagged());
    assert_eq!(found(&serial, (4, 4)).count(TriangleClass::Buried), 7);
}

mod never_panics {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn nonsense_about_the_game_alone_does_not_make_the_audit_fail(
            slots in prop::collection::vec(0usize..6, 0..4),
            removed in prop::collection::vec(0u32..300, 0..4),
            added in prop::collection::vec(0u32..300, 0..4),
            height in -5000i32..5000,
            lost_land in any::<bool>(),
            official_buried in 0usize..13,
            mod_buried in 0usize..13,
        ) {
            let mut snapshot = world(3, official_buried, mod_buried);
            {
                let cell = cell_mut(&mut snapshot, (1, 1));
                let official = cell.official.as_mut().unwrap();
                official.meshes = slots;
                official.removed = removed.iter().map(|n| RecordId::new("skyrim.esm", *n)).collect();
                official.added = added.iter().map(|n| object((1, 1), *n, "skyrim.esm")).collect();
                official.land = if lost_land {
                    OfficialLand::Differs(None)
                } else {
                    OfficialLand::Differs(Some(ground((1, 1), height)))
                };
            }
            let outcome = audit(&snapshot, 2);
            prop_assert_eq!(outcome.summary.cells_failed, 0);
            prop_assert_eq!(outcome.results.len(), 9);
        }
    }
}

/// The strip of [`mesh`] turned to run west from its first corner, so that
/// most of it lies in the cell to the west (the winding is kept).
fn reaching_west(cell: Cell, plugin: &str, used: bool) -> NavmeshShape {
    let mut shape = mesh(cell, plugin, used, 0);
    let from = cell.0 * 4096 + 500;
    for vertex in &mut shape.vertices {
        vertex[0] = cell.0 * 4096 + 4 - (vertex[0] - from);
    }
    for triangle in &mut shape.triangles {
        triangle.swap(1, 2);
    }
    shape
}

#[test]
fn a_mod_that_raises_the_land_of_a_neighbour_is_blamed_for_the_paths_over_it() {
    let mut snapshot = world(3, 0, 0);
    cell_mut(&mut snapshot, (1, 1)).navmeshes = vec![
        reaching_west((1, 1), "skyrim.esm", false),
        reaching_west((1, 1), "mod.esp", true),
    ];
    // The land stays as the game has it: the strip is healthy.
    let outcome = audit(&snapshot, 2);
    assert!(!found(&outcome, (1, 1)).flagged());
    // The mod raises the land of the cell to the west, not of the cell the
    // strip belongs to.
    {
        let neighbour = cell_mut(&mut snapshot, (0, 1));
        neighbour.ground = Some(ground((0, 1), 300));
        neighbour.official.as_mut().unwrap().land = OfficialLand::Differs(Some(ground((0, 1), 0)));
    }
    let outcome = audit(&snapshot, 2);
    let result = found(&outcome, (1, 1));
    assert!(result.flagged());
    assert!(result.count(TriangleClass::Buried) > 0);
    assert_eq!(result.inherited, 0);
}

// ------------------------------------------------- the second look, in batch

/// A reader whose snapshot has nothing of the game alone: that comes when it
/// is asked for, cell by cell, and every ask is written down.
struct Lazy {
    setup: WorldSnapshot,
    official: BTreeMap<Cell, OfficialCell>,
    asked: Arc<Mutex<Vec<BTreeSet<Cell>>>>,
    /// Stops the run as soon as the game alone is asked for.
    stop: Option<Arc<Control>>,
}

impl Lazy {
    fn new(full: &WorldSnapshot) -> Self {
        let mut setup = full.clone();
        let mut official = BTreeMap::new();
        if let Some(place) = setup.places.get_mut(&tamriel()) {
            for (cell, data) in &mut place.cells {
                if let Some(found) = data.official.take() {
                    official.insert(*cell, found);
                }
            }
        }
        Self {
            setup,
            official,
            asked: Arc::default(),
            stop: None,
        }
    }
}

impl WorldReader for Lazy {
    fn read(&mut self, _scope: &WorldScope) -> WorldSnapshot {
        self.setup.clone()
    }

    fn read_official(
        &mut self,
        snapshot: &mut WorldSnapshot,
        wanted: &BTreeMap<PlaceKey, BTreeSet<Cell>>,
    ) {
        for (place, cells) in wanted {
            let Some(data) = snapshot.places.get_mut(place) else {
                continue;
            };
            let todo: BTreeSet<Cell> = cells
                .iter()
                .copied()
                .filter(|cell| data.cells.get(cell).is_none_or(|d| d.official.is_none()))
                .collect();
            self.asked.lock().unwrap().push(todo.clone());
            if let Some(control) = &self.stop {
                control.cancel();
            }
            for cell in todo {
                data.cells.entry(cell).or_default().official =
                    Some(self.official.get(&cell).cloned().unwrap_or_default());
            }
        }
    }

    fn stamp(&self) -> String {
        self.setup.stamp.clone()
    }
}

fn run_lazy(reader: Lazy, cache: Option<mallet_engine::world::cache::WorldCache>) -> WorldOutcome {
    let control = reader.stop.clone().unwrap_or_default();
    let mut request = WorldRequest::new(WorldScope::default());
    request.cores = Cores::Exact(2);
    request.logical_cores = Some(16);
    request.low_priority = false;
    run_world(
        WorldServices {
            reader: Box::new(reader),
            models: Arc::new(NoModels),
            detector: Arc::new(AuditDetector::new()),
            cache,
        },
        &request,
        &control,
        None,
    )
}

/// The world of the byte test: damage the game has, damage a mod added, none.
fn mixed_world() -> WorldSnapshot {
    let mut snapshot = world(6, 5, 5);
    {
        let cell = cell_mut(&mut snapshot, (1, 1));
        cell.navmeshes = vec![
            mesh((1, 1), "skyrim.esm", false, 4),
            mesh((1, 1), "mod.esp", true, 8),
        ];
    }
    {
        let cell = cell_mut(&mut snapshot, (4, 4));
        cell.navmeshes = vec![mesh((4, 4), "mod.esp", true, 7)];
        cell.official.as_mut().unwrap().meshes = Vec::new();
    }
    {
        // A cell without any damage.
        let cell = cell_mut(&mut snapshot, (5, 0));
        cell.navmeshes = vec![
            mesh((5, 0), "skyrim.esm", false, 0),
            mesh((5, 0), "mod.esp", true, 0),
        ];
    }
    snapshot
}

fn bytes_of(outcome: &WorldOutcome) -> String {
    serde_json::to_string(&outcome.results.iter().collect::<Vec<_>>()).unwrap()
}

#[test]
fn reading_the_game_alone_only_where_damage_was_found_gives_the_same_bytes() {
    let snapshot = mixed_world();
    let everywhere = audit(&snapshot, 2);
    let reader = Lazy::new(&snapshot);
    let asked = Arc::clone(&reader.asked);
    let lazy = run_lazy(reader, None);
    assert_eq!(bytes_of(&everywhere), bytes_of(&lazy));
    // The damage is in the cells where either mesh has some: every cell of
    // the world but (5, 0), whose game's side was never read; the batch
    // holds the ring of those cells and not one cell more.
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    let batch = asked.first().unwrap();
    let damaged: BTreeSet<Cell> = lazy
        .results
        .iter()
        .filter(|(_, found)| found.flagged() || found.inherited > 0)
        .map(|((_, cell), _)| *cell)
        .collect();
    assert!(!damaged.contains(&(5, 0)));
    assert!(damaged.contains(&(1, 1)) && damaged.contains(&(4, 4)));
    let mut ring = BTreeSet::new();
    for (x, y) in &damaged {
        for dx in -1..=1 {
            for dy in -1..=1 {
                ring.insert((x + dx, y + dy));
            }
        }
    }
    assert_eq!(batch, &ring);
}

#[test]
fn a_world_without_damage_never_reads_the_game_alone() {
    let snapshot = world(3, 0, 0);
    let reader = Lazy::new(&snapshot);
    let asked = Arc::clone(&reader.asked);
    let outcome = run_lazy(reader, None);
    assert_eq!(outcome.results.len(), 9);
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn a_kept_result_with_damage_is_judged_again_when_only_the_games_side_changed() {
    let dir = tempfile::tempdir().unwrap();
    let cache = || mallet_engine::world::cache::WorldCache::new(dir.path(), "skyrimse");
    let snapshot = mixed_world();
    let first = run_lazy(Lazy::new(&snapshot), Some(cache()));
    assert_eq!(first.summary.cells_detected, 36);

    // Nothing changed: everything is kept, and the cells with damage had
    // their game's side looked at again, which is as it was.
    let reader = Lazy::new(&snapshot);
    let asked = Arc::clone(&reader.asked);
    let second = run_lazy(reader, Some(cache()));
    assert_eq!(second.summary.cells_detected, 0);
    assert_eq!(bytes_of(&first), bytes_of(&second));
    assert!(!asked.lock().unwrap().is_empty());

    // Only the game's side of one cell changed (the game has another land
    // there than before; the setup's side is the same): the cells that look
    // at it are judged again, those that do not are kept.
    let mut changed = Lazy::new(&snapshot);
    changed.official.get_mut(&(1, 1)).unwrap().land =
        OfficialLand::Differs(Some(ground((1, 1), 40)));
    let third = run_lazy(changed, Some(cache()));
    let again = third.summary.cells_detected;
    assert!(
        (1..=9).contains(&again),
        "the cell and the cells around it, not the world: {again}"
    );
    // A cell without damage never looked at the game's side: it is kept.
    assert!(again < 36);
}

#[test]
fn the_check_after_a_scan_notices_a_change_on_the_games_side_alone() {
    use mallet_engine::world::changed::changed_since;
    use mallet_engine::world::fingerprint::InputKind;
    let dir = tempfile::tempdir().unwrap();
    let cache = || mallet_engine::world::cache::WorldCache::new(dir.path(), "skyrimse");
    let snapshot = mixed_world();
    let _ = run_lazy(Lazy::new(&snapshot), Some(cache()));
    let version = AuditDetector::new().version().to_owned();
    // The plugins are another file, which says nothing yet: the stamp differs.
    let mut same = Lazy::new(&snapshot);
    same.setup.stamp = "stamp-2".to_owned();
    assert_eq!(
        changed_since(&mut same, &version, &cache()).changed.len(),
        0
    );
    let mut other = Lazy::new(&snapshot);
    other.setup.stamp = "stamp-3".to_owned();
    other.official.get_mut(&(1, 1)).unwrap().land = OfficialLand::Differs(Some(ground((1, 1), 40)));
    let found = changed_since(&mut other, &version, &cache());
    assert_ne!(found.changed.len(), 0);
    assert!(
        found
            .changed
            .iter()
            .all(|place| place.what == vec![InputKind::Official])
    );
    assert!(found.changed.iter().any(|place| place.cell == (1, 1)));
}

#[test]
fn a_run_stopped_before_the_second_pass_is_not_kept_as_judged_against_the_game() {
    use mallet_engine::world::changed::changed_since;
    use mallet_engine::world::fingerprint::InputKind;
    let dir = tempfile::tempdir().unwrap();
    let cache = || mallet_engine::world::cache::WorldCache::new(dir.path(), "skyrimse");
    let snapshot = mixed_world();
    // The run is stopped when the game alone is asked for: the first
    // judgement, made without it, is all that was kept.
    let mut stopped = Lazy::new(&snapshot);
    stopped.stop = Some(Arc::new(Control::new()));
    let _ = run_lazy(stopped, Some(cache()));
    // The check sees that the damaged cells were not judged against it.
    let version = AuditDetector::new().version().to_owned();
    let mut same = Lazy::new(&snapshot);
    same.setup.stamp = "stamp-2".to_owned();
    let found = changed_since(&mut same, &version, &cache());
    assert_ne!(found.changed.len(), 0);
    assert!(
        found
            .changed
            .iter()
            .all(|place| place.what == vec![InputKind::Official])
    );
    // The next run judges them again and gets what a whole run gets.
    let whole = run_lazy(Lazy::new(&snapshot), None);
    let next = run_lazy(Lazy::new(&snapshot), Some(cache()));
    assert!(next.summary.cells_detected > 0);
    assert_eq!(bytes_of(&whole), bytes_of(&next));
}
