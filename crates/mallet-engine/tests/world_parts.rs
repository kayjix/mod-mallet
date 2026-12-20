//! Whole dead parts across the border of a cell, end to end on a made-up
//! setup: two meshes in two cells, joined by a link at the border, both lying
//! deep under the land. Each cell cuts its own half and the two agree, so
//! nothing of the part is left behind; where the other side lives on, the
//! link keeps what hangs on it.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::assert_is_empty)]

use std::fs;
use std::path::Path;

use mallet_core::paths_between::PathLocation;
use mallet_core::paths_world::{WorldChoice, WorldStep};
use mallet_core::repair_proof::RepairKind;
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    EdgeLink, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};

/// The mesh of cell 5,3 and the mesh of cell 6,3, by form id.
const WEST: u32 = 0x210;
const EAST: u32 = 0x211;

/// A square of two triangles at `x`, `y` in cell `column`,3 at height `z`: the
/// first triangle leads onto triangle 0 of the mesh `beside`.
fn square(x: f32, column: u8, z: f32, beside: u32) -> NavmeshData {
    let y = 12_300.0;
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, column, 0]),
        vertices: vec![
            [x, y, z],
            [x + 100.0, y, z],
            [x + 100.0, y + 100.0, z],
            [x, y + 100.0, z],
        ],
        triangles: vec![
            Triangle {
                vertices: [0, 1, 2],
                edges: [0, NONE, 1],
                flags: flags::FOUND | 0b001,
                cover: 0,
            },
            Triangle {
                vertices: [0, 2, 3],
                edges: [0, NONE, NONE],
                flags: flags::FOUND,
                cover: 0,
            },
        ],
        edge_links: vec![EdgeLink {
            kind: 0,
            navmesh: beside,
            triangle: 0,
        }],
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size: 1,
            square: [100.0, 100.0],
            min: [x, y, z],
            max: [x + 100.0, y + 100.0, z],
            cells: vec![vec![0, 1]],
        },
        rest: Vec::new(),
    }
}

/// Writes the game with the two meshes, `west_z` and `east_z` high, and land of
/// height 0 over both cells.
fn setup(root: &Path, west_z: f32, east_z: f32) -> mallet_engine::ScanOptions {
    setup_with_mod(root, west_z, east_z, None)
}

/// As [`setup`], with a mod `Low.esp` that has the west mesh at `low` where
/// given.
fn setup_with_mod(
    root: &Path,
    west_z: f32,
    east_z: f32,
    low: Option<f32>,
) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = |form: u32, column: i32| {
        RecordSpec::new(*b"CELL", form).with(*b"XCLC", fixture::cell_grid(column, 3))
    };
    let mesh = |form: u32, data: &NavmeshData| {
        RecordSpec::new(*b"NAVM", form)
            .with(*b"NVNM", data.write().unwrap())
            .compressed()
    };
    let land = |form: u32| {
        let mut heights = 0f32.to_le_bytes().to_vec();
        heights.extend(vec![0u8; 33 * 33 + 3]);
        RecordSpec::new(*b"LAND", form).with(*b"VHGT", heights)
    };
    let both = fixture::worldspace(
        &world,
        &[
            (
                cell(0x200, 5),
                vec![mesh(WEST, &square(24_380.0, 5, west_z, EAST)), land(0x300)],
            ),
            (
                cell(0x201, 6),
                vec![mesh(EAST, &square(24_600.0, 6, east_z, WEST)), land(0x301)],
            ),
        ],
    );
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(&[], 1, &[both]),
    )
    .unwrap();
    let mut plugins = String::new();
    if let Some(low) = low {
        let moved = fixture::worldspace(
            &world,
            &[(
                cell(0x200, 5),
                vec![mesh(WEST, &square(24_380.0, 5, low, EAST))],
            )],
        );
        fs::write(
            data.join("Low.esp"),
            fixture::plugin_with_raw_groups(&["Skyrim.esm"], 0, &[moved]),
        )
        .unwrap();
        plugins.push_str("*Low.esp\n");
    }
    fs::write(local_dir.join("plugins.txt"), plugins).unwrap();
    mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        ..mallet_engine::ScanOptions::default()
    }
}

fn cell(column: i32) -> PathLocation {
    PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: column,
        y: 3,
    }
}

#[test]
fn a_dead_part_across_the_border_is_cut_whole_by_both_cells() {
    let root = tempfile::tempdir().unwrap();
    // Both halves lie 1,000 units under the land and join at the border.
    let options = setup(root.path(), -1_000.0, -1_000.0);
    let mut choices = Vec::new();
    for column in [5, 6] {
        let check = mallet_engine::world_check(&options, &cell(column), &[]).unwrap();
        let [count] = check.buried.as_slice() else {
            panic!("{:?}", check.buried);
        };
        // Judged alone, the triangle that leads onto the other mesh stays:
        // here it goes too, as the other side is cut as well.
        assert_eq!(count.buried, 2, "{count:?}");
        assert_eq!(count.protected, 0, "{count:?}");
        assert_eq!(count.dissolved, 2, "{count:?}");
        choices.push(check.choice.unwrap());
    }
    // Both choices go into one patch: both meshes are written, proved as
    // planned, and the link between them is gone with the triangles.
    let patch = mallet_core::Patch {
        name: "Parts Test".to_owned(),
        repairs: Some(PathRepairs {
            world: choices,
            ..PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    assert_eq!(created.repaired, 2);
    assert_eq!(created.repair_proofs.len(), 2);
    for proof in &created.repair_proofs {
        assert_eq!(proof.kind, RepairKind::World);
        assert!(proof.as_planned, "{proof:?}");
        assert!(proof.reach_kept(), "{proof:?}");
    }
}

#[test]
fn a_part_whose_far_side_lives_on_keeps_what_the_link_holds() {
    let root = tempfile::tempdir().unwrap();
    // The east half lies on the land: the west half's linked triangle stays.
    let options = setup(root.path(), -1_000.0, 0.0);
    let check = mallet_engine::world_check(&options, &cell(5), &[]).unwrap();
    let [count] = check.buried.as_slice() else {
        panic!("{:?}", check.buried);
    };
    assert_eq!(count.buried, 2);
    assert_eq!(count.protected, 1);
    assert_eq!(count.dissolved, 1);
    assert_eq!(
        check.choice.as_ref().map(|choice| choice.steps.clone()),
        Some(vec![WorldStep::Dissolve])
    );
    // The east cell has nothing to cut.
    let east = mallet_engine::world_check(&options, &cell(6), &[]).unwrap();
    assert!(east.choice.is_none());
}

#[test]
fn a_choice_made_for_one_side_is_refused_when_the_other_side_changed() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), -1_000.0, -1_000.0);
    let check = mallet_engine::world_check(&options, &cell(5), &[]).unwrap();
    let choice: WorldChoice = check.choice.unwrap();
    // A made-up world that reads otherwise (the east half lives on): the
    // fingerprint covers the window, so the old choice is refused.
    let other_root = tempfile::tempdir().unwrap();
    let other = setup(other_root.path(), -1_000.0, 0.0);
    mallet_engine::forget_setup_reads();
    let changed = mallet_engine::world_check(&other, &cell(5), &[]).unwrap();
    assert_ne!(changed.fingerprint, choice.fingerprint);
    let patch = mallet_core::Patch {
        name: "Stale Test".to_owned(),
        repairs: Some(PathRepairs {
            world: vec![choice],
            ..PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager_for =
        |dir: &std::path::Path, setup: &mallet_engine::ScanOptions| mallet_engine::ManagerOptions {
            link_dir: Some(dir.join("link")),
            setup: Some(setup.clone()),
            ..mallet_engine::ManagerOptions::default()
        };
    // Control: against the world it was made for, the same choice repairs.
    mallet_engine::forget_setup_reads();
    let control = mallet_engine::create_patch(&patch, &manager_for(root.path(), &options))
        .expect("the choice is written against its own world");
    assert!(control.repaired > 0, "{control:?}");
    // Written against the changed world, the old choice is refused as made
    // for another setup, and it was all the patch had: the patch is not
    // written, for that reason and no other (a setup that cannot be read or
    // a plugin that cannot be made would be another error and must not
    // pass for it). The refusal is only logged, so the log is read.
    mallet_engine::forget_setup_reads();
    let (stale, log) =
        logged(|| mallet_engine::create_patch(&patch, &manager_for(other_root.path(), &other)));
    assert!(
        matches!(stale, Err(mallet_engine::EngineError::NothingToHide)),
        "{stale:?}"
    );
    let refusals: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("path not repaired"))
        .collect();
    assert_eq!(refusals.len(), 1, "{log}");
    assert!(refusals[0].contains("SetupChanged"), "{log}");
    assert!(refusals[0].contains("|5,3"), "{log}");
}

/// What `run` returns, with what it logged on this thread.
fn logged<T>(run: impl FnOnce() -> T) -> (T, String) {
    use std::sync::{Arc, Mutex};
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    let value = tracing::subscriber::with_default(subscriber, run);
    let text = String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned();
    (value, text)
}

#[test]
fn paths_not_far_under_bare_ground_are_left_alone() {
    use mallet_core::paths_world::ProtectedReason;
    let root = tempfile::tempdir().unwrap();
    // Both halves lie 200 units under dry, flat land that has no other paths:
    // whoever walks that land is led by them.
    let options = setup(root.path(), -200.0, -200.0);
    let check = mallet_engine::world_check(&options, &cell(5), &[]).unwrap();
    let [count] = check.buried.as_slice() else {
        panic!("{:?}", check.buried);
    };
    assert_eq!(count.buried, 2, "{count:?}");
    assert_eq!(count.dissolved, 0, "{count:?}");
    assert_eq!(count.protected, 2, "{count:?}");
    // One of the two also leads onto the other mesh: the stronger reason is
    // told for it.
    assert!(
        count
            .protected_by
            .iter()
            .any(|told| told.reason == ProtectedReason::GroundAbove),
        "{count:?}"
    );
    assert!(check.choice.is_none(), "{:?}", check.choice);
}

#[test]
fn the_thorough_style_leaves_the_games_own_paths_under_the_ground() {
    use mallet_core::world_module::WorldStyle;
    let root = tempfile::tempdir().unwrap();
    // The game itself has its paths 200 units under its own land: no mod did
    // that, and nothing is laid anew for it.
    let options = setup(root.path(), -200.0, -200.0);
    let check =
        mallet_engine::world_check_in(&options, &cell(5), &[], WorldStyle::Thorough).unwrap();
    assert!(check.relay.is_none(), "{:?}", check.relay);
    assert!(check.choice.is_none(), "{:?}", check.choice);
}

#[test]
fn the_thorough_style_looks_at_laying_anew_where_a_mod_put_paths_under_the_ground() {
    use mallet_core::world_module::WorldStyle;
    let root = tempfile::tempdir().unwrap();
    // The game has the west mesh on the land; a mod lowered it by 200 units.
    let options = setup_with_mod(root.path(), 0.0, 0.0, Some(-200.0));
    // Minimal: the mod's paths still lead whoever walks the land, so they stay.
    let minimal = mallet_engine::world_check(&options, &cell(5), &[]).unwrap();
    assert!(minimal.choice.is_none(), "{:?}", minimal.choice);
    assert!(minimal.relay.is_none());
    assert_eq!(
        minimal
            .buried
            .iter()
            .map(|count| count.protected)
            .sum::<u32>(),
        2
    );
    // Thorough: laying the ground above anew is looked at, and nothing is cut
    // without it.
    let thorough =
        mallet_engine::world_check_in(&options, &cell(5), &[], WorldStyle::Thorough).unwrap();
    let proposal = thorough.relay.as_ref().expect("a region was looked at");
    let within = proposal
        .build
        .relay
        .as_ref()
        .and_then(|relay| relay.within)
        .unwrap();
    // The box lies round the mod's two triangles (24,380 to 24,480 east) and 512 more.
    assert!(within[0] < 24_380 && within[2] > 24_480, "{within:?}");
    let steps = thorough
        .choice
        .as_ref()
        .map_or_else(Vec::new, |choice| choice.steps.clone());
    assert!(!steps.contains(&WorldStep::Dissolve), "{steps:?}");
    // The region is a step exactly where it is worth offering.
    let offered = proposal.offer_first && proposal.check.laid > 0 && proposal.check.lost.is_empty();
    assert_eq!(
        steps.contains(&WorldStep::Relay { within }),
        offered,
        "{proposal:?}"
    );
}

#[test]
fn the_same_patch_over_the_same_setup_is_built_once() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), -1_000.0, -1_000.0);
    let mut choices = Vec::new();
    for column in [5, 6] {
        let check = mallet_engine::world_check(&options, &cell(column), &[]).unwrap();
        choices.push(check.choice.unwrap());
    }
    let patch = mallet_core::Patch {
        name: "Built Once Test".to_owned(),
        repairs: Some(PathRepairs {
            world: choices,
            ..PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    // A run writes a patch to read what it proves and then installs it:
    // the second request is the same patch over the same setup.
    let (first, first_log) = logged(|| mallet_engine::create_patch(&patch, &manager));
    let (second, second_log) = logged(|| mallet_engine::create_patch(&patch, &manager));
    let (first, second) = (first.unwrap(), second.unwrap());
    assert!(
        first_log.contains("patch built and read back"),
        "{first_log}"
    );
    assert!(!first_log.contains("reused"), "{first_log}");
    assert!(
        second_log.contains("patch built before reused"),
        "{second_log}"
    );
    assert!(!second_log.contains("read back"), "{second_log}");
    // Nothing differs but where the archive was written: the same place.
    assert_eq!(first, second);
    // Another patch is built anew.
    let other = mallet_core::Patch {
        name: "Built Once Other".to_owned(),
        ..patch.clone()
    };
    let (_, other_log) = logged(|| mallet_engine::create_patch(&other, &manager));
    assert!(!other_log.contains("reused"), "{other_log}");
}
