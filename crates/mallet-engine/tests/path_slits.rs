//! Tests of the slits in the paths over roads in "Mallet your world", end to
//! end on a made-up setup: a mesh of two blocks with a slit between them, over
//! land painted with a path texture or not, a patch that closes the slit, and
//! the proof read back from the plugin as written.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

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
use mallet_formats_bethesda::plugin;

/// The paths of Tamriel 5,3: two blocks of two triangles, 1,000 units wide
/// and 500 long, with a slit of `gap` units between them, at height 0.
fn blocks(gap: f32, buried: bool) -> NavmeshData {
    let (south, north) = (12_400.0, 12_900.0);
    let (west, middle) = (20_600.0, 21_600.0);
    let (east_start, east) = (middle + gap, middle + gap + 1_000.0);
    let triangle = |vertices: [u16; 3], edges: [u16; 3]| Triangle {
        vertices,
        edges,
        flags: flags::FOUND,
        cover: 0,
    };
    let mut mesh = NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([5, 0, 3, 0]),
        vertices: vec![
            [west, south, 0.0],
            [middle, south, 0.0],
            [middle, north, 0.0],
            [west, north, 0.0],
            [east_start, south, 0.0],
            [east, south, 0.0],
            [east, north, 0.0],
            [east_start, north, 0.0],
        ],
        triangles: vec![
            triangle([0, 1, 2], [NONE, NONE, 1]),
            triangle([0, 2, 3], [0, NONE, NONE]),
            triangle([4, 5, 6], [NONE, NONE, 3]),
            triangle([4, 6, 7], [2, NONE, NONE]),
        ],
        edge_links: Vec::<EdgeLink>::new(),
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size: 1,
            square: [east - west, north - south],
            min: [west, south, 0.0],
            max: [east, north, 0.0],
            cells: vec![vec![0, 1, 2, 3]],
        },
        rest: Vec::new(),
    };
    if buried {
        // A triangle far to the east, 900 units under the land: deeper than paths
        // still lead whoever walks the ground above them.
        mesh.vertices.extend([
            [23_000.0, 12_400.0, -900.0],
            [23_100.0, 12_400.0, -900.0],
            [23_000.0, 12_500.0, -900.0],
        ]);
        mesh.triangles
            .push(triangle([8, 9, 10], [NONE, NONE, NONE]));
        mesh.grid.max[0] = 23_100.0;
        mesh.grid.square[0] = 23_100.0 - 20_600.0;
        mesh.grid.cells = vec![vec![0, 1, 2, 3, 4]];
    }
    mesh
}

/// How the made-up land is painted.
#[derive(Clone, Copy)]
enum Painted {
    /// The whole cell is a path texture.
    Road,
    /// Grass only.
    Grass,
}

/// Writes the setup into `root`: the game's plugin with the mesh, flat land
/// painted as `painted`, and one landscape texture of the road or the grass.
fn setup(
    root: &Path,
    gap: f32,
    painted: Painted,
    water: bool,
    buried: bool,
) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let mut cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    if water {
        cell = cell
            .with(*b"DATA", vec![0x02, 0])
            .with(*b"XCLW", 500.0f32.to_le_bytes().to_vec());
    }
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", blocks(gap, buried).write().unwrap())
        .compressed();
    // A starting height of 0 and 33 by 33 steps of 0, with the three bytes
    // the field ends on.
    let mut heights = 0f32.to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let mut land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    for quarter in 0u8..4 {
        // The base texture of each quarter: the landscape texture 0x400.
        let mut base = 0x400u32.to_le_bytes().to_vec();
        base.extend([quarter, 0, 0xFF, 0xFF]);
        land = land.with(*b"BTXT", base);
    }
    let file = match painted {
        Painted::Road => "DirtPath01.dds",
        Painted::Grass => "FieldGrass01.dds",
    };
    let texture = RecordSpec::new(*b"LTEX", 0x400)
        .with(*b"EDID", fixture::zstring("Ground"))
        .with(*b"ICON", fixture::zstring(file));
    let textures = fixture::group(*b"LTEX", 0, &fixture::record(&texture));
    let place = fixture::worldspace(&world, &[(cell, vec![mesh, land])]);
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(&[], 1, &[textures, place]),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "").unwrap();
    mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        ..mallet_engine::ScanOptions::default()
    }
}

fn location() -> PathLocation {
    PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 5,
        y: 3,
    }
}

/// The files of a zip archive as Mod Mallet writes them: stored, one after
/// the other.
fn unzip(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut at = 0;
    while archive.get(at..at + 4) == Some(b"PK\x03\x04".as_slice()) {
        let number = |offset: usize, size: usize| {
            archive[at + offset..at + offset + size]
                .iter()
                .rev()
                .fold(0usize, |value, byte| (value << 8) | usize::from(*byte))
        };
        let (size, name_length, extra) = (number(18, 4), number(26, 2), number(28, 2));
        let name = String::from_utf8_lossy(&archive[at + 30..at + 30 + name_length]).into_owned();
        let start = at + 30 + name_length + extra;
        files.push((name, archive[start..start + size].to_vec()));
        at = start + size;
    }
    files
}

/// Writes a patch with `choice` and returns what it made and the mesh as
/// written.
fn write_patch(
    root: &Path,
    options: &mallet_engine::ScanOptions,
    choice: WorldChoice,
) -> Result<(mallet_engine::CreatedPatch, Option<NavmeshData>), mallet_engine::EngineError> {
    let patch = mallet_core::Patch {
        name: "Slit Test".to_owned(),
        repairs: Some(PathRepairs {
            world: vec![choice],
            ..PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager)?;
    let files = unzip(&fs::read(&created.path).unwrap());
    let written = files
        .iter()
        .find(|(name, _)| name.ends_with("Slit Test - Mod Mallet Paths.esp"))
        .map(|(_, bytes)| {
            let read = plugin::read_request(
                &mut std::io::Cursor::new(bytes),
                &plugin::Request {
                    flat: &[],
                    nested: &[*b"WRLD"],
                    nested_records: &[*b"WRLD", *b"CELL", *b"NAVM"],
                    nested_overrides: &[],
                },
            )
            .unwrap();
            let navmesh = read
                .records
                .iter()
                .find(|record| &record.signature == b"NAVM")
                .unwrap();
            NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap()
        });
    Ok((created, written))
}

#[test]
fn a_slit_over_a_road_is_offered_closed_and_read_back_with_the_blocks_joined() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 100.0, Painted::Road, false, false);
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_eq!(check.slits.closed, 1, "{:?}", check.slits);
    assert_eq!(check.slits.left(), 0);
    assert_eq!(check.slits.laid.len(), 2);
    let choice = check.choice.clone().unwrap();
    assert_eq!(choice.steps, vec![WorldStep::Slits { closed: 1 }]);

    let (created, written) = write_patch(root.path(), &options, choice).unwrap();
    assert_eq!(created.repaired, 1);
    let written = written.unwrap();
    // The four triangles keep their numbers; two are laid after them and the
    // open edges of the blocks lead onto them.
    assert_eq!(written.triangles.len(), 6);
    assert_eq!(written.triangles[0].edges[1], 4);
    assert_eq!(written.triangles[3].edges[2], 5);
    let [proof] = created.repair_proofs.as_slice() else {
        panic!("{:?}", created.repair_proofs);
    };
    assert_eq!(proof.kind, RepairKind::World);
    assert!(proof.reach_kept(), "{proof:?}");
}

#[test]
fn a_hole_wider_than_a_slit_is_only_counted() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 200.0, Painted::Road, false, false);
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_eq!(check.slits.closed, 0);
    assert_eq!(check.slits.left_wide, 1, "{:?}", check.slits);
    assert!(check.choice.is_none());
}

#[test]
fn a_slit_off_the_road_is_not_even_counted() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 100.0, Painted::Grass, false, false);
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_eq!(check.slits.closed, 0);
    assert_eq!(check.slits.left(), 0);
    assert!(check.choice.is_none());
}

#[test]
fn a_slit_over_water_is_left_and_counted() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 100.0, Painted::Road, true, false);
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_eq!(check.slits.closed, 0);
    assert_eq!(check.slits.left_water, 1, "{:?}", check.slits);
    assert!(check.choice.is_none());
}

#[test]
fn a_choice_made_for_another_number_of_slits_is_refused_when_written() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 100.0, Painted::Road, false, false);
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    let choice = WorldChoice {
        location: location(),
        fingerprint: check.fingerprint,
        steps: vec![WorldStep::Slits { closed: 7 }],
    };
    assert!(write_patch(root.path(), &options, choice).is_err());
}

#[test]
fn slits_and_buried_triangles_are_written_together_into_one_mesh() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 100.0, Painted::Road, false, true);
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_eq!(check.slits.closed, 1, "{:?}", check.slits);
    let choice = check.choice.clone().unwrap();
    assert_eq!(
        choice.steps,
        vec![WorldStep::Dissolve, WorldStep::Slits { closed: 1 }]
    );
    let (created, written) = write_patch(root.path(), &options, choice).unwrap();
    // One mesh, written once: the buried triangle keeps its number and
    // leads nowhere; the two laid after it join the blocks.
    assert_eq!(created.repaired, 1);
    let written = written.unwrap();
    assert_eq!(written.triangles.len(), 7);
    assert_eq!(written.triangles[0].edges[1], 5);
    assert_eq!(written.triangles[3].edges[2], 6);
    assert_eq!(written.triangles[4].edges, [NONE, NONE, NONE]);
    let [proof] = created.repair_proofs.as_slice() else {
        panic!("{:?}", created.repair_proofs);
    };
    assert!(proof.reach_kept(), "{proof:?}");
}
