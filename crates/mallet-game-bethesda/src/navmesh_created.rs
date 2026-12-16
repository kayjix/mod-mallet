//! The records of navigation meshes that no plugin has yet (ADR 0119):
//! meshes the generator made for cells that had none.
//!
//! A new mesh is a record of the patch's own plugin, with a form ID of its
//! own, in the temporary children of its cell (the cell is copied from the
//! version the game uses, as for a repaired mesh). Its `NVNM` field is made
//! from the mesh as the analyses have it: vertices, triangles, the links
//! onto the triangles of neighbouring meshes, the door triangles, and the
//! search grid. Nothing here writes a file.

use std::collections::BTreeSet;
use std::path::PathBuf;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::NavmeshShape;
use mallet_core::facts::objects::Place;
use mallet_formats_bethesda::navmesh_write::{
    DoorTriangle, Grid, NONE, NavmeshData, SKYRIM_VERSION, Triangle, flags,
};
use mallet_formats_bethesda::plugin::Subrecord;

use crate::cells::holds_near;
use crate::moves::{self, Found};
use crate::navmesh_records::{DOOR_KIND, NavmeshRecord, encode, form_id_in};

/// The record format version new meshes are written with: that of Skyrim
/// Special Edition's own meshes.
const FORM_VERSION: u16 = 44;

/// The squares of the search grid along each side.
const GRID_SIZE: u32 = 8;

/// One mesh the generator made, as the writer is given it.
#[derive(Debug, Clone, Copy)]
pub struct Created<'a> {
    /// The mesh: its form ID is that of the patch's own plugin, `shape.plugin`.
    pub shape: &'a NavmeshShape,
    /// The cell outside, by its column and row; `None` inside.
    pub grid: Option<(i32, i32)>,
    /// The triangles under water.
    pub water: &'a BTreeSet<u32>,
}

/// The records of the meshes `created`, for the plugin named `own`: each
/// in the cell the game uses at its place, as the plugins of `plugins` (the
/// active ones in load order, by name and file) have it. A mesh whose cell
/// cannot be found, or that does not fit the field's limits, is left out.
pub fn created_records(
    plugins: &[(String, PathBuf)],
    created: &[Created<'_>],
    own: &str,
) -> Vec<NavmeshRecord> {
    let points: Vec<(i32, i32)> = created.iter().filter_map(|mesh| mesh.grid).collect();
    let mut found = Found::default();
    if !points.is_empty() {
        let near = |group| holds_near(group, &points);
        for (index, (name, path)) in plugins.iter().enumerate() {
            moves::read_into(&mut found, index, name, path, &[*b"WRLD"], &near, &[]);
        }
    }
    created
        .iter()
        .filter_map(|mesh| record_of(plugins, &found, mesh, own))
        .collect()
}

/// The record of one new mesh.
fn record_of(
    plugins: &[(String, PathBuf)],
    found: &Found,
    mesh: &Created<'_>,
    own: &str,
) -> Option<NavmeshRecord> {
    let shape = mesh.shape;
    let (cell, world) = match (&shape.place, mesh.grid) {
        (Place::Exterior { worldspace }, Some(grid)) => (
            found.cell_at(plugins, worldspace, grid)?,
            Some(worldspace.clone()),
        ),
        (Place::Interior { cell }, None) => (cell.clone(), None),
        _ => return None,
    };
    // The plugins the field names, besides the patch's own.
    let mut masters: Vec<String> = Vec::new();
    let mut note = |id: &RecordId| {
        if !id.plugin.eq_ignore_ascii_case(own)
            && !masters
                .iter()
                .any(|known| known.eq_ignore_ascii_case(&id.plugin))
        {
            masters.push(id.plugin.clone());
        }
    };
    world.iter().for_each(&mut note);
    if world.is_none() {
        note(&cell);
    }
    for (_, door) in &shape.doors {
        note(door);
    }
    for beyond in shape.edges.iter().flatten() {
        if let mallet_core::facts::navmeshes::Beyond::Link { navmesh, .. } = beyond {
            note(navmesh);
        }
    }
    let form_id = |id: &RecordId| form_id_in(id, &masters, own);
    let data = data_of(shape, mesh, world.as_ref(), &cell, &form_id)?;
    Some(NavmeshRecord {
        navmesh: shape.id.clone(),
        plugin: own.to_owned(),
        masters,
        flags: 0,
        form_version: FORM_VERSION,
        place: shape.place.clone(),
        cell,
        grid: mesh.grid,
        fields: vec![Subrecord {
            signature: *b"NVNM",
            data: data.write()?,
        }],
        relinked: Vec::new(),
        doors_out: Vec::new(),
        doors_in: Vec::new(),
        kept_flags: Vec::new(),
    })
}

/// The `NVNM` field of a new mesh.
fn data_of(
    shape: &NavmeshShape,
    mesh: &Created<'_>,
    world: Option<&RecordId>,
    cell: &RecordId,
    form_id: &dyn Fn(&RecordId) -> Option<u32>,
) -> Option<NavmeshData> {
    let vertices: Vec<[f32; 3]> = shape
        .vertices
        .iter()
        .map(|vertex| vertex.map(as_f32))
        .collect();
    if vertices.len() >= usize::from(NONE) || shape.triangles.len() >= usize::from(NONE) {
        return None;
    }
    let (low, high) =
        vertices
            .iter()
            .fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), vertex| {
                (
                    [
                        low[0].min(vertex[0]),
                        low[1].min(vertex[1]),
                        low[2].min(vertex[2]),
                    ],
                    [
                        high[0].max(vertex[0]),
                        high[1].max(vertex[1]),
                        high[2].max(vertex[2]),
                    ],
                )
            });
    if vertices.is_empty() {
        return None;
    }
    let (worldspace, parent) = match (world, mesh.grid) {
        (Some(world), Some((x, y))) => (
            form_id(world)?,
            // The row in the low half, the column in the high half.
            (u32::from(as_i16(y))) | (u32::from(as_i16(x)) << 16),
        ),
        _ => (0, form_id(cell)?),
    };
    let size = GRID_SIZE;
    let squares = as_f32_count(size);
    let square = [
        ((high[0] - low[0]) / squares).max(1.0),
        ((high[1] - low[1]) / squares).max(1.0),
    ];
    let mut data = NavmeshData {
        version: SKYRIM_VERSION,
        checksum: 0,
        worldspace,
        parent,
        vertices,
        triangles: Vec::with_capacity(shape.triangles.len()),
        edge_links: Vec::new(),
        doors: Vec::new(),
        cover_triangles: Vec::new(),
        grid: Grid {
            size,
            square,
            min: low,
            max: high,
            cells: vec![Vec::new(); usize::try_from(size * size).ok()?],
        },
        rest: Vec::new(),
    };
    for (number, (corners, edges)) in (0u32..).zip(shape.triangles.iter().zip(&shape.edges)) {
        let vertices = corners.map(|corner| u16::try_from(corner).unwrap_or(NONE));
        if vertices.contains(&NONE) {
            return None;
        }
        let (raw, links) = encode(&mut data, edges, form_id)?;
        let water = if mesh.water.contains(&number) {
            flags::WATER
        } else {
            0
        };
        data.triangles.push(Triangle {
            vertices,
            edges: raw,
            flags: flags::FOUND | water | links,
            cover: 0,
        });
    }
    for (triangle, door) in &shape.doors {
        let triangle = u16::try_from(*triangle).ok()?;
        data.doors.push(DoorTriangle {
            triangle,
            kind: DOOR_KIND,
            door: form_id(door)?,
        });
        data.triangles.get_mut(usize::from(triangle))?.flags |= flags::DOOR;
    }
    data.doors.sort_by_key(|door| door.triangle);
    for number in 0..data.triangles.len() {
        data.add_to_grid(u16::try_from(number).ok()?)?;
    }
    Some(data)
}

/// A whole game unit as a float.
#[allow(clippy::cast_precision_loss)]
fn as_f32(value: i32) -> f32 {
    // Coordinates of the games are far below 2^24.
    value as f32
}

#[allow(clippy::cast_precision_loss)]
fn as_f32_count(value: u32) -> f32 {
    value as f32
}

/// A cell number as the two bytes the field has for it.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn as_i16(value: i32) -> u16 {
    // Cells lie within a few hundred of the origin.
    (value.clamp(-32_768, 32_767) as i16) as u16
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use mallet_core::facts::navmeshes::Beyond;
    use mallet_formats_bethesda::plugin;

    use super::*;
    use crate::game::Game;
    use crate::navmesh_records::tests::setup;
    use crate::paths_plugin;

    /// A square of two triangles in cell 5,3 of Tamriel, with a door on the
    /// second and a link onto a mesh of the game.
    fn square(own: &str) -> NavmeshShape {
        NavmeshShape {
            id: RecordId::new(own, 0x0900),
            plugin: own.to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices: vec![
                [20_600, 12_400, 10],
                [20_700, 12_400, 10],
                [20_700, 12_500, 12],
                [20_600, 12_500, 10],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            edges: vec![
                [
                    Beyond::Nothing,
                    Beyond::Nothing,
                    Beyond::Link {
                        navmesh: RecordId::new("skyrim.esm", 0x210),
                        triangle: 1,
                    },
                ],
                [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
            ],
            doors: vec![(1, RecordId::new("skyrim.esm", 0x0900))],
        }
    }

    #[test]
    fn a_new_mesh_is_a_record_of_the_patch_in_the_cell_the_game_uses() {
        let (_directory, plugins) = setup();
        let own = "Mod Mallet - Paths.esp";
        let shape = square(own);
        let water = BTreeSet::from([1]);
        let created = [Created {
            shape: &shape,
            grid: Some((5, 3)),
            water: &water,
        }];
        let records = created_records(&plugins, &created, own);
        assert_eq!(records.len(), 1);
        let built = paths_plugin::build(Game::SkyrimSe, &plugins, &records, &|_, _| None, own)
            .expect("written");
        assert_eq!(built.refused, Vec::new());
        assert_eq!(built.repaired, vec![shape.id.clone()]);
        // The patch is no master of itself.
        assert!(built.masters.iter().all(|master| master != own));

        let bytes = built.bytes.expect("a plugin");
        let read = plugin::read_request(
            &mut Cursor::new(bytes),
            &plugin::Request {
                flat: &[],
                nested: &[*b"WRLD"],
                nested_records: &[*b"WRLD", *b"CELL", *b"NAVM"],
                nested_overrides: &[],
            },
        )
        .unwrap();
        let kinds: Vec<_> = read.records.iter().map(|record| record.signature).collect();
        assert_eq!(kinds, vec![*b"WRLD", *b"CELL", *b"NAVM"]);
        let navmesh = read.records.last().unwrap();
        // The form ID counts the masters: it is the patch's own.
        assert_eq!(
            navmesh.form_id >> 24,
            u32::try_from(built.masters.len()).unwrap()
        );
        assert_eq!(navmesh.form_id & 0x00FF_FFFF, 0x0900);

        let data = NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap();
        assert_eq!(data.vertices.len(), 4);
        assert_eq!(data.triangles.len(), 2);
        assert_eq!(data.parent, u32::from_le_bytes([3, 0, 5, 0]));
        // One link, onto the game's mesh, written for the patch's masters.
        assert_eq!(data.edge_links.len(), 1);
        assert_eq!(data.edge_links[0].triangle, 1);
        assert_eq!(data.triangles[0].flags & flags::EDGE_LINKS, 0b100);
        assert_eq!(data.triangles[1].edges, [0, NONE, NONE]);
        assert!(data.triangles[1].flags & flags::WATER != 0);
        assert!(data.triangles[1].flags & flags::DOOR != 0);
        assert_eq!(data.doors.len(), 1);
        assert_eq!(data.doors[0].triangle, 1);
        // Both triangles are in the search grid.
        let listed: BTreeSet<u16> = data.grid.cells.iter().flatten().copied().collect();
        assert_eq!(listed, BTreeSet::from([0, 1]));
        // It reads back as planned.
        let planned = records[0]
            .planned_shape(&built.masters, own)
            .expect("reads back");
        assert_eq!(planned.triangles, shape.triangles);
        assert_eq!(planned.doors.len(), 1);
    }

    #[test]
    fn a_new_mesh_inside_names_its_cell() {
        use mallet_formats_bethesda::fixture::{self, RecordSpec};
        let room = RecordSpec::new(*b"CELL", 0x300).with(*b"EDID", fixture::zstring("TestRoom"));
        let game = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[fixture::interior_cells(&[(room, Vec::new())])],
        );
        let (_folder, plugins) = crate::test_support::plugin_files(&[("Skyrim.esm", game)]);
        let own = "Mod Mallet - Paths.esp";
        let mut shape = square(own);
        shape.place = Place::Interior {
            cell: RecordId::new("skyrim.esm", 0x300),
        };
        shape.edges[0][2] = Beyond::Nothing;
        shape.doors.clear();
        let water = BTreeSet::new();
        let created = [Created {
            shape: &shape,
            grid: None,
            water: &water,
        }];
        let records = created_records(&plugins, &created, own);
        assert_eq!(records.len(), 1);
        let built = paths_plugin::build(Game::SkyrimSe, &plugins, &records, &|_, _| None, own)
            .expect("written");
        assert_eq!(built.refused, Vec::new());
        let bytes = built.bytes.expect("a plugin");
        let read = plugin::read_request(
            &mut Cursor::new(bytes),
            &plugin::Request {
                flat: &[*b"CELL"],
                nested: &[*b"CELL"],
                nested_records: &[*b"CELL", *b"NAVM"],
                nested_overrides: &[],
            },
        )
        .unwrap();
        let navmesh = read
            .records
            .iter()
            .find(|record| &record.signature == b"NAVM")
            .expect("the mesh is written");
        let data = NavmeshData::read(navmesh.first(b"NVNM").unwrap()).unwrap();
        // Inside, the field names the cell and no worldspace.
        assert_eq!(data.worldspace, 0);
        assert_eq!(data.parent & 0x00FF_FFFF, 0x300);
    }

    #[test]
    fn a_cell_nobody_has_leaves_the_mesh_out() {
        let (_directory, plugins) = setup();
        let own = "Mod Mallet - Paths.esp";
        let shape = square(own);
        let water = BTreeSet::new();
        let created = [Created {
            shape: &shape,
            grid: Some((40, 40)),
            water: &water,
        }];
        assert_eq!(created_records(&plugins, &created, own), Vec::new());
    }
}

#[cfg(test)]
mod never_panics {
    use mallet_core::facts::navmeshes::Beyond;
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn on_any_mesh(
            vertices in prop::collection::vec([any::<i32>(), any::<i32>(), any::<i32>()], 0..8),
            triangles in prop::collection::vec([0u32..12, 0u32..12, 0u32..12], 0..8),
            links in prop::collection::vec((0u32..12, 0u32..4), 0..8),
            doors in prop::collection::vec(0u32..12, 0..4),
        ) {
            let own = "Mod Mallet - Paths.esp";
            let edges: Vec<[Beyond; 3]> = triangles
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let (to, plugin) = links.get(index).copied().unwrap_or((0, 0));
                    [
                        Beyond::Triangle(to),
                        Beyond::Link {
                            navmesh: RecordId::new(["a.esm", own, "b.esp", "c.esl"][plugin as usize % 4], 0x800),
                            triangle: to,
                        },
                        Beyond::Nothing,
                    ]
                })
                .collect();
            let shape = NavmeshShape {
                id: RecordId::new(own, 0x900),
                plugin: own.to_owned(),
                used: true,
                place: Place::Interior { cell: RecordId::new("a.esm", 0x100) },
                place_name: None,
                vertices,
                triangles,
                edges,
                doors: doors.into_iter().map(|triangle| (triangle, RecordId::new("a.esm", 0x500))).collect(),
            };
            let water = BTreeSet::new();
            let mesh = Created { shape: &shape, grid: None, water: &water };
            let masters = vec!["a.esm".to_owned(), "b.esp".to_owned(), "c.esl".to_owned()];
            let form_id = |id: &RecordId| form_id_in(id, &masters, own);
            let _ = data_of(&shape, &mesh, None, &RecordId::new("a.esm", 0x100), &form_id)
                .and_then(|data| data.write());
        }
    }
}
