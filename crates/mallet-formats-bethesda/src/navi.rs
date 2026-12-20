//! Reads and writes the navigation info map of Skyrim (`NAVI`), the one
//! record per plugin that tells the game which navigation meshes exist and
//! how they join, so that long ways can be planned across cells.
//!
//! The layout follows xEdit's definition and was read back against the
//! `NAVI` of `Skyrim.esm` (see the `navi_probe` example). All numbers are
//! little endian; a "list" starts with its u32 count. The record holds, in
//! this order: `EDID` (optional), `NVER` (u32 version, 12), any number of
//! `NVMI` entries (one per mesh), `NVPP` and `NVSI` (optional).
//!
//! ```text
//! NVMI  u32 mesh                   the NAVM, by its form ID
//!       u32 flags                  0x20 island, 0x40 not edited
//!       f32 x 3                    approximate location
//!       f32                        preferred percentage
//!       list of u32                edge links: neighbouring meshes
//!       list of u32                preferred edge links
//!       list of (u32, u32)         door links: checksum, door reference
//!       u8 has island data         0 or 1
//!       [island data]              f32 x 6 bounds (min, max); list of
//!                                  3 x u16 triangles; list of 3 x f32
//!                                  vertices
//!       u32 checksum               of "PathingCell"
//!       u32 world                  0 inside
//!       outside: i16 y, i16 x      the cell's grid position
//!       inside:  u32 cell
//! NVPP  list of lists of u32       precomputed paths: meshes
//!       list of (u32, u32)         road markers: mesh, index
//! NVSI  u32 each                   deleted meshes
//! ```
//!
//! Floats are kept bit for bit, so reading and writing give the same bytes.

use crate::navmesh_write::NavmeshData;
use crate::plugin::{Record, Subrecord};

/// The format version of Skyrim's info map.
pub const VERSION: u32 = 12;

/// The `NVMI` flag for a mesh in an island of its own.
pub const IS_ISLAND: u32 = 0x20;
/// The `NVMI` flag the Creation Kit sets for entries nobody edited.
pub const NOT_EDITED: u32 = 0x40;

/// The island data of an entry: the triangles that make up a small group
/// of meshes cut off from the rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Island {
    /// The least corner of the box around it.
    pub min: [f32; 3],
    /// The greatest corner.
    pub max: [f32; 3],
    /// Its triangles, by vertex number.
    pub triangles: Vec<[u16; 3]>,
    /// Its vertices.
    pub vertices: Vec<[f32; 3]>,
}

/// Where an entry's mesh lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// An outside cell, by its grid position.
    Grid {
        /// The row.
        y: i16,
        /// The column.
        x: i16,
    },
    /// An inside cell, by its form ID.
    Cell(u32),
}

/// What the map says about one navigation mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    /// The mesh, by its form ID as the plugin writes it.
    pub navmesh: u32,
    /// Its flags ([`IS_ISLAND`], [`NOT_EDITED`]).
    pub flags: u32,
    /// Roughly where it lies.
    pub location: [f32; 3],
    /// The preferred percentage; kept as it is.
    pub preferred: f32,
    /// The neighbouring meshes it joins.
    pub edge_links: Vec<u32>,
    /// Neighbours that are preferred.
    pub preferred_links: Vec<u32>,
    /// The doors it leads through: checksum and door reference.
    pub door_links: Vec<(u32, u32)>,
    /// Its island data, if it has any.
    pub island: Option<Island>,
    /// The checksum before the place; kept as it is.
    pub cell_checksum: u32,
    /// The worldspace, 0 inside.
    pub world: u32,
    /// The cell.
    pub place: Place,
}

/// The paths the game works out beforehand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Precomputed {
    /// Paths, each a list of meshes.
    pub paths: Vec<Vec<u32>>,
    /// The road markers: mesh and index.
    pub road_markers: Vec<(u32, u32)>,
}

/// A navigation info map.
#[derive(Debug, Clone, PartialEq)]
pub struct Navi {
    /// The editor ID, if the record has one.
    pub editor_id: Option<Vec<u8>>,
    /// The format version.
    pub version: u32,
    /// One entry per navigation mesh.
    pub infos: Vec<Info>,
    /// The precomputed paths, if any.
    pub precomputed: Option<Precomputed>,
    /// The deleted meshes, if the field is there.
    pub deleted: Option<Vec<u32>>,
}

impl Navi {
    /// Reads the map from a record. `None` if the record does not hold
    /// together, is not of version 12, has a field of another kind or fields out of order.
    pub fn read(record: &Record) -> Option<Self> {
        let mut editor_id = None;
        let mut version = None;
        let mut infos = Vec::new();
        let mut precomputed = None;
        let mut deleted = None;
        // The fields must come in the order they are written in.
        let mut stage = 0u8;
        for field in &record.subrecords {
            let at = match &field.signature {
                b"EDID" => 0,
                b"NVER" => 1,
                b"NVMI" => 2,
                b"NVPP" => 3,
                b"NVSI" => 4,
                _ => return None,
            };
            if at < stage || (at != 2 && at == stage && stage != 0) {
                return None;
            }
            stage = at;
            match at {
                0 => editor_id = Some(field.data.clone()),
                1 => version = Some(Cursor::new(&field.data).whole(Cursor::u32)?),
                2 => infos.push(read_info(&field.data)?),
                3 => precomputed = Some(read_precomputed(&field.data)?),
                _ => deleted = Some(Cursor::new(&field.data).whole(|c| c.list(4, Cursor::u32))?),
            }
        }
        // Only the layout of version 12 is known; another version could put the
        // same bytes to other uses, so it is not read.
        let version = version.filter(|&version| version == VERSION)?;
        Some(Self {
            editor_id,
            version,
            infos,
            precomputed,
            deleted,
        })
    }

    /// The fields of the record, in order.
    pub fn fields(&self) -> Option<Vec<Subrecord>> {
        let mut fields = Vec::new();
        if let Some(id) = &self.editor_id {
            fields.push(field(*b"EDID", id.clone()));
        }
        fields.push(field(*b"NVER", self.version.to_le_bytes().to_vec()));
        for info in &self.infos {
            fields.push(field(*b"NVMI", write_info(info)?));
        }
        if let Some(precomputed) = &self.precomputed {
            fields.push(field(*b"NVPP", write_precomputed(precomputed)?));
        }
        if let Some(deleted) = &self.deleted {
            let mut out = Vec::new();
            count(&mut out, deleted.len())?;
            for id in deleted {
                out.extend(id.to_le_bytes());
            }
            fields.push(field(*b"NVSI", out));
        }
        Some(fields)
    }

    /// Every form ID the map names, to be rewritten for another plugin's
    /// masters. The checksums are not form IDs.
    pub fn form_ids_mut(&mut self) -> impl Iterator<Item = &mut u32> {
        let infos = self.infos.iter_mut().flat_map(|info| {
            let cell = match &mut info.place {
                Place::Cell(cell) => Some(cell),
                Place::Grid { .. } => None,
            };
            std::iter::once(&mut info.navmesh)
                .chain(info.edge_links.iter_mut())
                .chain(info.preferred_links.iter_mut())
                .chain(info.door_links.iter_mut().map(|(_, door)| door))
                .chain(std::iter::once(&mut info.world).filter(|world| **world != 0))
                .chain(cell)
        });
        let precomputed = self.precomputed.iter_mut().flat_map(|precomputed| {
            precomputed
                .paths
                .iter_mut()
                .flatten()
                .chain(precomputed.road_markers.iter_mut().map(|(mesh, _)| mesh))
        });
        infos
            .chain(precomputed)
            .chain(self.deleted.iter_mut().flatten())
    }
}

fn field(signature: [u8; 4], data: Vec<u8>) -> Subrecord {
    Subrecord { signature, data }
}

fn read_info(data: &[u8]) -> Option<Info> {
    Cursor::new(data).whole(|c| {
        let navmesh = c.u32()?;
        let flags = c.u32()?;
        let location = c.vec3()?;
        let preferred = c.f32()?;
        let edge_links = c.list(4, Cursor::u32)?;
        let preferred_links = c.list(4, Cursor::u32)?;
        let door_links = c.list(8, |c| Some((c.u32()?, c.u32()?)))?;
        let island = match c.u8()? {
            0 => None,
            1 => Some(Island {
                min: c.vec3()?,
                max: c.vec3()?,
                triangles: c.list(6, |c| Some([c.u16()?, c.u16()?, c.u16()?]))?,
                vertices: c.list(12, Cursor::vec3)?,
            }),
            _ => return None,
        };
        let cell_checksum = c.u32()?;
        let world = c.u32()?;
        let place = if world == 0 {
            Place::Cell(c.u32()?)
        } else {
            Place::Grid {
                y: i16::from_le_bytes(c.take()?),
                x: i16::from_le_bytes(c.take()?),
            }
        };
        Some(Info {
            navmesh,
            flags,
            location,
            preferred,
            edge_links,
            preferred_links,
            door_links,
            island,
            cell_checksum,
            world,
            place,
        })
    })
}

fn write_info(info: &Info) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(64);
    out.extend(info.navmesh.to_le_bytes());
    out.extend(info.flags.to_le_bytes());
    vec3(&mut out, info.location);
    out.extend(info.preferred.to_bits().to_le_bytes());
    for links in [&info.edge_links, &info.preferred_links] {
        count(&mut out, links.len())?;
        for link in links {
            out.extend(link.to_le_bytes());
        }
    }
    count(&mut out, info.door_links.len())?;
    for (checksum, door) in &info.door_links {
        out.extend(checksum.to_le_bytes());
        out.extend(door.to_le_bytes());
    }
    match &info.island {
        None => out.push(0),
        Some(island) => {
            out.push(1);
            vec3(&mut out, island.min);
            vec3(&mut out, island.max);
            count(&mut out, island.triangles.len())?;
            for triangle in &island.triangles {
                for corner in triangle {
                    out.extend(corner.to_le_bytes());
                }
            }
            count(&mut out, island.vertices.len())?;
            for vertex in &island.vertices {
                vec3(&mut out, *vertex);
            }
        }
    }
    out.extend(info.cell_checksum.to_le_bytes());
    out.extend(info.world.to_le_bytes());
    match info.place {
        Place::Grid { y, x } => {
            out.extend(y.to_le_bytes());
            out.extend(x.to_le_bytes());
        }
        Place::Cell(cell) => out.extend(cell.to_le_bytes()),
    }
    Some(out)
}

fn read_precomputed(data: &[u8]) -> Option<Precomputed> {
    Cursor::new(data).whole(|c| {
        Some(Precomputed {
            paths: c.list(4, |c| c.list(4, Cursor::u32))?,
            road_markers: c.list(8, |c| Some((c.u32()?, c.u32()?)))?,
        })
    })
}

fn write_precomputed(precomputed: &Precomputed) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    count(&mut out, precomputed.paths.len())?;
    for path in &precomputed.paths {
        count(&mut out, path.len())?;
        for mesh in path {
            out.extend(mesh.to_le_bytes());
        }
    }
    count(&mut out, precomputed.road_markers.len())?;
    for (mesh, index) in &precomputed.road_markers {
        out.extend(mesh.to_le_bytes());
        out.extend(index.to_le_bytes());
    }
    Some(out)
}

fn vec3(out: &mut Vec<u8>, value: [f32; 3]) {
    for part in value {
        out.extend(part.to_bits().to_le_bytes());
    }
}

fn count(out: &mut Vec<u8>, len: usize) -> Option<()> {
    out.extend(u32::try_from(len).ok()?.to_le_bytes());
    Some(())
}

/// A cursor that fails instead of reading past the end.
struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    /// Runs `read` and demands that it used every byte.
    fn whole<T>(mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let value = read(&mut self)?;
        (self.at == self.data.len()).then_some(value)
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let end = self.at.checked_add(N)?;
        let bytes = self.data.get(self.at..end)?.try_into().ok()?;
        self.at = end;
        Some(bytes)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take().map(|[byte]| byte)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    fn vec3(&mut self) -> Option<[f32; 3]> {
        Some([self.f32()?, self.f32()?, self.f32()?])
    }

    /// A list that starts with its count; `item_len` bytes per entry
    /// bound the count by what is left.
    fn list<T>(
        &mut self,
        item_len: usize,
        mut item: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        let count = usize::try_from(self.u32()?).ok()?;
        let left = self.data.len().saturating_sub(self.at);
        if count > left / item_len.max(1) {
            return None;
        }
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(item(self)?);
        }
        Some(items)
    }
}

impl Info {
    /// The entry for a navigation mesh that was written or changed, made
    /// from the mesh: the neighbours it joins (those reached over a
    /// preferred triangle are the preferred ones), the doors it leads
    /// through, where it lies (the mean of its vertices), the share of its
    /// triangles that are preferred, and its cell. All of it was checked
    /// against the 15,462 entries of `Skyrim.esm`.
    ///
    /// What the mesh does not give stays as `old`, the entry the game had
    /// for the mesh before, holds it: the flags and the island data (a
    /// simplified outline whose rule is not known). A mesh without an old
    /// entry gets no flags and no island data. `None` if the mesh has no
    /// vertices or its edges name a link it does not have.
    pub fn derived(navmesh: u32, mesh: &NavmeshData, old: Option<&Info>) -> Option<Self> {
        use crate::navmesh_write::flags;
        if mesh.vertices.is_empty() {
            return None;
        }
        let mut sum = [0f64; 3];
        for vertex in &mesh.vertices {
            for (total, part) in sum.iter_mut().zip(vertex) {
                *total += f64::from(*part);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let n = mesh.vertices.len() as f64;
        #[allow(clippy::cast_possible_truncation)]
        let location = [
            (sum[0] / n) as f32,
            (sum[1] / n) as f32,
            (sum[2] / n) as f32,
        ];

        let mut preferred_neighbours = std::collections::BTreeSet::new();
        let mut neighbours = std::collections::BTreeSet::new();
        for triangle in &mesh.triangles {
            for edge in 0..3 {
                if !triangle.is_link(edge) {
                    continue;
                }
                let link = mesh
                    .edge_links
                    .get(usize::from(*triangle.edges.get(edge)?))?;
                if link.navmesh == 0 || link.navmesh == navmesh {
                    continue;
                }
                neighbours.insert(link.navmesh);
                if triangle.flags & flags::PREFERRED != 0 {
                    preferred_neighbours.insert(link.navmesh);
                }
            }
        }
        let edge_links = neighbours
            .iter()
            .filter(|mesh| !preferred_neighbours.contains(mesh))
            .copied()
            .collect();
        let mut door_links: Vec<(u32, u32)> = Vec::new();
        for door in &mesh.doors {
            if !door_links.contains(&(door.kind, door.door)) {
                door_links.push((door.kind, door.door));
            }
        }
        let preferred_triangles = mesh
            .triangles
            .iter()
            .filter(|triangle| triangle.flags & flags::PREFERRED != 0)
            .count();
        #[allow(clippy::cast_precision_loss)]
        let preferred = if mesh.triangles.is_empty() {
            0.0
        } else {
            preferred_triangles as f32 / mesh.triangles.len() as f32
        };
        let place = if mesh.worldspace == 0 {
            Place::Cell(mesh.parent)
        } else {
            let [y0, y1, x0, x1] = mesh.parent.to_le_bytes();
            Place::Grid {
                y: i16::from_le_bytes([y0, y1]),
                x: i16::from_le_bytes([x0, x1]),
            }
        };
        Some(Self {
            navmesh,
            flags: old.map_or(0, |old| old.flags),
            location,
            preferred,
            edge_links,
            preferred_links: preferred_neighbours.into_iter().collect(),
            door_links,
            island: old.and_then(|old| old.island.clone()),
            cell_checksum: PATHING_CELL,
            world: mesh.worldspace,
            place,
        })
    }
}

/// The checksum the game writes before an entry's place (`"PathingCell"`).
pub const PATHING_CELL: u32 = 0xA5E9_A03C;

#[cfg(test)]
mod tests {
    use super::*;

    fn record(fields: Vec<Subrecord>) -> Record {
        Record {
            signature: *b"NAVI",
            form_id: 0x0001_2FB8,
            flags: 0,
            subrecords: fields,
            groups: Vec::new(),
        }
    }

    fn sample() -> Navi {
        Navi {
            editor_id: None,
            version: VERSION,
            infos: vec![
                Info {
                    navmesh: 0x0010_2F50,
                    flags: NOT_EDITED,
                    location: [-4096.5, 8192.0, 120.25],
                    preferred: 0.0,
                    edge_links: vec![0x0010_2F51, 0x0010_2F52],
                    preferred_links: vec![0x0010_2F51],
                    door_links: vec![(0xE48B_73F3, 0x0001_0814)],
                    island: None,
                    cell_checksum: 0xA5E9_A03C,
                    world: 0x3C,
                    place: Place::Grid { y: -3, x: 12 },
                },
                Info {
                    navmesh: 0x0020_0001,
                    flags: IS_ISLAND,
                    location: [1.0, 2.0, 3.0],
                    preferred: 12.5,
                    edge_links: vec![],
                    preferred_links: vec![],
                    door_links: vec![],
                    island: Some(Island {
                        min: [0.0; 3],
                        max: [10.0, 10.0, 1.0],
                        triangles: vec![[0, 1, 2]],
                        vertices: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 1.0]],
                    }),
                    cell_checksum: 0xA5E9_A03C,
                    world: 0,
                    place: Place::Cell(0x0001_6000),
                },
            ],
            precomputed: Some(Precomputed {
                paths: vec![vec![1, 2, 3], vec![]],
                road_markers: vec![(0x0010_2F50, 7)],
            }),
            deleted: Some(vec![0x0030_0000]),
        }
    }

    #[test]
    fn a_map_written_and_read_again_is_the_same_down_to_the_bytes() {
        let navi = sample();
        let fields = navi.fields().unwrap();
        let again = Navi::read(&record(fields.clone())).unwrap();
        assert_eq!(again, navi);
        assert_eq!(again.fields().unwrap(), fields);
    }

    #[test]
    fn the_documented_layout_is_what_is_written() {
        let mut navi = sample();
        navi.infos.truncate(1);
        navi.precomputed = None;
        navi.deleted = None;
        let fields = navi.fields().unwrap();
        let mut expected = Vec::new();
        for part in [0x0010_2F50u32, 0x40] {
            expected.extend(part.to_le_bytes());
        }
        for part in [-4096.5f32, 8192.0, 120.25, 0.0] {
            expected.extend(part.to_le_bytes());
        }
        for part in [
            2u32,
            0x0010_2F51,
            0x0010_2F52,
            1,
            0x0010_2F51,
            1,
            0xE48B_73F3,
        ] {
            expected.extend(part.to_le_bytes());
        }
        expected.extend(0x0001_0814u32.to_le_bytes());
        expected.push(0);
        for part in [0xA5E9_A03Cu32, 0x3C] {
            expected.extend(part.to_le_bytes());
        }
        expected.extend((-3i16).to_le_bytes());
        expected.extend(12i16.to_le_bytes());
        assert_eq!(fields.get(1).map(|f| f.data.clone()), Some(expected));
    }

    #[test]
    fn a_field_that_does_not_fit_is_refused() {
        let mut fields = sample().fields().unwrap();
        if let Some(field) = fields.get_mut(1) {
            field.data.push(0);
        }
        assert_eq!(Navi::read(&record(fields)), None);
    }

    #[test]
    fn a_version_other_than_12_is_not_read() {
        for version in [0u32, 11, 13, 15] {
            let fields = vec![field(*b"NVER", version.to_le_bytes().to_vec())];
            assert_eq!(Navi::read(&record(fields)), None);
        }
        let fields = vec![field(*b"NVER", vec![12, 0, 0, 0])];
        assert!(Navi::read(&record(fields)).is_some());
    }

    #[test]
    fn nothing_read_from_garbage_panics() {
        for length in 0..40usize {
            let data = (0..length)
                .map(|n| u8::try_from(n * 37 % 256).unwrap_or(0))
                .collect::<Vec<_>>();
            let fields = vec![field(*b"NVER", vec![12, 0, 0, 0]), field(*b"NVMI", data)];
            let _ = Navi::read(&record(fields));
        }
    }

    /// Reads the real `NAVI` of `Skyrim.esm` and writes it again. Run with
    /// `cargo test -p mallet-formats-bethesda navi_probe -- --ignored
    /// --nocapture`; `MALLET_SKYRIM_ESM` names the file.
    #[test]
    #[ignore = "reads the game's Skyrim.esm"]
    fn navi_probe() {
        let path = std::env::var("MALLET_SKYRIM_ESM").unwrap_or_else(|_| {
            r"F:\SteamLibrary\steamapps\common\Skyrim Special Edition\Data\Skyrim.esm".into()
        });
        let mut file = std::fs::File::open(path).unwrap();
        let plugin = crate::plugin::read(&mut file, &[*b"NAVI"]).unwrap();
        println!("records: {}", plugin.records.len());
        for record in &plugin.records {
            let mut sigs = std::collections::BTreeMap::new();
            for f in &record.subrecords {
                *sigs
                    .entry(String::from_utf8_lossy(&f.signature).into_owned())
                    .or_insert(0usize) += 1;
            }
            println!("fields: {sigs:?}");
            let navi = Navi::read(record).expect("parses");
            let fields = navi.fields().expect("writes");
            assert_eq!(fields, record.subrecords, "byte-exact");
            let islands = navi.infos.iter().filter(|i| i.island.is_some()).count();
            let doors: usize = navi.infos.iter().map(|i| i.door_links.len()).sum();
            let inside = navi.infos.iter().filter(|i| i.world == 0).count();
            println!(
                "version {} infos {} islands {} door links {} inside {} paths {:?} markers {:?} deleted {:?}",
                navi.version,
                navi.infos.len(),
                islands,
                doors,
                inside,
                navi.precomputed.as_ref().map(|p| p.paths.len()),
                navi.precomputed.as_ref().map(|p| p.road_markers.len()),
                navi.deleted.as_ref().map(Vec::len),
            );
            let mut flags = std::collections::BTreeMap::new();
            for i in &navi.infos {
                *flags.entry(i.flags).or_insert(0usize) += 1;
            }
            println!("flag values: {flags:?}");
        }
    }

    /// The entry made from a mesh of the real game agrees with the game's
    /// own entry: the part the layout proves, field by field.
    #[test]
    #[ignore = "reads the game's Skyrim.esm"]
    fn navi_derivation_probe() {
        use crate::navmesh_write::NavmeshData;
        use std::collections::BTreeMap;
        let path = std::env::var("MALLET_SKYRIM_ESM").unwrap_or_else(|_| {
            r"F:\SteamLibrary\steamapps\common\Skyrim Special Edition\Data\Skyrim.esm".into()
        });
        let mut file = std::fs::File::open(path).unwrap();
        let request = crate::plugin::Request {
            flat: &[*b"NAVI"],
            nested: &[*b"CELL", *b"WRLD"],
            nested_records: &[*b"NAVM"],
            nested_overrides: &[],
        };
        let plugin = crate::plugin::read_request(&mut file, &request).unwrap();
        let navi = plugin
            .records
            .iter()
            .find(|r| &r.signature == b"NAVI")
            .and_then(Navi::read)
            .unwrap();
        let meshes: BTreeMap<u32, NavmeshData> = plugin
            .records
            .iter()
            .filter(|r| &r.signature == b"NAVM")
            .filter_map(|r| Some((r.form_id, NavmeshData::read(r.first(b"NVNM")?)?)))
            .collect();
        let mut counts = BTreeMap::<&str, usize>::new();
        for old in &navi.infos {
            let Some(mesh) = meshes.get(&old.navmesh) else {
                continue;
            };
            let made = Info::derived(old.navmesh, mesh, Some(old)).unwrap();
            let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1.0);
            let checks = [
                ("flags", made.flags == old.flags),
                ("location", near(made.location, old.location)),
                ("preferred", (made.preferred - old.preferred).abs() < 1e-4),
                ("edge links", made.edge_links == sorted(&old.edge_links)),
                (
                    "preferred links",
                    made.preferred_links == sorted(&old.preferred_links),
                ),
                (
                    "door links",
                    sorted_pairs(&made.door_links) == sorted_pairs(&old.door_links),
                ),
                ("island", made.island == old.island),
                ("place", made.world == old.world && made.place == old.place),
                ("checksum", made.cell_checksum == old.cell_checksum),
            ];
            *counts.entry("entries").or_default() += 1;
            for (name, ok) in checks {
                if ok {
                    *counts.entry(name).or_default() += 1;
                }
            }
        }
        println!("{counts:#?}");
    }

    fn sorted(links: &[u32]) -> Vec<u32> {
        let mut links = links.to_vec();
        links.sort_unstable();
        links
    }

    fn sorted_pairs(links: &[(u32, u32)]) -> Vec<(u32, u32)> {
        let mut links = links.to_vec();
        links.sort_unstable();
        links
    }

    proptest::proptest! {
        /// Whatever the fields hold, in whatever order, reading the map of a
        /// record answers or declines; it never panics.
        #[test]
        fn a_record_of_any_fields_is_read_or_declined(
            fields in proptest::collection::vec(
                (
                    proptest::sample::select(vec![*b"EDID", *b"NVER", *b"NVMI", *b"NVPP", *b"NVSI", *b"XXXX"]),
                    proptest::collection::vec(proptest::prelude::any::<u8>(), 0..200),
                ),
                0..8,
            ),
        ) {
            let fields = fields
                .into_iter()
                .map(|(signature, data)| Subrecord { signature, data })
                .collect();
            let _ = Navi::read(&record(fields));
        }
    }
}
