//! The override of the navigation info map (`NAVI`) that goes with the
//! navigation meshes a plugin changes or lays (ADR 0119).
//!
//! The game's long ways run over the info map, not over the meshes: it
//! says which meshes join which, through which doors, and roughly where
//! each lies. A changed mesh with a stale entry can let a character plan a
//! way the mesh then refuses. Every plugin's `NAVI` holds only the entries
//! of the meshes it changed, and the game merges them by mesh; so the
//! override written here holds exactly the entries of the meshes the plugin
//! writes, made from the meshes ([`Info::derived`]), and a copy of the
//! precomputed paths (`NVPP`) of the version the game uses, which every
//! override carries whole. What the meshes do not give (the flags and the
//! island data of an entry) stays as the game had it. Nothing here writes
//! a file.

use std::collections::BTreeMap;
use std::path::PathBuf;

use mallet_core::facts::RecordId;
use mallet_formats_bethesda::navi::{Info, Navi, Precomputed};
use mallet_formats_bethesda::navmesh_write::NavmeshData;
use mallet_formats_bethesda::plugin::{self, Signature};
use mallet_formats_bethesda::plugin_write::WrittenRecord;

use crate::navmesh_records::form_id_in;
use crate::records::record_id;

const NAVI: Signature = *b"NAVI";

/// Precomputed paths: the paths, and the road markers with their index.
type NamedPaths = (Vec<Vec<RecordId>>, Vec<(RecordId, u32)>);

/// What the active plugins' info maps say, as the game merges them: for
/// each mesh the entry of the last plugin that has one, and the
/// precomputed paths of the last plugin that has any.
#[derive(Debug, Clone, Default)]
pub struct Source {
    /// The record the map is, with its flags.
    record: Option<(RecordId, u32)>,
    /// The entry the game uses for each mesh.
    entries: BTreeMap<RecordId, Info>,
    /// The precomputed paths, their meshes named by plugin.
    paths: Option<NamedPaths>,
}

/// Reads the info maps of `plugins` (name and file, in load order).
/// A plugin whose map cannot be read is left out.
pub fn read(plugins: &[(String, PathBuf)]) -> Source {
    let mut source = Source::default();
    for (name, path) in plugins {
        let Ok(file) = std::fs::File::open(path) else {
            continue;
        };
        let Ok(read) = plugin::read(&mut std::io::BufReader::new(file), &[NAVI]) else {
            continue;
        };
        let masters = &read.header.masters;
        for record in &read.records {
            let Some(navi) = Navi::read(record) else {
                continue;
            };
            source.record = Some((record_id(record.form_id, masters, name), record.flags));
            for info in navi.infos {
                let id = record_id(info.navmesh, masters, name);
                source.entries.insert(id, info);
            }
            if let Some(precomputed) = navi.precomputed {
                let named = |form_id: &u32| record_id(*form_id, masters, name);
                source.paths = Some((
                    precomputed
                        .paths
                        .iter()
                        .map(|path| path.iter().map(named).collect())
                        .collect(),
                    precomputed
                        .road_markers
                        .iter()
                        .map(|(mesh, index)| (named(mesh), *index))
                        .collect(),
                ));
            }
        }
    }
    source
}

/// `masters` and the plugins the override needs besides: the one that
/// defines the info map and those its precomputed paths name, in load
/// order. Unchanged if `needed` is false or the game has no info map.
pub fn masters_with(
    masters: Vec<String>,
    source: &Source,
    plugins: &[(String, PathBuf)],
    needed: bool,
) -> Vec<String> {
    let Some((record, _)) = source.record.as_ref().filter(|_| needed) else {
        return masters;
    };
    let mut all = masters;
    let named = source.paths.iter().flat_map(|(paths, markers)| {
        paths
            .iter()
            .flatten()
            .chain(markers.iter().map(|(mesh, _)| mesh))
    });
    for id in std::iter::once(record).chain(named) {
        let name = plugins
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(&id.plugin))
            .map_or(id.plugin.as_str(), |(known, _)| known.as_str());
        if !all.iter().any(|known| known.eq_ignore_ascii_case(name)) {
            all.push(name.to_owned());
        }
    }
    let position = |name: &str| {
        plugins
            .iter()
            .position(|(known, _)| known.eq_ignore_ascii_case(name))
            .unwrap_or(usize::MAX)
    };
    all.sort_by_key(|name| position(name));
    all
}

/// The override of the info map for `meshes`, the navigation mesh records
/// a plugin named `own` with `masters` writes. `None` if the game has no
/// info map, a mesh cannot be read, or something the map names belongs to
/// a plugin that is not among the masters: then the plugin goes without
/// one, as before.
pub fn record(
    source: &Source,
    masters: &[String],
    own: &str,
    meshes: &[WrittenRecord],
) -> Option<WrittenRecord> {
    let (record, flags) = source.record.as_ref()?;
    let mut infos = Vec::new();
    for mesh in meshes.iter().filter(|mesh| mesh.signature == *b"NAVM") {
        let data = NavmeshData::read(mesh.first(b"NVNM")?)?;
        let old = source.entries.get(&record_id(mesh.form_id, masters, own));
        infos.push(Info::derived(mesh.form_id, &data, old)?);
    }
    if infos.is_empty() {
        return None;
    }
    infos.sort_by_key(|info| info.navmesh);
    infos.dedup_by_key(|info| info.navmesh);
    let id = |id: &RecordId| form_id_in(id, masters, own);
    let precomputed = match &source.paths {
        None => None,
        Some((paths, markers)) => Some(Precomputed {
            paths: paths
                .iter()
                .map(|path| path.iter().map(id).collect::<Option<Vec<_>>>())
                .collect::<Option<_>>()?,
            road_markers: markers
                .iter()
                .map(|(mesh, index)| Some((id(mesh)?, *index)))
                .collect::<Option<_>>()?,
        }),
    };
    let navi = Navi {
        editor_id: None,
        version: mallet_formats_bethesda::navi::VERSION,
        infos,
        precomputed,
        deleted: None,
    };
    Some(WrittenRecord {
        signature: NAVI,
        form_id: id(record)?,
        flags: *flags,
        form_version: 0,
        subrecords: navi.fields()?,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use mallet_formats_bethesda::fixture::{self, RecordSpec};
    use mallet_formats_bethesda::navi::{Island, Place};
    use mallet_formats_bethesda::plugin_write::WrittenRecord;

    use super::*;
    use crate::navmesh_records::tests::docks;

    /// A `Skyrim.esm` whose info map knows mesh 0x210 as an island and has
    /// one precomputed path over it and the mesh 0xAAA.
    pub(crate) fn game_map() -> Vec<u8> {
        let old = Info {
            navmesh: 0x0000_0210,
            flags: 0x20,
            location: [0.0; 3],
            preferred: 0.0,
            edge_links: Vec::new(),
            preferred_links: Vec::new(),
            door_links: Vec::new(),
            island: Some(Island {
                min: [0.0; 3],
                max: [1.0; 3],
                triangles: vec![[0, 1, 2]],
                vertices: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            }),
            cell_checksum: 0xA5E9_A03C,
            world: 0x3C,
            place: Place::Grid { y: 3, x: 5 },
        };
        let navi = Navi {
            editor_id: None,
            version: 12,
            infos: vec![old],
            precomputed: Some(Precomputed {
                paths: vec![vec![0x210, 0xAAA]],
                road_markers: vec![(0xAAA, 4)],
            }),
            deleted: None,
        };
        let mut spec = RecordSpec::new(*b"NAVI", 0x0001_2FB8);
        for field in navi.fields().unwrap() {
            spec = spec.with(field.signature, field.data);
        }
        fixture::plugin(&[], 0, &[(*b"NAVI", vec![spec])])
    }

    fn mesh_record() -> WrittenRecord {
        WrittenRecord {
            signature: *b"NAVM",
            form_id: 0x0000_0210,
            flags: 0,
            form_version: 0,
            subrecords: vec![mallet_formats_bethesda::plugin::Subrecord {
                signature: *b"NVNM",
                data: docks().write().unwrap(),
            }],
        }
    }

    #[test]
    fn a_written_mesh_gets_an_entry_that_keeps_what_the_game_had() {
        let (_directory, plugins) = crate::test_support::plugin_files(&[
            ("Skyrim.esm", game_map()),
            ("Docks.esp", fixture::plugin(&["Skyrim.esm"], 0, &[])),
        ]);
        let source = read(&plugins);
        let masters = masters_with(vec!["Docks.esp".to_owned()], &source, &plugins, true);
        assert_eq!(
            masters,
            vec!["Skyrim.esm".to_owned(), "Docks.esp".to_owned()]
        );

        let own = "Mod Mallet - Paths.esp";
        let written = record(&source, &masters, own, &[mesh_record()]).unwrap();
        assert_eq!(written.signature, *b"NAVI");
        assert_eq!(written.form_id, 0x0001_2FB8);
        let navi = Navi::read(&plugin::Record {
            signature: written.signature,
            form_id: written.form_id,
            flags: 0,
            subrecords: written.subrecords,
            groups: Vec::new(),
        })
        .unwrap();
        let [info] = navi.infos.as_slice() else {
            panic!("one entry");
        };
        assert_eq!(info.navmesh, 0x0000_0210);
        // Kept from the game's entry.
        assert_eq!(info.flags, 0x20);
        assert!(info.island.is_some());
        // Made from the mesh: its link, door, place and mean vertex.
        assert_eq!(info.edge_links, vec![0x0000_0AAA]);
        assert_eq!(info.door_links, vec![(0xE48A_0A33, 0x0100_0900)]);
        assert_eq!(info.place, Place::Grid { y: 3, x: 5 });
        assert_eq!(info.location, [20_530.0, 12_338.0, 10.125]);
        // The game's precomputed paths, renumbered for the plugin.
        let precomputed = navi.precomputed.unwrap();
        assert_eq!(precomputed.paths, vec![vec![0x210, 0xAAA]]);
        assert_eq!(precomputed.road_markers, vec![(0xAAA, 4)]);
    }

    /// A mesh like the docks' whose one link leads to `other`.
    fn linked_to(form_id: u32, other: u32) -> WrittenRecord {
        let mut data = docks();
        data.edge_links[0].navmesh = other;
        WrittenRecord {
            signature: *b"NAVM",
            form_id,
            flags: 0,
            form_version: 0,
            subrecords: vec![mallet_formats_bethesda::plugin::Subrecord {
                signature: *b"NVNM",
                data: data.write().unwrap(),
            }],
        }
    }

    #[test]
    fn a_neighbour_of_a_new_mesh_lists_it_and_the_new_mesh_lists_the_neighbour() {
        let (_directory, plugins) =
            crate::test_support::plugin_files(&[("Skyrim.esm", game_map())]);
        let source = read(&plugins);
        let masters = vec!["Skyrim.esm".to_owned()];
        // The game's mesh 0x210, changed by a link onto the new mesh, which
        // the plugin itself defines (index 1 of its form IDs).
        let new = 0x0100_0800;
        let written = record(
            &source,
            &masters,
            "x.esp",
            &[linked_to(0x0000_0210, new), linked_to(new, 0x0000_0210)],
        )
        .unwrap();
        let navi = Navi::read(&plugin::Record {
            signature: written.signature,
            form_id: written.form_id,
            flags: 0,
            subrecords: written.subrecords,
            groups: Vec::new(),
        })
        .unwrap();
        let entry = |mesh: u32| navi.infos.iter().find(|info| info.navmesh == mesh).unwrap();
        // The neighbour keeps what the game knew of it and now lists the
        // new mesh among those it joins.
        assert_eq!(entry(0x0000_0210).edge_links, vec![new]);
        assert_eq!(entry(0x0000_0210).flags, 0x20);
        assert!(entry(0x0000_0210).island.is_some());
        // The new mesh lists the neighbour; it has no old entry to keep.
        assert_eq!(entry(new).edge_links, vec![0x0000_0210]);
        assert_eq!(entry(new).flags, 0);
    }

    #[test]
    fn nothing_is_written_without_an_info_map_or_without_meshes() {
        let (_directory, plugins) =
            crate::test_support::plugin_files(&[("Skyrim.esm", fixture::plugin(&[], 0, &[]))]);
        let source = read(&plugins);
        let masters = vec!["Skyrim.esm".to_owned()];
        assert_eq!(
            masters_with(masters.clone(), &source, &plugins, true),
            masters
        );
        assert!(record(&source, &masters, "x.esp", &[mesh_record()]).is_none());

        let (_directory, plugins) =
            crate::test_support::plugin_files(&[("Skyrim.esm", game_map())]);
        let source = read(&plugins);
        assert!(record(&source, &masters, "x.esp", &[]).is_none());
    }
}
