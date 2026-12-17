//! Which plugin attaches which script, for the duels over scripts.
//!
//! A script of a mod does something because a record of one of the mod's
//! plugins names it. When two mods bring the same script, the one whose
//! plugin attaches it should have it, and where both plugins do, the one
//! that loads last (it wins the record). The load order of the loose files
//! is only the fallback. The map is read only for the scripts duels are
//! about, and only from the plugins of the two mods of such a duel.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use mallet_analysis::{Context, ScriptOwners};
use mallet_core::duel::{ModDuel, TechnicalRule};
use mallet_core::{Finding, GamePath};
use mallet_game_bethesda::{locate, scripts};

/// The duels among `findings`, the scripts among them settled by the
/// plugin that attaches them. `game_dir` is where the plugins lie.
pub(crate) fn duels(findings: &[Finding], context: &Context<'_>, game_dir: &Path) -> Vec<ModDuel> {
    let found = mallet_analysis::duels::duels(findings, context);
    let owners = owners_of(&found, context, game_dir);
    if owners.is_empty() {
        return found;
    }
    context.set_script_owners(owners);
    mallet_analysis::duels::duels(findings, context)
}

/// The plugins that attach each script some duel is about, in load order.
fn owners_of(duels: &[ModDuel], context: &Context<'_>, game_dir: &Path) -> ScriptOwners {
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    let mut mods: BTreeSet<(String, String)> = BTreeSet::new();
    for duel in duels {
        let scripts_of = duel
            .files
            .iter()
            .filter(|file| {
                file.technical
                    .is_some_and(|call| call.rule == TechnicalRule::Script)
            })
            .filter_map(|file| script_name(&file.path))
            .collect::<Vec<_>>();
        if scripts_of.is_empty() {
            continue;
        }
        wanted.extend(scripts_of);
        for side in &duel.sides {
            if let Some(mod_ref) = &side.mod_ref {
                mods.insert((mod_ref.source.clone(), mod_ref.id.clone()));
            }
        }
    }
    if wanted.is_empty() {
        return ScriptOwners::new();
    }
    let started = std::time::Instant::now();
    let data_dir = locate::data_dir(game_dir);
    let mut owners: HashMap<String, Vec<String>> = HashMap::new();
    let mut read = 0_u32;
    // In load order, so that the owners of a script come in load order.
    for plugin in &context.facts.plugins {
        let path = GamePath::new(&format!("data/{}", plugin.name));
        let Some(mod_ref) = context.mods.provider_of(&path) else {
            continue;
        };
        if !mods.contains(&(mod_ref.source.clone(), mod_ref.id.clone())) {
            continue;
        }
        read += 1;
        let stem = plugin_stem(&plugin.name);
        for script in scripts::scripts_of_plugin(&data_dir.join(&plugin.name)) {
            if wanted.contains(&script) {
                owners.entry(script).or_default().push(stem.clone());
            }
        }
    }
    tracing::info!(
        plugins = read,
        scripts = owners.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read which plugins attach the scripts of duels"
    );
    owners
}

/// The name of the script a file is, in lower case without ending.
fn script_name(path: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let name = lower.rsplit('/').next()?;
    Some(
        name.rsplit_once('.')
            .map_or(name, |(stem, _)| stem)
            .to_owned(),
    )
}

/// A plugin's name in lower case without its ending.
fn plugin_stem(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    lower
        .rsplit_once('.')
        .map_or(lower.as_str(), |(stem, _)| stem)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cut_down_to_what_the_map_is_keyed_by() {
        assert_eq!(
            script_name("Scripts/Source/MyGate.psc").as_deref(),
            Some("mygate")
        );
        assert_eq!(script_name("scripts\\Gate.PEX").as_deref(), Some("gate"));
        assert_eq!(plugin_stem("My Mod.ESP"), "my mod");
    }
}
