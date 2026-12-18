//! A worldspace that stands on the land of another (a city on Tamriel's)
//! has cells with the same numbers. The reader of the tile engine keeps by
//! cell what belongs to the world being judged: its meshes, its land and
//! what stands there, never a child's. A made-up setup of two worldspaces,
//! Tamriel and a city, each with a mesh in the cell 5,3.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    missing_docs
)]

use std::fs;

use mallet_engine::world::setup::SetupReader;
use mallet_engine::world::snapshot::PlaceKey;
use mallet_engine::world::source::{WorldReader, WorldScope};
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};

const WEST: f32 = 20_480.0;
const SOUTH: f32 = 12_288.0;

/// Two triangles over a square of 512 units in Tamriel 5,3.
fn square() -> NavmeshData {
    let vertices = vec![
        [WEST, SOUTH, 0.0],
        [WEST + 512.0, SOUTH, 0.0],
        [WEST + 512.0, SOUTH + 512.0, 0.0],
        [WEST, SOUTH + 512.0, 0.0],
    ];
    let triangle = |vertices: [u16; 3], edges: [u16; 3]| Triangle {
        vertices,
        edges,
        flags: flags::FOUND,
        cover: 0,
    };
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, 5, 0]),
        vertices,
        triangles: vec![
            triangle([0, 1, 2], [NONE, NONE, 1]),
            triangle([0, 2, 3], [0, NONE, NONE]),
        ],
        edge_links: Vec::new(),
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size: 1,
            square: [512.0, 512.0],
            min: [WEST, SOUTH, 0.0],
            max: [WEST + 512.0, SOUTH + 512.0, 0.0],
            cells: vec![vec![0, 1]],
        },
        rest: Vec::new(),
    }
}

/// The game with Tamriel and a city that stands on Tamriel's land, one mesh
/// in the cell 5,3 of each.
fn setup(root: &std::path::Path) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let cell = |form: u32| RecordSpec::new(*b"CELL", form).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = |form: u32| {
        RecordSpec::new(*b"NAVM", form)
            .with(*b"NVNM", square().write().unwrap())
            .compressed()
    };
    let tamriel = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let city = RecordSpec::new(*b"WRLD", 0x3D)
        .with(*b"EDID", fixture::zstring("TestCityWorld"))
        .with(*b"WNAM", 0x3Cu32.to_le_bytes().to_vec())
        .with(*b"PNAM", vec![1, 0]);
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::worldspace(&tamriel, &[(cell(0x200), vec![mesh(0x210)])]),
                fixture::worldspace(&city, &[(cell(0x300), vec![mesh(0x310)])]),
            ],
        ),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "").unwrap();
    mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        ..mallet_engine::ScanOptions::default()
    }
}

fn meshes_of(reader: &mut SetupReader, world: &str) -> Vec<u32> {
    let snapshot = reader.read(&WorldScope::cells(world, [(5, 3)]));
    let Some(place) = snapshot.places.get(&PlaceKey::World(world.to_owned())) else {
        return Vec::new();
    };
    let mut found: Vec<u32> = place
        .cells
        .get(&(5, 3))
        .map(|cell| cell.navmeshes.iter().map(|mesh| mesh.id.local_id).collect())
        .unwrap_or_default();
    found.sort_unstable();
    found
}

#[test]
fn the_meshes_of_a_child_world_are_not_merged_into_its_parents_cells() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let mut reader = SetupReader::new(&options).unwrap();
    // Tamriel's cell has Tamriel's mesh alone; the city's is its own place.
    assert_eq!(meshes_of(&mut reader, "Tamriel"), vec![0x210]);
    assert_eq!(meshes_of(&mut reader, "TestCityWorld"), vec![0x310]);
}
