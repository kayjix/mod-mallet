//! Tests of "Mallet your world", first milestone, end to end on a made-up
//! setup: who placed what and whose paths serve it, the class of an override,
//! the graft of a preventive override with its obstacle check, the
//! dissolving of buried triangles, and the proof on the plugin as written.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::assert_is_empty)]

use std::fs;
use std::path::Path;

use mallet_core::paths_between::{PathFix, PathLocation};
use mallet_core::paths_world::{OverrideClass, PlaceCase, WorldChoice, WorldStep};
use mallet_core::repair_proof::RepairKind;
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    DoorTriangle, EdgeLink, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin;

/// The mesh, as the window names it.
const MESH: &str = "skyrim.esm:000210";

/// The game's mesh of Tamriel 5,3 at height `z`: a square of two triangles,
/// the first leading onto a mesh of the cell beside, which is not read.
fn game_mesh(z: f32) -> NavmeshData {
    NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace: 0x0000_003C,
        parent: u32::from_le_bytes([3, 0, 5, 0]),
        vertices: vec![
            [20_480.0, 12_288.0, z],
            [20_580.0, 12_288.0, z],
            [20_580.0, 12_388.0, z],
            [20_480.0, 12_388.0, z],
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
            min: [20_480.0, 12_288.0, z],
            max: [20_580.0, 12_388.0, z],
            cells: vec![vec![0, 1]],
        },
        rest: Vec::new(),
    }
}

/// The stables' version: a triangle north of the square, on which
/// characters step through its door (`House.esp` 0x800).
fn house_mesh() -> NavmeshData {
    let mut mesh = game_mesh(0.0);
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

/// The later mod's version: the game's square with one corner moved, and,
/// where it has paths of its own, a triangle west of the square with a door
/// of its own (`Copy.esp` 0xA00).
fn copy_mesh(own: bool) -> NavmeshData {
    let mut mesh = game_mesh(0.0);
    mesh.vertices[1][0] = 20_600.0;
    if own {
        mesh.vertices.push([20_430.0, 12_338.0, 0.0]);
        mesh.triangles[1].edges[2] = 2;
        mesh.triangles.push(Triangle {
            vertices: [3, 0, 4],
            edges: [1, NONE, NONE],
            flags: flags::FOUND | flags::DOOR,
            cover: 0,
        });
        mesh.doors.push(DoorTriangle {
            triangle: 2,
            kind: 0x1234_5678,
            door: 0x0100_0A00,
        });
        mesh.grid.min[0] = 20_430.0;
        mesh.grid.cells = vec![vec![0, 1, 2]];
    }
    mesh
}

/// What the made-up setup holds.
struct Setup {
    /// The height of the game's paths.
    game_z: f32,
    /// Whether the game has flat land at height 0.
    land: bool,
    /// Whether the stables mod is there.
    house: bool,
    /// The later mod: nothing, a copy that only moves a corner, or one with
    /// paths and a door of its own.
    copy: Option<bool>,
}

/// Writes the setup into `root`.
fn setup(root: &Path, spec: &Setup) -> mallet_engine::ScanOptions {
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
    let mut game = vec![mesh(&game_mesh(spec.game_z))];
    if spec.land {
        // A starting height of 0 and 33 by 33 steps of 0, with the three
        // bytes the field ends on.
        let mut heights = 0f32.to_le_bytes().to_vec();
        heights.extend(vec![0u8; 33 * 33 + 3]);
        game.push(RecordSpec::new(*b"LAND", 0x300).with(*b"VHGT", heights));
    }
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(&[], 1, &[in_cell(game)]),
    )
    .unwrap();
    let door_at = |at: [f32; 3], form: u32, base: u32, to: u32| {
        let mut xtel = to.to_le_bytes().to_vec();
        xtel.extend([0; 28]);
        fixture::reference(form, base, at, [0.0; 3], None).with(*b"XTEL", xtel)
    };
    let door_base = |base: u32| {
        fixture::group(
            *b"DOOR",
            0,
            &fixture::record(
                &RecordSpec::new(*b"DOOR", base).with(*b"EDID", fixture::zstring("TestDoor")),
            ),
        )
    };
    let mut plugins = Vec::new();
    if spec.house {
        fs::write(
            data.join("House.esp"),
            fixture::plugin_with_raw_groups(
                &["Skyrim.esm"],
                0,
                &[
                    door_base(0x0100_0900),
                    in_cell(vec![
                        mesh(&house_mesh()),
                        door_at(
                            [20_530.0, 12_420.0, 0.0],
                            0x0100_0800,
                            0x0100_0900,
                            0x0100_0801,
                        ),
                    ]),
                ],
            ),
        )
        .unwrap();
        plugins.push("*House.esp");
    }
    if let Some(own) = spec.copy {
        let mut placed = vec![mesh(&copy_mesh(own))];
        let mut groups = Vec::new();
        if own {
            placed.push(door_at(
                [20_445.0, 12_350.0, 0.0],
                0x0100_0A00,
                0x0100_0B00,
                0x0100_0A01,
            ));
            groups.push(door_base(0x0100_0B00));
        }
        groups.push(in_cell(placed));
        fs::write(
            data.join("Copy.esp"),
            fixture::plugin_with_raw_groups(&["Skyrim.esm"], 0, &groups),
        )
        .unwrap();
        plugins.push("*Copy.esp");
    }
    fs::write(local_dir.join("plugins.txt"), plugins.join("\n") + "\n").unwrap();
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

/// Writes a patch with `choice` and returns what it made.
fn write_patch(
    root: &Path,
    options: &mallet_engine::ScanOptions,
    choice: WorldChoice,
) -> Result<(mallet_engine::CreatedPatch, Option<NavmeshData>), mallet_engine::EngineError> {
    let patch = mallet_core::Patch {
        name: "World Test".to_owned(),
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
        .find(|(name, _)| name.ends_with("World Test - Mod Mallet Paths.esp"))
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
fn a_preventive_override_is_told_and_the_paths_it_overrode_are_grafted_and_proved() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(
        root.path(),
        &Setup {
            game_z: 0.0,
            land: true,
            house: true,
            copy: Some(false),
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    // The later mod only moved a corner; the stables' door is served by the
    // stables' version alone.
    assert_eq!(check.provenance.case, PlaceCase::BetweenMods);
    let [mesh] = check.provenance.meshes.as_slice() else {
        panic!("{:?}", check.provenance);
    };
    assert_eq!(mesh.winner, "Copy.esp");
    assert_eq!(mesh.class, Some(OverrideClass::Preventive));
    assert!(mesh.winner_serves.is_empty());
    let [loser] = mesh.losers.as_slice() else {
        panic!("{mesh:?}");
    };
    assert_eq!(loser.plugin, "House.esp");
    assert_eq!(loser.serves.len(), 1);
    assert_eq!(loser.serves[0].placed_by, "house.esp");
    assert_eq!(loser.serves[0].moved_by, "house.esp");
    // One placer in the place.
    assert_eq!(check.provenance.placed.len(), 1);
    assert_eq!(check.provenance.placed[0].plugin, "house.esp");
    // Nothing is buried: the paths lie on the land.
    assert!(check.buried.iter().all(|count| count.buried == 0));
    // The graft is offered, with the door and what it reaches again.
    let [graft] = check.grafts.as_slice() else {
        panic!("{:?}", check.grafts);
    };
    assert!(matches!(
        &graft.fix,
        PathFix::Graft { loser, triangles: 1, restored: 1, .. } if loser == "House.esp"
    ));
    let choice = check.choice.clone().unwrap();
    assert_eq!(choice.steps.len(), 1);
    assert!(matches!(&choice.steps[0], WorldStep::Graft { loser, .. } if loser == "House.esp"));

    // Chosen and written: the later mod's mesh with the stables' triangle
    // after its own, read back as planned, nothing lost.
    let (created, written) = write_patch(root.path(), &options, choice.clone()).unwrap();
    assert_eq!(created.repaired, 1);
    let written = written.unwrap();
    assert_eq!(written.triangles.len(), 3);
    assert_eq!(written.doors.len(), 1);
    let [proof] = created.repair_proofs.as_slice() else {
        panic!("{:?}", created.repair_proofs);
    };
    assert_eq!(proof.kind, RepairKind::World);
    assert_eq!(proof.key, "tamriel|5,3");
    assert!(proof.proven(), "{proof:?}");
    assert!(proof.reach_kept(), "{proof:?}");

    // The same choice made for a place that reads otherwise is refused.
    let mut old = choice;
    old.fingerprint = "0000000000000000".to_owned();
    let refused = write_patch(root.path(), &options, old);
    assert!(matches!(
        refused,
        Err(mallet_engine::EngineError::NothingToHide)
    ));
}

#[test]
fn an_override_with_paths_of_its_own_is_not_grafted() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(
        root.path(),
        &Setup {
            game_z: 0.0,
            land: true,
            house: true,
            copy: Some(true),
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    let [mesh] = check.provenance.meshes.as_slice() else {
        panic!("{:?}", check.provenance);
    };
    // Both sides serve a door of their own.
    assert_eq!(mesh.class, Some(OverrideClass::Mixed));
    assert_eq!(mesh.winner_serves.len(), 1);
    assert_eq!(mesh.winner_serves[0].placed_by, "copy.esp");
    assert_eq!(mesh.losers[0].serves.len(), 1);
    assert_eq!(check.provenance.placed.len(), 2);
    // Nothing is grafted, and nothing else is to be done; the refusal is
    // told, so that the module lists the place with its reason.
    let [graft] = check.grafts.as_slice() else {
        panic!("{:?}", check.grafts);
    };
    assert_eq!(graft.class, OverrideClass::Mixed);
    assert_eq!(
        graft.fix,
        mallet_core::paths_between::PathFix::Refused {
            reason: mallet_core::paths_between::PathFixRefusal::OverrideChangesPaths
        }
    );
    assert!(check.choice.is_none());
}

#[test]
fn a_mesh_nobody_overrode_has_no_class() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(
        root.path(),
        &Setup {
            game_z: 0.0,
            land: true,
            house: true,
            copy: None,
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    // The stables' version is the one the game uses: no override.
    assert_eq!(check.provenance.case, PlaceCase::Neither);
    assert_eq!(check.provenance.meshes.len(), 1);
    assert_eq!(check.provenance.meshes[0].class, None);
    assert!(check.choice.is_none());
}

#[test]
fn buried_triangles_are_dissolved_keep_their_numbers_and_read_back() {
    let root = tempfile::tempdir().unwrap();
    // The game's paths lie 300 units under the land; the first triangle
    // leads onto another mesh and is kept, the second may go.
    let options = setup(
        root.path(),
        &Setup {
            game_z: -1_000.0,
            land: true,
            house: false,
            copy: None,
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    let [count] = check.buried.as_slice() else {
        panic!("{:?}", check.buried);
    };
    assert_eq!(count.navmesh, MESH);
    assert_eq!(count.triangles, 2);
    assert_eq!(count.buried, 2);
    assert_eq!(count.protected, 1);
    assert_eq!(count.dissolved, 1);
    let choice = check.choice.clone().unwrap();
    assert_eq!(choice.steps, vec![WorldStep::Dissolve]);

    let (created, written) = write_patch(root.path(), &options, choice).unwrap();
    assert_eq!(created.repaired, 1);
    let written = written.unwrap();
    // Both triangles keep their numbers; nothing leads onto or away from
    // the dissolved one.
    assert_eq!(written.triangles.len(), 2);
    assert_eq!(written.triangles[1].edges, [NONE, NONE, NONE]);
    assert!(!written.triangles[0].edges.contains(&1));
    let [proof] = created.repair_proofs.as_slice() else {
        panic!("{:?}", created.repair_proofs);
    };
    assert_eq!(proof.kind, RepairKind::World);
    assert!(proof.reach_kept(), "{proof:?}");
}

#[test]
fn paths_that_hang_a_little_in_the_land_are_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(
        root.path(),
        &Setup {
            game_z: -40.0,
            land: true,
            house: false,
            copy: None,
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert!(check.buried.iter().all(|count| count.buried == 0));
    assert!(check.choice.is_none());
    // A place without land is not judged.
    let root = tempfile::tempdir().unwrap();
    let options = setup(
        root.path(),
        &Setup {
            game_z: -1_000.0,
            land: false,
            house: false,
            copy: None,
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert!(check.buried.iter().all(|count| count.dissolved == 0));
    assert!(check.choice.is_none());
}

#[test]
fn the_fingerprint_follows_the_paths_not_the_order() {
    let root = tempfile::tempdir().unwrap();
    let spec = Setup {
        game_z: 0.0,
        land: true,
        house: true,
        copy: Some(false),
    };
    let options = setup(root.path(), &spec);
    let first = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    let again = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_eq!(first.fingerprint, again.fingerprint);
    // Another version of the mesh changes it.
    let other = tempfile::tempdir().unwrap();
    let options = setup(other.path(), &Setup { copy: None, ..spec });
    let changed = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert_ne!(first.fingerprint, changed.fingerprint);
}

#[test]
fn a_graft_into_an_override_that_is_not_preventive_is_refused_when_written() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(
        root.path(),
        &Setup {
            game_z: 0.0,
            land: true,
            house: true,
            copy: Some(true),
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    // A graft asked for by hand: the plugin of paths checks it again.
    let choice = WorldChoice {
        location: location(),
        fingerprint: check.fingerprint,
        steps: vec![WorldStep::Graft {
            navmesh: MESH.to_owned(),
            loser: "House.esp".to_owned(),
        }],
    };
    let made = write_patch(root.path(), &options, choice);
    // The override has a door of its own: it is not grafted into, however
    // the choice was made, and nothing is written.
    assert!(matches!(
        made,
        Err(mallet_engine::EngineError::NothingToHide)
    ));
}

/// What stands near the cut: a placed activator, a character's start or
/// a marker, as `Anchors.esp` places it at `at`.
#[derive(Clone, Copy)]
enum Placed {
    Activator,
    Character,
    Marker,
    SpawnMarker,
}

/// Adds `Anchors.esp` to a setup written by [`setup`]: one placed thing of
/// the kind `placed`, standing in the cell at `at`.
fn add_anchor(root: &Path, placed: Placed, at: [f32; 3]) {
    let data = root.join("Game").join("Data");
    let base = |signature: [u8; 4], model: Option<&str>| {
        let mut spec =
            RecordSpec::new(signature, 0x0100_0B00).with(*b"EDID", fixture::zstring("Thing"));
        if let Some(model) = model {
            spec = spec.with(*b"MODL", fixture::zstring(model));
        }
        fixture::group(signature, 0, &fixture::record(&spec))
    };
    let (group, mut reference) = match placed {
        Placed::Activator => (
            base(*b"ACTI", Some("Activators\\Lever.nif")),
            fixture::reference(0x0100_0C00, 0x0100_0B00, at, [0.0; 3], None),
        ),
        Placed::Character => (
            base(*b"STAT", None),
            fixture::reference(0x0100_0C00, 0x0100_0B00, at, [0.0; 3], None),
        ),
        Placed::Marker => (
            base(*b"STAT", Some("Markers\\XMarker.nif")),
            fixture::reference(0x0100_0C00, 0x0100_0B00, at, [0.0; 3], None),
        ),
        Placed::SpawnMarker => (
            base(*b"STAT", Some("Markers\\CreatureSpawnMarker.nif")),
            fixture::reference(0x0100_0C00, 0x0100_0B00, at, [0.0; 3], None),
        ),
    };
    if matches!(placed, Placed::Character) {
        reference.signature = *b"ACHR";
    }
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    fs::write(
        data.join("Anchors.esp"),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[
                group,
                fixture::worldspace(&world, &[(cell, vec![reference])]),
            ],
        ),
    )
    .unwrap();
    let local = root.join("Local").join("plugins.txt");
    let mut known = fs::read_to_string(&local).unwrap();
    known.push_str("*Anchors.esp\n");
    fs::write(local, known).unwrap();
}

fn buried_setup(root: &Path) -> mallet_engine::ScanOptions {
    setup(
        root,
        &Setup {
            game_z: -1_000.0,
            land: true,
            house: false,
            copy: None,
        },
    )
}

#[test]
fn nothing_is_cut_within_reach_of_an_activator_a_character_or_a_marker() {
    use mallet_core::paths_world::ProtectedReason;
    for (placed, reason) in [
        (Placed::Activator, ProtectedReason::Activator),
        (Placed::Character, ProtectedReason::NpcStart),
        (Placed::Marker, ProtectedReason::Marker),
        (Placed::SpawnMarker, ProtectedReason::Marker),
    ] {
        let root = tempfile::tempdir().unwrap();
        let options = buried_setup(root.path());
        // Without it the second triangle is cut (the test above).
        let bare = mallet_engine::world_check(&options, &location(), &[]).unwrap();
        assert_eq!(bare.buried[0].dissolved, 1);
        // On the land above the second triangle, which lies 300 under it:
        // the distance is 300 straight down, so put it a little closer.
        add_anchor(root.path(), placed, [20_513.0, 12_354.0, -850.0]);
        // The app forgets what it read when a plugin changes (the watcher, or
        // a scan); without this the reads of the first check would be used.
        mallet_engine::forget_setup_reads();
        let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
        let [count] = check.buried.as_slice() else {
            panic!("{:?}", check.buried);
        };
        assert_eq!(count.buried, 2);
        assert_eq!(count.protected, 2, "{reason:?} {:?}", count.protected_by);
        assert_eq!(count.dissolved, 0, "{reason:?}");
        assert!(check.choice.is_none());
        let told: Vec<_> = count
            .protected_by
            .iter()
            .map(|told| (told.reason, told.triangles))
            .collect();
        assert!(told.contains(&(reason, 1)), "{told:?}");
        assert!(told.contains(&(ProtectedReason::Link, 1)), "{told:?}");
        // Its place changes what the check says of the place.
        assert_ne!(check.fingerprint, bare.fingerprint);
    }
}

#[test]
fn a_thing_far_off_or_high_above_protects_nothing() {
    for at in [[20_513.0, 14_000.0, -850.0], [20_513.0, 12_354.0, 600.0]] {
        let root = tempfile::tempdir().unwrap();
        let options = buried_setup(root.path());
        add_anchor(root.path(), Placed::Activator, at);
        let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
        assert_eq!(check.buried[0].protected, 1, "{at:?}");
        assert_eq!(check.buried[0].dissolved, 1, "{at:?}");
    }
}

#[test]
fn a_dissolve_chosen_before_a_thing_was_placed_is_refused_as_changed() {
    let root = tempfile::tempdir().unwrap();
    let options = buried_setup(root.path());
    let before = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    let choice = before.choice.clone().unwrap();
    add_anchor(root.path(), Placed::Activator, [20_513.0, 12_354.0, -850.0]);
    mallet_engine::forget_setup_reads();
    let made = write_patch(root.path(), &options, choice);
    assert!(
        matches!(&made, Err(mallet_engine::EngineError::NothingToHide)),
        "an old choice must not cut what now has an activator near it, got {:?}",
        made.as_ref().err()
    );
}

#[test]
fn paths_the_game_itself_holds_in_the_air_are_never_offered_for_a_cut() {
    let root = tempfile::tempdir().unwrap();
    // The game's own paths lie 800 units over the land with nothing under
    // them: they hang in the air, and they are the game's.
    let options = setup(
        root.path(),
        &Setup {
            game_z: 800.0,
            land: true,
            house: false,
            copy: None,
        },
    );
    let check = mallet_engine::world_check(&options, &location(), &[]).unwrap();
    assert!(check.buried.iter().all(|count| count.floating == 0));
    assert!(check.buried.iter().all(|count| count.dissolved == 0));
    assert!(check.choice.is_none(), "{:?}", check.choice);
}
