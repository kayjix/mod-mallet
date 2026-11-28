//! Tests of repairing paths between mods (ADR 0093) end to end, on a
//! made-up setup: the game's mesh of a cell, a house mod that adds a
//! triangle with its door, and a later mod that carries the game's mesh
//! unchanged and so cuts the door off.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::Path;

use mallet_core::ObjectRef;
use mallet_core::paths_between::{PathFix, PathFixChoice, PathFixRefusal, PathLocation};
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    DoorTriangle, EdgeLink, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin;

/// The mesh, as the window names it.
const MESH: &str = "skyrim.esm:000210";

/// The game's mesh of Tamriel 5,3: a square of two triangles, the first
/// leading onto a mesh of the cell beside, which is not read.
fn game_mesh() -> NavmeshData {
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, 5, 0]),
        vertices: vec![
            [20_480.0, 12_288.0, 0.0],
            [20_580.0, 12_288.0, 0.0],
            [20_580.0, 12_388.0, 0.0],
            [20_480.0, 12_388.0, 0.0],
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
            navmesh: 0x0000_0AAA,
            triangle: 5,
        }],
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size: 1,
            square: [100.0, 100.0],
            min: [20_480.0, 12_288.0, 0.0],
            max: [20_580.0, 12_388.0, 0.0],
            cells: vec![vec![0, 1]],
        },
        rest: Vec::new(),
    }
}

/// The house mod's version: a triangle north of the square, on which
/// characters step through its door (`House.esp` 0x800).
fn house_mesh() -> NavmeshData {
    let mut mesh = game_mesh();
    mesh.vertices.push([20_530.0, 12_450.0, 0.0]);
    mesh.triangles[1].edges[1] = 2;
    mesh.triangles.push(Triangle {
        vertices: [3, 2, 4],
        edges: [1, NONE, NONE],
        flags: flags::FOUND | flags::DOOR,
        cover: 0,
    });
    mesh.doors.push(DoorTriangle {
        triangle: 2,
        kind: 0x1234_5678,
        door: 0x0100_0800,
    });
    mesh.grid.max[1] = 12_450.0;
    mesh.grid.cells = vec![vec![0, 1, 2]];
    mesh
}

/// Writes the setup into `root`: the game, the house mod and the later mod,
/// loaded in that order.
fn setup(root: &Path) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = |data: &NavmeshData| {
        RecordSpec::new(*b"NAVM", 0x210)
            .with(*b"NVNM", data.write().unwrap())
            .compressed()
    };
    let in_cell = |placed: Vec<RecordSpec>| fixture::worldspace(&world(), &[(cell(), placed)]);
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(&[], 1, &[in_cell(vec![mesh(&game_mesh())])]),
    )
    .unwrap();
    // The house's door leads into a house that is not read here.
    let mut xtel = 0x0100_0801u32.to_le_bytes().to_vec();
    xtel.extend([0; 28]);
    let door = fixture::reference(
        0x0100_0800,
        0x0100_0900,
        [20_530.0, 12_420.0, 0.0],
        [0.0; 3],
        None,
    )
    .with(*b"XTEL", xtel);
    let door_base =
        RecordSpec::new(*b"DOOR", 0x0100_0900).with(*b"EDID", fixture::zstring("HouseDoor"));
    fs::write(
        data.join("House.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"DOOR", 0, &fixture::record(&door_base)),
                in_cell(vec![mesh(&house_mesh()), door]),
            ],
        ),
    )
    .unwrap();
    fs::write(
        data.join("Copy.esp"),
        fixture::plugin_with_raw_groups(&["Skyrim.esm"], 0, &[in_cell(vec![mesh(&game_mesh())])]),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "*House.esp\n*Copy.esp\n").unwrap();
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

#[test]
fn a_door_cut_off_by_an_old_copy_is_brought_back_and_used_again() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());

    let check = mallet_engine::path_fix(&options, MESH, &location()).unwrap();
    assert_eq!(check.winner, "Copy.esp");
    assert_eq!(
        check.fix,
        PathFix::TakeBack {
            loser: "House.esp".to_owned(),
            doors_kept_out: Vec::new(),
        }
    );
    // The house's triangle comes back; nothing of the copy goes.
    assert_eq!(check.added.len(), 1);
    assert_eq!(check.removed, Vec::<[[i32; 3]; 3]>::new());
    // The door is cut off today and reached and walked through again.
    let door = ObjectRef {
        plugin: "house.esp".to_owned(),
        local_id: 0x800,
    };
    assert_eq!(check.doors.len(), 1);
    assert_eq!(check.doors[0].door, door);
    assert!(check.doors[0].through);

    // Chosen and written, the patch's plugin of paths carries the house's
    // mesh as the house mod made it.
    let patch = mallet_core::Patch {
        name: "Paths Test".to_owned(),
        repairs: Some(PathRepairs {
            between: vec![PathFixChoice {
                navmesh: MESH.to_owned(),
                location: location(),
                loser: "House.esp".to_owned(),
            }],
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
    assert_eq!(created.repaired, 1);
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Paths Test - Mod Mallet Paths.esp"))
        .unwrap();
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
    // The winner is a master too: its cell is copied, and the plugin of
    // paths has to load after it to win.
    assert_eq!(
        read.header.masters,
        vec![
            "Skyrim.esm".to_owned(),
            "House.esp".to_owned(),
            "Copy.esp".to_owned()
        ]
    );
    let navmesh = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM")
        .unwrap();
    assert_eq!(navmesh.form_id, 0x0000_0210);
    let written = NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap();
    // The house's own field, byte for byte: its door is named through the
    // second master, House.esp, as in the house mod.
    assert_eq!(written, house_mesh());
}

/// Writes the later mod's version of the mesh: the game's square with
/// one corner moved, and `extra`, triangles over corners 4 and on.
fn later_mod(options: &mallet_engine::ScanOptions, extra: &[([f32; 3], Triangle)]) -> NavmeshData {
    let mut changed = game_mesh();
    changed.vertices[1][0] = 20_600.0;
    for (vertex, triangle) in extra {
        changed.vertices.push(*vertex);
        changed.triangles.push(*triangle);
    }
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = RecordSpec::new(*b"NAVM", 0x210).with(*b"NVNM", changed.write().unwrap());
    fs::write(
        options
            .game_dir
            .as_ref()
            .unwrap()
            .join("Data")
            .join("Copy.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(&world, &[(cell, vec![mesh])])],
        ),
    )
    .unwrap();
    changed
}

#[test]
fn the_houses_paths_are_grafted_into_a_mesh_the_later_mod_changed_itself() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    // The later mod moves a corner of the game's square: it changed the
    // paths there itself, so the house's version cannot simply come back.
    let changed = later_mod(&options, &[]);
    let check = mallet_engine::path_fix(&options, MESH, &location()).unwrap();
    let door = ObjectRef {
        plugin: "house.esp".to_owned(),
        local_id: 0x800,
    };
    assert_eq!(
        check.fix,
        PathFix::Graft {
            loser: "House.esp".to_owned(),
            triangles: 1,
            doors: vec![door.clone()],
            neighbours: 0,
            left_out: 0,
            restored: 1,
        }
    );
    // Drawn: the house's triangle comes; nothing of the later mod goes.
    assert_eq!(check.added.len(), 1);
    assert_eq!(check.removed, Vec::<[[i32; 3]; 3]>::new());
    assert_eq!(check.doors.len(), 1);
    assert_eq!(check.doors[0].door, door);
    assert!(check.doors[0].through);

    // Chosen and written, the plugin of paths carries the later mod's mesh
    // with the house's triangle and its door after its own.
    let patch = mallet_core::Patch {
        name: "Paths Test".to_owned(),
        repairs: Some(PathRepairs {
            between: vec![PathFixChoice {
                navmesh: MESH.to_owned(),
                location: location(),
                loser: "House.esp".to_owned(),
            }],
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
    assert_eq!(created.repaired, 1);
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Paths Test - Mod Mallet Paths.esp"))
        .unwrap();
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
    assert_eq!(
        read.header.masters,
        vec![
            "Skyrim.esm".to_owned(),
            "House.esp".to_owned(),
            "Copy.esp".to_owned()
        ]
    );
    let navmesh = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM")
        .unwrap();
    let written = NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap();
    // The later mod's triangles keep their numbers, corners and link; only
    // the edge the graft joins changes.
    let mut expected = changed.triangles.clone();
    expected[1].edges[1] = 2;
    assert_eq!(written.triangles[..2], expected[..]);
    assert_eq!(written.vertices[..4], changed.vertices[..]);
    assert_eq!(written.edge_links, changed.edge_links);
    // The house's triangle follows, with its flags, joined both ways to
    // the square's north edge.
    assert_eq!(written.triangles.len(), 3);
    assert_eq!(written.vertices[4], [20_530.0, 12_450.0, 0.0]);
    let grafted = written.triangles[2];
    assert_eq!(grafted.vertices, [3, 2, 4]);
    assert_eq!(grafted.edges, [1, NONE, NONE]);
    assert_eq!(
        grafted.flags & (flags::FOUND | flags::DOOR),
        flags::FOUND | flags::DOOR
    );
    // Its door entry, named through the house mod, with the house's number
    // before it.
    assert_eq!(
        written.doors,
        vec![DoorTriangle {
            triangle: 2,
            kind: 0x1234_5678,
            door: 0x0100_0800,
        }]
    );
    // The new triangle is in the search grid.
    assert!(written.grid.cells.iter().any(|cell| cell.contains(&2)));
}

#[test]
fn where_both_laid_the_same_place_the_creation_kit_is_needed() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    // The later mod lays a triangle of its own where the house's lies.
    later_mod(
        &options,
        &[(
            [20_530.0, 12_440.0, 0.0],
            Triangle {
                vertices: [3, 2, 4],
                edges: [NONE, NONE, NONE],
                flags: flags::FOUND,
                cover: 0,
            },
        )],
    );
    let check = mallet_engine::path_fix(&options, MESH, &location()).unwrap();
    assert_eq!(
        check.fix,
        PathFix::Refused {
            reason: PathFixRefusal::SamePlace
        }
    );
    assert!(check.added.is_empty() && check.removed.is_empty());
    // The door stays unused.
    assert_eq!(check.doors.len(), 1);
    assert!(!check.doors[0].through);
}
