//! Active plugins that build on a plugin which is not installed.
//!
//! A plugin names the plugins it builds on, its masters. The game loads
//! them first and closes while starting if one of them is not there. This
//! happens when a patch for two mods is installed and one of the two is
//! not, or when a mod was removed and its patches stayed.
//!
//! Only a master whose file is gone is reported. A master that is
//! installed but switched off is left to the mod manager, which shows it.
//!
//! Each finding recommends the way out that fits the plugin first (see
//! [`crate::removal`]):
//!
//! * the plugin came from an option of its mod's installer: run the
//!   installer again, which leaves the option out;
//! * every plugin of its mod loses a master: the mod is only a patch for
//!   what is gone, so switch the mod off;
//! * otherwise switch off only this plugin, and what builds on it.
//!
//! Then switching the mod that has the missing master back on, where the
//! mod manager keeps it switched off, and last switching off the whole mod
//! the plugin comes from.

use std::collections::HashSet;

use mallet_core::{Action, Finding, GamePath, ModRef, Subject, kinds};

use crate::dependencies::stranded_positions;
use crate::{Analysis, Context, examples};

/// How many missing masters a finding names.
const EXAMPLE_LIMIT: usize = 5;

/// Reports active plugins with a master that is not installed.
pub struct MissingMasters;

impl Analysis for MissingMasters {
    fn id(&self) -> &'static str {
        "missing-masters"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        let plugins = &context.facts.plugins;
        let active: HashSet<String> = plugins
            .iter()
            .map(|plugin| plugin.name.to_lowercase())
            .collect();
        let is_there = |master: &str| {
            active.contains(&master.to_lowercase())
                || context.assets.is_loose(&GamePath::new("data").join(master))
        };
        let stranded = stranded(plugins, &is_there);
        let removal = context.removal();

        plugins
            .iter()
            .enumerate()
            .filter_map(|(position, plugin)| {
                let missing: Vec<&str> = plugin
                    .masters
                    .iter()
                    .map(String::as_str)
                    .filter(|master| !is_there(master))
                    .collect();
                if missing.is_empty() {
                    return None;
                }
                let provider = context.mods.provider_of(&plugin.path);
                let unfit = provider
                    .as_ref()
                    .and_then(|mod_ref| removal.unfit_of(mod_ref))
                    .filter(|unfit| unfit.leaves_out(&plugin.name));
                let patch_mod = provider
                    .as_ref()
                    .filter(|mod_ref| only_patches(context, mod_ref, &stranded));

                let (way_out, first) = first_way(plugins, position, unfit, patch_mod);
                let mut actions = vec![first];
                let mut sources: Vec<ModRef> = Vec::new();
                for source in missing
                    .iter()
                    .filter_map(|master| removal.missing(master))
                    .flat_map(|known| &known.sources)
                {
                    if !sources.contains(source) {
                        sources.push(source.clone());
                    }
                }
                actions.extend(sources.iter().map(|source| Action::EnableMod {
                    mod_ref: source.clone(),
                }));
                if let Some(mod_ref) = provider.as_ref().filter(|_| patch_mod.is_none()) {
                    actions.push(Action::DisableMod {
                        mod_ref: mod_ref.clone(),
                    });
                }
                let options = removal
                    .origin(&plugin.name)
                    .filter(|_| unfit.is_some())
                    .map_or_default(|origin| origin.options.join(", "));
                let page = missing
                    .iter()
                    .filter_map(|master| removal.missing(master))
                    .find_map(|known| known.page.clone())
                    .unwrap_or_default();
                let master_mods = sources
                    .iter()
                    .map(|source| source.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");

                let mut finding = Finding::new(
                    &kinds::PLUGINS_MASTER_MISSING,
                    Subject::File {
                        path: plugin.path.clone(),
                    },
                )
                .with_arg("plugin", plugin.name.as_str())
                .with_arg("count", i64::try_from(missing.len()).unwrap_or(i64::MAX))
                .with_arg("masters", examples(missing.iter().copied(), EXAMPLE_LIMIT))
                .with_arg("wayOut", way_out)
                .with_arg(
                    "wayOutMod",
                    unfit
                        .map(|unfit| &unfit.mod_ref)
                        .or(patch_mod)
                        .map_or("", |mod_ref| mod_ref.name.as_str()),
                )
                .with_arg("options", options)
                .with_arg("masterMods", master_mods)
                .with_arg("masterPage", page)
                .with_arg("gone", removal.gone_of(missing.iter().copied()))
                .with_provider(provider);
                for action in actions {
                    finding = finding.with_action(action);
                }
                Some(finding)
            })
            .collect()
    }
}

/// The positions of the plugins that lose a master, and of those that
/// build on them: all of them would have to go. A master counts as lost
/// by the same test the findings use.
fn stranded(
    plugins: &[mallet_core::facts::PluginFacts],
    is_there: &dyn Fn(&str) -> bool,
) -> HashSet<usize> {
    let losing: Vec<usize> = plugins
        .iter()
        .enumerate()
        .filter(|(_, plugin)| plugin.masters.iter().any(|master| !is_there(master)))
        .map(|(position, _)| position)
        .collect();
    let mut stranded: HashSet<usize> = losing.iter().copied().collect();
    stranded.extend(stranded_positions(plugins, &losing));
    stranded
}

/// The way out recommended first, by name, and its action: the reinstall
/// that leaves the plugin out, switching off a mod that is only patches,
/// or switching off the plugin and what builds on it.
fn first_way(
    plugins: &[mallet_core::facts::PluginFacts],
    position: usize,
    unfit: Option<&crate::removal::Unfit>,
    patch_mod: Option<&ModRef>,
) -> (&'static str, Action) {
    if let Some(action) = unfit.and_then(crate::removal::Unfit::action) {
        return ("reinstall", action);
    }
    if let Some(mod_ref) = patch_mod {
        return (
            "patch-mod",
            Action::DisableMod {
                mod_ref: mod_ref.clone(),
            },
        );
    }
    let mut off: Vec<String> = plugins
        .get(position)
        .map(|plugin| plugin.name.clone())
        .into_iter()
        .collect();
    off.extend(
        stranded_positions(plugins, &[position])
            .into_iter()
            .filter_map(|other| plugins.get(other))
            .map(|other| other.name.clone()),
    );
    ("plugin", Action::DisablePlugins { plugins: off })
}

/// Whether every active plugin of `mod_ref` is among the `stranded` ones:
/// the mod is only a patch for what is gone. Its plugins are those the mod
/// manager keeps for it, else those the load order credits to it.
fn only_patches(context: &Context<'_>, mod_ref: &ModRef, stranded: &HashSet<usize>) -> bool {
    let plugins = &context.facts.plugins;
    let kept: Option<HashSet<String>> = context.mods.staged_files(mod_ref).map(|files| {
        files
            .iter()
            .map(|path| path.file_name().to_lowercase())
            .collect()
    });
    let own: Vec<usize> = plugins
        .iter()
        .enumerate()
        .filter(|(_, plugin)| match &kept {
            Some(kept) => kept.contains(&plugin.name.to_lowercase()),
            None => context.mods.provider_of(&plugin.path).as_ref() == Some(mod_ref),
        })
        .map(|(position, _)| position)
        .collect();
    !own.is_empty() && own.iter().all(|position| stranded.contains(position))
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::PluginFacts;
    use mallet_core::{ArgValue, Confidence, Facts, NoModSource, Severity};

    use super::*;
    use crate::run_all;

    fn plugin(name: &str, masters: &[&str]) -> PluginFacts {
        PluginFacts {
            name: name.to_owned(),
            path: GamePath::new("data").join(name),
            masters: masters.iter().map(|master| (*master).to_owned()).collect(),
            npcs: Vec::new(),
        }
    }

    #[test]
    fn a_patch_whose_mod_is_gone_is_reported() {
        let facts = Facts {
            plugins: vec![
                plugin("Skyrim.esm", &[]),
                plugin("City.esp", &["Skyrim.esm"]),
                plugin(
                    "City - Dungeons Patch.esp",
                    &["Skyrim.esm", "City.esp", "Dungeons.esp"],
                ),
            ],
            ..Facts::default()
        };
        let findings = run_all(&Context::new(&facts, &NoModSource));

        let [finding] = findings.as_slice() else {
            panic!("expected one finding, got {findings:?}");
        };
        assert_eq!(finding.kind, "plugins.master-missing");
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(finding.confidence, Confidence::Certain);
        assert_eq!(
            finding.id.as_str(),
            "plugins.master-missing:file:data/city - dungeons patch.esp"
        );
        assert_eq!(
            finding.args["plugin"],
            ArgValue::from("City - Dungeons Patch.esp")
        );
        assert_eq!(finding.args["count"], ArgValue::Number(1));
        assert_eq!(finding.args["masters"], ArgValue::from("Dungeons.esp"));
    }

    #[test]
    fn masters_are_matched_without_regard_to_case() {
        let facts = Facts {
            plugins: vec![
                plugin("skyrim.ESM", &[]),
                plugin("Mine.esp", &["Skyrim.esm"]),
            ],
            ..Facts::default()
        };
        assert_eq!(run_all(&Context::new(&facts, &NoModSource)), Vec::new());
    }

    #[test]
    fn a_master_that_is_installed_but_switched_off_is_not_reported() {
        let facts = Facts {
            loose_files: vec![GamePath::new("data/Resting.esp")],
            plugins: vec![plugin("Mine.esp", &["Resting.esp"])],
            ..Facts::default()
        };
        assert_eq!(run_all(&Context::new(&facts, &NoModSource)), Vec::new());
    }

    #[test]
    fn a_master_that_is_installed_but_not_active_does_not_strand_its_plugins() {
        let plugins = [plugin("Patch.esp", &["Present.esm"])];
        assert_eq!(stranded(&plugins, &|_| true), HashSet::new());
        assert_eq!(stranded(&plugins, &|_| false), HashSet::from([0usize]));
    }
}
