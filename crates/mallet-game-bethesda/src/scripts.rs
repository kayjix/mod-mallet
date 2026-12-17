//! Which plugin attaches which script (ADR 0029, scripts follow the plugin
//! that uses them).
//!
//! A script of a mod does something only because a record of a plugin
//! names it in its `VMAD` field. Two mods that both bring `foo.pex` are
//! therefore best settled by the plugin that attaches it: the script goes
//! with the plugin, not with the load order of the loose files.
//!
//! Only reads. Scripts attached to placed references (`REFR`, `ACHR`) in
//! cells are not looked at: reading every cell of every plugin costs far
//! more than the rest, and a script of a placed reference nearly always
//! belongs to a quest or base object of the same plugin as well.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use mallet_formats_bethesda::plugin::{self, Signature};

use crate::anchors::script_names;

/// The top-level groups whose records may carry scripts.
const GROUPS: [Signature; 29] = [
    *b"QUST", *b"NPC_", *b"ACTI", *b"DOOR", *b"CONT", *b"FURN", *b"WEAP", *b"ARMO", *b"ALCH",
    *b"BOOK", *b"MISC", *b"INGR", *b"LIGH", *b"FLOR", *b"SCRL", *b"AMMO", *b"KEYM", *b"SLGM",
    *b"PERK", *b"SPEL", *b"MGEF", *b"TACT", *b"TREE", *b"APPA", *b"PACK", *b"SCEN", *b"ENCH",
    *b"EXPL", *b"HAZD",
];

/// The groups whose nested groups hold records that carry scripts: the
/// lines of dialogue.
const NESTED: [Signature; 1] = [*b"DIAL"];

/// The records inside [`NESTED`] that carry scripts.
const NESTED_RECORDS: [Signature; 1] = [*b"INFO"];

/// The names, in lower case and without ending, of the scripts the records
/// of the plugin at `path` attach; empty where it cannot be read.
pub fn scripts_of_plugin(path: &Path) -> BTreeSet<String> {
    let Ok(file) = File::open(path) else {
        return BTreeSet::new();
    };
    let request = plugin::Request {
        flat: &GROUPS,
        nested: &NESTED,
        nested_records: &NESTED_RECORDS,
        nested_overrides: &[],
    };
    let Ok(plugin) = plugin::read_request(&mut BufReader::new(file), &request) else {
        return BTreeSet::new();
    };
    plugin
        .records
        .iter()
        .filter_map(|record| {
            record
                .first(b"VMAD")
                .map(|data| script_names(data, &record.signature == b"QUST"))
        })
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_damaged_plugin_attaches_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(scripts_of_plugin(&dir.path().join("Missing.esp")).is_empty());
        let junk = dir.path().join("Junk.esp");
        std::fs::write(&junk, b"not a plugin").unwrap();
        assert!(scripts_of_plugin(&junk).is_empty());
    }

    #[test]
    fn the_scripts_a_plugin_attaches_are_read_from_its_records() {
        use mallet_formats_bethesda::fixture::{self, RecordSpec};
        let mut vmad = vec![5, 0, 2, 0, 1, 0];
        let name = b"MyQuestScript";
        vmad.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
        vmad.extend(name);
        vmad.extend([0, 0, 0]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Quest.esp");
        std::fs::write(
            &path,
            fixture::plugin(
                &["Skyrim.esm"],
                0,
                &[(
                    *b"QUST",
                    vec![RecordSpec::new(*b"QUST", 0x0000_0800).with(*b"VMAD", vmad)],
                )],
            ),
        )
        .unwrap();
        assert_eq!(
            scripts_of_plugin(&path).into_iter().collect::<Vec<_>>(),
            ["myquestscript"]
        );
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]

        /// A file of any bytes attaches some scripts or none; reading it
        /// never panics.
        #[test]
        fn a_file_of_any_bytes_is_read_or_declined(
            bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..400),
        ) {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("Any.esp");
            std::fs::write(&path, &bytes).unwrap();
            let _ = scripts_of_plugin(&path);
        }

        /// The same for the field the names are read from.
        #[test]
        fn a_field_of_any_bytes_names_some_scripts_or_none(
            data in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..400),
            quest in proptest::prelude::any::<bool>(),
        ) {
            let _ = script_names(&data, quest);
        }
    }
}
