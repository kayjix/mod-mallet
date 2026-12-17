//! The characters placed in the world (`ACHR`): who they are and what
//! they do, for showing them where they stand and carrying them along with
//! what they stand on (package 16).
//!
//! A placed character is a reference to a base character (`NPC_`). The
//! base has an internal name, often a name players see, and a list of
//! packages (`PKID`) that tell what it does: the first package's internal
//! name is the best short answer ("`SolitudeDockWorkerSweep`").

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use mallet_core::facts::RecordId;
use mallet_formats_bethesda::plugin::{self, Record, Signature};

use super::AreaObject;
use crate::records::{FLAG_DELETED, editor_id, record_id, spelt_name};

/// The records read: characters and the packages they follow.
const TYPES: [Signature; 2] = [*b"NPC_", *b"PACK"];

/// What is known of a base character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcBase {
    /// Its internal name.
    pub editor_id: Option<String>,
    /// The name players see, where the plugin spells it out.
    pub name: Option<String>,
    /// The internal name of the first package it follows: what it does.
    pub package: Option<String>,
}

/// A character placed in the world, with what is known of its base.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaCharacter {
    /// The placed reference; `base` is the base character.
    pub object: AreaObject,
    /// Who it is, where the base could be read.
    pub base: Option<NpcBase>,
}

/// A base character as one plugin writes it, before its package is named.
struct Read {
    editor_id: Option<String>,
    name: Option<String>,
    package: Option<RecordId>,
}

/// The base characters of `plugins` (name and file, in load order), in the
/// versions the game uses. A plugin that cannot be read is skipped.
pub(super) fn read_npcs(plugins: &[(String, PathBuf)]) -> HashMap<RecordId, NpcBase> {
    let mut bases: HashMap<RecordId, Option<Read>> = HashMap::new();
    let mut packages: HashMap<RecordId, String> = HashMap::new();
    for (name, path) in plugins {
        let Ok(file) = File::open(path) else {
            continue;
        };
        let Ok(found) = plugin::read(&mut BufReader::new(file), &TYPES) else {
            continue;
        };
        let masters = &found.header.masters;
        let localized = found.header.is_localized;
        for record in &found.records {
            let id = record_id(record.form_id, masters, name);
            match &record.signature {
                b"PACK" => {
                    if let Some(editor_id) = editor_id(record) {
                        packages.insert(id, editor_id);
                    }
                }
                b"NPC_" => {
                    let read = (record.flags & FLAG_DELETED == 0)
                        .then(|| read_base(record, masters, name, localized));
                    bases.insert(id, read);
                }
                _ => {}
            }
        }
    }
    bases
        .into_iter()
        .filter_map(|(id, read)| {
            let read = read?;
            Some((
                id,
                NpcBase {
                    editor_id: read.editor_id,
                    name: read.name,
                    package: read
                        .package
                        .and_then(|package| packages.get(&package).cloned()),
                },
            ))
        })
        .collect()
}

/// A base character record as this version writes it.
fn read_base(record: &Record, masters: &[String], plugin_name: &str, localized: bool) -> Read {
    let package = record
        .subrecords
        .iter()
        .find(|field| &field.signature == b"PKID")
        .and_then(|field| field.data.get(..4))
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .map(u32::from_le_bytes)
        .filter(|id| *id != 0)
        .map(|id| record_id(id, masters, plugin_name));
    Read {
        editor_id: editor_id(record),
        name: spelt_name(record, localized),
        package,
    }
}
