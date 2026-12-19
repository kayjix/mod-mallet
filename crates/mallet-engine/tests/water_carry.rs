//! A move that carries swimming paths, end to end (2026-12-18): the game's
//! bank with a pier's deck joined to it, the deck flagged as water in the
//! game's mesh (characters swim there); the pier moved 600 units east. The
//! patch's plugin of paths, read back, keeps the water flag on the carried
//! triangles and lays no dry triangle where a swimming one stood.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]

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
fn bank_and_deck(water: bool) -> NavmeshData {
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
    if water {
        triangles[6].flags |= flags::WATER;
        triangles[7].flags |= flags::WATER;
    }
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
fn setup(root: &Path, water: bool, land: bool) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", bank_and_deck(water).write().unwrap())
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
    let mut placed = vec![mesh, pier, door];
    if land {
        // Flat ground, so that paths can be laid where the deck stood.
        let mut heights = 0f32.to_le_bytes().to_vec();
        heights.extend(vec![0u8; 33 * 33 + 3]);
        placed.push(RecordSpec::new(*b"LAND", 0x802).with(*b"VHGT", heights));
    }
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
                fixture::worldspace(&world, &[(cell, placed)]),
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

/// The pier moved 600 units east.
fn moves() -> Vec<ObjectMove> {
    vec![ObjectMove {
        object: pier(),
        cell: None,
        from: [20_480 + 1000, 12_288 + 700, 0],
        offset: [600, 0, 0],
        turn: 0,
        teleport: None,
        restore: None,
    }]
}

/// The pier, 0x800 of `Skyrim.esm`.
fn pier() -> ObjectRef {
    ObjectRef {
        plugin: "Skyrim.esm".to_owned(),
        local_id: 0x800,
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

/// The deck's triangles (6 and 7) and the bank's as written into the plugin
/// of paths after the pier moved.
fn carried(water: bool, land: bool) -> NavmeshData {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), water, land);
    let patch = mallet_core::Patch {
        name: "Water Carry".to_owned(),
        moves: Some(Moves { moves: moves() }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    assert_eq!(created.moved, 1);
    assert_eq!(created.carried, 2);
    written_mesh(&created.path, "Water Carry - Mod Mallet Paths.esp")
}

#[test]
fn the_carried_deck_of_a_swimming_pier_is_still_water_where_it_stands() {
    let written = carried(true, true);
    // The deck stands 600 units east, under its own numbers.
    assert_eq!(
        written.vertices[usize::from(written.triangles[6].vertices[0])],
        [WEST + 1500.0, SOUTH + 400.0, 44.0]
    );
    for number in [6, 7] {
        assert_ne!(
            written.triangles[number].flags & flags::WATER,
            0,
            "{number}"
        );
    }
    // What was laid where the deck stood (its middle over the old footprint)
    // is water, as the deck was; what lies elsewhere is dry ground.
    let middle = |triangle: &Triangle| {
        let corners = triangle
            .vertices
            .map(|corner| written.vertices[usize::from(corner)]);
        let sum = corners
            .iter()
            .fold([0.0f32; 2], |sum, c| [sum[0] + c[0], sum[1] + c[1]]);
        [sum[0] / 3.0, sum[1] / 3.0]
    };
    let stood = |at: [f32; 2]| {
        at[0] > WEST + 900.0
            && at[0] < WEST + 1100.0
            && at[1] > SOUTH + 400.0
            && at[1] < SOUTH + 1000.0
    };
    let laid: Vec<&Triangle> = written.triangles.iter().skip(8).collect();
    let over: Vec<&&Triangle> = laid.iter().filter(|t| stood(middle(t))).collect();
    assert!(!over.is_empty(), "nothing was laid where the deck stood");
    for triangle in over {
        assert_ne!(triangle.flags & flags::WATER, 0, "{triangle:?}");
    }
    for triangle in laid.iter().filter(|t| !stood(middle(t))) {
        assert_eq!(triangle.flags & flags::WATER, 0, "{triangle:?}");
    }
    for triangle in written.triangles.iter().take(6) {
        assert_eq!(triangle.flags & flags::WATER, 0, "{triangle:?}");
    }
}

#[test]
fn the_carried_deck_of_a_dry_pier_stays_dry() {
    let written = carried(false, true);
    assert!(
        written
            .triangles
            .iter()
            .all(|triangle| triangle.flags & flags::WATER == 0)
    );
}

/// The plugin of paths after the pier is hidden and the paths over it
/// repaired (`walkways.rs`, the same ground and flags as above).
fn repaired_under_hidden_pier(water: bool) -> NavmeshData {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), water, true);
    let patch = mallet_core::Patch {
        name: "Water Hidden".to_owned(),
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
    written_mesh(&created.path, "Water Hidden - Mod Mallet Paths.esp")
}

#[test]
fn paths_laid_where_a_swimming_deck_over_a_hidden_object_was_are_water() {
    let wet = repaired_under_hidden_pier(true);
    let laid: Vec<&Triangle> = wet.triangles.iter().skip(8).collect();
    assert!(!laid.is_empty(), "nothing was laid");
    assert!(laid.iter().any(|t| t.flags & flags::WATER != 0), "{laid:?}");
    let dry = repaired_under_hidden_pier(false);
    assert!(
        dry.triangles
            .iter()
            .all(|triangle| triangle.flags & flags::WATER == 0)
    );
}

/// Adds to a setup of [`setup`] the pier's model (a box whose top is the
/// deck, 36 units up) and `Spots.esp` with two X markers: one standing on
/// the deck (0xC00), one on the bank beside it (0xC01).
fn add_markers(root: &Path) {
    let data = root.join("Game").join("Data");
    let meshes = data.join("meshes").join("test");
    fs::create_dir_all(&meshes).unwrap();
    // Half 100 by 300 by 48 game units (a Havok unit is about 70 of them),
    // its middle 12 below the pier's origin.
    fs::write(
        meshes.join("pier.nif"),
        fixture::collision::box_mesh(
            [100.0 / 69.99, 300.0 / 69.99, 48.0 / 69.99],
            [0.0, 0.0, -12.0],
            1,
        ),
    )
    .unwrap();
    let marker = RecordSpec::new(*b"STAT", 0x0100_0B00)
        .with(*b"EDID", fixture::zstring("XMarker"))
        .with(*b"MODL", fixture::zstring("Markers\\XMarker.nif"));
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let on_deck = fixture::reference(
        0x0100_0C00,
        0x0100_0B00,
        [WEST + 1000.0, SOUTH + 800.0, 40.0],
        [0.0; 3],
        None,
    );
    let on_bank = fixture::reference(
        0x0100_0C01,
        0x0100_0B00,
        [WEST + 500.0, SOUTH + 200.0, 24.0],
        [0.0; 3],
        None,
    );
    fs::write(
        data.join("Spots.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&marker)),
                fixture::worldspace(&world, &[(cell, vec![on_deck, on_bank])]),
            ],
        ),
    )
    .unwrap();
    fs::write(root.join("Local").join("plugins.txt"), "*Spots.esp\n").unwrap();
}

/// The harbour case: a move that names only the pier. The marker that
/// stands on its deck has no move of its own, as with a move recorded
/// before a move took along what stands on it, so it used to stay where
/// the pier had stood, in the view and in the game.
#[test]
fn what_stands_on_a_moved_pier_and_has_no_move_goes_with_it() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), false, false);
    add_markers(root.path());

    let along = mallet_engine::carried_moves(&options, "Tamriel", &moves());
    assert_eq!(along.len(), 1, "{along:?}");
    assert_eq!(along[0].object.plugin.to_lowercase(), "spots.esp");
    assert_eq!(along[0].object.local_id, 0xC00);
    assert_eq!(along[0].offset, [600, 0, 0]);
    assert_eq!(along[0].from, [20_480 + 1000, 12_288 + 800, 40]);

    // A thing moved by hand keeps its own move.
    let mut own = moves();
    own.push(ObjectMove {
        object: along[0].object.clone(),
        offset: [5, 5, 0],
        ..along[0].clone()
    });
    assert_eq!(
        mallet_engine::carried_moves(&options, "Tamriel", &own),
        Vec::new()
    );

    // The patch moves it with the pier.
    let patch = mallet_core::Patch {
        name: "Deck Marker".to_owned(),
        moves: Some(Moves { moves: moves() }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    assert_eq!(created.moved, 2, "the pier and the marker on its deck");
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Deck Marker - Mod Mallet Moves.esp"))
        .unwrap();
    let read = plugin::read_request(
        &mut std::io::Cursor::new(bytes),
        &plugin::Request {
            flat: &[],
            nested: &[*b"WRLD"],
            nested_records: &[*b"WRLD", *b"CELL", *b"REFR"],
            nested_overrides: &[],
        },
    )
    .unwrap();
    let places: Vec<[i32; 3]> = read
        .records
        .iter()
        .filter(|record| &record.signature == b"REFR")
        .map(|record| {
            let data = record.first(b"DATA").unwrap();
            let at = |index: usize| {
                f32::from_le_bytes(data[index * 4..index * 4 + 4].try_into().unwrap()).round()
                    as i32
            };
            [at(0), at(1), at(2)]
        })
        .collect();
    assert!(
        places.contains(&[20_480 + 1600, 12_288 + 800, 40]),
        "the marker stands on the deck where the pier now is: {places:?}"
    );
    assert!(
        places.contains(&[20_480 + 1600, 12_288 + 700, 0]),
        "{places:?}"
    );
    assert_eq!(places.len(), 2, "the marker on the bank stays: {places:?}");
}
