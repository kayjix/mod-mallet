//! Tests of paths built for things a mod placed without any (ADR 0118) end
//! to end, on a made-up setup: the game's mesh over a square of Tamriel
//! 5,3, and a mod's wall standing across it without paths of its own.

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
use mallet_core::path_build::{PathBuild, PathBuildRefusal};
use mallet_core::paths_between::PathLocation;
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin;

/// The west and south edge of the cell Tamriel 5,3.
const WEST: f32 = 20_480.0;
const SOUTH: f32 = 12_288.0;

/// The game's paths: 1,024 units square from the cell's south-west corner,
/// in squares of 256, two triangles each, joined where they meet.
fn ground() -> NavmeshData {
    let (step, count) = (256.0, 4u16);
    let mut vertices = Vec::new();
    for row in 0..=count {
        for column in 0..=count {
            vertices.push([
                WEST + f32::from(column) * step,
                SOUTH + f32::from(row) * step,
                0.0,
            ]);
        }
    }
    let at = |column: u16, row: u16| row * (count + 1) + column;
    let mut corners: Vec<[u16; 3]> = Vec::new();
    for row in 0..count {
        for column in 0..count {
            corners.push([
                at(column, row),
                at(column + 1, row),
                at(column + 1, row + 1),
            ]);
            corners.push([
                at(column, row),
                at(column + 1, row + 1),
                at(column, row + 1),
            ]);
        }
    }
    let triangles: Vec<Triangle> = corners
        .iter()
        .map(|triangle| {
            let mut edges = [NONE; 3];
            for (edge, slot) in edges.iter_mut().enumerate() {
                let (a, b) = (triangle[edge], triangle[(edge + 1) % 3]);
                if let Some(other) = corners
                    .iter()
                    .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
                {
                    *slot = u16::try_from(other).unwrap();
                }
            }
            Triangle {
                vertices: *triangle,
                edges,
                flags: flags::FOUND,
                cover: 0,
            }
        })
        .collect();
    let all: Vec<u16> = (0..u16::try_from(triangles.len()).unwrap()).collect();
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, 5, 0]),
        vertices,
        triangles,
        edge_links: Vec::new(),
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size: 1,
            square: [1024.0, 1024.0],
            min: [WEST, SOUTH, 0.0],
            max: [WEST + 1024.0, SOUTH + 1024.0, 0.0],
            cells: vec![all],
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

/// Writes the game and the wall's mod into `root`. The wall's model is not
/// there, so its box stands for it: 400 long, 16 thick, 200 high, from west
/// to east across the middle of a row of the game's triangles.
fn setup(root: &Path) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", ground().write().unwrap())
        .compressed();
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world(), &[(cell(), vec![mesh])])],
        ),
    )
    .unwrap();
    let wall_base = RecordSpec::new(*b"STAT", 0x0100_0900)
        .with(*b"EDID", fixture::zstring("TestWall"))
        .with(*b"OBND", bounds([-200, -8, 0], [200, 8, 200]))
        .with(*b"MODL", fixture::zstring("test\\wall.nif"));
    let wall = fixture::reference(
        0x0100_0800,
        0x0100_0900,
        [WEST + 512.0, SOUTH + 640.0, 0.0],
        [0.0; 3],
        None,
    );
    fs::write(
        data.join("Walls.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&wall_base)),
                fixture::worldspace(&world(), &[(cell(), vec![wall])]),
            ],
        ),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "*Walls.esp\n").unwrap();
    mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        ..mallet_engine::ScanOptions::default()
    }
}

fn build() -> PathBuild {
    PathBuild {
        location: PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 5,
            y: 3,
        },
        plugin: "Walls.esp".to_owned(),
        objects: vec![ObjectRef {
            plugin: "walls.esp".to_owned(),
            local_id: 0x800,
        }],
        relay: None,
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

/// Whether a triangle runs through the wall seen from above.
fn through_wall(corners: &[[i32; 3]; 3]) -> bool {
    let (west, east) = (WEST as i32 + 312, WEST as i32 + 712);
    let (south, north) = (SOUTH as i32 + 632, SOUTH as i32 + 648);
    let low = corners.iter().map(|c| c[1]).min().unwrap();
    let high = corners.iter().map(|c| c[1]).max().unwrap();
    let left = corners.iter().map(|c| c[0]).min().unwrap();
    let right = corners.iter().map(|c| c[0]).max().unwrap();
    low < south && high > north && right > west && left < east
}

#[test]
fn paths_through_a_wall_are_cut_and_laid_around_it() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());

    let check = mallet_engine::path_build(&options, &build());

    assert_eq!(check.refusal, None);
    assert!(check.taken_out > 0);
    assert!(check.laid > 0);
    assert!(check.joined > 0);
    assert_eq!(check.navmeshes, vec!["skyrim.esm:000210".to_owned()]);
    assert!(check.removed_triangles.iter().any(through_wall));
    assert!(!check.added_triangles.iter().any(through_wall));
}

#[test]
fn a_build_is_written_into_the_plugin_of_paths() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let patch = mallet_core::Patch {
        name: "Build Test".to_owned(),
        repairs: Some(PathRepairs {
            builds: vec![build()],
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
    // The build is read back and proved as planned.
    assert_eq!(created.repair_proofs.len(), 1);
    assert_eq!(
        created.repair_proofs[0].kind,
        mallet_core::repair_proof::RepairKind::Build
    );
    assert!(
        created.repair_proofs[0].proven(),
        "{:?}",
        created.repair_proofs
    );
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Build Test - Mod Mallet Paths.esp"))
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
    let record = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM" && record.form_id == 0x210)
        .unwrap();
    let written = NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap();
    // The game's triangles keep their numbers; new ones follow them.
    assert!(written.triangles.len() > ground().triangles.len());
    for (kept, before) in written.triangles.iter().zip(&ground().triangles) {
        assert_eq!(kept.vertices, before.vertices);
    }
    // No triangle that still leads somewhere runs through the wall.
    let corners = |triangle: &Triangle| {
        triangle
            .vertices
            .map(|vertex| written.vertices[usize::from(vertex)].map(|value| value.round() as i32))
    };
    for triangle in &written.triangles {
        if triangle.edges.iter().any(|edge| *edge != NONE) {
            assert!(!through_wall(&corners(triangle)));
        }
    }
}

#[test]
fn a_build_of_things_not_there_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let mut missing = build();
    missing.objects[0].local_id = 0x999;
    let check = mallet_engine::path_build(&options, &missing);
    assert_eq!(check.refusal, Some(PathBuildRefusal::NotRead));
}

/// Like [`setup`], but the game has no paths in Tamriel 5,3, only land,
/// flat at height 0: a cell a mod made paths for nowhere.
fn setup_without_paths(root: &Path) -> mallet_engine::ScanOptions {
    let options = setup(root);
    let data = root.join("Game").join("Data");
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    // A starting height of 0 and 33 by 33 steps of 0, with the three
    // bytes the field ends on.
    let mut heights = 0f32.to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world(), &[(cell(), vec![land])])],
        ),
    )
    .unwrap();
    options
}

#[test]
fn paths_are_made_new_for_a_cell_that_has_none() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_without_paths(root.path());

    let check = mallet_engine::path_build(&options, &build());

    assert_eq!(check.refusal, None, "{check:?}");
    assert_eq!(check.new_meshes, 1);
    assert!(check.laid > 0);
    assert!(!check.added_triangles.iter().any(through_wall));
    // Ground on both sides of the wall: more than a strip.
    assert!(check.laid_square_metres > 100);
    assert!(check.quality.is_some());
}

#[test]
fn new_paths_are_written_as_a_record_of_the_patch_and_read_back() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_without_paths(root.path());
    let patch = mallet_core::Patch {
        name: "New Mesh Test".to_owned(),
        repairs: Some(PathRepairs {
            builds: vec![build()],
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
    let files = unzip(&fs::read(&created.path).unwrap());
    assert_eq!(created.repair_proofs.len(), 1);
    assert!(
        created.repair_proofs[0].proven(),
        "{:?}",
        created.repair_proofs
    );
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("New Mesh Test - Mod Mallet Paths.esp"))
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
    // The patch has the cell and, in it, a mesh of its own.
    let kinds: Vec<_> = read.records.iter().map(|record| record.signature).collect();
    assert_eq!(kinds, vec![*b"WRLD", *b"CELL", *b"NAVM"]);
    let record = read.records.last().unwrap();
    assert!(record.form_id & 0x00FF_FFFF >= 0x800);
    let written = NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap();
    // Flat ground on both sides of the wall; the generator lays no inner
    // points on flat ground, so a few triangles per side are enough.
    assert!(
        written.triangles.len() >= 6,
        "{} triangles",
        written.triangles.len()
    );
    let corners = |triangle: &Triangle| {
        triangle
            .vertices
            .map(|vertex| written.vertices[usize::from(vertex)].map(|value| value.round() as i32))
    };
    for triangle in &written.triangles {
        assert!(!through_wall(&corners(triangle)));
    }
    // Every triangle is in the search grid.
    let listed: std::collections::BTreeSet<u16> =
        written.grid.cells.iter().flatten().copied().collect();
    assert_eq!(listed.len(), written.triangles.len());
}

#[test]
fn things_the_game_starts_switched_off_are_refused_as_such() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let data = root.path().join("Game").join("Data");
    // The wall hangs on an enable parent that starts switched off.
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let wall_base = RecordSpec::new(*b"STAT", 0x0100_0900)
        .with(*b"EDID", fixture::zstring("TestWall"))
        .with(*b"OBND", bounds([-200, -8, 0], [200, 8, 200]))
        .with(*b"MODL", fixture::zstring("test\\wall.nif"));
    let mut parent = fixture::reference(
        0x0100_0801,
        0x0100_0900,
        [WEST + 100.0, SOUTH + 100.0, 0.0],
        [0.0; 3],
        None,
    );
    // Initially disabled.
    parent.flags |= 0x0800;
    let mut xesp = 0x0100_0801u32.to_le_bytes().to_vec();
    xesp.extend([0u8; 4]);
    let wall = fixture::reference(
        0x0100_0800,
        0x0100_0900,
        [WEST + 512.0, SOUTH + 640.0, 0.0],
        [0.0; 3],
        None,
    )
    .with(*b"XESP", xesp);
    fs::write(
        data.join("Walls.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&wall_base)),
                fixture::worldspace(&world(), &[(cell(), vec![parent, wall])]),
            ],
        ),
    )
    .unwrap();
    let check = mallet_engine::path_build(&options, &build());
    assert_eq!(check.refusal, Some(PathBuildRefusal::SwitchedOff));
}

/// Like [`setup`], with the land of the cell too, flat at height 0.
fn setup_with_land(root: &Path) -> mallet_engine::ScanOptions {
    let options = setup(root);
    let data = root.join("Game").join("Data");
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mut heights = 0f32.to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", ground().write().unwrap())
        .compressed();
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world(), &[(cell(), vec![land, mesh])])],
        ),
    )
    .unwrap();
    options
}

/// The region of the wall laid anew (package 2C), the wall's own plugin
/// being no part of the choice.
fn relay_of(hidden: Vec<ObjectRef>, moves: Vec<mallet_core::moves::ObjectMove>) -> PathBuild {
    PathBuild {
        plugin: String::new(),
        relay: Some(mallet_core::path_build::PathRelay {
            hidden,
            moves,
            within: None,
        }),
        ..build()
    }
}

fn the_wall() -> ObjectRef {
    ObjectRef {
        plugin: "walls.esp".to_owned(),
        local_id: 0x800,
    }
}

/// Whether a triangle covers the middle of a wall like the test's, standing
/// `south_of_wall` units north of the cell's edge.
fn covers_wall_at(corners: &[[i32; 3]; 3], south_of_wall: i32) -> bool {
    let at = [WEST as i32 + 560, SOUTH as i32 + south_of_wall];
    let side = |a: [i32; 3], b: [i32; 3]| {
        i64::from(b[0] - a[0]) * i64::from(at[1] - a[1])
            - i64::from(b[1] - a[1]) * i64::from(at[0] - a[0])
    };
    let signs = [
        side(corners[0], corners[1]),
        side(corners[1], corners[2]),
        side(corners[2], corners[0]),
    ];
    signs.iter().all(|sign| *sign > 0) || signs.iter().all(|sign| *sign < 0)
}

#[test]
fn a_region_is_laid_anew_around_the_wall_where_it_stands() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());

    let check = mallet_engine::path_build(&options, &relay_of(Vec::new(), Vec::new()));

    assert_eq!(check.refusal, None, "{check:?}");
    assert!(check.taken_out > 0);
    assert!(check.laid > 0);
    assert!(check.joined > 0);
    assert!(check.removed_triangles.iter().any(through_wall));
    assert!(!check.added_triangles.iter().any(|t| covers_wall_at(t, 640)));
    assert!(check.quality.is_some());
}

#[test]
fn a_hidden_wall_leaves_the_region_open() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());

    let check = mallet_engine::path_build(&options, &relay_of(vec![the_wall()], Vec::new()));

    assert_eq!(check.refusal, None, "{check:?}");
    assert!(check.laid > 0);
    // Nothing stands there any more: the new paths run where the wall was.
    assert!(
        check.added_triangles.iter().any(|t| covers_wall_at(t, 640)),
        "{check:?}"
    );
}

#[test]
fn a_moved_wall_is_walled_at_its_new_place() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());
    let moves = vec![mallet_core::moves::ObjectMove {
        object: the_wall(),
        cell: None,
        from: [0, 0, 0],
        offset: [0, -300, 0],
        turn: 0,
        teleport: None,
        restore: None,
    }];

    let check = mallet_engine::path_build(&options, &relay_of(Vec::new(), moves));

    assert_eq!(check.refusal, None, "{check:?}");
    assert!(check.laid > 0, "{check:?}");
    assert!(!check.added_triangles.iter().any(|t| covers_wall_at(t, 340)));
    assert!(check.added_triangles.iter().any(|t| covers_wall_at(t, 640)));
}

#[test]
fn a_region_laid_anew_is_written_and_read_back() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());
    let patch = mallet_core::Patch {
        name: "Relay Test".to_owned(),
        repairs: Some(PathRepairs {
            hidden: Vec::new(),
            builds: vec![relay_of(Vec::new(), Vec::new())],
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
    assert_eq!(created.repair_proofs.len(), 1);
    assert_eq!(
        created.repair_proofs[0].kind,
        mallet_core::repair_proof::RepairKind::Relay
    );
    assert!(
        created.repair_proofs[0].proven(),
        "{:?}",
        created.repair_proofs
    );
}

/// Like [`setup_with_land`], and a mod lays a net of its own over the game's,
/// ten units higher, without a link between them: two nets over one floor.
fn setup_stacked(root: &Path) -> mallet_engine::ScanOptions {
    let options = setup_with_land(root);
    let data = root.join("Game").join("Data");
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mut higher = ground();
    for vertex in &mut higher.vertices {
        vertex[2] += 10.0;
    }
    higher.grid.min[2] = 10.0;
    higher.grid.max[2] = 10.0;
    let mesh = RecordSpec::new(*b"NAVM", 0x0100_0A00)
        .with(*b"NVNM", higher.write().unwrap())
        .compressed();
    fs::write(
        data.join("Stack.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(&world(), &[(cell(), vec![mesh])])],
        ),
    )
    .unwrap();
    fs::write(
        root.join("Local").join("plugins.txt"),
        "*Walls.esp\n*Stack.esp\n",
    )
    .unwrap();
    options
}

fn stacked_region() -> PathBuild {
    PathBuild {
        plugin: String::new(),
        objects: Vec::new(),
        relay: Some(mallet_core::path_build::PathRelay {
            hidden: Vec::new(),
            moves: Vec::new(),
            within: Some([
                WEST as i32 + 256,
                SOUTH as i32 + 256,
                WEST as i32 + 768,
                SOUTH as i32 + 768,
            ]),
        }),
        ..build()
    }
}

#[test]
fn two_nets_over_each_other_are_laid_as_one_where_no_object_says_where() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_stacked(root.path());

    let check = mallet_engine::path_build(&options, &stacked_region());

    assert_eq!(check.refusal, None, "{check:?}");
    // Both nets are cut in the box.
    assert_eq!(check.navmeshes.len(), 2, "{:?}", check.navmeshes);
    assert!(check.taken_out >= 16, "{check:?}");
    assert!(check.laid > 0);
    assert!(check.joined > 0);
}

#[test]
fn a_box_alone_is_written_and_read_back() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_stacked(root.path());
    let patch = mallet_core::Patch {
        name: "Stack Test".to_owned(),
        repairs: Some(PathRepairs {
            builds: vec![stacked_region()],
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
    assert_eq!(created.repair_proofs.len(), 1);
    assert!(
        created.repair_proofs[0].proven(),
        "{:?}",
        created.repair_proofs
    );
    assert_eq!(created.repair_proofs[0].meshes, 2);
}

/// Like [`setup_with_land`], with the land 32 units below the game's paths and a
/// deck of Walls.esp under them, which carries them.
fn setup_with_deck(root: &Path) -> mallet_engine::ScanOptions {
    let options = setup_with_land(root);
    let data = root.join("Game").join("Data");
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mut heights = (-4f32).to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", ground().write().unwrap())
        .compressed();
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world(), &[(cell(), vec![land, mesh])])],
        ),
    )
    .unwrap();
    let deck_base = RecordSpec::new(*b"STAT", 0x0100_0901)
        .with(*b"EDID", fixture::zstring("TestDeck"))
        .with(*b"OBND", bounds([-150, -150, -80], [150, 150, 0]))
        .with(*b"MODL", fixture::zstring("test\\deck.nif"));
    let deck = fixture::reference(
        0x0100_0801,
        0x0100_0901,
        [WEST + 512.0, SOUTH + 300.0, 0.0],
        [0.0; 3],
        None,
    );
    fs::write(
        data.join("Walls.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&deck_base)),
                fixture::worldspace(&world(), &[(cell(), vec![deck])]),
            ],
        ),
    )
    .unwrap();
    options
}

#[test]
fn a_region_laid_anew_replaces_the_repair_over_what_the_patch_hides() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_deck(root.path());
    let deck = ObjectRef {
        plugin: "walls.esp".to_owned(),
        local_id: 0x801,
    };
    let place = mallet_core::walkway_repair::RepairPlace {
        place: "Tamriel".to_owned(),
        centre: Some([WEST as i32 + 512, SOUTH as i32 + 300]),
        navmeshes: Vec::new(),
        every: true,
        doors: Vec::new(),
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let kinds_of = |name: &str, builds: Vec<PathBuild>| {
        let patch = mallet_core::Patch {
            name: name.to_owned(),
            repairs: Some(PathRepairs {
                hidden: vec![deck.clone()],
                places: vec![place.clone()],
                builds,
                ..PathRepairs::default()
            }),
            ..mallet_core::Patch::default()
        };
        let created = mallet_engine::create_patch(&patch, &manager).unwrap();
        (
            created
                .repair_proofs
                .iter()
                .map(|proof| proof.kind)
                .collect::<Vec<_>>(),
            created
                .repair_proofs
                .iter()
                .all(mallet_core::repair_proof::RepairProof::proven),
        )
    };
    // The repair over the hidden deck alone.
    let (alone, _) = kinds_of("Alone", Vec::new());
    assert_eq!(
        alone,
        vec![mallet_core::repair_proof::RepairKind::OverHidden]
    );
    // With the region laid anew the repair gives way to it.
    let relay = PathBuild {
        objects: vec![deck.clone()],
        ..relay_of(Vec::new(), Vec::new())
    };
    let checked = mallet_engine::path_build(
        &options,
        &PathBuild {
            relay: Some(mallet_core::path_build::PathRelay {
                hidden: vec![deck.clone()],
                moves: Vec::new(),
                within: None,
            }),
            ..relay.clone()
        },
    );
    assert_eq!(checked.refusal, None);
    assert!(checked.laid > 0);
    let (both, proven) = kinds_of("Both", vec![relay]);
    assert_eq!(both, vec![mallet_core::repair_proof::RepairKind::Relay]);
    assert!(proven);
}

/// Like [`setup_with_land`], with the game's paths over the two southern rows
/// of squares flagged as water: characters swim there.
fn setup_swimming(root: &Path) -> mallet_engine::ScanOptions {
    let options = setup_with_land(root);
    let data = root.join("Game").join("Data");
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mut wet = ground();
    for triangle in wet.triangles.iter_mut().take(16) {
        triangle.flags |= flags::WATER;
    }
    let mut heights = 0f32.to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", wet.write().unwrap())
        .compressed();
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world(), &[(cell(), vec![land, mesh])])],
        ),
    )
    .unwrap();
    options
}

#[test]
fn paths_laid_anew_where_characters_swam_are_written_as_water() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_swimming(root.path());
    let patch = mallet_core::Patch {
        name: "Swim Test".to_owned(),
        repairs: Some(PathRepairs {
            builds: vec![stacked_region()],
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
    assert!(
        created.repair_proofs[0].proven(),
        "{:?}",
        created.repair_proofs
    );
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Swim Test - Mod Mallet Paths.esp"))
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
    let record = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM" && record.form_id == 0x210)
        .unwrap();
    let written = NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap();
    let (mut wet, mut dry) = (0, 0);
    for triangle in written.triangles.iter().skip(ground().triangles.len()) {
        let middle_y = triangle
            .vertices
            .iter()
            .map(|vertex| written.vertices[usize::from(*vertex)][1])
            .sum::<f32>()
            / 3.0
            - SOUTH;
        let swims = triangle.flags & flags::WATER != 0;
        if middle_y < 500.0 {
            assert!(swims, "a triangle at {middle_y} lies where characters swam");
            wet += 1;
        } else if middle_y > 520.0 {
            assert!(!swims, "a triangle at {middle_y} lies on dry ground");
            dry += 1;
        }
    }
    assert!(wet > 0 && dry > 0, "wet {wet}, dry {dry}");
}

#[test]
fn the_proposal_for_a_place_is_the_real_check_of_its_region() {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());
    let location = PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 5,
        y: 3,
    };

    // The objects in conflict say where the region lies.
    let proposal =
        mallet_engine::relay_proposal(&options, location.clone(), &[], &[the_wall()]).unwrap();

    assert_eq!(proposal.build.key(), "relay|tamriel 5,3");
    assert_eq!(proposal.build.relay.as_ref().unwrap().within, None);
    // It is the check the build gets by itself, not a stand-in.
    let again = mallet_engine::path_build(&options, &proposal.build);
    assert_eq!(proposal.check.refusal, None, "{:?}", proposal.check);
    assert_eq!(proposal.check.taken_out, again.taken_out);
    assert_eq!(proposal.check.laid, again.laid);
    assert_eq!(proposal.check.quality, again.quality);
    assert!(proposal.check.taken_out > 0 && proposal.check.laid > 0);
    // And the same as a build written out by hand, not made by the proposal:
    // the region of the wall alone (no box), nothing hidden or moved.
    let by_hand = mallet_core::path_build::PathBuild {
        location: PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 5,
            y: 3,
        },
        plugin: String::new(),
        objects: vec![the_wall()],
        relay: Some(mallet_core::path_build::PathRelay::default()),
    };
    let hand = mallet_engine::path_build(&options, &by_hand);
    assert_eq!(hand.refusal, None, "{hand:?}");
    assert_eq!(proposal.check.taken_out, hand.taken_out);
    assert_eq!(proposal.check.laid, hand.laid);
    assert_eq!(proposal.check.inside_buildings, hand.inside_buildings);
    let tier = proposal.tier.expect("the generator rated it");
    assert_eq!(proposal.tier, proposal.check.quality.map(|q| q.tier));
    assert_eq!(
        proposal.offer_first,
        matches!(
            tier,
            mallet_core::path_build::PathQualityTier::Good
                | mallet_core::path_build::PathQualityTier::Okay
        )
    );

    // Places that say where take 512 units more on each side. Here that is the
    // whole net, which leaves nothing to join the new paths to: refused by
    // the build's own check, and never offered first.
    let at = [WEST as i32 + 512, SOUTH as i32 + 512];
    let refused = mallet_engine::relay_proposal(&options, location, &[at], &[]).unwrap();
    assert_eq!(
        refused.build.relay.as_ref().unwrap().within,
        Some([at[0] - 512, at[1] - 512, at[0] + 512, at[1] + 512])
    );
    assert_eq!(refused.check.refusal, Some(PathBuildRefusal::NothingJoins));
    assert!(!refused.offer_first);
    assert_eq!(refused.tier, None);

    // A place the setup has no paths for is refused as well.
    let far = PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 40,
        y: 40,
    };
    let none = mallet_engine::relay_proposal(&options, far, &[[163_840, 163_840]], &[]).unwrap();
    assert!(none.check.refusal.is_some());
    assert!(!none.offer_first);
}

/// A place where characters do something, standing at `at` (north and east
/// of the cell's south-west corner).
fn spot_at(local_id: u32, east: i32, north: i32) -> mallet_core::action_places::SpotAsked {
    mallet_core::action_places::SpotAsked {
        object: ObjectRef {
            plugin: "boat.esp".to_owned(),
            local_id,
        },
        at: [WEST as i32 + east, SOUTH as i32 + north, 0],
    }
}

#[test]
fn places_that_went_along_are_asked_on_the_paths_laid_anew() {
    use mallet_core::action_places::SpotState;
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());
    // One beside the wall (a bench that came along), one clear of it, one
    // far off the paths.
    let spots = [
        spot_at(1, 560, 640),
        spot_at(2, 120, 120),
        spot_at(3, 3000, 300),
    ];

    // With the wall where it is, the paths are laid around it: a spot beside
    // it and one clear of it are reached, one far off the paths is not.
    let walled = mallet_engine::spots_reach_relaid(
        &options,
        "Tamriel",
        &relay_of(Vec::new(), Vec::new()),
        &spots,
    )
    .unwrap();
    assert_eq!(walled.place, "Tamriel");
    assert_eq!(walled.spots.len(), 3);
    let state = |found: &mallet_core::action_places::SpotsReach, at: usize| {
        found.spots.get(at).map(|spot| spot.state)
    };
    assert_eq!(state(&walled, 0), Some(SpotState::Reached), "{walled:?}");
    assert_eq!(state(&walled, 1), Some(SpotState::Reached), "{walled:?}");
    assert_eq!(state(&walled, 2), Some(SpotState::OffPaths), "{walled:?}");

    // With the wall hidden the paths run where it stood: both are reached.
    let open = mallet_engine::spots_reach_relaid(
        &options,
        "Tamriel",
        &relay_of(vec![the_wall()], Vec::new()),
        &spots,
    )
    .unwrap();
    assert_eq!(state(&open, 0), Some(SpotState::Reached), "{open:?}");
    assert_eq!(state(&open, 1), Some(SpotState::Reached), "{open:?}");

    // A build without a region says nothing.
    assert!(mallet_engine::spots_reach_relaid(&options, "Tamriel", &build(), &spots).is_none());
}

#[test]
fn a_place_is_judged_where_the_moves_of_the_patch_put_it() {
    use mallet_core::action_places::SpotState;
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_land(root.path());
    let centre = Some([WEST + 2048.0, SOUTH + 2048.0]);
    // One on the paths, one far off them.
    let spots = [spot_at(2, 120, 120), spot_at(3, 3000, 300)];
    let state = |found: &mallet_core::action_places::SpotsReach, at: usize| {
        found.spots.get(at).map(|spot| (spot.at, spot.state))
    };

    // Nothing moves: each where the game has it.
    let still =
        mallet_engine::spots_reach_after(&options, "Tamriel", centre, &spots, &[], (&[], &[]))
            .unwrap();
    assert_eq!(state(&still, 0), Some((spots[0].at, SpotState::Reached)));
    assert_eq!(state(&still, 1), Some((spots[1].at, SpotState::OffPaths)));

    // The far one is moved onto the paths: judged there, and the answer
    // says where it then stands. The other stays as it is.
    let moved = mallet_core::moves::ObjectMove {
        object: spots[1].object.clone(),
        cell: None,
        from: spots[1].at,
        offset: [-2700, -100, 0],
        turn: 0,
        teleport: None,
        restore: None,
    };
    let there = [spots[1].at[0] - 2700, spots[1].at[1] - 100, 0];
    let after = mallet_engine::spots_reach_after(
        &options,
        "Tamriel",
        centre,
        &spots,
        &[],
        (std::slice::from_ref(&moved), &[]),
    )
    .unwrap();
    assert_eq!(state(&after, 0), Some((spots[0].at, SpotState::Reached)));
    assert_eq!(
        state(&after, 1),
        Some((there, SpotState::Reached)),
        "{after:?}"
    );

    // With the region laid anew in the same patch: over the paths it lays.
    let relaid = mallet_engine::spots_reach_after(
        &options,
        "Tamriel",
        centre,
        &spots,
        &[],
        (
            std::slice::from_ref(&moved),
            &[relay_of(Vec::new(), vec![moved.clone()])],
        ),
    )
    .unwrap();
    assert_eq!(state(&relaid, 0), Some((spots[0].at, SpotState::Reached)));
    assert_eq!(
        state(&relaid, 1),
        Some((there, SpotState::Reached)),
        "{relaid:?}"
    );
}

/// [`ground`] with two more triangles 300 units under the land, far from the
/// wall and joined only to each other: buried paths nobody can walk.
fn ground_with_buried() -> NavmeshData {
    let mut mesh = ground();
    let first = u16::try_from(mesh.vertices.len()).unwrap();
    // Deeper than paths still lead whoever walks the ground above them.
    let (west, south, deep) = (WEST + 2_600.0, SOUTH + 2_600.0, -900.0);
    mesh.vertices.extend([
        [west, south, deep],
        [west + 256.0, south, deep],
        [west + 256.0, south + 256.0, deep],
        [west, south + 256.0, deep],
    ]);
    let number = u16::try_from(mesh.triangles.len()).unwrap();
    mesh.triangles.push(Triangle {
        vertices: [first, first + 1, first + 2],
        edges: [NONE, NONE, number + 1],
        flags: flags::FOUND,
        cover: 0,
    });
    mesh.triangles.push(Triangle {
        vertices: [first, first + 2, first + 3],
        edges: [number, NONE, NONE],
        flags: flags::FOUND,
        cover: 0,
    });
    mesh.grid.square = [2_856.0, 2_856.0];
    mesh.grid.min[2] = deep;
    mesh.grid.max = [WEST + 2_856.0, SOUTH + 2_856.0, 0.0];
    mesh.grid.cells = vec![(0..number + 2).collect()];
    mesh
}

/// Like [`setup_with_land`], with the buried triangles in the game's mesh.
fn setup_with_buried(root: &Path) -> mallet_engine::ScanOptions {
    let options = setup(root);
    let data = root.join("Game").join("Data");
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mut heights = 0f32.to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", ground_with_buried().write().unwrap())
        .compressed();
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world(), &[(cell(), vec![land, mesh])])],
        ),
    )
    .unwrap();
    options
}

/// The harbour case: Mal's cut of buried paths and a region laid anew at
/// the same place both write the one mesh of the cell. The patch must hold
/// both: the cut made first used to push the whole region out of the patch
/// (refused as *mesh taken*), so that "Do it" left the place with two
/// triangles cut and none of the paths laid anew.
#[test]
fn a_cut_of_buried_paths_and_a_region_laid_anew_share_a_mesh() {
    use mallet_core::paths_world::{WorldChoice, WorldStep};
    use mallet_core::repair_proof::RepairKind;

    let root = tempfile::tempdir().unwrap();
    let options = setup_with_buried(root.path());
    let place = build().location;
    let check = mallet_engine::world_check(&options, &place, &[]).unwrap();
    let dissolved: u32 = check.buried.iter().map(|count| count.dissolved).sum();
    assert_eq!(dissolved, 2, "{:?}", check.buried);
    let cut = WorldChoice {
        location: place,
        fingerprint: check.fingerprint.clone(),
        steps: vec![WorldStep::Dissolve],
    };
    let patch = mallet_core::Patch {
        name: "Both Test".to_owned(),
        repairs: Some(PathRepairs {
            builds: vec![relay_of(Vec::new(), Vec::new())],
            world: vec![cut],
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

    // Both repairs are in the patch, and both read back as planned.
    let mut kinds: Vec<RepairKind> = created
        .repair_proofs
        .iter()
        .map(|proof| proof.kind)
        .collect();
    kinds.sort_by_key(|kind| format!("{kind:?}"));
    assert_eq!(
        kinds,
        [RepairKind::Relay, RepairKind::World],
        "{:?}",
        created.repair_proofs
    );
    assert!(
        created
            .repair_proofs
            .iter()
            .all(mallet_core::repair_proof::RepairProof::proven),
        "{:?}",
        created.repair_proofs
    );
    assert_eq!(created.repaired, 1, "the mesh is written once");

    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Both Test - Mod Mallet Paths.esp"))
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
    let records: Vec<_> = read
        .records
        .iter()
        .filter(|record| &record.signature == b"NAVM")
        .collect();
    assert_eq!(records.len(), 1);
    let written = NavmeshData::read(records[0].first(b"NVNM").unwrap()).unwrap();
    let before = ground_with_buried();
    // The region was laid: new triangles follow the game's.
    assert!(written.triangles.len() > before.triangles.len());
    // The buried triangles keep their numbers and lead nowhere.
    let buried = before.triangles.len() - 2..before.triangles.len();
    for number in buried {
        assert_eq!(
            written.triangles[number].vertices,
            before.triangles[number].vertices
        );
        assert_eq!(written.triangles[number].edges, [NONE; 3]);
    }
}

/// The harbour as the user has it: the patch also holds another repair of
/// the same mesh, made before the places of "Mallet your world" (there the
/// paths a moved boat carries, here the repair over a hidden deck). The cut
/// used to be refused then, as the mesh was taken, while the card said
/// "Repaired". It now waits for the region laid anew that replaces that
/// repair, and is made in the region's version of the mesh.
#[test]
#[allow(clippy::too_many_lines)]
fn a_cut_waits_for_the_region_that_replaces_the_repair_holding_its_mesh() {
    use mallet_core::paths_world::{WorldChoice, WorldStep};
    use mallet_core::repair_proof::RepairKind;

    let root = tempfile::tempdir().unwrap();
    let options = setup_with_deck(root.path());
    // The same game, with the buried triangles in its mesh.
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mut heights = (-4f32).to_le_bytes().to_vec();
    heights.extend(vec![0u8; 33 * 33 + 3]);
    let land = RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights);
    let mesh = RecordSpec::new(*b"NAVM", 0x210)
        .with(*b"NVNM", ground_with_buried().write().unwrap())
        .compressed();
    fs::write(
        root.path().join("Game").join("Data").join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world, &[(cell, vec![land, mesh])])],
        ),
    )
    .unwrap();

    let deck = ObjectRef {
        plugin: "walls.esp".to_owned(),
        local_id: 0x801,
    };
    let location = build().location;
    let check = mallet_engine::world_check(&options, &location, &[]).unwrap();
    let dissolved: u32 = check.buried.iter().map(|count| count.dissolved).sum();
    assert_eq!(dissolved, 2, "{:?}", check.buried);
    let cut = WorldChoice {
        location,
        fingerprint: check.fingerprint.clone(),
        steps: vec![WorldStep::Dissolve],
    };
    let over_hidden = mallet_core::walkway_repair::RepairPlace {
        place: "Tamriel".to_owned(),
        centre: Some([WEST as i32 + 512, SOUTH as i32 + 300]),
        navmeshes: Vec::new(),
        every: true,
        doors: Vec::new(),
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let written = |name: &str, builds: Vec<PathBuild>| {
        let patch = mallet_core::Patch {
            name: name.to_owned(),
            repairs: Some(PathRepairs {
                hidden: vec![deck.clone()],
                places: vec![over_hidden.clone()],
                builds,
                world: vec![cut.clone()],
                ..PathRepairs::default()
            }),
            ..mallet_core::Patch::default()
        };
        mallet_engine::create_patch(&patch, &manager).unwrap()
    };
    let kinds = |created: &mallet_engine::CreatedPatch| {
        let mut kinds: Vec<RepairKind> = created
            .repair_proofs
            .iter()
            .map(|proof| proof.kind)
            .collect();
        kinds.sort_by_key(|kind| format!("{kind:?}"));
        kinds
    };

    // With the region laid anew the cut is made in the region's version.
    let relay = PathBuild {
        objects: vec![deck.clone()],
        ..relay_of(Vec::new(), Vec::new())
    };
    let both = written("Waited", vec![relay]);
    assert_eq!(
        kinds(&both),
        [RepairKind::Relay, RepairKind::World],
        "{:?}",
        both.repair_proofs
    );
    assert!(
        both.repair_proofs
            .iter()
            .all(mallet_core::repair_proof::RepairProof::proven),
        "{:?}",
        both.repair_proofs
    );
    let files = unzip(&fs::read(&both.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Waited - Mod Mallet Paths.esp"))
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
    let record = read
        .records
        .iter()
        .find(|record| &record.signature == b"NAVM" && record.form_id == 0x210)
        .unwrap();
    let mesh = NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap();
    let before = ground_with_buried();
    for cut in &mesh.triangles[before.triangles.len() - 2..before.triangles.len()] {
        assert_eq!(cut.edges, [NONE; 3]);
    }

    // Without a region the mesh stays the other repair's: the cut is not
    // written (and the patch says so), it does not push the repair out.
    let alone = written("Alone", Vec::new());
    assert_eq!(kinds(&alone), [RepairKind::OverHidden]);
}
