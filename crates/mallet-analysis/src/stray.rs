//! Plugins in the game's Data folder that no mod manager put there
//!.
//!
//! The game loads such a plugin all the same. Most often it is a copy from
//! before the mod manager, or a mod put there by hand: an old copy of a mod
//! the manager now installs again, which then fights with it.
//!
//! Only reported where the mod manager says which mod brought the other
//! plugins; without that, every plugin would look stray.

use mallet_core::{Finding, GamePath, Subject, kinds};

use crate::{Analysis, Context};

/// How many plugin names a finding names in its list.
const EXAMPLE_LIMIT: usize = 10;

/// Reports plugins the game loads that no mod manager deployed.
pub struct StrayPlugins;

impl Analysis for StrayPlugins {
    fn id(&self) -> &'static str {
        "stray-plugins"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        let facts = context.facts;
        // Nothing is known about the game's own plugins: say nothing.
        if facts.game_plugins.is_empty() {
            return Vec::new();
        }
        let known = |plugin: &mallet_core::facts::PluginFacts| {
            context.mods.provider_of(&plugin.path).is_some()
        };
        // Without a single deployed plugin the manager tells nothing.
        if !facts.plugins.iter().any(known) {
            return Vec::new();
        }
        facts
            .plugins
            .iter()
            .filter(|plugin| {
                let name = plugin.name.to_lowercase();
                !known(plugin)
                    && !facts.game_plugins.contains(&name)
                    && !mallet_core::patch::is_own_plugin(&plugin.name)
                    && crate::generated::generator(&plugin.name).is_none()
            })
            .map(|plugin| {
                let stem = plugin_stem(&plugin.name).to_lowercase();
                // Archives named after the plugin that no mod manager put
                // there either.
                let mut files: Vec<String> = facts
                    .archives
                    .iter()
                    .filter(|archive| {
                        let name = archive.path.file_name().to_lowercase();
                        // The game loads `stem.bsa` and `stem - Part.bsa`,
                        // not every archive that begins with the same letters.
                        let archive_stem = plugin_stem(&name);
                        (archive_stem == stem || archive_stem.starts_with(&format!("{stem} - ")))
                            && context.mods.provider_of(&archive.path).is_none()
                            && name
                                .rsplit_once('.')
                                .is_some_and(|(_, extension)| extension == "bsa")
                    })
                    .map(|archive| archive.path.file_name().to_owned())
                    .collect();
                files.sort_unstable();
                files.insert(0, plugin.name.clone());
                let twin = context
                    .mods
                    .switched_off_with(&plugin.path)
                    .first()
                    .map_or_else(String::new, |mod_ref| mod_ref.name.clone());
                let listed: Vec<&str> = files
                    .iter()
                    .take(EXAMPLE_LIMIT)
                    .map(String::as_str)
                    .collect();
                Finding::new(
                    &kinds::PLUGINS_STRAY_IN_DATA,
                    Subject::File {
                        path: GamePath::new("data").join(&plugin.name),
                    },
                )
                .with_arg("plugin", plugin.name.clone())
                .with_arg("fileCount", i64::try_from(files.len()).unwrap_or(i64::MAX))
                .with_arg("files", listed.join(", "))
                .with_arg("fileList", listed.join("\n"))
                .with_arg("twinCount", i64::from(!twin.is_empty()))
                .with_arg("twin", twin)
            })
            .collect()
    }
}

/// A plugin's file name without its extension.
fn plugin_stem(plugin: &str) -> &str {
    plugin.rsplit_once('.').map_or(plugin, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::PluginFacts;
    use mallet_core::{ArgValue, Facts};

    use super::*;
    use crate::assets::testing::Mods;

    fn plugin(name: &str) -> PluginFacts {
        PluginFacts {
            name: name.to_owned(),
            path: GamePath::new("data").join(name),
            masters: Vec::new(),
            npcs: Vec::new(),
        }
    }

    fn setup(plugins: &[&str]) -> Facts {
        Facts {
            plugins: plugins.iter().map(|name| plugin(name)).collect(),
            game_plugins: vec!["skyrim.esm".to_owned()],
            ..Facts::default()
        }
    }

    fn run(facts: &Facts, mods: &Mods) -> Vec<Finding> {
        StrayPlugins.run(&Context::new(facts, mods))
    }

    #[test]
    fn a_plugin_no_manager_deployed_is_stray() {
        let facts = setup(&["Skyrim.esm", "Deployed.esp", "Immersive Citizens.esp"]);
        let mods = Mods(vec![("data/deployed.esp", "Deployed")]);
        let found = run(&facts, &mods);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].args.get("plugin"),
            Some(&ArgValue::from("Immersive Citizens.esp".to_owned()))
        );
        assert_eq!(found[0].kind, kinds::PLUGINS_STRAY_IN_DATA.id);
    }

    #[test]
    fn the_games_generated_and_own_plugins_are_not_stray() {
        let facts = setup(&[
            "Skyrim.esm",
            "Deployed.esp",
            "DynDOLOD.esp",
            "Mod Mallet - Moves.esp",
        ]);
        let mods = Mods(vec![("data/deployed.esp", "Deployed")]);
        assert_eq!(run(&facts, &mods), Vec::new());
    }

    #[test]
    fn a_manager_that_deployed_nothing_tells_nothing() {
        let facts = setup(&["Skyrim.esm", "Alone.esp"]);
        assert_eq!(run(&facts, &Mods(Vec::new())), Vec::new());
    }

    #[test]
    fn unknown_game_plugins_say_nothing() {
        let mut facts = setup(&["Skyrim.esm", "Deployed.esp", "Other.esp"]);
        facts.game_plugins.clear();
        let mods = Mods(vec![("data/deployed.esp", "Deployed")]);
        assert_eq!(run(&facts, &mods), Vec::new());
    }

    #[test]
    fn only_archives_of_the_plugins_name_belong_to_it() {
        let mut facts = setup(&["Skyrim.esm", "Deployed.esp", "Dawn.esp"]);
        for name in ["Dawn.bsa", "Dawn - Textures.bsa", "Dawnguard.bsa"] {
            facts.archives.push(mallet_core::facts::ArchiveFacts {
                path: GamePath::new("data").join(name),
                files: Vec::new(),
            });
        }
        let mods = Mods(vec![("data/deployed.esp", "Deployed")]);
        let found = run(&facts, &mods);
        let [finding] = found.as_slice() else {
            panic!("expected one finding, got {found:?}");
        };
        assert_eq!(finding.args["fileCount"], ArgValue::Number(3));
    }
}
