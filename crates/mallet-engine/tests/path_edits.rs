//! Tests of the edits of the paths by hand (ADR 0098) end to end, on a
//! made-up setup: the game's two meshes of Tamriel 5,3, 400 units apart,
//! the western one leading on into the cell beside, the eastern one with a
//! door nobody reaches; and a house mod's door between them.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::Path;

use mallet_core::ObjectRef;
use mallet_core::path_edits::{ConnectTo, PathEdge, PathEdit, PathEditRefusal, PathTool};
use mallet_core::paths_between::PathLocation;
use mallet_core::reach::ReachOutcome;
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    EdgeLink, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin;

/// A square of two triangles from `x` to `x + 200` and 12,288 to 12,488 on
/// the ground of Tamriel 5,3, sharing their diagonal.
fn square(x: f32) -> NavmeshData {
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, 5, 0]),
        vertices: vec![
            [x, 12_288.0, 0.0],
            [x + 200.0, 12_288.0, 0.0],
            [x + 200.0, 12_488.0, 0.0],
            [x, 12_488.0, 0.0],
        ],
        triangles: vec![
            Triangle {
                vertices: [0, 1, 2],
                edges: [NONE, NONE, 1],
                flags: flags::FOUND,
                cover: 0,
            },
            Triangle {
                vertices: [0, 2, 3],
                edges: [0, NONE, NONE],
                flags: flags::FOUND,
                cover: 0,
            },
        ],
        edge_links: Vec::new(),
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size: 1,
            square: [200.0, 200.0],
            min: [x, 12_288.0, 0.0],
            max: [x + 200.0, 12_488.0, 0.0],
            cells: vec![vec![0, 1]],
        },
        rest: Vec::new(),
    }
}

/// The western mesh: its southern edge leads into a mesh of the cell
/// beside, which is not read.
fn west() -> NavmeshData {
    let mut mesh = square(20_480.0);
    mesh.triangles[0].edges[0] = 0;
    mesh.triangles[0].flags |= 0b001;
    mesh.edge_links.push(EdgeLink {
        kind: 0,
        navmesh: 0x0000_0AAA,
        triangle: 5,
    });
    mesh
}

/// The eastern mesh, around the game's door, which no triangle connects.
fn east() -> NavmeshData {
    square(21_080.0)
}

/// A door placed at `position`, leading to `other` where given, which is
/// not read.
fn door(form_id: u32, base: u32, position: [f32; 3], other: Option<u32>) -> RecordSpec {
    let placed = fixture::reference(form_id, base, position, [0.0; 3], None);
    match other {
        Some(other) => {
            let mut xtel = other.to_le_bytes().to_vec();
            xtel.extend([0; 28]);
            placed.with(*b"XTEL", xtel)
        }
        None => placed,
    }
}

fn setup(root: &Path) -> mallet_engine::ScanOptions {
    setup_with_water(root, None)
}

/// As [`setup`], the cell with a water surface at `water` units, if given.
fn setup_with_water(root: &Path, water: Option<f32>) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || {
        let spec = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
        match water {
            Some(height) => spec
                .with(*b"DATA", vec![0x02, 0])
                .with(*b"XCLW", height.to_le_bytes().to_vec()),
            None => spec,
        }
    };
    let mesh = |form_id: u32, data: &NavmeshData| {
        RecordSpec::new(*b"NAVM", form_id)
            .with(*b"NVNM", data.write().unwrap())
            .compressed()
    };
    let in_cell = |placed: Vec<RecordSpec>| fixture::worldspace(&world(), &[(cell(), placed)]);
    let mut placed = vec![
        mesh(0x210, &west()),
        mesh(0x220, &east()),
        door(0x300, 0x310, [21_180.0, 12_330.0, 0.0], None),
    ];
    if water.is_some() {
        // Flat ground, which is where the cell's water is read.
        let mut heights = 0f32.to_le_bytes().to_vec();
        heights.extend(vec![0u8; 33 * 33 + 3]);
        placed.push(RecordSpec::new(*b"LAND", 0x300 + 1).with(*b"VHGT", heights));
    }
    let game_door = RecordSpec::new(*b"DOOR", 0x310).with(*b"EDID", fixture::zstring("GameDoor"));
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"DOOR", 0, &fixture::record(&game_door)),
                in_cell(placed),
            ],
        ),
    )
    .unwrap();
    let house_door =
        RecordSpec::new(*b"DOOR", 0x0100_0900).with(*b"EDID", fixture::zstring("HouseDoor"));
    fs::write(
        data.join("House.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                fixture::group(*b"DOOR", 0, &fixture::record(&house_door)),
                in_cell(vec![door(
                    0x0100_0800,
                    0x0100_0900,
                    [20_800.0, 12_350.0, 0.0],
                    Some(0x0100_0801),
                )]),
            ],
        ),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "*House.esp\n").unwrap();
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

fn edge(navmesh: &str, triangle: u32, edge: u8) -> PathEdge {
    PathEdge {
        navmesh: navmesh.to_owned(),
        triangle,
        edge,
        corners: None,
    }
}

fn connect() -> PathEdit {
    PathEdit {
        id: "connect".to_owned(),
        order: 1,
        location: location(),
        tool: PathTool::Connect {
            from: edge("skyrim.esm:000210", 0, 1),
            to: ConnectTo::Edge {
                edge: edge("skyrim.esm:000220", 1, 2),
            },
        },
    }
}

fn attach() -> PathEdit {
    PathEdit {
        id: "door".to_owned(),
        order: 2,
        location: location(),
        tool: PathTool::AttachDoor {
            door: ObjectRef {
                plugin: "House.esp".to_owned(),
                local_id: 0x800,
            },
            triangle: None,
        },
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
fn connecting_two_paths_brings_a_door_back_within_reach() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());

    // Neither door is on the paths yet.
    let doors = mallet_engine::path_doors(&options, &location()).unwrap();
    assert_eq!(doors.doors.len(), 2);
    assert!(doors.doors.iter().all(|door| !door.connected));

    let check = mallet_engine::path_edit(&options, &connect(), &[]).unwrap();
    assert_eq!(check.refused, None);
    // Two pieces of two triangles across the 400 units between them.
    assert_eq!(check.added.len(), 4);
    assert_eq!(
        check.navmeshes,
        vec![
            "skyrim.esm:000210".to_owned(),
            "skyrim.esm:000220".to_owned()
        ]
    );
    // The game's door on the eastern mesh was cut off and is reached now.
    let game_door = ObjectRef {
        plugin: "skyrim.esm".to_owned(),
        local_id: 0x300,
    };
    assert_eq!(check.lost, Vec::new());
    assert!(
        check
            .gained
            .iter()
            .any(|change| change.destination.object == game_door
                && change.outcome == ReachOutcome::CutOff
                && change.after.is_some()),
        "{:?}",
        check.gained
    );
    // The edit as stored names its edges by their corners too.
    let PathTool::Connect { from, .. } = &check.edit.tool else {
        panic!("not a connection");
    };
    assert_eq!(
        from.corners,
        Some([[20_680, 12_288, 0], [20_680, 12_488, 0]])
    );

    // After it, the house's door is attached to the strip.
    let door =
        mallet_engine::path_edit(&options, &attach(), std::slice::from_ref(&check.edit)).unwrap();
    assert_eq!(door.refused, None);
    assert_eq!(door.door_triangles.len(), 1);
    assert_eq!(door.doors.len(), 1);
    assert!(!door.doors[0].before);
    assert!(door.doors[0].after);
    // It stands on the strip, the nearest path once the strip is laid;
    // without the strip, the western square is nearest.
    assert!(
        door.door_triangles[0]
            .iter()
            .all(|corner| corner[0] >= 20_680)
    );
    let alone = mallet_engine::path_edit(&options, &attach(), &[]).unwrap();
    assert!(
        alone.door_triangles[0]
            .iter()
            .all(|corner| corner[0] <= 20_680)
    );
}

#[test]
fn edits_are_written_into_the_plugin_of_paths_and_read_back() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let connect = mallet_engine::path_edit(&options, &connect(), &[])
        .unwrap()
        .edit;
    let attach = mallet_engine::path_edit(&options, &attach(), std::slice::from_ref(&connect))
        .unwrap()
        .edit;

    let patch = mallet_core::Patch {
        name: "Edits Test".to_owned(),
        repairs: Some(PathRepairs {
            edits: vec![attach, connect],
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
    assert_eq!(created.edited, 2);
    // Each edit is read back and proved as planned.
    let edits: Vec<_> = created
        .repair_proofs
        .iter()
        .filter(|proof| proof.kind == mallet_core::repair_proof::RepairKind::Edit)
        .collect();
    assert_eq!(edits.len(), 2);
    assert!(edits.iter().all(|proof| proof.proven()), "{edits:?}");
    let files = unzip(&fs::read(&created.path).unwrap());
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Edits Test - Mod Mallet Paths.esp"))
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
    // The house's door is named, so its plugin is a master.
    assert_eq!(
        read.header.masters,
        vec!["Skyrim.esm".to_owned(), "House.esp".to_owned()]
    );
    let mesh = |form_id: u32| {
        let record = read
            .records
            .iter()
            .find(|record| &record.signature == b"NAVM" && record.form_id == form_id)
            .unwrap();
        NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap()
    };
    let (west_written, east_written) = (mesh(0x210), mesh(0x220));

    // The western mesh carries the strip after its own two triangles, its
    // eastern edge leads onto it, and the strip's last piece links east.
    assert_eq!(west_written.triangles.len(), 6);
    assert_eq!(west_written.triangles[..2].len(), west().triangles.len());
    assert_eq!(west_written.triangles[0].edges[1], 2);
    assert_eq!(west_written.edge_links[0], west().edge_links[0]);
    let to_east: Vec<&EdgeLink> = west_written
        .edge_links
        .iter()
        .filter(|link| link.navmesh == 0x0000_0220)
        .collect();
    assert_eq!(to_east.len(), 1);
    // Every new triangle is in the search grid.
    let listed: Vec<u16> = west_written.grid.cells.iter().flatten().copied().collect();
    assert!((2..6).all(|triangle| listed.contains(&triangle)));

    // The eastern mesh links back to the strip.
    assert_eq!(east_written.triangles.len(), 2);
    assert_eq!(east_written.triangles[1].flags & 0b100, 0b100);
    let back = &east_written.edge_links[usize::from(east_written.triangles[1].edges[2])];
    assert_eq!(back.navmesh, 0x0000_0210);
    assert!((2..6).contains(&back.triangle));
    assert_ne!(
        west_written.triangles[usize::from(back.triangle)].flags & 0b111,
        0
    );

    // The house's door is attached to a triangle of the strip, flagged as a
    // door, with the number the game writes before every door.
    assert_eq!(west_written.doors.len(), 1);
    let entry = west_written.doors[0];
    assert!(entry.triangle >= 2);
    assert_eq!(entry.door, 0x0100_0800);
    assert_eq!(entry.kind, 0xE48B_73F3);
    assert_ne!(
        west_written.triangles[usize::from(entry.triangle)].flags & flags::DOOR,
        0
    );
}

#[test]
fn an_edit_whose_triangles_are_gone_is_refused_when_written() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let mut stale = connect();
    // Stored when the eastern edge had other corners.
    if let PathTool::Connect {
        to: ConnectTo::Edge { edge },
        ..
    } = &mut stale.tool
    {
        edge.corners = Some([[1, 2, 3], [4, 5, 6]]);
    }
    let check = mallet_engine::path_edit(&options, &stale, &[]).unwrap();
    assert!(matches!(
        check.refused,
        Some(PathEditRefusal::NotFound { .. })
    ));
    // Written with a good edit, the stale one is left out and the good one
    // kept.
    let attach = mallet_engine::path_edit(&options, &attach(), &[])
        .unwrap()
        .edit;
    let patch = mallet_core::Patch {
        name: "Stale Test".to_owned(),
        repairs: Some(PathRepairs {
            edits: vec![stale.clone(), attach],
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
    assert_eq!(created.edited, 1);
    // Alone, it writes nothing.
    let alone = mallet_core::Patch {
        repairs: Some(PathRepairs {
            edits: vec![stale],
            ..PathRepairs::default()
        }),
        ..patch
    };
    assert!(matches!(
        mallet_engine::create_patch(&alone, &manager),
        Err(mallet_engine::EngineError::NothingToHide)
    ));
}

/// The new triangles of the strip a hand edit lays between the two meshes,
/// as written into the plugin of paths: `(flags of the strip)` for the
/// triangles after the first two of the western mesh.
fn written_strip_flags(water: Option<f32>) -> Vec<u16> {
    let root = tempfile::tempdir().unwrap();
    let options = setup_with_water(root.path(), water);
    let connect = mallet_engine::path_edit(&options, &connect(), &[])
        .unwrap()
        .edit;
    let patch = mallet_core::Patch {
        name: "Water Test".to_owned(),
        repairs: Some(PathRepairs {
            edits: vec![connect],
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
    let (_, bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with("Water Test - Mod Mallet Paths.esp"))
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
    written
        .triangles
        .iter()
        .skip(west().triangles.len())
        .map(|triangle| triangle.flags)
        .collect()
}

#[test]
fn triangles_laid_by_hand_under_the_water_surface_are_water() {
    let wet = written_strip_flags(Some(100.0));
    assert_eq!(wet.len(), 4);
    assert!(wet.iter().all(|flags| flags & flags::WATER != 0), "{wet:?}");
    let dry = written_strip_flags(None);
    assert_eq!(dry.len(), 4);
    assert!(dry.iter().all(|flags| flags & flags::WATER == 0), "{dry:?}");
}
