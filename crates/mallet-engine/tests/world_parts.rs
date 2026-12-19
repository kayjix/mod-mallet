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
    fs::write(local_dir.join("plugins.txt"), "").unwrap();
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
    // Both halves lie 500 units under the land and join at the border.
    let options = setup(root.path(), -500.0, -500.0);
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
    let options = setup(root.path(), -500.0, 0.0);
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
    let options = setup(root.path(), -500.0, -500.0);
    let check = mallet_engine::world_check(&options, &cell(5), &[]).unwrap();
    let choice: WorldChoice = check.choice.unwrap();
    // A made-up world that reads otherwise (the east half lives on): the
    // fingerprint covers the window, so the old choice is refused.
    let other_root = tempfile::tempdir().unwrap();
    let other = setup(other_root.path(), -500.0, 0.0);
    mallet_engine::forget_setup_reads();
    let changed = mallet_engine::world_check(&other, &cell(5), &[]).unwrap();
    assert_ne!(changed.fingerprint, choice.fingerprint);
}
