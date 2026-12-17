//! The records of the navigation meshes Mod Mallet repairs (ADR 0058), to
//! be written into a patch plugin as overrides.
//!
//! A repaired mesh is a copy of the version the game uses, with its
//! `NVNM` field changed as the repair says: triangles taken out lead
//! nowhere and leave the search grid, new triangles follow the old ones,
//! and edges that lead onto other meshes get links. Everything the repair
//! does not change stays byte for byte. Nothing is written here: the
//! records are handed to the plugin writer, which places them in the
//! groups of their cell and worldspace and rewrites their form IDs for
//! the patch's masters with [`NavmeshRecord::fields_for`].

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};
use mallet_core::facts::objects::Place;
use mallet_formats_bethesda::navmesh_write::{
    DoorTriangle, EdgeLink, NONE, NavmeshData, Triangle, flags,
};
use mallet_formats_bethesda::plugin::{self, GroupLabel, Signature, Subrecord, group_type};

use crate::cells::{CHILDREN, cell_position, holds_any, world_of};
use crate::navmeshes::NAVMESH;
use crate::records::record_id;
use crate::walkways::Around;

/// A navigation mesh repaired, ready to be written as an override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavmeshRecord {
    /// The mesh, by the plugin that first defined it.
    pub navmesh: RecordId,
    /// The plugin whose version was copied: the one the game used.
    pub plugin: String,
    /// That plugin's masters, which the form IDs in [`Self::fields`] refer
    /// to.
    pub masters: Vec<String>,
    /// The record's flags in that plugin. Bit `0x0004_0000` says that it
    /// stored the record compressed; [`Self::fields`] are not.
    pub flags: u32,
    /// The record format version it was written with.
    pub form_version: u16,
    /// Where the mesh lies: its worldspace outside, its cell inside.
    pub place: Place,
    /// The cell whose children the record belongs to.
    pub cell: RecordId,
    /// Outside, the cell's column and row.
    pub grid: Option<(i32, i32)>,
    /// The record's fields in order, the `NVNM` field repaired, with form
    /// IDs as [`Self::plugin`] writes them. A field may be longer than
    /// 65535 bytes; the writer then needs an `XXXX` field before it.
    pub fields: Vec<Subrecord>,
    /// The door triangles that are to name another door in the copy (ADR
    /// 0088). They are changed by [`Self::fields_for`], where the door kept
    /// can be named whichever plugin it is of.
    pub relinked: Vec<Relink>,
    /// Door entries left out of the copy, by triangle and door: doors the
    /// version the game used took out, where another mod's version is
    /// brought back (ADR 0093).
    pub doors_out: Vec<(u16, RecordId)>,
    /// Door entries added to the copy (ADR 0093).
    pub doors_in: Vec<AddedDoor>,
    /// Flags given to triangles of the copy, as another version has them
    /// on the triangle they come from: triangles grafted from an earlier
    /// mod's version and pieces of a split triangle. Whether an edge is a
    /// link and whether the triangle lies in a door stay as the copy says.
    pub kept_flags: Vec<KeptFlags>,
}

impl NavmeshRecord {
    /// The paths the plugin named `own` with the masters `masters` is to
    /// carry for this record, as reading it back reads them: the record's
    /// field written for that plugin ([`Self::fields_for`]) and read again.
    /// Its place is the cell the record belongs to. `None` if the field
    /// cannot be written for that plugin or read.
    pub fn planned_shape(&self, masters: &[String], own: &str) -> Option<NavmeshShape> {
        let fields = self.fields_for(masters, own)?;
        let nvnm = fields.iter().find(|field| &field.signature == b"NVNM")?;
        let geometry = mallet_formats_bethesda::navmesh::geometry(&nvnm.data)?;
        Some(crate::walkways::shape_of(
            &geometry,
            &self.navmesh,
            masters,
            own,
            Place::Interior {
                cell: self.cell.clone(),
            },
            None,
        ))
    }
}

/// The flags a triangle of a copied mesh takes from the triangle it comes
/// from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptFlags {
    /// The triangle, by its number in the copy.
    pub triangle: u16,
    /// The flags of the triangle it comes from.
    pub flags: u16,
}

/// The number Skyrim's meshes write before the door of every door entry:
/// all 1,703 entries of `Skyrim.esm` and all 163 of `Dawnguard.esm` carry
/// it. What it means is not known; a door attached by hand (ADR 0098) gets
/// it where the mesh has no door entry to copy it from.
pub const DOOR_KIND: u32 = 0xE48B_73F3;

/// A door entry added to a copied mesh: a door of another mod's version
/// re-attached to the triangle with the same corners (ADR 0093), or a
/// door attached by hand (ADR 0098).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedDoor {
    /// The triangle, by its number in the copied mesh.
    pub triangle: u16,
    /// The number the other version writes before the door, kept as it is.
    pub kind: u32,
    /// The door.
    pub door: RecordId,
}

/// A door triangle that names another door in the written copy of a mesh:
/// the paths of the characters re-attached from a hidden door to the door
/// kept in its place (ADR 0088).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relink {
    /// The triangle, by its number in the mesh.
    pub triangle: u16,
    /// The door it names in the version copied.
    pub from: RecordId,
    /// The door it is to name.
    pub to: RecordId,
}

impl NavmeshRecord {
    /// The fields with every form ID rewritten for a plugin named `own`
    /// whose masters are `masters`, and the door triangles of
    /// [`Self::relinked`] naming their new doors. `None` if a record they
    /// name belongs to a plugin that is neither.
    pub fn fields_for(&self, masters: &[String], own: &str) -> Option<Vec<Subrecord>> {
        self.fields
            .iter()
            .map(|field| {
                if &field.signature != b"NVNM" {
                    return Some(field.clone());
                }
                let mut data = NavmeshData::read(&field.data)?;
                // Which door entries change, found while their form IDs
                // are still those of the version copied.
                let relinked: Vec<(usize, &RecordId)> = data
                    .doors
                    .iter()
                    .enumerate()
                    .filter_map(|(index, door)| {
                        let named = record_id(door.door, &self.masters, &self.plugin);
                        self.relink_of(door.triangle, &named)
                            .map(|relink| (index, &relink.to))
                    })
                    .collect();
                for form_id in data.form_ids_mut() {
                    let id = record_id(*form_id, &self.masters, &self.plugin);
                    *form_id = form_id_in(&id, masters, own)?;
                }
                for (index, to) in relinked {
                    data.doors.get_mut(index)?.door = form_id_in(to, masters, own)?;
                }
                for kept in &self.kept_flags {
                    let triangle = data.triangles.get_mut(usize::from(kept.triangle))?;
                    let own_bits = flags::EDGE_LINKS | flags::DOOR;
                    triangle.flags = (kept.flags & !own_bits) | (triangle.flags & own_bits);
                }
                self.change_doors(&mut data, masters, own)?;
                // A triangle that named both the hidden and the kept door
                // names the kept one once.
                if !self.relinked.is_empty() {
                    let mut kept: Vec<(u16, u32)> = Vec::new();
                    data.doors.retain(|door| {
                        let key = (door.triangle, door.door);
                        let first = !kept.contains(&key);
                        kept.push(key);
                        first
                    });
                }
                Some(Subrecord {
                    signature: field.signature,
                    data: data.write()?,
                })
            })
            .collect()
    }
}

impl NavmeshRecord {
    /// Leaves out [`Self::doors_out`] and adds [`Self::doors_in`] in
    /// `data`, whose form IDs are already those of a plugin named `own`
    /// with `masters`. A triangle with a door entry is flagged as lying in
    /// a door, as every door triangle the game's meshes have is; one left
    /// without any is not.
    fn change_doors(&self, data: &mut NavmeshData, masters: &[String], own: &str) -> Option<()> {
        if self.doors_out.is_empty() && self.doors_in.is_empty() {
            return Some(());
        }
        let mut out = Vec::new();
        for (triangle, door) in &self.doors_out {
            out.push((*triangle, form_id_in(door, masters, own)?));
        }
        data.doors
            .retain(|entry| !out.contains(&(entry.triangle, entry.door)));
        for added in &self.doors_in {
            let door = form_id_in(&added.door, masters, own)?;
            if usize::from(added.triangle) >= data.triangles.len() {
                return None;
            }
            if !data
                .doors
                .iter()
                .any(|entry| entry.triangle == added.triangle && entry.door == door)
            {
                data.doors.push(DoorTriangle {
                    triangle: added.triangle,
                    kind: added.kind,
                    door,
                });
            }
        }
        data.doors.sort_by_key(|entry| entry.triangle);
        let with_door: BTreeSet<u16> = data.doors.iter().map(|entry| entry.triangle).collect();
        let touched = self
            .doors_out
            .iter()
            .map(|(triangle, _)| *triangle)
            .chain(self.doors_in.iter().map(|added| added.triangle));
        for triangle in touched {
            let flags = &mut data.triangles.get_mut(usize::from(triangle))?.flags;
            if with_door.contains(&triangle) {
                *flags |= flags::DOOR;
            } else {
                *flags &= !flags::DOOR;
            }
        }
        Some(())
    }

    /// Whether the field written for a plugin named `own` with `masters`
    /// lists every triangle that leads anywhere in the search grid square its
    /// middle lies in, and flags every triangle with a door entry as a door.
    /// A field that cannot be written or read does not.
    pub fn holds_together(&self, masters: &[String], own: &str) -> bool {
        let Some(data) = self.fields_for(masters, own).and_then(|fields| {
            let field = fields.iter().find(|field| &field.signature == b"NVNM")?;
            NavmeshData::read(&field.data)
        }) else {
            return false;
        };
        if data.grid.size == 0 {
            return true;
        }
        let doors_flagged = data.doors.iter().all(|door| {
            data.triangles
                .get(usize::from(door.triangle))
                .is_some_and(|triangle| triangle.flags & flags::DOOR != 0)
        });
        let listed = data.triangles.iter().enumerate().all(|(number, triangle)| {
            // A triangle taken out leads nowhere and is listed nowhere.
            if triangle.edges.iter().all(|edge| *edge == NONE) {
                return true;
            }
            let mut middle = [0.0f32; 2];
            for corner in triangle.vertices {
                let Some(vertex) = data.vertices.get(usize::from(corner)) else {
                    return false;
                };
                middle[0] += vertex[0] / 3.0;
                middle[1] += vertex[1] / 3.0;
            }
            let Ok(number) = u16::try_from(number) else {
                return false;
            };
            data.square_of(middle[0], middle[1])
                .and_then(|square| data.grid.cells.get(square))
                .is_some_and(|cell| cell.contains(&number))
        });
        doors_flagged && listed
    }

    /// The number to write before a door added to the copy (ADR 0098):
    /// the one its own door entries use most, else [`DOOR_KIND`].
    pub fn door_kind(&self) -> u32 {
        let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        for (_, kind, _) in self.door_entries() {
            *counts.entry(kind).or_default() += 1;
        }
        counts
            .into_iter()
            .max_by_key(|(kind, count)| (*count, *kind))
            .map_or(DOOR_KIND, |(kind, _)| kind)
    }

    /// The re-attachment of [`Self::relinked`] made on the door entry of
    /// `triangle` that names `door` in the version copied: none where the
    /// copy leaves that entry out ([`Self::doors_out`], a door that moved
    /// on with its object), so that what was moved away is not renamed.
    fn relink_of(&self, triangle: u16, door: &RecordId) -> Option<&Relink> {
        if self
            .doors_out
            .iter()
            .any(|(out, out_door)| *out == triangle && out_door == door)
        {
            return None;
        }
        self.relinked
            .iter()
            .find(|relink| relink.triangle == triangle && &relink.from == door)
    }

    /// The re-attachments of [`Self::relinked`] that the copy makes: those
    /// whose door entry is in the version copied and stays in the copy. A
    /// re-attachment whose triangle a repair took out, or whose entry the
    /// moves carried elsewhere, is not made, and [`Self::fields_for`]
    /// leaves it alone.
    pub fn relinks_made(&self) -> Vec<&Relink> {
        let mut made: Vec<&Relink> = Vec::new();
        for (triangle, _, door) in self.door_entries() {
            if let Some(relink) = self.relink_of(triangle, &door)
                && !made.contains(&relink)
            {
                made.push(relink);
            }
        }
        made
    }

    /// The flags of every triangle of the copy, by number, as the plugin it
    /// was copied from writes them. Empty if the field cannot be read.
    pub fn triangle_flags(&self) -> Vec<u16> {
        self.fields
            .iter()
            .find(|field| &field.signature == b"NVNM")
            .and_then(|field| NavmeshData::read(&field.data))
            .map_or_default(|data| {
                data.triangles
                    .iter()
                    .map(|triangle| triangle.flags)
                    .collect()
            })
    }

    /// The door entries of the copy as the plugin it was copied from
    /// writes them: triangle, the number before the door, and the door.
    /// Empty if the field cannot be read.
    pub fn door_entries(&self) -> Vec<(u16, u32, RecordId)> {
        self.fields
            .iter()
            .find(|field| &field.signature == b"NVNM")
            .and_then(|field| NavmeshData::read(&field.data))
            .map_or_default(|data| {
                data.doors
                    .iter()
                    .map(|entry| {
                        (
                            entry.triangle,
                            entry.kind,
                            record_id(entry.door, &self.masters, &self.plugin),
                        )
                    })
                    .collect()
            })
    }
}

/// One mesh as the repair leaves it, in the analyses' representation.
#[derive(Debug, Clone, Copy)]
pub struct Repaired<'a> {
    /// The version the game uses, as read.
    pub before: &'a NavmeshShape,
    /// The same after the repair: the same triangles in the same order,
    /// new ones after them.
    pub after: &'a NavmeshShape,
    /// The triangles taken out.
    pub removed: &'a BTreeSet<u32>,
    /// The new triangles that lie in water.
    pub water: &'a BTreeSet<u32>,
}

/// A record as read, with its form version.
type Versioned = (plugin::Record, u16);

/// The records `request` asks for in the plugin at `path`, through the
/// groups `descend` enters, each with its form version, and the plugin's
/// masters.
fn read_versions(
    path: &std::path::Path,
    request: &plugin::Request<'_>,
    descend: &dyn Fn(GroupLabel) -> bool,
) -> Option<(Vec<String>, Vec<Versioned>)> {
    let file = std::fs::File::open(path).ok()?;
    let mut records = Vec::new();
    let (header, _) = plugin::read_request_versions(
        &mut std::io::BufReader::new(file),
        request,
        descend,
        &mut |_, record, version| records.push((record, version)),
    )
    .ok()?;
    Some((header.masters, records))
}

/// One pass over a plugin: the top-level group, which nested groups to
/// enter, and whether it is needed.
type Pass<'a> = (Signature, &'a dyn Fn(GroupLabel) -> bool, bool);

/// The records of the meshes in `repaired`, read from `plugins` (the
/// active plugins in load order, by name and file) in the cells `around`,
/// and repaired. A mesh whose record cannot be read, or whose field does
/// not hold together with what the analyses read, is left out.
pub fn repaired_records(
    plugins: &[(String, PathBuf)],
    around: &Around,
    repaired: &[Repaired<'_>],
) -> Vec<NavmeshRecord> {
    let sources: BTreeSet<String> = repaired
        .iter()
        .map(|mesh| mesh.before.plugin.to_lowercase())
        .collect();
    let all_cells: BTreeSet<(i32, i32)> = around.worlds.values().flatten().copied().collect();
    let outside = |group: GroupLabel| holds_any(group, &all_cells);
    // A plugin labels a cell's children by its form ID as it writes it:
    // the number within the plugin decides which children are entered.
    let numbers: BTreeSet<u32> = around.interiors.iter().map(|cell| cell.local_id).collect();
    let inside = |group: GroupLabel| {
        !CHILDREN.contains(&group.group_type) || numbers.contains(&(group.label & 0x00FF_FFFF))
    };
    let passes: [Pass<'_>; 2] = [
        (*b"WRLD", &outside, !all_cells.is_empty()),
        (*b"CELL", &inside, !numbers.is_empty()),
    ];
    let mut records = Vec::new();
    for (name, path) in plugins {
        if !sources.contains(&name.to_lowercase()) {
            continue;
        }
        for (top, descend, wanted) in &passes {
            if !wanted {
                continue;
            }
            let request = plugin::Request {
                flat: &[],
                nested: std::slice::from_ref(top),
                nested_records: &[*b"CELL", NAVMESH],
                nested_overrides: &[],
            };
            let Some((masters, read)) = read_versions(path, &request, *descend) else {
                continue;
            };
            records.extend(records_of(name, &masters, &read, repaired));
        }
    }
    records
}

/// The repaired records of `repaired` among those `read` from the plugin
/// `name`.
fn records_of(
    name: &str,
    masters: &[String],
    read: &[Versioned],
    repaired: &[Repaired<'_>],
) -> Vec<NavmeshRecord> {
    let mut grids: HashMap<RecordId, (i32, i32)> = HashMap::new();
    let mut records = Vec::new();
    for (record, form_version) in read {
        if &record.signature == b"CELL" {
            if let Some(position) = cell_position(record) {
                grids.insert(record_id(record.form_id, masters, name), position);
            }
            continue;
        }
        let id = record_id(record.form_id, masters, name);
        let Some(mesh) = repaired
            .iter()
            .find(|mesh| mesh.before.id == id && mesh.before.plugin.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        let Some(cell) = record
            .groups
            .iter()
            .find(|group| group.group_type == group_type::CELL_CHILDREN)
            .map(|group| record_id(group.label, masters, name))
        else {
            continue;
        };
        let Some(mut data) = record.first(b"NVNM").and_then(NavmeshData::read) else {
            continue;
        };
        // A mesh copied as it is keeps its field byte for byte.
        let mut record_masters = masters.to_vec();
        let written = if mesh.before == mesh.after && mesh.removed.is_empty() {
            field_of(record)
        } else {
            // Links to meshes of plugins the copied one does not know: its
            // form IDs are written for its masters, itself, and those.
            let own_name = match widened_masters(masters, name, mesh.after) {
                Some(widened) => {
                    let mut fits = true;
                    for form_id in data.form_ids_mut() {
                        let id = record_id(*form_id, masters, name);
                        match form_id_in(&id, &widened, "") {
                            Some(value) => *form_id = value,
                            None => fits = false,
                        }
                    }
                    if !fits {
                        continue;
                    }
                    record_masters = widened;
                    ""
                }
                None => name,
            };
            let own_id = |id: &RecordId| form_id_in(id, &record_masters, own_name);
            if apply(&mut data, mesh, &own_id).is_none() {
                continue;
            }
            data.write()
        };
        let Some(written) = written else {
            continue;
        };
        let fields = record
            .subrecords
            .iter()
            .map(|field| Subrecord {
                signature: field.signature,
                data: if &field.signature == b"NVNM" {
                    written.clone()
                } else {
                    field.data.clone()
                },
            })
            .collect();
        let place = match world_of(record, masters, name) {
            Some(worldspace) => Place::Exterior { worldspace },
            None => Place::Interior { cell: cell.clone() },
        };
        let grid = matches!(place, Place::Exterior { .. })
            .then(|| grids.get(&cell).copied())
            .flatten();
        records.push(NavmeshRecord {
            navmesh: id,
            plugin: name.to_owned(),
            masters: record_masters,
            flags: record.flags,
            form_version: *form_version,
            place,
            cell,
            grid,
            fields,
            relinked: relinks_of(mesh),
            doors_out: Vec::new(),
            doors_in: Vec::new(),
            kept_flags: Vec::new(),
        });
    }
    records
}

/// The masters a copy of the plugin `name` with `masters` needs to name
/// every mesh `after` links to: `None` where those do, else its masters,
/// the plugin itself, and the plugins of the meshes they lack, in that
/// order, so that every form ID the plugin writes keeps naming the same
/// record.
fn widened_masters(masters: &[String], name: &str, after: &NavmeshShape) -> Option<Vec<String>> {
    let mut extra: Vec<String> = Vec::new();
    for beyond in after.edges.iter().flatten() {
        let Beyond::Link { navmesh, .. } = beyond else {
            continue;
        };
        let plugin = &navmesh.plugin;
        let known = masters
            .iter()
            .chain(&extra)
            .any(|master| master.eq_ignore_ascii_case(plugin))
            || name.eq_ignore_ascii_case(plugin);
        if !known {
            extra.push(plugin.clone());
        }
    }
    if extra.is_empty() {
        return None;
    }
    let mut widened = masters.to_vec();
    widened.push(name.to_owned());
    widened.extend(extra);
    Some(widened)
}

/// The `NVNM` field of a record as it is.
fn field_of(record: &plugin::Record) -> Option<Vec<u8>> {
    record.first(b"NVNM").map(<[u8]>::to_vec)
}

/// The door triangles that name another door after than before: the
/// paths re-attached to a kept door (ADR 0088). A triangle may name
/// several doors, such as two stacked ones; its entries are matched in
/// their order. A triangle taken out names no door any more and is not
/// among them.
fn relinks_of(mesh: &Repaired<'_>) -> Vec<Relink> {
    let nth = |doors: &[(u32, RecordId)], triangle: u32, n: usize| -> Option<RecordId> {
        doors
            .iter()
            .filter(|(known, _)| *known == triangle)
            .nth(n)
            .map(|(_, door)| door.clone())
    };
    let mut seen: HashMap<u32, usize> = HashMap::new();
    let mut relinks = Vec::new();
    for (triangle, to) in &mesh.after.doors {
        let count = seen.entry(*triangle).or_insert(0);
        let n = *count;
        *count += 1;
        if mesh.removed.contains(triangle) {
            continue;
        }
        let (Some(from), Ok(number)) = (
            nth(&mesh.before.doors, *triangle, n),
            u16::try_from(*triangle),
        ) else {
            continue;
        };
        let relink = Relink {
            triangle: number,
            from,
            to: to.clone(),
        };
        if relink.from != relink.to && !relinks.contains(&relink) {
            relinks.push(relink);
        }
    }
    relinks
}

/// The form ID of `id` in a plugin named `own` with `masters`.
pub(crate) fn form_id_in(id: &RecordId, masters: &[String], own: &str) -> Option<u32> {
    let index = masters
        .iter()
        .position(|master| master.eq_ignore_ascii_case(&id.plugin))
        .or_else(|| {
            own.eq_ignore_ascii_case(&id.plugin)
                .then_some(masters.len())
        })?;
    let index = u32::try_from(index).ok().filter(|index| *index < 0xFF)?;
    Some((index << 24) | (id.local_id & 0x00FF_FFFF))
}

/// Changes `data`, the field of `mesh.before`, as the repair says. `None`
/// if the field and the analyses' reading of it do not agree.
fn apply(
    data: &mut NavmeshData,
    mesh: &Repaired<'_>,
    form_id: &dyn Fn(&RecordId) -> Option<u32>,
) -> Option<()> {
    let (before, after) = (mesh.before, mesh.after);
    if data.triangles.len() != before.triangles.len()
        || data.vertices.len() != before.vertices.len()
        || after.triangles.len() < before.triangles.len()
        || after.vertices.len() < before.vertices.len()
        || after.edges.len() != after.triangles.len()
    {
        return None;
    }
    // Vertices: those that moved, and the new ones.
    for (index, vertex) in after.vertices.iter().enumerate() {
        let value = vertex.map(as_f32);
        match data.vertices.get_mut(index) {
            Some(slot) => {
                if before.vertices.get(index) != Some(vertex) {
                    *slot = value;
                }
            }
            None => data.vertices.push(value),
        }
    }
    // Triangles: edges that changed, the removed ones, the new ones.
    let old_count = before.triangles.len();
    for (index, (corners, edges)) in after.triangles.iter().zip(&after.edges).enumerate() {
        let number = u32::try_from(index).ok()?;
        let vertices = corners.map(|corner| u16::try_from(corner).unwrap_or(NONE));
        if vertices.contains(&NONE) {
            return None;
        }
        if index < old_count {
            let unchanged = before.edges.get(index) == Some(edges)
                && before.triangles.get(index) == Some(corners);
            if unchanged {
                continue;
            }
            let (raw, links) = encode(data, edges, form_id)?;
            let triangle = data.triangles.get_mut(index)?;
            triangle.vertices = vertices;
            triangle.edges = raw;
            triangle.flags = (triangle.flags & !flags::EDGE_LINKS) | links;
        } else {
            let (raw, links) = encode(data, edges, form_id)?;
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
    }
    let removed: BTreeSet<u16> = mesh
        .removed
        .iter()
        .filter_map(|triangle| u16::try_from(*triangle).ok())
        .collect();
    data.doors.retain(|door| !removed.contains(&door.triangle));
    data.cover_triangles
        .retain(|triangle| !removed.contains(triangle));
    // Triangles whose corners moved, carried along with a moved object
    // (ADR 0096), are listed again where they now lie.
    let moved: BTreeSet<u16> = (0..old_count)
        .filter(|index| corners_moved(before, after, *index))
        .filter_map(|index| u16::try_from(index).ok())
        .filter(|triangle| !removed.contains(triangle))
        .collect();
    for cell in &mut data.grid.cells {
        cell.retain(|triangle| !removed.contains(triangle) && !moved.contains(triangle));
    }
    let moved: Vec<u16> = moved.into_iter().collect();
    data.widen_grid_for(&moved)?;
    for triangle in moved {
        data.add_to_grid(triangle)?;
    }
    let new: Vec<u16> = (old_count..after.triangles.len())
        .filter_map(|index| u16::try_from(index).ok())
        // A new triangle taken out again by a later edit (ADR 0098) is
        // listed nowhere, as the old ones taken out are not.
        .filter(|number| !removed.contains(number))
        .collect();
    // New ground may lie beyond the box the old mesh covered.
    data.widen_grid_for(&new)?;
    for number in new {
        data.add_to_grid(number)?;
    }
    data.fit_grid_height();
    Some(())
}

/// Whether triangle `index` has other corners in `after` than in
/// `before`, or corners that stand elsewhere.
fn corners_moved(before: &NavmeshShape, after: &NavmeshShape, index: usize) -> bool {
    let (Some(old), Some(new)) = (before.triangles.get(index), after.triangles.get(index)) else {
        return false;
    };
    old != new
        || new.iter().any(|corner| {
            let at = |shape: &NavmeshShape| {
                usize::try_from(*corner)
                    .ok()
                    .and_then(|corner| shape.vertices.get(corner).copied())
            };
            at(before) != at(after)
        })
}

/// The three edges as written, and the flags that say which are links;
/// links the field lacks are added.
pub(crate) fn encode(
    data: &mut NavmeshData,
    edges: &[Beyond; 3],
    form_id: &dyn Fn(&RecordId) -> Option<u32>,
) -> Option<([u16; 3], u16)> {
    let mut raw = [NONE; 3];
    let mut links = 0u16;
    for ((edge, beyond), slot) in edges.iter().enumerate().zip(raw.iter_mut()) {
        *slot = match beyond {
            Beyond::Nothing => NONE,
            Beyond::Triangle(triangle) => u16::try_from(*triangle)
                .ok()
                .filter(|value| *value != NONE)?,
            Beyond::Link { navmesh, triangle } => {
                let navmesh = form_id(navmesh)?;
                let triangle = u16::try_from(*triangle).ok()?;
                let known = data
                    .edge_links
                    .iter()
                    .position(|link| link.navmesh == navmesh && link.triangle == triangle);
                let index = known.unwrap_or(data.edge_links.len());
                if known.is_none() {
                    data.edge_links.push(EdgeLink {
                        kind: 0,
                        navmesh,
                        triangle,
                    });
                }
                links |= 1 << edge;
                u16::try_from(index).ok().filter(|value| *value != NONE)?
            }
        };
    }
    Some((raw, links))
}

/// A whole game unit as a float.
#[allow(clippy::cast_precision_loss)]
fn as_f32(value: i32) -> f32 {
    // Coordinates of the games are far below 2^24.
    value as f32
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
pub(crate) mod tests {
    use mallet_formats_bethesda::fixture::{self, RecordSpec};
    use mallet_formats_bethesda::navmesh_write::{Grid, SKYRIM_VERSION};
    use proptest::prelude::*;

    use super::*;
    use crate::walkways::read_plugins;

    /// The docks' mesh as `Docks.esp` writes it (masters: `Skyrim.esm`):
    /// two triangles side by side on the ground, a door on the second,
    /// which also leads onto triangle 5 of the game's mesh `0x0000_0AAA`.
    pub(crate) fn docks() -> NavmeshData {
        NavmeshData {
            version: SKYRIM_VERSION,
            checksum: 0xA5E9_A03C,
            worldspace: 0x0000_003C,
            parent: u32::from_le_bytes([3, 0, 5, 0]),
            vertices: vec![
                [20_480.0, 12_288.0, 10.5],
                [20_580.0, 12_288.0, 10.0],
                [20_580.0, 12_388.0, 10.0],
                [20_480.0, 12_388.0, 10.0],
            ],
            triangles: vec![
                Triangle {
                    vertices: [0, 1, 2],
                    edges: [NONE, NONE, 1],
                    flags: flags::FOUND,
                    cover: 0x0011,
                },
                Triangle {
                    vertices: [0, 2, 3],
                    edges: [0, 0, NONE],
                    flags: flags::FOUND | 0b010,
                    cover: 0,
                },
            ],
            edge_links: vec![EdgeLink {
                kind: 0,
                navmesh: 0x0000_0AAA,
                triangle: 5,
            }],
            doors: vec![DoorTriangle {
                triangle: 1,
                kind: 0xE48A_0A33,
                door: 0x0100_0900,
            }],
            cover_triangles: vec![0],
            grid: Grid {
                size: 1,
                square: [100.0, 100.0],
                min: [20_480.0, 12_288.0, 10.0],
                max: [20_580.0, 12_388.0, 10.5],
                cells: vec![vec![0, 1]],
            },
            rest: Vec::new(),
        }
    }

    /// The game and `Docks.esp`, which changes the game's mesh 0x210 in
    /// cell 5,3 of Tamriel; written into a folder.
    pub(crate) fn setup() -> (tempfile::TempDir, Vec<(String, PathBuf)>) {
        let world =
            RecordSpec::new(*b"WRLD", 0x0000_003C).with(*b"EDID", fixture::zstring("Tamriel"));
        let cell =
            || RecordSpec::new(*b"CELL", 0x0000_0200).with(*b"XCLC", fixture::cell_grid(5, 3));
        let mesh = |data: Vec<u8>| {
            RecordSpec::new(*b"NAVM", 0x0000_0210)
                .with(*b"NVNM", data)
                .compressed()
        };
        let mut game_mesh = docks();
        game_mesh.doors.clear();
        game_mesh.edge_links.clear();
        game_mesh.triangles[1].edges = [0, NONE, NONE];
        game_mesh.triangles[1].flags = flags::FOUND;
        let game = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[fixture::worldspace(
                &world,
                &[(cell(), vec![mesh(game_mesh.write().unwrap())])],
            )],
        );
        let docks = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(
                &world,
                &[(cell(), vec![mesh(docks().write().unwrap())])],
            )],
        );
        crate::test_support::plugin_files(&[("Skyrim.esm", game), ("Docks.esp", docks)])
    }

    pub(crate) fn around() -> Around {
        Around {
            worlds: std::collections::BTreeMap::from([(
                "Tamriel".to_owned(),
                BTreeSet::from([(5, 3)]),
            )]),
            interiors: BTreeSet::new(),
        }
    }

    #[test]
    fn a_repaired_mesh_is_a_copy_of_the_used_version_with_its_repair() {
        let (_directory, plugins) = setup();
        let near = read_plugins(&plugins, &around());
        let before = near.navmeshes.iter().find(|shape| shape.used).unwrap();
        assert_eq!(before.plugin, "Docks.esp");

        // Triangle 1 is taken out; a new triangle beyond triangle 0's
        // first edge leads onto triangle 0 and onto triangle 9 of the
        // game's mesh 0xBBB.
        let mut after = before.clone();
        after.edges[0][2] = Beyond::Nothing;
        after.edges[1] = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        after.doors.clear();
        after.vertices.push([20_530, 12_200, 0]);
        after.triangles.push([1, 0, 4]);
        after.edges[0][0] = Beyond::Triangle(2);
        after.edges.push([
            Beyond::Triangle(0),
            Beyond::Link {
                navmesh: RecordId::new("skyrim.esm", 0xBBB),
                triangle: 9,
            },
            Beyond::Nothing,
        ]);
        let removed = BTreeSet::from([1]);
        let water = BTreeSet::from([2]);
        let records = repaired_records(
            &plugins,
            &around(),
            &[Repaired {
                before,
                after: &after,
                removed: &removed,
                water: &water,
            }],
        );
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(record.navmesh, RecordId::new("skyrim.esm", 0x210));
        assert_eq!(record.plugin, "Docks.esp");
        assert_eq!(record.masters, vec!["Skyrim.esm".to_owned()]);
        assert_eq!(record.cell, RecordId::new("skyrim.esm", 0x200));
        assert_eq!(record.grid, Some((5, 3)));
        assert_eq!(
            record.place,
            Place::Exterior {
                worldspace: RecordId::new("skyrim.esm", 0x3C)
            }
        );
        assert_ne!(record.flags & 0x0004_0000, 0);

        let field = record
            .fields
            .iter()
            .find(|field| &field.signature == b"NVNM")
            .unwrap();
        let data = NavmeshData::read(&field.data).unwrap();
        let original = docks();
        // Untouched: the first vertex bit for bit, the cover of triangle 0.
        assert_eq!(data.vertices[0], original.vertices[0]);
        assert_eq!(data.vertices[4], [20_530.0, 12_200.0, 0.0]);
        assert_eq!(data.triangles[0].cover, 0x0011);
        assert_eq!(data.triangles[0].edges, [2, NONE, NONE]);
        // Taken out: no edges, no link flag, no door, in no square.
        assert_eq!(data.triangles[1].edges, [NONE; 3]);
        assert_eq!(data.triangles[1].flags & flags::EDGE_LINKS, 0);
        assert_eq!(data.doors, Vec::new());
        assert!(data.grid.cells.iter().all(|cell| !cell.contains(&1)));
        // New: water, a new link, in the grid; the box reaches down to it.
        let new = data.triangles[2];
        assert_eq!(new.vertices, [1, 0, 4]);
        assert_eq!(new.flags, flags::FOUND | flags::WATER | 0b010);
        assert_eq!(new.edges, [0, 1, NONE]);
        assert_eq!(
            data.edge_links[1],
            EdgeLink {
                kind: 0,
                navmesh: 0x0000_0BBB,
                triangle: 9
            }
        );
        assert!(data.grid.cells[0].contains(&2));
        assert_eq!(data.grid.min[2], 0.0);
        // What the analyses read back is the repair.
        let geometry = mallet_formats_bethesda::navmesh::geometry(&field.data).unwrap();
        assert_eq!(geometry.triangles.len(), 3);

        // For a patch whose masters are the game and the docks, the docks'
        // own records move to the second master.
        let fields = record
            .fields_for(
                &["Skyrim.esm".to_owned(), "Docks.esp".to_owned()],
                "Patch.esp",
            )
            .unwrap();
        let patched = NavmeshData::read(&fields[0].data).unwrap();
        assert_eq!(patched.worldspace, 0x0000_003C);
        assert_eq!(patched.edge_links[1].navmesh, 0x0000_0BBB);
        // A plugin without the game among its masters cannot hold it.
        assert_eq!(record.fields_for(&[], "Patch.esp"), None);
    }

    #[test]
    fn a_link_to_a_mesh_of_a_plugin_the_copy_does_not_know_widens_its_masters() {
        let (_directory, plugins) = setup();
        let near = read_plugins(&plugins, &around());
        let before = near.navmeshes.iter().find(|shape| shape.used).unwrap();
        // A grafted triangle leads onto triangle 4 of a mesh `Pier.esp`
        // adds; the docks do not have the pier among their masters.
        let mut after = before.clone();
        after.vertices.push([20_530, 12_200, 10]);
        after.triangles.push([1, 0, 4]);
        after.edges.push([
            Beyond::Nothing,
            Beyond::Link {
                navmesh: RecordId::new("pier.esp", 0x801),
                triangle: 4,
            },
            Beyond::Nothing,
        ]);
        let empty = BTreeSet::new();
        let records = repaired_records(
            &plugins,
            &around(),
            &[Repaired {
                before,
                after: &after,
                removed: &empty,
                water: &empty,
            }],
        );
        let mut record = records.into_iter().next().unwrap();
        // Its masters, itself, then the pier: every form ID it wrote still
        // names the same record.
        assert_eq!(
            record.masters,
            vec![
                "Skyrim.esm".to_owned(),
                "Docks.esp".to_owned(),
                "pier.esp".to_owned()
            ]
        );
        assert_eq!(
            record.door_entries(),
            vec![(1, 0xE48A_0A33, RecordId::new("docks.esp", 0x900))]
        );
        // Grafted with the flags of where it comes from; whether it lies in
        // a door and which edges are links stay the copy's.
        record.kept_flags.push(KeptFlags {
            triangle: 2,
            flags: flags::FOUND | flags::PREFERRED | flags::DOOR | 0b001,
        });
        let masters = [
            "Skyrim.esm".to_owned(),
            "Docks.esp".to_owned(),
            "Pier.esp".to_owned(),
        ];
        let fields = record.fields_for(&masters, "Patch.esp").unwrap();
        let patched = NavmeshData::read(&fields[0].data).unwrap();
        let link = patched.triangles[2].edges[1];
        assert_eq!(
            patched.edge_links[usize::from(link)],
            EdgeLink {
                kind: 0,
                navmesh: 0x0200_0801,
                triangle: 4
            }
        );
        assert_eq!(
            patched.triangles[2].flags,
            flags::FOUND | flags::PREFERRED | 0b010
        );
        // The docks' own door is named through the docks in the patch.
        assert_eq!(patched.doors[0].door, 0x0100_0900);
        // A patch without the pier among its masters cannot hold it.
        assert_eq!(record.fields_for(&masters[..2], "Patch.esp"), None);
    }

    #[test]
    fn a_door_triangle_is_re_attached_to_the_kept_door_of_another_plugin() {
        let (_directory, plugins) = setup();
        let near = read_plugins(&plugins, &around());
        let before = near.navmeshes.iter().find(|shape| shape.used).unwrap();
        assert_eq!(before.doors, vec![(1, RecordId::new("docks.esp", 0x900))]);
        // The docks' door is hidden; Town.esp's door stays in its place.
        let mut after = before.clone();
        after.doors = vec![(1, RecordId::new("town.esp", 0x800))];
        let empty = BTreeSet::new();
        let records = repaired_records(
            &plugins,
            &around(),
            &[Repaired {
                before,
                after: &after,
                removed: &empty,
                water: &empty,
            }],
        );
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(
            record.relinked,
            vec![Relink {
                triangle: 1,
                from: RecordId::new("docks.esp", 0x900),
                to: RecordId::new("town.esp", 0x800),
            }]
        );
        // Nothing else of the field changes.
        let field = record
            .fields
            .iter()
            .find(|f| &f.signature == b"NVNM")
            .unwrap();
        assert_eq!(NavmeshData::read(&field.data).unwrap(), docks());

        let masters = [
            "Skyrim.esm".to_owned(),
            "Docks.esp".to_owned(),
            "Town.esp".to_owned(),
        ];
        let fields = record.fields_for(&masters, "Patch.esp").unwrap();
        let written = NavmeshData::read(&fields[0].data).unwrap();
        assert_eq!(written.doors.len(), 1);
        assert_eq!(written.doors[0].door, 0x0200_0800);
        assert_eq!(written.doors[0].kind, docks().doors[0].kind);
        // Without the kept door's plugin among the masters it cannot be
        // named.
        assert_eq!(record.fields_for(&masters[..2], "Patch.esp"), None);

        // A triangle taken out names no door: nothing to re-attach.
        let removed = BTreeSet::from([1]);
        let mut cut = after.clone();
        cut.edges[0][2] = Beyond::Nothing;
        cut.edges[1] = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        let records = repaired_records(
            &plugins,
            &around(),
            &[Repaired {
                before,
                after: &cut,
                removed: &removed,
                water: &empty,
            }],
        );
        assert_eq!(records[0].relinked, Vec::new());
    }

    #[test]
    fn a_triangle_that_names_both_stacked_doors_names_the_kept_one_once() {
        let shape = |doors: Vec<(u32, RecordId)>| NavmeshShape {
            id: RecordId::new("skyrim.esm", 0x210),
            plugin: "Docks.esp".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices: Vec::new(),
            triangles: Vec::new(),
            edges: Vec::new(),
            doors,
        };
        let (hidden, kept, other) = (
            RecordId::new("docks.esp", 0x900),
            RecordId::new("town.esp", 0x800),
            RecordId::new("docks.esp", 0x901),
        );
        let before = shape(vec![
            (1, hidden.clone()),
            (1, kept.clone()),
            (0, other.clone()),
        ]);
        let after = shape(vec![(1, kept.clone()), (1, kept.clone()), (0, other)]);
        let empty = BTreeSet::new();
        let relinks = relinks_of(&Repaired {
            before: &before,
            after: &after,
            removed: &empty,
            water: &empty,
        });
        assert_eq!(
            relinks,
            vec![Relink {
                triangle: 1,
                from: hidden,
                to: kept,
            }]
        );

        // Written, the triangle names the kept door once.
        let mut data = docks();
        data.doors = vec![
            // The docks' own door, the plugin itself after its two masters.
            DoorTriangle {
                triangle: 1,
                kind: 0,
                door: 0x0200_0900,
            },
            // Town.esp's door, its second master.
            DoorTriangle {
                triangle: 1,
                kind: 0,
                door: 0x0100_0800,
            },
        ];
        let record = NavmeshRecord {
            navmesh: RecordId::new("skyrim.esm", 0x210),
            plugin: "Docks.esp".to_owned(),
            masters: vec!["Skyrim.esm".to_owned(), "Town.esp".to_owned()],
            flags: 0,
            form_version: 44,
            place: before.place.clone(),
            cell: RecordId::new("skyrim.esm", 0x200),
            grid: Some((5, 3)),
            fields: vec![Subrecord {
                signature: *b"NVNM",
                data: data.write().unwrap(),
            }],
            relinked: relinks,
            doors_out: Vec::new(),
            doors_in: Vec::new(),
            kept_flags: Vec::new(),
        };
        let masters = [
            "Skyrim.esm".to_owned(),
            "Docks.esp".to_owned(),
            "Town.esp".to_owned(),
        ];
        let fields = record.fields_for(&masters, "Patch.esp").unwrap();
        let written = NavmeshData::read(&fields[0].data).unwrap();
        assert_eq!(
            written.doors,
            vec![DoorTriangle {
                triangle: 1,
                kind: 0,
                door: 0x0200_0800,
            }]
        );
    }

    #[test]
    fn a_mesh_copied_as_it_is_keeps_its_bytes_and_changes_only_its_doors() {
        let (_directory, plugins) = setup();
        let near = read_plugins(&plugins, &around());
        let used = near.navmeshes.iter().find(|shape| shape.used).unwrap();
        let empty = BTreeSet::new();
        let mut records = repaired_records(
            &plugins,
            &around(),
            &[Repaired {
                before: used,
                after: used,
                removed: &empty,
                water: &empty,
            }],
        );
        assert_eq!(records.len(), 1);
        let record = &mut records[0];
        let field = record
            .fields
            .iter()
            .find(|f| &f.signature == b"NVNM")
            .unwrap();
        assert_eq!(field.data, docks().write().unwrap());
        assert_eq!(
            record.door_entries(),
            vec![(1, 0xE48A_0A33, RecordId::new("docks.esp", 0x900))]
        );

        // The docks' door is left out; Town.esp's door goes onto the
        // first triangle.
        record.doors_out = vec![(1, RecordId::new("docks.esp", 0x900))];
        record.doors_in = vec![AddedDoor {
            triangle: 0,
            kind: 7,
            door: RecordId::new("town.esp", 0x800),
        }];
        let masters = [
            "Skyrim.esm".to_owned(),
            "Docks.esp".to_owned(),
            "Town.esp".to_owned(),
        ];
        let fields = record.fields_for(&masters, "Patch.esp").unwrap();
        let written = NavmeshData::read(&fields[0].data).unwrap();
        assert_eq!(
            written.doors,
            vec![DoorTriangle {
                triangle: 0,
                kind: 7,
                door: 0x0200_0800,
            }]
        );
        assert_ne!(written.triangles[0].flags & flags::DOOR, 0);
        assert_eq!(written.triangles[1].flags & flags::DOOR, 0);
        // Everything else as the docks wrote it.
        assert_eq!(written.triangles[0].edges, docks().triangles[0].edges);
        assert_eq!(written.grid, docks().grid);
        // A door on a triangle the mesh does not have, or of a plugin that
        // is not a master, cannot be written.
        record.doors_in[0].triangle = 9;
        assert_eq!(record.fields_for(&masters, "Patch.esp"), None);
        record.doors_in[0].triangle = 0;
        assert_eq!(record.fields_for(&masters[..2], "Patch.esp"), None);
    }

    #[test]
    fn a_repair_that_does_not_fit_the_field_is_left_out() {
        let (_directory, plugins) = setup();
        let near = read_plugins(&plugins, &around());
        let before = near.navmeshes.iter().find(|shape| shape.used).unwrap();
        let mut after = before.clone();
        after.triangles.pop();
        after.edges.pop();
        let empty = BTreeSet::new();
        let records = repaired_records(
            &plugins,
            &around(),
            &[Repaired {
                before,
                after: &after,
                removed: &empty,
                water: &empty,
            }],
        );
        assert_eq!(records, Vec::new());
    }

    #[test]
    fn a_triangle_carried_along_is_listed_where_it_now_lies() {
        // The docks' mesh in a grid of two by two squares of 50 units.
        let mut data = docks();
        data.edge_links.clear();
        data.doors.clear();
        data.triangles[1].edges = [0, NONE, NONE];
        data.triangles[1].flags = flags::FOUND;
        data.grid = Grid {
            size: 2,
            square: [50.0, 50.0],
            min: [20_480.0, 12_288.0, 10.0],
            max: [20_580.0, 12_388.0, 10.5],
            cells: vec![vec![0, 1]; 4],
        };
        let shape = |vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>| NavmeshShape {
            id: RecordId::new("skyrim.esm", 0x210),
            plugin: "Docks.esp".to_owned(),
            used: true,
            place: Place::Interior {
                cell: RecordId::new("skyrim.esm", 0x200),
            },
            place_name: None,
            vertices,
            triangles,
            edges: vec![
                [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(1)],
                [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
            ],
            doors: Vec::new(),
        };
        let corners = vec![
            [20_480, 12_288, 10],
            [20_580, 12_288, 10],
            [20_580, 12_388, 10],
            [20_480, 12_388, 10],
        ];
        let before = shape(corners.clone(), vec![[0, 1, 2], [0, 2, 3]]);
        // Triangle 1 goes along with a moved object, on corners of its own
        // in the eastern squares, and no longer meets triangle 0.
        let mut moved_corners = corners;
        moved_corners.extend([
            [20_560, 12_300, 30],
            [20_575, 12_380, 30],
            [20_560, 12_380, 30],
        ]);
        let mut after = shape(moved_corners, vec![[0, 1, 2], [4, 5, 6]]);
        after.edges = vec![[const { Beyond::Nothing }; 3]; 2];
        let empty = BTreeSet::new();
        let mesh = Repaired {
            before: &before,
            after: &after,
            removed: &empty,
            water: &empty,
        };
        apply(&mut data, &mesh, &|_| None).unwrap();
        assert_eq!(data.triangles[1].vertices, [4, 5, 6]);
        assert_eq!(data.triangles[0].edges, [NONE; 3]);
        assert_eq!(data.vertices[5], [20_575.0, 12_380.0, 30.0]);
        // Squares row by row from the south: the west ones keep only
        // triangle 0, the east ones hold both.
        assert_eq!(
            data.grid.cells,
            vec![vec![0], vec![0, 1], vec![0], vec![0, 1]]
        );
        assert_eq!(data.grid.max[2], 30.0);
        let read = NavmeshData::read(&data.write().unwrap()).unwrap();
        assert_eq!(read.grid.cells, data.grid.cells);
    }

    #[test]
    fn form_ids_name_the_plugin_by_its_place_among_the_masters() {
        let masters = ["Skyrim.esm".to_owned(), "Docks.esp".to_owned()];
        assert_eq!(
            form_id_in(&RecordId::new("docks.esp", 0x900), &masters, "Patch.esp"),
            Some(0x0100_0900)
        );
        assert_eq!(
            form_id_in(&RecordId::new("patch.esp", 0x800), &masters, "Patch.esp"),
            Some(0x0200_0800)
        );
        assert_eq!(
            form_id_in(&RecordId::new("other.esp", 0x800), &masters, "Patch.esp"),
            None
        );
    }

    proptest! {
        #[test]
        fn never_panics_on_odd_door_changes(
            out in prop::collection::vec((any::<u16>(), 0u32..0x1000), 0..4),
            added in prop::collection::vec((any::<u16>(), any::<u32>(), 0u32..0x1000), 0..4),
        ) {
            let record = NavmeshRecord {
                navmesh: RecordId::new("skyrim.esm", 0x210),
                plugin: "Docks.esp".to_owned(),
                masters: vec!["Skyrim.esm".to_owned()],
                flags: 0,
                form_version: 44,
                place: Place::Interior { cell: RecordId::new("skyrim.esm", 0x200) },
                cell: RecordId::new("skyrim.esm", 0x200),
                grid: None,
                fields: vec![Subrecord { signature: *b"NVNM", data: docks().write().unwrap() }],
                relinked: Vec::new(),
                doors_out: out.iter().map(|(t, d)| (*t, RecordId::new("docks.esp", *d))).collect(),
                doors_in: added
                    .iter()
                    .map(|(t, kind, d)| AddedDoor { triangle: *t, kind: *kind, door: RecordId::new("docks.esp", *d) })
                    .collect(),
                kept_flags: out.iter().map(|(t, d)| KeptFlags { triangle: *t, flags: u16::try_from(*d).unwrap_or(0) }).collect(),
            };
            let masters = ["Skyrim.esm".to_owned(), "Docks.esp".to_owned()];
            if let Some(fields) = record.fields_for(&masters, "Patch.esp") {
                prop_assert!(NavmeshData::read(&fields[0].data).is_some());
            }
            let _ = record.door_entries();
        }

        #[test]
        fn never_panics_on_odd_repairs(
            removed in prop::collection::btree_set(0u32..4, 0..4),
            corners in prop::collection::vec(any::<[u8; 3]>(), 0..4),
            edges in prop::collection::vec(0u32..6, 0..12),
        ) {
            let mut data = docks();
            let written = data.write().unwrap();
            let geometry = mallet_formats_bethesda::navmesh::geometry(&written).unwrap();
            let before = NavmeshShape {
                id: RecordId::new("skyrim.esm", 0x210),
                plugin: "Docks.esp".to_owned(),
                used: true,
                place: Place::Exterior { worldspace: RecordId::new("skyrim.esm", 0x3C) },
                place_name: None,
                vertices: geometry.vertices.iter().map(|v| v.map(|value| value.round() as i32)).collect(),
                triangles: geometry.triangles.iter().map(|t| t.map(u32::from)).collect(),
                edges: vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; 2],
                doors: Vec::new(),
            };
            let mut after = before.clone();
            for corner in &corners {
                after.triangles.push(corner.map(|value| u32::from(value % 6)));
                after.edges.push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
            }
            for (slot, edge) in after.edges.iter_mut().flatten().zip(&edges) {
                *slot = Beyond::Triangle(*edge);
            }
            let water = BTreeSet::new();
            let mesh = Repaired { before: &before, after: &after, removed: &removed, water: &water };
            let _ = apply(&mut data, &mesh, &|id| form_id_in(id, &["Skyrim.esm".to_owned()], "Docks.esp"));
            let _ = data.write();
        }
    }
}
