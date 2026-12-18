//! A graft over a swimming stretch, end to end (2026-12-18): the game's
//! ground, a house mod that laid ground (shifted east, all of it flagged as
//! water) with a ramp and an upper floor beyond it, and a later mod that
//! changed the ground itself. The patch's plugin carries the later mod's
//! mesh with the house's ramp and floor and the triangles that fill the gap
//! between the two borders; read back, those that lie over the swimming
//! ground are water, those on the ramp and the floor are not.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::Path;

use mallet_core::paths_between::{PathFix, PathFixChoice, PathLocation};
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::fixture::{self, RecordSpec};
use mallet_formats_bethesda::navmesh_write::{
    DoorTriangle, EdgeLink, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin;

const MESH: &str = "skyrim.esm:000210";

/// Where the cell Tamriel 5,3 begins.
const ORIGIN: [f32; 2] = [20_480.0, 12_288.0];

/// A mesh being made: corners relative to the cell's corner, triangles.
#[derive(Clone, Default)]
struct Plan {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<([u16; 3], u16)>,
    doors: Vec<(u16, u32)>,
}

impl Plan {
    /// Squares of 100 units, two triangles each, along x from `start`.
    fn strip(&mut self, start: f32, count: u16, z: f32, flags: u16) {
        let first = u16::try_from(self.vertices.len()).unwrap();
        for i in 0..=count {
            self.vertices.push([start + f32::from(i) * 100.0, 0.0, z]);
            self.vertices.push([start + f32::from(i) * 100.0, 100.0, z]);
        }
        for i in 0..count {
            let a = first + i * 2;
            self.triangles.push(([a, a + 2, a + 3], flags));
            self.triangles.push(([a, a + 3, a + 1], flags));
        }
    }

    fn data(&self) -> NavmeshData {
        let triangles: Vec<Triangle> = self
            .triangles
            .iter()
            .enumerate()
            .map(|(number, (corners, flag))| {
                let mut edges = [NONE; 3];
                for (edge, slot) in edges.iter_mut().enumerate() {
                    let side = [corners[edge], corners[(edge + 1) % 3]];
                    *slot = self
                        .triangles
                        .iter()
                        .enumerate()
                        .find(|(other, (theirs, _))| {
                            *other != number
                                && (0..3).any(|e| {
                                    let there = [theirs[e], theirs[(e + 1) % 3]];
                                    there == [side[1], side[0]] || there == side
                                })
                        })
                        .map_or(NONE, |(other, _)| u16::try_from(other).unwrap());
                }
                // The first triangle leads on into a mesh of the cell beside, which
                // is not read.
                let mut flag = *flag;
                if number == 0 {
                    edges[0] = 0;
                    flag |= 0b001;
                }
                Triangle {
                    vertices: *corners,
                    edges,
                    flags: flags::FOUND | flag,
                    cover: 0,
                }
            })
            .collect();
        let vertices: Vec<[f32; 3]> = self
            .vertices
            .iter()
            .map(|v| [v[0] + ORIGIN[0], v[1] + ORIGIN[1], v[2]])
            .collect();
        let max = vertices.iter().fold([f32::MIN; 3], |m, v| {
            [m[0].max(v[0]), m[1].max(v[1]), m[2].max(v[2])]
        });
        let min = vertices.iter().fold([f32::MAX; 3], |m, v| {
            [m[0].min(v[0]), m[1].min(v[1]), m[2].min(v[2])]
        });
        NavmeshData {
            version: SKYRIM_VERSION,
            checksum: 0,
            worldspace: 0x0000_003C,
            parent: u32::from_le_bytes([3, 0, 5, 0]),
            vertices,
            triangles,
            edge_links: vec![EdgeLink {
                kind: 0,
                navmesh: 0x0000_0AAA,
                triangle: 5,
            }],
            doors: self
                .doors
                .iter()
                .map(|(triangle, door)| DoorTriangle {
                    triangle: *triangle,
                    kind: 0x1234_5678,
                    door: *door,
                })
                .collect(),
            cover_triangles: Vec::new(),
            grid: Grid {
                size: 1,
                square: [max[0] - min[0], max[1] - min[1]],
                min,
                max,
                cells: vec![(0..u16::try_from(self.triangles.len()).unwrap()).collect()],
            },
            rest: Vec::new(),
        }
    }
}

/// The game's ground: four squares.
fn game() -> Plan {
    let mut plan = Plan::default();
    plan.strip(0.0, 4, 0.0, 0);
    plan
}

/// The later mod's: the ground with its east square in three triangles.
fn winner() -> Plan {
    let mut plan = Plan::default();
    plan.strip(0.0, 4, 0.0, 0);
    plan.triangles.truncate(6);
    plan.vertices.push([400.0, 50.0, 0.0]);
    plan.triangles.push(([6, 8, 10], 0));
    plan.triangles.push(([6, 10, 7], 0));
    plan.triangles.push(([7, 10, 9], 0));
    plan
}

/// The house's: the ground 60 units further east, all of it swimming, a
/// ramp up from its east edge and an upper floor with a door.
fn house(water: u16) -> Plan {
    let mut plan = Plan::default();
    plan.strip(60.0, 4, 0.0, 0);
    // Its eastern squares swim; the western ones are dry land.
    for (_, flags) in plan.triangles.iter_mut().skip(4) {
        *flags = water;
    }
    let base = u16::try_from(plan.vertices.len()).unwrap();
    plan.vertices.push([600.0, 0.0, 300.0]);
    plan.vertices.push([600.0, 100.0, 300.0]);
    plan.triangles.push(([8, base, base + 1], 0));
    plan.triangles.push(([8, base + 1, 9], 0));
    let top = base + 2;
    plan.vertices.push([700.0, 0.0, 300.0]);
    plan.vertices.push([700.0, 100.0, 300.0]);
    plan.vertices.push([800.0, 0.0, 300.0]);
    plan.vertices.push([800.0, 100.0, 300.0]);
    plan.triangles.push(([base, top, top + 1], 0));
    plan.triangles.push(([base, top + 1, base + 1], 0));
    plan.triangles.push(([top, top + 2, top + 3], 0));
    plan.triangles.push(([top, top + 3, top + 1], flags::DOOR));
    plan.doors.push((13, 0x0100_0800));
    plan
}

fn setup(root: &Path, water: u16) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = || RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = || RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(5, 3));
    let mesh = |plan: &Plan| {
        RecordSpec::new(*b"NAVM", 0x210)
            .with(*b"NVNM", plan.data().write().unwrap())
            .compressed()
    };
    let in_cell = |placed: Vec<RecordSpec>| fixture::worldspace(&world(), &[(cell(), placed)]);
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(&[], 1, &[in_cell(vec![mesh(&game())])]),
    )
    .unwrap();
    let mut xtel = 0x0100_0801u32.to_le_bytes().to_vec();
    xtel.extend([0; 28]);
    let door = fixture::reference(
        0x0100_0800,
        0x0100_0900,
        [ORIGIN[0] + 750.0, ORIGIN[1] + 60.0, 300.0],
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
                in_cell(vec![mesh(&house(water)), door]),
            ],
        ),
    )
    .unwrap();
    fs::write(
        data.join("Copy.esp"),
        fixture::plugin_with_raw_groups(&["Skyrim.esm"], 0, &[in_cell(vec![mesh(&winner())])]),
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

/// The graft written and read back: the mesh the patch's plugin carries, and
/// the number of triangles the later mod's version has.
fn written(water: u16) -> (NavmeshData, usize) {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), water);
    let check = mallet_engine::path_fix(&options, MESH, &location()).unwrap();
    assert!(
        matches!(check.fix, PathFix::Graft { .. }),
        "{:?}",
        check.fix
    );
    let patch = mallet_core::Patch {
        name: "Water Graft".to_owned(),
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
        .find(|(name, _)| name.ends_with("Water Graft - Mod Mallet Paths.esp"))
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
    (
        NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap(),
        winner().triangles.len(),
    )
}

/// The height of a triangle's middle.
fn height(mesh: &NavmeshData, triangle: &Triangle) -> f32 {
    let sum: f32 = triangle
        .vertices
        .iter()
        .map(|corner| mesh.vertices[usize::from(*corner)][2])
        .sum();
    sum / 3.0
}

#[test]
fn what_a_graft_lays_over_swimming_ground_is_written_as_water() {
    let (mesh, own) = written(flags::WATER);
    let new: Vec<&Triangle> = mesh.triangles.iter().skip(own).collect();
    assert!(new.len() >= 3, "{} new triangles", new.len());
    // What lies on the ground the house flagged is water, what lies on its
    // ramp and floor is not.
    let low: Vec<&&Triangle> = new.iter().filter(|t| height(&mesh, t) < 1.0).collect();
    let high: Vec<&&Triangle> = new.iter().filter(|t| height(&mesh, t) > 100.0).collect();
    assert!(!low.is_empty() && !high.is_empty(), "{low:?} {high:?}");
    assert!(
        low.iter().all(|t| t.flags & flags::WATER != 0),
        "gap triangles: {low:?}"
    );
    assert!(
        high.iter().all(|t| t.flags & flags::WATER == 0),
        "floor triangles: {high:?}"
    );
    // The later mod's own triangles stay as they were.
    assert!(
        mesh.triangles
            .iter()
            .take(own)
            .all(|t| t.flags & flags::WATER == 0)
    );
}

#[test]
fn without_swimming_ground_nothing_it_lays_is_water() {
    let (mesh, own) = written(0);
    assert!(mesh.triangles.len() > own);
    assert!(mesh.triangles.iter().all(|t| t.flags & flags::WATER == 0));
}

#[test]
fn a_door_reached_only_through_swimming_ground_is_marked_so() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), flags::WATER);
    let check = mallet_engine::path_fix(&options, MESH, &location()).unwrap();
    assert_eq!(check.doors.len(), 1);
    // Characters swim to the door, which counts as reached ...
    assert!(check.doors[0].through);
    // ... and the check says it is by swimming.
    assert!(check.doors[0].swimming);
}

#[test]
fn a_door_reached_on_dry_ground_is_not_marked() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path(), 0);
    let check = mallet_engine::path_fix(&options, MESH, &location()).unwrap();
    assert_eq!(check.doors.len(), 1);
    assert!(check.doors[0].through);
    assert!(!check.doors[0].swimming);
}
