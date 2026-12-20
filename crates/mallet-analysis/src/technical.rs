//! Technical files of a duel that a clear rule decides: English menu texts and
//! settings of the MCM Helper go to the mod that brings the plugin they
//! belong to, scripts go with the plugin that attaches them (and follow the
//! load order only where no plugin does).
//!
//! The rules read names only. What needs the files' bytes (identical
//! copies, the DLL that fits the game) is worked out where the files are
//! compared.

use std::collections::{BTreeSet, HashMap};

use mallet_core::duel::{DuelFile, TechnicalCall, TechnicalRule, Topic};

use crate::ScriptOwners;

/// The rule that applies to a file below the data directory, and the name
/// of the plugin (without ending, lower case) the file belongs to, where
/// the rule goes by one.
fn rule_of(path: &str) -> Option<(TechnicalRule, Option<String>)> {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
    if let Some(name) = lower.strip_prefix("interface/translations/") {
        let name = name.strip_suffix(".txt")?;
        if name.contains('/') {
            return None;
        }
        // `MyMod_ENGLISH`: the language comes after the last underscore.
        // Only the English text belongs to the mod with the plugin. Another
        // language may come from a translation mod, which has no plugin of
        // that name, so it is left open; so is a name with no language.
        let plugin = name
            .rsplit_once('_')
            .filter(|(_, language)| *language == "english")
            .map(|(stem, _)| stem.to_owned());
        return Some((TechnicalRule::MenuText, plugin));
    }
    if let Some(rest) = lower.strip_prefix("mcm/config/") {
        let (folder, file) = rest.split_once('/')?;
        if folder.is_empty() || file.is_empty() {
            return None;
        }
        return Some((TechnicalRule::McmSettings, Some(folder.to_owned())));
    }
    if lower.starts_with("scripts/") && matches!(extension, Some("pex" | "psc")) {
        return Some((TechnicalRule::Script, None));
    }
    None
}

/// The side whose plugin attaches the script at `path`: where plugins of
/// both sides do, the one that loads last, as it wins the record. `None`
/// where no plugin of either side attaches it (or the map was not read).
fn script_side(path: &str, stems: &[BTreeSet<String>; 2], owners: &ScriptOwners) -> Option<u8> {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let name = lower.rsplit('/').next()?;
    let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    owners.get(name)?.iter().rev().find_map(|plugin| {
        match (stems[0].contains(plugin), stems[1].contains(plugin)) {
            (true, false) => Some(0),
            (false, true) => Some(1),
            _ => None,
        }
    })
}

/// Marks each file of the files topic that a clear rule covers.
/// `stems` are the plugin names (without ending, lower case) of each of
/// the two sides; `winning` is the side the game takes the files from now.
pub(crate) fn annotate(
    files: &mut [DuelFile],
    stems: &[BTreeSet<String>; 2],
    winning: Option<u8>,
    owners: &ScriptOwners,
) {
    for file in files.iter_mut().filter(|file| file.topic == Topic::Files) {
        let Some((rule, plugin)) = rule_of(&file.path) else {
            continue;
        };
        let side = match (rule, plugin) {
            (TechnicalRule::Script, _) => script_side(&file.path, stems, owners).or(winning),
            (_, Some(plugin)) => match (stems[0].contains(&plugin), stems[1].contains(&plugin)) {
                (true, false) => Some(0),
                (false, true) => Some(1),
                _ => None,
            },
            _ => None,
        };
        file.technical = Some(TechnicalCall { rule, side });
    }
}

/// The side every file of the duel agrees on, if every file is a technical
/// one with a clear side and `counted` is all that the duel is about.
pub(crate) fn agreed_side(files: &[DuelFile], only_files: bool, counted: u32) -> Option<u8> {
    if !only_files {
        return None;
    }
    let others: Vec<&DuelFile> = files
        .iter()
        .filter(|file| file.topic == Topic::Files)
        .collect();
    if others.is_empty() || usize::try_from(counted).ok()? != others.len() {
        return None;
    }
    let mut sides = others
        .iter()
        .map(|file| file.technical.and_then(|call| call.side));
    let first = sides.next()??;
    sides.all(|side| side == Some(first)).then_some(first)
}

/// The names of the plugins of each side, without ending, lower case.
pub(crate) fn stems_by_key(
    plugins: impl Iterator<Item = (String, String)>,
) -> HashMap<String, BTreeSet<String>> {
    let mut found: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (key, plugin) in plugins {
        let lower = plugin.to_ascii_lowercase();
        let stem = lower
            .rsplit_once('.')
            .map_or(lower.as_str(), |(stem, _)| stem)
            .to_owned();
        found.entry(key).or_default().insert(stem);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> DuelFile {
        DuelFile {
            path: path.to_owned(),
            topic: Topic::Files,
            object: None,
            object_kind: None,
            technical: None,
        }
    }

    fn stems(a: &[&str], b: &[&str]) -> [BTreeSet<String>; 2] {
        let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        [set(a), set(b)]
    }

    #[test]
    fn a_menu_text_goes_to_the_mod_with_its_plugin() {
        let mut files = [file("interface/translations/SkyUI_SE_english.txt")];
        annotate(
            &mut files,
            &stems(&["other"], &["skyui_se"]),
            Some(0),
            &ScriptOwners::new(),
        );
        let call = files[0].technical;
        assert_eq!(call.map(|call| call.rule), Some(TechnicalRule::MenuText));
        assert_eq!(call.and_then(|call| call.side), Some(1));
    }

    #[test]
    fn a_text_in_another_language_may_be_a_translation_and_stays_open() {
        let mut files = [
            file("interface/translations/SkyUI_SE_german.txt"),
            file("interface/translations/skyui_se.txt"),
        ];
        annotate(
            &mut files,
            &stems(&["other"], &["skyui_se"]),
            Some(0),
            &ScriptOwners::new(),
        );
        assert!(files.iter().all(|file| {
            file.technical
                .is_some_and(|call| call.rule == TechnicalRule::MenuText && call.side.is_none())
        }));
    }

    #[test]
    fn mcm_settings_go_to_the_mod_with_the_plugin_of_their_folder() {
        let mut files = [file("MCM/Config/Frostfall/config.json")];
        annotate(
            &mut files,
            &stems(&["frostfall"], &["x"]),
            Some(1),
            &ScriptOwners::new(),
        );
        assert_eq!(files[0].technical.and_then(|call| call.side), Some(0));
    }

    #[test]
    fn a_script_has_no_side_when_the_duel_has_no_single_winner() {
        let mut files = [file("scripts/foo.pex")];
        annotate(&mut files, &stems(&[], &[]), None, &ScriptOwners::new());
        assert_eq!(agreed_side(&files, true, 1), None);
    }

    #[test]
    fn a_plugin_of_neither_or_both_sides_decides_nothing() {
        let mut files = [file("interface/translations/foo_english.txt")];
        annotate(
            &mut files,
            &stems(&["bar"], &["baz"]),
            Some(0),
            &ScriptOwners::new(),
        );
        assert_eq!(files[0].technical.and_then(|call| call.side), None);
        annotate(
            &mut files,
            &stems(&["foo"], &["foo"]),
            Some(0),
            &ScriptOwners::new(),
        );
        assert_eq!(files[0].technical.and_then(|call| call.side), None);
    }

    fn owners(list: &[(&str, &[&str])]) -> ScriptOwners {
        list.iter()
            .map(|(script, plugins)| {
                (
                    (*script).to_owned(),
                    plugins.iter().map(|plugin| (*plugin).to_owned()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_script_goes_with_the_plugin_that_attaches_it() {
        // Side 1 wins the file on load order, but only side 0's plugin
        // uses the script.
        let mut files = [file("scripts/Gate.pex"), file("Scripts/Source/gate.psc")];
        annotate(
            &mut files,
            &stems(&["gatemod"], &["other"]),
            Some(1),
            &owners(&[("gate", &["gatemod"])]),
        );
        assert!(
            files
                .iter()
                .all(|file| file.technical.and_then(|call| call.side) == Some(0))
        );
    }

    #[test]
    fn where_both_plugins_attach_a_script_the_later_one_decides() {
        let mut files = [file("scripts/gate.pex")];
        let both = owners(&[("gate", &["early", "late"])]);
        annotate(&mut files, &stems(&["early"], &["late"]), Some(0), &both);
        assert_eq!(files[0].technical.and_then(|call| call.side), Some(1));
        annotate(&mut files, &stems(&["late"], &["early"]), Some(1), &both);
        assert_eq!(files[0].technical.and_then(|call| call.side), Some(0));
    }

    #[test]
    fn a_script_no_plugin_of_the_sides_attaches_follows_the_load_order() {
        let mut files = [file("scripts/gate.pex")];
        annotate(
            &mut files,
            &stems(&["a"], &["b"]),
            Some(1),
            &owners(&[("gate", &["third"])]),
        );
        assert_eq!(files[0].technical.and_then(|call| call.side), Some(1));
    }
    #[test]
    fn scripts_follow_the_load_order() {
        let mut files = [file("scripts/foo.pex"), file("Scripts/Source/foo.psc")];
        annotate(&mut files, &stems(&[], &[]), Some(1), &ScriptOwners::new());
        assert!(
            files
                .iter()
                .all(|file| file.technical.and_then(|call| call.side) == Some(1))
        );
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut files = [file("sound/fx/a.xwm"), file("skse/plugins/x.dll")];
        annotate(&mut files, &stems(&[], &[]), Some(0), &ScriptOwners::new());
        assert!(files.iter().all(|file| file.technical.is_none()));
    }

    #[test]
    fn a_duel_agrees_only_when_every_file_does() {
        let mut files = [
            file("interface/translations/a_english.txt"),
            file("scripts/a.pex"),
        ];
        annotate(
            &mut files,
            &stems(&["a"], &[]),
            Some(0),
            &ScriptOwners::new(),
        );
        assert_eq!(agreed_side(&files, true, 2), Some(0));
        // A file the duel is about but did not list.
        assert_eq!(agreed_side(&files, true, 3), None);
        assert_eq!(agreed_side(&files, false, 2), None);
        annotate(
            &mut files,
            &stems(&["a"], &[]),
            Some(1),
            &ScriptOwners::new(),
        );
        assert_eq!(agreed_side(&files, true, 2), None);
    }

    mod never_panics {
        use proptest::prelude::*;

        use super::super::rule_of;

        proptest! {
            #[test]
            fn any_path_is_read(path in ".{0,80}") {
                let _ = rule_of(&path);
            }
        }
    }
}
