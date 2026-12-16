//! Tests of carrying paths along with moved objects (ADR 0096) end to
//! end, on a made-up setup: the game's mesh of a bank with a pier's deck
//! joined to it, the pier, and a door whose triangle lies on the bank.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::Path;

use mallet_core::ObjectRef;
use mallet_core::moves::{Moves, ObjectMove};
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    DoorTriangle, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin;

/// Where the cell 5,3 of Tamriel begins.
const WEST: f32 = 20_480.0;
const SOUTH: f32 = 12_288.0;

/// The game's mesh of Tamriel 5,3: a bank from x 0 to 2000 of the cell,
/// rising to 44 units at y 400, and a deck at that height from x 900 to
/// 1100 and y 400 to 1000, joined to the bank along y 400 (triangles 6
/// and 7). Triangle 0 is where characters step through the door 0x801.
fn bank_and_deck() -> NavmeshData {
    let at = |x: f32, y: f32, z: f32| [WEST + x, SOUTH + y, z];
    let triangle = |vertices: [u16; 3], edges: [u16; 3]| Triangle {
        vertices,
        edges,
        flags: flags::FOUND,
        cover: 0,
    };
    let mut triangles = vec![
        triangle([0, 1, 5], [NONE, 3, 1]),
        triangle([0, 5, 4], [0, NONE, NONE]),
        triangle([1, 2, 6], [NONE, 5, 3]),
        triangle([1, 6, 5], [2, 6, 0]),
        triangle([2, 3, 7], [NONE, NONE, 5]),
        triangle([2, 7, 6], [4, NONE, 2]),
        triangle([5, 6, 8], [3, NONE, 7]),
        triangle([5, 8, 9], [6, NONE, NONE]),
    ];
    triangles[0].flags |= flags::DOOR;
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, 5, 0]),
        vertices: vec![
            at(0.0, 0.0, 0.0),
            at(900.0, 0.0, 0.0),
            at(1100.0, 0.0, 0.0),
            at(2000.0, 0.0, 0.0),
            at(0.0, 400.0, 44.0),
            at(900.0, 400.0, 44.0),
            at(1100.0, 400.0, 44.0),
            at(2000.0, 400.0, 44.0),
            at(1100.0, 1000.0, 44.0),
            at(900.0, 1000.0, 44.0),
        ],
        triangles,
        edge_links: Vec::new(),
        doors: vec![DoorTriangle {
            triangle: 0,
            kind: 0x1234_5678,
            door: 0x0000_0801,
        }],
        cover_triangles: Vec::new(),
        // Two by two squares of 1000 by 500 units: the deck lies in all
        // four, the bank's west part in the first, its east part in the
        // second.
        grid: Grid {
            size: 2,
            square: [1000.0, 500.0],
            min: [WEST, SOUTH, 0.0],
            max: [WEST + 2000.0, SOUTH + 1000.0, 44.0],
            cells: vec![
                vec![0, 1, 2, 3, 6, 7],
                vec![2, 3, 4, 5, 6, 7],
                vec![6, 7],
                vec![6, 7],
            ],
        },
        rest: Vec::new(),
    }
}

/// The box of a base object, as its `OBND` field.
fn bounds(min: [i16; 3], max: [i16; 3]) -> Vec<u8> {
    min.iter()
        .chain(&max)
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// Writes the game into `root`: the mesh, the pier (0x800, under the deck)
/// and the door (0x801, south of the bank). Their models are not there, so
/// their boxes stand for them.
fn setup(root: &Path) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", bank_and_deck().write().unwrap())
        .compressed();
    let pier = fixture::reference(
        0x800,
        0x900,
        [WEST + 1000.0, SOUTH + 700.0, 0.0],
        [0.0; 3],
        None,
    );
    let door = fixture::reference(
        0x801,
        0x901,
        [WEST + 600.0, SOUTH - 48.0, 0.0],
        [0.0; 3],
        None,
    );
    let pier_base = RecordSpec::new(*b"STAT", 0x900)
        .with(*b"EDID", fixture::zstring("TestPier"))
        .with(*b"OBND", bounds([-100, -300, -60], [100, 300, 36]))
        .with(*b"MODL", fixture::zstring("test\\pier.nif"));
    let door_base = RecordSpec::new(*b"DOOR", 0x901)
        .with(*b"EDID", fixture::zstring("TestDoor"))
        .with(*b"OBND", bounds([-30, -10, 0], [30, 10, 200]))
        .with(*b"MODL", fixture::zstring("test\\door.nif"));
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&pier_base)),
                fixture::group(*b"DOOR", 0, &fixture::record(&door_base)),
                fixture::worldspace(&world, &[(cell, vec![mesh, pier, door])]),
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

/// The pier moved 600 units east, the door 1100.
fn moves() -> Vec<ObjectMove> {
    let moved = |local_id, from: [i32; 2], east| ObjectMove {
        object: ObjectRef {
            plugin: "Skyrim.esm".to_owned(),
            local_id,
        },
        cell: None,
        from: [from[0], from[1], 0],
        offset: [east, 0, 0],
        turn: 0,
        teleport: None,
        restore: None,
    };
    vec![
        moved(0x800, [20_480 + 1000, 12_288 + 700], 600),
        moved(0x801, [20_480 + 600, 12_288 - 48], 1100),
    ]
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
fn the_move_panel_is_told_what_goes_along() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let paths = mallet_engine::moved_walkways(
        &options,
        "Tamriel",
        Some([WEST + 1000.0, SOUTH + 700.0]),
        &moves(),
        &[],
    )
    .unwrap();
    assert_eq!(paths.carrying, 1);
    assert_eq!(paths.carried, 2);
    // Without land to lay paths on, the deck's edge to the bank stays
    // open where it now stands.
    assert_eq!(paths.joined, 0);
    assert_eq!(paths.open, 1);
    assert_eq!(paths.blocked, 0);
    assert_eq!(paths.doors_followed, 1);
    assert_eq!(paths.navmeshes.len(), 1);
    assert_eq!(paths.navmeshes[0].moved.len(), 2);
    assert_eq!(
        paths.navmeshes[0].moved[0][2],
        [21_580 + 600, 12_288 + 1000, 44]
    );
}

#[test]
fn a_patch_that_moves_writes_the_carried_paths_and_they_read_back() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let patch = mallet_core::Patch {
        name: "Carry Test".to_owned(),
        moves: Some(Moves { moves: moves() }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    assert_eq!(created.moved, 2);
    assert_eq!(created.carried, 2);
    // The carried paths are read back and proved like every other repair.
    assert_eq!(created.repair_proofs.len(), 1);
    let proof = &created.repair_proofs[0];
    assert_eq!(proof.kind, mallet_core::repair_proof::RepairKind::Carried);
    assert!(proof.proven(), "{proof:?}");
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Carry Test - Mod Mallet Paths.esp"))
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
    assert_eq!(read.header.masters, vec!["Skyrim.esm".to_owned()]);
    let navmesh = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM")
        .unwrap();
    assert_eq!(navmesh.form_id, 0x0000_0210);
    let written = NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap();
    let before = bank_and_deck();

    // The deck keeps its numbers and stands 600 units east; it has corners
    // of its own where it met the bank, which keeps its corners.
    assert_eq!(written.triangles.len(), before.triangles.len());
    assert_eq!(written.vertices.len(), before.vertices.len() + 2);
    let corner = |triangle: usize, at: usize| {
        written.vertices[usize::from(written.triangles[triangle].vertices[at])]
    };
    assert_eq!(corner(6, 0), [WEST + 1500.0, SOUTH + 400.0, 44.0]);
    assert_eq!(corner(6, 1), [WEST + 1700.0, SOUTH + 400.0, 44.0]);
    assert_eq!(corner(6, 2), [WEST + 1700.0, SOUTH + 1000.0, 44.0]);
    assert_eq!(corner(7, 2), [WEST + 1500.0, SOUTH + 1000.0, 44.0]);
    assert_eq!(written.vertices[5], before.vertices[5]);
    // The deck and the bank no longer lead onto each other; the deck's
    // own triangles still do.
    assert_eq!(written.triangles[6].edges, [NONE, NONE, 7]);
    assert_eq!(written.triangles[3].edges, [2, NONE, 0]);
    assert_eq!(written.triangles[7].edges, [6, NONE, NONE]);
    // The deck is listed in the squares where it now stands: the eastern
    // ones.
    for (square, cell) in written.grid.cells.iter().enumerate() {
        let east = square % 2 == 1;
        assert_eq!(cell.contains(&6), east, "square {square}: {cell:?}");
        assert_eq!(cell.contains(&7), east, "square {square}: {cell:?}");
    }
    // The door's triangle followed the door: from the bank's west part to
    // its east part, with its flag.
    assert_eq!(
        written.doors,
        vec![DoorTriangle {
            triangle: 4,
            kind: 0x1234_5678,
            door: 0x0000_0801,
        }]
    );
    assert_eq!(written.triangles[0].flags & flags::DOOR, 0);
    assert_ne!(written.triangles[4].flags & flags::DOOR, 0);

    // What the analyses read back is what the move made.
    let geometry =
        mallet_formats_bethesda::navmesh::geometry(navmesh.first(b"NVNM").unwrap()).unwrap();
    assert_eq!(geometry.triangles.len(), 8);
    // Nothing was written into the game.
    let data: Vec<_> = fs::read_dir(options.game_dir.as_ref().unwrap().join("Data"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(data, ["Skyrim.esm"]);
}

/// The pier, 0x800 of `Skyrim.esm`.
fn pier() -> ObjectRef {
    ObjectRef {
        plugin: "Skyrim.esm".to_owned(),
        local_id: 0x800,
    }
}

/// The navigation mesh of `bytes`, the plugin of paths of a patch's
/// archive, as it was written.
fn written_mesh(archive: &Path, plugin_name: &str) -> NavmeshData {
    let files = unzip(&fs::read(archive).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with(plugin_name))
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
    let navmesh = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM")
        .unwrap();
    NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap()
}

#[test]
fn the_window_finds_the_paths_over_a_hidden_object_by_its_box() {
    // The pier's model is not there: as in the scan's check, the box of a
    // static stands for it, and the deck's two triangles lie on it.
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let found = mallet_engine::hidden_walkways(
        &options,
        "Tamriel",
        Some([WEST + 1000.0, SOUTH + 700.0]),
        &[pier()],
    )
    .unwrap();
    assert_eq!(found.walkways.len(), 1);
    assert_eq!(found.walkways[0].triangles, 2);
}

#[test]
fn a_patch_repairs_the_paths_over_a_hidden_object_known_by_its_box() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let patch = mallet_core::Patch {
        name: "Box Test".to_owned(),
        repairs: Some(mallet_core::walkway_repair::PathRepairs {
            places: vec![mallet_core::walkway_repair::RepairPlace {
                place: "Tamriel".to_owned(),
                centre: Some([20_480 + 1000, 12_288 + 700]),
                navmeshes: Vec::new(),
                every: true,
                doors: Vec::new(),
            }],
            hidden: vec![pier()],
            ..mallet_core::walkway_repair::PathRepairs::default()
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
    // The paths over the hidden object read back as planned.
    assert_eq!(created.repair_proofs.len(), 1);
    assert_eq!(
        created.repair_proofs[0].kind,
        mallet_core::repair_proof::RepairKind::OverHidden
    );
    assert!(
        created.repair_proofs[0].proven(),
        "{:?}",
        created.repair_proofs
    );
    assert!(created.repair_proofs[0].reach_checked);
    let written = written_mesh(&created.path, "Box Test - Mod Mallet Paths.esp");
    // The deck over the pier is taken out: it leads nowhere, and the bank
    // no longer leads onto it.
    assert_eq!(written.triangles[6].edges, [NONE; 3]);
    assert_eq!(written.triangles[7].edges, [NONE; 3]);
    assert_eq!(written.triangles[3].edges, [2, NONE, 0]);
}

#[test]
fn a_door_path_the_moves_took_away_is_not_counted_as_re_attached() {
    // The door 0x801 is merged into a kept door 0x802, so its triangle 0
    // is to name 0x802; but the patch also moves the door, and its entry
    // follows it to triangle 4 in the copy the moves make. The
    // re-attachment cannot be made there and is not counted.
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let door = |local_id| ObjectRef {
        plugin: "Skyrim.esm".to_owned(),
        local_id,
    };
    let patch = mallet_core::Patch {
        name: "Relink Test".to_owned(),
        moves: Some(Moves { moves: moves() }),
        repairs: Some(mallet_core::walkway_repair::PathRepairs {
            places: vec![mallet_core::walkway_repair::RepairPlace {
                place: "Tamriel".to_owned(),
                centre: Some([20_480 + 600, 12_288 - 48]),
                navmeshes: Vec::new(),
                every: false,
                doors: vec![mallet_core::walkway_repair::DoorRelink {
                    navmesh: door(0x210),
                    triangle: 0,
                    from: door(0x801),
                    to: door(0x802),
                }],
            }],
            ..mallet_core::walkway_repair::PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    assert_eq!(created.moved, 2);
    let written = written_mesh(&created.path, "Relink Test - Mod Mallet Paths.esp");
    assert_eq!(
        written.doors,
        vec![DoorTriangle {
            triangle: 4,
            kind: 0x1234_5678,
            door: 0x0000_0801,
        }]
    );
    assert_eq!(created.relinked, 0);
}

/// The masters of the plugin `plugin_name` in the patch's archive.
fn masters_of(archive: &Path, plugin_name: &str) -> Vec<String> {
    let files = unzip(&fs::read(archive).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with(plugin_name))
        .unwrap();
    plugin::read(&mut std::io::Cursor::new(bytes), &[])
        .unwrap()
        .header
        .masters
}

#[test]
fn a_patch_written_anew_copies_no_cell_from_its_own_installed_plugins() {
    // An earlier version of the patch is installed: its plugins of moves
    // and of paths both hold the winning copy of the cell. Written anew,
    // neither plugin copies the cell from the other, so that they never
    // become each other's masters.
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let data = options.game_dir.as_ref().unwrap().join("Data");
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let pier_moved = fixture::reference(
        0x800,
        0x900,
        [WEST + 1000.0, SOUTH + 760.0, 0.0],
        [0.0; 3],
        None,
    );
    fs::write(
        data.join("Carry Test - Mod Mallet Moves.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(&world, &[(cell(), vec![pier_moved])])],
        ),
    )
    .unwrap();
    fs::write(
        data.join("Carry Test - Mod Mallet Paths.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm", "Carry Test - Mod Mallet Moves.esp"],
            0,
            &[fixture::worldspace(&world, &[(cell(), Vec::new())])],
        ),
    )
    .unwrap();
    fs::write(
        options.local_dir.as_ref().unwrap().join("plugins.txt"),
        "*Carry Test - Mod Mallet Moves.esp\n*Carry Test - Mod Mallet Paths.esp\n",
    )
    .unwrap();
    let patch = mallet_core::Patch {
        name: "Carry Test".to_owned(),
        moves: Some(Moves { moves: moves() }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    assert_eq!(created.moved, 2);
    assert_eq!(
        masters_of(&created.path, "Carry Test - Mod Mallet Moves.esp"),
        ["Skyrim.esm"]
    );
    assert_eq!(
        masters_of(&created.path, "Carry Test - Mod Mallet Paths.esp"),
        ["Skyrim.esm"]
    );
}
