//! What is left behind when a mod is removed or switched off.
//!
//! Many mods bring patches for other mods: as plugins of their own that
//! name the other mod's plugin as a master, or as options of their
//! installer that the user ticked, or that the installer put in by itself,
//! because the other mod was there at the time. When that other mod goes,
//! the patches stay. A patch whose master is gone stops the game while it
//! starts; one that only expected the other mod no longer does anything
//! useful.
//!
//! This module works out, once per scan, what such a removal left behind:
//!
//! * the masters active plugins need that are not active, with the mod the
//!   mod manager keeps switched off that has each, and the page LOOT names
//!   for it;
//! * which installer option put each plugin into the game;
//! * for each installer, the chosen options that no longer fit: a patch for
//!   a plugin that is no longer active, or an option that put in a plugin
//!   whose master is gone. Running the installer again without them leaves
//!   those patches out ([`Unfit::action`]).
//!
//! The analysis [`OptionsNoLongerFit`] reports the installers; the
//! analysis of missing masters uses the rest to recommend, per plugin, the
//! way out that fits it.

use std::collections::{HashMap, HashSet};

use mallet_core::facts::installer::{
    Condition, FileInstall, FileState, InstallerFacts, InstallerOption, OptionStatus, Selection,
};
use mallet_core::{Action, Finding, GamePath, ModRef, OptionToTick, Subject, kinds};

use crate::installer::{Deciding, PLUGIN_EXTENSIONS, Setup, place};
use crate::{Analysis, Context, examples};

/// How many names a finding quotes.
const EXAMPLE_LIMIT: usize = 5;

/// What removing or switching off mods left behind in a setup.
#[derive(Debug, Default)]
pub struct Removal {
    /// The plugins active plugins need that are not active, in the order
    /// they are first named.
    pub missing: Vec<Missing>,
    /// The installers with chosen options that no longer fit.
    pub unfit: Vec<Unfit>,
    /// Which installer option put each plugin into the game, by the
    /// plugin's file name in lower case.
    origins: HashMap<String, Origin>,
}

/// A plugin active plugins need that is not active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// The plugin, as the first plugin that needs it names it.
    pub plugin: String,
    /// Whether its file is in the data directory all the same.
    pub file_there: bool,
    /// The mods the mod manager keeps switched off that have it.
    pub sources: Vec<ModRef>,
    /// The page LOOT names for the plugin, if it names one.
    pub page: Option<String>,
    /// The active plugins that name it as a master, in load order.
    pub dependents: Vec<String>,
}

impl Missing {
    /// What went, for people: the mod that has the plugin, if the mod
    /// manager knows it, else the plugin itself.
    pub fn gone(&self) -> &str {
        self.sources
            .first()
            .map_or(self.plugin.as_str(), |source| source.name.as_str())
    }
}

/// Where a plugin came from: options of its mod's installer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The mod whose installer put it in.
    pub mod_ref: ModRef,
    /// The chosen options that install it, as `step › group › option`.
    /// Only chosen options are recorded: a plugin the installer put in by
    /// itself, under a condition, has no origin at all.
    pub options: Vec<String>,
}

/// An installer with chosen options that no longer fit the setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit {
    /// The mod the installer belongs to.
    pub mod_ref: ModRef,
    /// The chosen options to leave out when the installer runs again.
    pub untick: Vec<OptionToTick>,
    /// Options to choose instead, where a group needs one.
    pub tick: Vec<OptionToTick>,
    /// Chosen options that no longer fit in a group that needs an option
    /// while no other option of it can be chosen. They stay ticked: no
    /// reinstall can fix them, and the finding says so.
    pub stuck: Vec<OptionToTick>,
    /// The plugins the options to leave out were made for that are not
    /// active, by file name.
    pub needs: Vec<String>,
    /// The plugins that lose a master and that the installer leaves out
    /// when it runs again, by file name.
    pub plugins: Vec<String>,
    /// The masters those plugins lose, by file name.
    pub masters: Vec<String>,
}

impl Unfit {
    /// Running the installer again, with the options that no longer fit
    /// unticked and the other choices kept. `None` where there is nothing
    /// a reinstall could change.
    pub fn action(&self) -> Option<Action> {
        // The installer on its own leaves out the plugins it names, so a
        // reinstall helps with them even where no option is unticked.
        if self.untick.is_empty() && self.plugins.is_empty() {
            return None;
        }
        Some(Action::ReinstallMod {
            mod_ref: self.mod_ref.clone(),
            tick: self.tick.clone(),
            untick: self.untick.clone(),
        })
    }

    /// Whether running the installer again leaves `plugin` out.
    pub fn leaves_out(&self, plugin: &str) -> bool {
        self.plugins
            .iter()
            .any(|left_out| left_out.eq_ignore_ascii_case(plugin))
    }
}

impl Removal {
    /// Works out what removing or switching off mods left behind.
    pub fn compute(context: &Context<'_>) -> Self {
        let setup = Setup::new(context);
        let missing = missing_masters(context, &setup);
        // Active plugins with a master that is not active.
        let lost: HashSet<String> = context
            .facts
            .plugins
            .iter()
            .filter(|plugin| plugin.masters.iter().any(|master| !setup.is_active(master)))
            .map(|plugin| plugin.name.to_lowercase())
            .collect();

        let mut origins = HashMap::new();
        let mut unfit = Vec::new();
        for installer in &context.facts.installers {
            let review = Review::of(&setup, installer, &lost);
            for (plugin, options) in &review.origins {
                origins.entry(plugin.clone()).or_insert_with(|| Origin {
                    mod_ref: installer.mod_ref.clone(),
                    options: options.clone(),
                });
            }
            if let Some(found) = review.unfit(context, &setup) {
                unfit.push(found);
            }
        }
        Self {
            missing,
            unfit,
            origins,
        }
    }

    /// Which installer option put `plugin` into the game, if known.
    pub fn origin(&self, plugin: &str) -> Option<&Origin> {
        self.origins.get(&plugin.to_lowercase())
    }

    /// The missing master `plugin`, if it is one.
    pub fn missing(&self, plugin: &str) -> Option<&Missing> {
        self.missing
            .iter()
            .find(|missing| missing.plugin.eq_ignore_ascii_case(plugin))
    }

    /// The options of `mod_ref`'s installer that no longer fit, if any.
    pub fn unfit_of(&self, mod_ref: &ModRef) -> Option<&Unfit> {
        self.unfit.iter().find(|unfit| unfit.mod_ref == *mod_ref)
    }

    /// What went, for a set of masters that are missing: the name of the
    /// first one's mod or the plugin itself, or empty if none is known.
    pub fn gone_of<'a>(&'a self, masters: impl IntoIterator<Item = &'a str>) -> &'a str {
        masters
            .into_iter()
            .find_map(|master| self.missing(master).map(Missing::gone))
            .unwrap_or_default()
    }
}

/// The masters active plugins need that are not active.
fn missing_masters(context: &Context<'_>, setup: &Setup<'_>) -> Vec<Missing> {
    let mut missing: Vec<Missing> = Vec::new();
    for plugin in &context.facts.plugins {
        for master in &plugin.masters {
            if setup.is_active(master) {
                continue;
            }
            if let Some(known) = missing
                .iter_mut()
                .find(|known| known.plugin.eq_ignore_ascii_case(master))
            {
                if !known.dependents.contains(&plugin.name) {
                    known.dependents.push(plugin.name.clone());
                }
                continue;
            }
            let path = GamePath::new("data").join(master);
            missing.push(Missing {
                plugin: master.clone(),
                file_there: context.assets.is_loose(&path),
                sources: context.mods.switched_off_with(&path),
                page: context
                    .facts
                    .knowledge
                    .absent
                    .iter()
                    .find(|absent| absent.plugin.eq_ignore_ascii_case(master))
                    .and_then(|absent| absent.page.clone()),
                dependents: vec![plugin.name.clone()],
            });
        }
    }
    missing
}

/// One installer looked at against the setup.
struct Review<'a> {
    installer: &'a InstallerFacts,
    /// The options that were chosen, by step, group and option.
    chosen: HashSet<(&'a str, &'a str, &'a str)>,
    /// The flags as they stand after all chosen options.
    flags: HashMap<&'a str, &'a str>,
    /// The steps shown with those flags, with their page, counting from 1.
    shown: Vec<(u32, &'a mallet_core::facts::installer::InstallerStep)>,
    /// The plugins each chosen option installs, by plugin in lower case.
    origins: HashMap<String, Vec<String>>,
    /// The chosen options that no longer fit, with the plugins they were
    /// made for that are not active and the plugins they installed that
    /// lose a master.
    candidates: Vec<Candidate>,
    /// File names, in lower case, of the active plugins that lose a master.
    lost: &'a HashSet<String>,
}

/// A chosen option that no longer fits.
struct Candidate {
    place: OptionToTick,
    needs: Vec<String>,
    plugins: Vec<String>,
}

impl<'a> Review<'a> {
    fn of(setup: &Setup<'_>, installer: &'a InstallerFacts, lost: &'a HashSet<String>) -> Self {
        let chosen: HashSet<(&str, &str, &str)> = installer
            .chosen
            .iter()
            .map(|choice| {
                (
                    choice.step.as_str(),
                    choice.group.as_str(),
                    choice.option.as_str(),
                )
            })
            .collect();
        let flags = flags_of(installer, |step, group, option| {
            chosen.contains(&(step, group, option))
        });
        let shown: Vec<_> = (1..)
            .zip(installer.steps.iter().filter(|step| {
                step.visible
                    .as_ref()
                    .is_none_or(|condition| setup.holds(condition, &flags))
            }))
            .collect();
        let pages = u32::try_from(shown.len()).unwrap_or(u32::MAX);

        let mut review = Self {
            installer,
            chosen,
            flags,
            shown: Vec::new(),
            origins: HashMap::new(),
            candidates: Vec::new(),
            lost,
        };
        for &(page, step) in &shown {
            for group in &step.groups {
                for (index, option) in (0..).zip(&group.options) {
                    if !review.is_chosen(&step.name, &group.name, option) {
                        continue;
                    }
                    let tick = OptionToTick {
                        page,
                        pages,
                        step: step.name.clone(),
                        group: group.name.clone(),
                        option: option.name.clone(),
                        index,
                        description: option.description.clone(),
                    };
                    let brought = plugins_of(&option.installs, &installer.archive_plugins);
                    for plugin in &brought {
                        review
                            .origins
                            .entry(plugin.to_lowercase())
                            .or_default()
                            .push(place(&[&step.name, &group.name, &option.name]));
                    }
                    let needs = gone_from(setup, option, &review.flags);
                    let plugins: Vec<String> = brought
                        .into_iter()
                        .filter(|plugin| lost.contains(&plugin.to_lowercase()))
                        .collect();
                    if !needs.is_empty() || !plugins.is_empty() {
                        review.candidates.push(Candidate {
                            place: tick,
                            needs,
                            plugins,
                        });
                    }
                }
            }
        }
        review.shown = shown;
        review
    }

    fn is_chosen(&self, step: &str, group: &str, option: &InstallerOption) -> bool {
        self.chosen.contains(&(step, group, option.name.as_str()))
    }

    /// The options to leave out and to choose instead, if any option no
    /// longer fits or the installer would leave out a plugin by itself
    /// that loses a master.
    fn unfit(&self, context: &Context<'_>, setup: &Setup<'_>) -> Option<Unfit> {
        let mut untick: Vec<OptionToTick> = Vec::new();
        let mut tick: Vec<OptionToTick> = Vec::new();
        let mut stuck: Vec<OptionToTick> = Vec::new();
        let mut needs: Vec<String> = Vec::new();
        let mut plugins: Vec<String> = Vec::new();

        for &(_, step) in &self.shown {
            for group in &step.groups {
                let leaving: Vec<&Candidate> = self
                    .candidates
                    .iter()
                    .filter(|candidate| {
                        candidate.place.step == step.name && candidate.place.group == group.name
                    })
                    .collect();
                if leaving.is_empty() || group.selection == Selection::All {
                    // Nothing to leave out, or nothing can be: the
                    // installer puts in every option of the group.
                    continue;
                }
                let stays = group.options.iter().any(|option| {
                    self.is_chosen(&step.name, &group.name, option)
                        && !leaving
                            .iter()
                            .any(|candidate| candidate.place.option == option.name)
                });
                if !stays
                    && matches!(
                        group.selection,
                        Selection::ExactlyOne | Selection::AtLeastOne
                    )
                {
                    // The group needs an option: the one the installer
                    // recommends now, else the first that can be used.
                    let Some(instead) = self.instead(setup, step, group, &leaving) else {
                        // Nothing to choose instead: leaving them out would
                        // leave the group empty. They are reported, without
                        // a reinstall that cannot work.
                        for candidate in leaving {
                            stuck.push(candidate.place.clone());
                            needs.extend(candidate.needs.iter().cloned());
                        }
                        continue;
                    };
                    tick.push(instead);
                }
                for candidate in leaving {
                    untick.push(candidate.place.clone());
                    needs.extend(candidate.needs.iter().cloned());
                    plugins.extend(candidate.plugins.iter().cloned());
                }
            }
        }

        // The flags once the options are left out and the others chosen;
        // what they hide or no longer install goes too.
        let left_out = |step: &str, group: &str, option: &str| {
            untick
                .iter()
                .any(|gone| gone.step == step && gone.group == group && gone.option == option)
        };
        let added = |step: &str, group: &str, option: &str| {
            tick.iter()
                .any(|new| new.step == step && new.group == group && new.option == option)
        };
        let after = flags_of(self.installer, |step, group, option| {
            (self.chosen.contains(&(step, group, option)) && !left_out(step, group, option))
                || added(step, group, option)
        });
        let hidden = self.hidden_with(setup, &after, &left_out);
        untick.extend(hidden);
        for install in &self.installer.conditional {
            if setup.holds(&install.condition, &after) {
                continue;
            }
            plugins.extend(
                plugins_of(&install.installs, &self.installer.archive_plugins)
                    .into_iter()
                    .filter(|plugin| self.lost.contains(&plugin.to_lowercase())),
            );
        }

        if untick.is_empty() && plugins.is_empty() && stuck.is_empty() {
            return None;
        }
        dedup_names(&mut needs);
        dedup_names(&mut plugins);
        let mut masters: Vec<String> = plugins
            .iter()
            .filter_map(|name| {
                context
                    .facts
                    .plugins
                    .iter()
                    .find(|plugin| plugin.name.eq_ignore_ascii_case(name))
            })
            .flat_map(|plugin| plugin.masters.iter())
            .filter(|master| !setup.is_active(master))
            .cloned()
            .collect();
        dedup_names(&mut masters);
        Some(Unfit {
            mod_ref: self.installer.mod_ref.clone(),
            untick,
            tick,
            stuck,
            needs,
            plugins,
            masters,
        })
    }

    /// The chosen options, not left out already, on pages that the flags
    /// `after` no longer show.
    fn hidden_with(
        &self,
        setup: &Setup<'_>,
        after: &HashMap<&str, &str>,
        left_out: &dyn Fn(&str, &str, &str) -> bool,
    ) -> Vec<OptionToTick> {
        let mut hidden = Vec::new();
        for &(page, step) in &self.shown {
            let still_shown = step
                .visible
                .as_ref()
                .is_none_or(|condition| setup.holds(condition, after));
            if still_shown {
                continue;
            }
            for group in &step.groups {
                for (index, option) in (0..).zip(&group.options) {
                    if self.is_chosen(&step.name, &group.name, option)
                        && !left_out(&step.name, &group.name, &option.name)
                    {
                        hidden.push(OptionToTick {
                            page,
                            pages: self.pages(),
                            step: step.name.clone(),
                            group: group.name.clone(),
                            option: option.name.clone(),
                            index,
                            description: option.description.clone(),
                        });
                    }
                }
            }
        }
        hidden
    }

    fn pages(&self) -> u32 {
        u32::try_from(self.shown.len()).unwrap_or(u32::MAX)
    }

    /// The option to choose in a group that needs one, in place of those
    /// that no longer fit: the first the installer recommends now, else
    /// the first it does not grey out.
    fn instead(
        &self,
        setup: &Setup<'_>,
        step: &mallet_core::facts::installer::InstallerStep,
        group: &mallet_core::facts::installer::InstallerGroup,
        leaving: &[&Candidate],
    ) -> Option<OptionToTick> {
        let page = self
            .shown
            .iter()
            .find(|(_, shown)| std::ptr::eq(*shown, step))
            .map_or(1, |(page, _)| *page);
        let others: Vec<(u32, &InstallerOption, OptionStatus)> = (0..)
            .zip(&group.options)
            .filter(|(_, option)| {
                !leaving
                    .iter()
                    .any(|candidate| candidate.place.option == option.name)
            })
            .map(|(index, option)| (index, option, status_now(setup, option, &self.flags)))
            .collect();
        let (index, option, _) = others
            .iter()
            .find(|(_, _, status)| {
                matches!(status, OptionStatus::Recommended | OptionStatus::Required)
            })
            .or_else(|| {
                others
                    .iter()
                    .find(|(_, _, status)| *status != OptionStatus::NotUsable)
            })?;
        Some(OptionToTick {
            page,
            pages: self.pages(),
            step: step.name.clone(),
            group: group.name.clone(),
            option: option.name.clone(),
            index: *index,
            description: option.description.clone(),
        })
    }
}

/// The flags an installer sets with the options `chosen` says are chosen.
fn flags_of(
    installer: &InstallerFacts,
    chosen: impl Fn(&str, &str, &str) -> bool,
) -> HashMap<&str, &str> {
    let mut flags = HashMap::new();
    for step in &installer.steps {
        for group in &step.groups {
            for option in &group.options {
                if chosen(&step.name, &group.name, &option.name) {
                    for (name, value) in &option.sets_flags {
                        flags.insert(name.as_str(), value.as_str());
                    }
                }
            }
        }
    }
    flags
}

/// How the installer would present `option` now.
fn status_now(
    setup: &Setup<'_>,
    option: &InstallerOption,
    flags: &HashMap<&str, &str>,
) -> OptionStatus {
    match setup.deciding_rule(option, flags) {
        Deciding::Rule((_, status)) => *status,
        Deciding::Default => option.default_status,
        // Nothing is known: not a preference, and not greyed out.
        Deciding::Unclear => OptionStatus::Optional,
    }
}

/// The plugins a chosen option was made for that are not active, if the
/// installer would no longer recommend it because of them: the plugins
/// its recommending rules want active that are not, or, where the
/// installer now greys the option out, the plugins it names as missing.
/// Empty while the option still fits.
fn gone_from(
    setup: &Setup<'_>,
    option: &InstallerOption,
    flags: &HashMap<&str, &str>,
) -> Vec<String> {
    let deciding = match setup.deciding_rule(option, flags) {
        Deciding::Rule(rule) => Some(rule),
        Deciding::Default => None,
        // An unreadable rule decides: the option is not said to be unfit.
        Deciding::Unclear => return Vec::new(),
    };
    let now = deciding.map_or(option.default_status, |(_, status)| *status);
    if matches!(now, OptionStatus::Recommended | OptionStatus::Required) {
        return Vec::new();
    }
    let mut gone = Vec::new();
    for (condition, status) in &option.rules {
        if matches!(status, OptionStatus::Recommended | OptionStatus::Required) {
            plugin_files(condition, FileState::Active, &mut |file| {
                if !setup.is_active(file) {
                    gone.push(file.to_owned());
                }
            });
        }
    }
    if let Some((condition, OptionStatus::NotUsable)) = deciding {
        plugin_files(condition, FileState::Missing, &mut |file| {
            if !setup.is_active(file) {
                gone.push(file.to_owned());
            }
        });
    }
    dedup_names(&mut gone);
    gone
}

/// Calls `found` with every plugin a condition asks to be in `state`.
fn plugin_files(condition: &Condition, state: FileState, found: &mut dyn FnMut(&str)) {
    match condition {
        Condition::All(parts) | Condition::Any(parts) => {
            for part in parts {
                plugin_files(part, state, found);
            }
        }
        Condition::File { file, state: asked } if *asked == state && is_plugin(file) => {
            found(file_name(file));
        }
        Condition::File { .. } | Condition::Flag { .. } | Condition::Unknown => {}
    }
}

/// The plugins that files and folders of an installer put into the data
/// directory's top, by file name. A folder's plugins are known from the
/// archive's listing, `archive_plugins`.
pub(crate) fn plugins_of(installs: &[FileInstall], archive_plugins: &[String]) -> Vec<String> {
    let mut plugins = Vec::new();
    for install in installs {
        let destination = install.destination.trim_matches('/');
        if install.folder {
            if !destination.is_empty() {
                continue;
            }
            let source = install.source.trim_matches('/').to_lowercase();
            for inside in archive_plugins {
                let lower = inside.to_lowercase();
                let rest = if source.is_empty() {
                    Some(lower.as_str())
                } else {
                    lower
                        .strip_prefix(source.as_str())
                        .and_then(|rest| rest.strip_prefix('/'))
                };
                if let Some(rest) = rest
                    && !rest.contains('/')
                    && is_plugin(rest)
                {
                    plugins.push(file_name(inside).to_owned());
                }
            }
        } else {
            let target = if is_plugin(destination) {
                destination
            } else if destination.is_empty() {
                install.source.as_str()
            } else {
                continue;
            };
            if is_plugin(target) && (destination.is_empty() || !destination.contains('/')) {
                plugins.push(file_name(target).to_owned());
            }
        }
    }
    dedup_names(&mut plugins);
    plugins
}

fn is_plugin(path: &str) -> bool {
    let lower = path.to_lowercase();
    PLUGIN_EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(extension))
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Leaves each name once, the first spelling, in the order first named.
fn dedup_names(names: &mut Vec<String>) {
    let mut seen = HashSet::new();
    names.retain(|name| seen.insert(name.to_lowercase()));
}

fn count(number: usize) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

/// Reports installers with chosen options that no longer fit the setup.
pub struct OptionsNoLongerFit;

impl Analysis for OptionsNoLongerFit {
    fn id(&self) -> &'static str {
        "installer-options-no-longer-fit"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        // Without a load order nothing can be said about what is active.
        if context.facts.plugins.is_empty() {
            return Vec::new();
        }
        let removal = context.removal();
        removal
            .unfit
            .iter()
            .map(|unfit| {
                let mod_ref = &unfit.mod_ref;
                let places: Vec<String> = unfit
                    .untick
                    .iter()
                    .chain(&unfit.stuck)
                    .map(|option| place(&[&option.step, &option.group, &option.option]))
                    .collect();
                // What went: the mod that has a lost master, else a mod the
                // mod manager keeps switched off that has a plugin the
                // options were made for. A plugin that was never installed
                // names nothing that went.
                let switched_off = unfit.needs.iter().find_map(|plugin| {
                    context
                        .mods
                        .switched_off_with(&GamePath::new("data").join(plugin))
                        .into_iter()
                        .next()
                });
                let gone = match removal
                    .gone_of(unfit.masters.iter().chain(&unfit.needs).map(String::as_str))
                {
                    "" => switched_off.map_or_default(|source| source.name),
                    known => known.to_owned(),
                };
                let finding = Finding::new(
                    &kinds::INSTALLER_OPTIONS_NO_LONGER_FIT,
                    Subject::Mod {
                        source: mod_ref.source.clone(),
                        id: mod_ref.id.clone(),
                    },
                )
                .with_arg("mod", mod_ref.name.as_str())
                .with_arg("count", count(unfit.untick.len() + unfit.stuck.len()))
                .with_arg(
                    "examples",
                    examples(places.iter().map(String::as_str), EXAMPLE_LIMIT),
                )
                .with_arg(
                    "needs",
                    examples(unfit.needs.iter().map(String::as_str), EXAMPLE_LIMIT),
                )
                .with_arg("needCount", count(unfit.needs.len()))
                .with_arg(
                    "plugins",
                    examples(unfit.plugins.iter().map(String::as_str), EXAMPLE_LIMIT),
                )
                .with_arg("pluginCount", count(unfit.plugins.len()))
                .with_arg("gone", gone)
                // The options a reinstall cannot leave out, and whether a
                // reinstall can change anything at all: the texts promise
                // it only where it can.
                .with_arg("stuckCount", count(unfit.stuck.len()))
                .with_arg("reinstall", count(usize::from(unfit.action().is_some())))
                .with_provider(Some(mod_ref.clone()));
                match unfit.action() {
                    Some(action) => finding.with_action(action),
                    None => finding,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::PluginFacts;
    use mallet_core::facts::installer::{
        ChosenOption, ConditionalInstall, InstallerGroup, InstallerStep,
    };
    use mallet_core::facts::knowledge::AbsentPlugin;
    use mallet_core::{ArgValue, Facts, ModSource};

    use super::*;
    use crate::assets::testing::mod_ref;
    use crate::run_all;

    /// A mod manager that knows who brought which plugin, and which mods
    /// it keeps switched off.
    struct Manager {
        owners: Vec<(&'static str, &'static str)>,
        switched_off: Vec<(&'static str, &'static str)>,
    }

    impl ModSource for Manager {
        fn provider_of(&self, path: &GamePath) -> Option<ModRef> {
            self.owners
                .iter()
                .find(|(plugin, _)| GamePath::new("data").join(plugin) == *path)
                .map(|(_, name)| mod_ref(name))
        }

        fn switched_off_with(&self, path: &GamePath) -> Vec<ModRef> {
            self.switched_off
                .iter()
                .filter(|(plugin, _)| GamePath::new("data").join(plugin) == *path)
                .map(|(_, name)| mod_ref(name))
                .collect()
        }
    }

    fn plugin(name: &str, masters: &[&str]) -> PluginFacts {
        PluginFacts {
            name: name.to_owned(),
            path: GamePath::new("data").join(name),
            masters: masters.iter().map(|master| (*master).to_owned()).collect(),
            npcs: Vec::new(),
        }
    }

    fn recommended_if_active(file: &str) -> Vec<(Condition, OptionStatus)> {
        vec![(
            Condition::All(vec![Condition::File {
                file: file.to_owned(),
                state: FileState::Active,
            }]),
            OptionStatus::Recommended,
        )]
    }

    fn option(
        name: &str,
        rules: Vec<(Condition, OptionStatus)>,
        installs: &[&str],
    ) -> InstallerOption {
        InstallerOption {
            name: name.to_owned(),
            description: String::new(),
            sets_flags: Vec::new(),
            default_status: OptionStatus::Optional,
            rules,
            installs: installs
                .iter()
                .map(|file| FileInstall {
                    source: format!("patches/{file}"),
                    destination: (*file).to_owned(),
                    folder: false,
                })
                .collect(),
        }
    }

    fn step(name: &str, selection: Selection, options: Vec<InstallerOption>) -> InstallerStep {
        InstallerStep {
            name: name.to_owned(),
            visible: None,
            groups: vec![InstallerGroup {
                name: "Group".to_owned(),
                selection,
                options,
            }],
        }
    }

    fn chosen(step: &str, option: &str) -> ChosenOption {
        ChosenOption {
            step: step.to_owned(),
            group: "Group".to_owned(),
            option: option.to_owned(),
        }
    }

    fn hub(steps: Vec<InstallerStep>, chosen: Vec<ChosenOption>) -> InstallerFacts {
        InstallerFacts {
            mod_ref: mod_ref("Lighting Hub"),
            steps,
            chosen,
            conditional: Vec::new(),
            archive_plugins: Vec::new(),
        }
    }

    /// A lighting hub whose installer put in a patch for a college mod and
    /// one for a city mod. The college mod was switched off: its plugin is
    /// gone and the patch for it lost its master.
    fn college_gone() -> (Facts, Manager) {
        let facts = Facts {
            plugins: vec![
                plugin("Skyrim.esm", &[]),
                plugin("City.esp", &["Skyrim.esm"]),
                plugin("Lighting.esp", &["Skyrim.esm"]),
                plugin("Lighting - City patch.esp", &["Lighting.esp", "City.esp"]),
                plugin(
                    "Lighting - College patch.esp",
                    &["Lighting.esp", "College.esp"],
                ),
            ],
            installers: vec![hub(
                vec![step(
                    "Patches",
                    Selection::Any,
                    vec![
                        option(
                            "City",
                            recommended_if_active("City.esp"),
                            &["Lighting - City patch.esp"],
                        ),
                        option(
                            "College",
                            recommended_if_active("College.esp"),
                            &["Lighting - College patch.esp"],
                        ),
                    ],
                )],
                vec![chosen("Patches", "City"), chosen("Patches", "College")],
            )],
            knowledge: mallet_core::facts::KnowledgeFacts {
                absent: vec![AbsentPlugin {
                    plugin: "College.esp".to_owned(),
                    name: None,
                    page: Some("https://www.nexusmods.com/skyrimspecialedition/mods/1/".to_owned()),
                }],
                ..mallet_core::facts::KnowledgeFacts::default()
            },
            ..Facts::default()
        };
        let manager = Manager {
            owners: vec![
                ("City.esp", "City"),
                ("Lighting.esp", "Lighting Hub"),
                ("Lighting - City patch.esp", "Lighting Hub"),
                ("Lighting - College patch.esp", "Lighting Hub"),
            ],
            switched_off: vec![("College.esp", "Immersive College")],
        };
        (facts, manager)
    }

    fn of_kind<'a>(findings: &'a [Finding], kind: &str) -> Vec<&'a Finding> {
        findings
            .iter()
            .filter(|finding| finding.kind == kind)
            .collect()
    }

    fn action_types(finding: &Finding) -> Vec<&'static str> {
        finding
            .actions
            .iter()
            .map(|action| match action {
                Action::ReinstallMod { .. } => "reinstall",
                Action::EnableMod { .. } => "enable",
                Action::DisableMod { .. } => "disable-mod",
                Action::DisablePlugins { .. } => "disable-plugins",
                _ => "other",
            })
            .collect()
    }

    #[test]
    fn options_no_other_option_can_replace_are_reported_without_a_reinstall() {
        let facts = Facts {
            plugins: vec![
                plugin("Skyrim.esm", &[]),
                plugin("Lighting.esp", &["Skyrim.esm"]),
            ],
            installers: vec![hub(
                vec![step(
                    "Patches",
                    Selection::ExactlyOne,
                    vec![option("College", recommended_if_active("College.esp"), &[])],
                )],
                vec![chosen("Patches", "College")],
            )],
            ..Facts::default()
        };
        let manager = Manager {
            owners: Vec::new(),
            switched_off: Vec::new(),
        };
        let findings = run_all(&Context::new(&facts, &manager));
        let [unfit] = of_kind(&findings, "installer.options-no-longer-fit")[..] else {
            panic!("expected one installer finding, got {findings:?}");
        };
        // Reported, but nothing a reinstall could leave out: the finding
        // says so to the texts, which promise a reinstall only where it helps.
        assert_eq!(unfit.args["count"], ArgValue::Number(1));
        assert_eq!(unfit.args["stuckCount"], ArgValue::Number(1));
        assert_eq!(unfit.args["reinstall"], ArgValue::Number(0));
        assert!(unfit.actions.is_empty(), "{:?}", unfit.actions);
    }

    #[test]
    fn an_option_for_a_mod_that_went_is_left_out_by_a_reinstall() {
        let (facts, manager) = college_gone();
        let findings = run_all(&Context::new(&facts, &manager));

        let [unfit] = of_kind(&findings, "installer.options-no-longer-fit")[..] else {
            panic!("expected one installer finding, got {findings:?}");
        };
        assert_eq!(unfit.args["mod"], ArgValue::from("Lighting Hub"));
        assert_eq!(unfit.args["count"], ArgValue::Number(1));
        assert_eq!(
            unfit.args["examples"],
            ArgValue::from("Patches › Group › College")
        );
        assert_eq!(unfit.args["needs"], ArgValue::from("College.esp"));
        assert_eq!(
            unfit.args["plugins"],
            ArgValue::from("Lighting - College patch.esp")
        );
        assert_eq!(unfit.args["gone"], ArgValue::from("Immersive College"));
        assert_eq!(unfit.args["stuckCount"], ArgValue::Number(0));
        assert_eq!(unfit.args["reinstall"], ArgValue::Number(1));
        let [Action::ReinstallMod { tick, untick, .. }] = unfit.actions.as_slice() else {
            panic!("expected a reinstall, got {:?}", unfit.actions);
        };
        assert_eq!(tick, &Vec::new());
        let names: Vec<_> = untick.iter().map(|option| option.option.as_str()).collect();
        assert_eq!(names, ["College"]);

        // The patch's own finding recommends the same reinstall first,
        // then switching the college back on, then the whole hub off.
        let [missing] = of_kind(&findings, "plugins.master-missing")[..] else {
            panic!("expected one missing master, got {findings:?}");
        };
        assert_eq!(missing.args["wayOut"], ArgValue::from("reinstall"));
        assert_eq!(missing.args["wayOutMod"], ArgValue::from("Lighting Hub"));
        assert_eq!(
            missing.args["options"],
            ArgValue::from("Patches › Group › College")
        );
        assert_eq!(
            missing.args["masterMods"],
            ArgValue::from("Immersive College")
        );
        assert_eq!(
            missing.args["masterPage"],
            ArgValue::from("https://www.nexusmods.com/skyrimspecialedition/mods/1/")
        );
        assert_eq!(missing.args["gone"], ArgValue::from("Immersive College"));
        assert_eq!(
            action_types(missing),
            ["reinstall", "enable", "disable-mod"]
        );
        assert_eq!(missing.actions.first(), unfit.actions.first());
    }

    #[test]
    fn the_report_learns_where_plugins_came_from_and_what_is_missing() {
        let (facts, manager) = college_gone();
        let context = Context::new(&facts, &manager);
        let removal = context.removal();
        assert_eq!(
            removal
                .origin("lighting - city PATCH.esp")
                .map(|origin| origin.options.clone()),
            Some(vec!["Patches › Group › City".to_owned()])
        );
        let [missing] = removal.missing.as_slice() else {
            panic!("expected one missing master, got {:?}", removal.missing);
        };
        assert_eq!(missing.plugin, "College.esp");
        assert!(!missing.file_there);
        assert_eq!(missing.sources, [mod_ref("Immersive College")]);
        assert_eq!(missing.dependents, ["Lighting - College patch.esp"]);
    }

    #[test]
    fn an_option_that_still_fits_is_kept() {
        let (mut facts, manager) = college_gone();
        facts
            .plugins
            .insert(1, plugin("College.esp", &["Skyrim.esm"]));
        let findings = run_all(&Context::new(&facts, &manager));
        assert_eq!(
            of_kind(&findings, "installer.options-no-longer-fit"),
            Vec::<&Finding>::new()
        );
        assert_eq!(
            of_kind(&findings, "plugins.master-missing"),
            Vec::<&Finding>::new()
        );
    }

    #[test]
    fn a_group_that_needs_an_option_gets_the_one_that_fits_now() {
        let facts = Facts {
            plugins: vec![plugin("Skyrim.esm", &[])],
            installers: vec![hub(
                vec![step(
                    "Version",
                    Selection::ExactlyOne,
                    vec![
                        option("For Open Town", recommended_if_active("Town.esp"), &[]),
                        option("Plain", Vec::new(), &[]),
                    ],
                )],
                vec![chosen("Version", "For Open Town")],
            )],
            ..Facts::default()
        };
        let context = Context::new(&facts, &mallet_core::NoModSource);
        let [unfit] = context.removal().unfit.as_slice() else {
            panic!("expected one installer");
        };
        let names = |options: &[OptionToTick]| -> Vec<String> {
            options.iter().map(|option| option.option.clone()).collect()
        };
        assert_eq!(names(&unfit.untick), ["For Open Town"]);
        assert_eq!(names(&unfit.tick), ["Plain"]);
        assert_eq!(unfit.needs, ["Town.esp"]);
        assert_eq!(unfit.plugins, Vec::<String>::new());
    }

    #[test]
    fn a_group_of_all_options_is_left_as_it_is() {
        let facts = Facts {
            plugins: vec![plugin("Skyrim.esm", &[])],
            installers: vec![hub(
                vec![step(
                    "Core",
                    Selection::All,
                    vec![option("For Town", recommended_if_active("Town.esp"), &[])],
                )],
                vec![chosen("Core", "For Town")],
            )],
            ..Facts::default()
        };
        let context = Context::new(&facts, &mallet_core::NoModSource);
        assert_eq!(context.removal().unfit, Vec::new());
    }

    #[test]
    fn a_step_shown_only_for_a_left_out_option_goes_with_it() {
        let mut switch = option("Open Town version", recommended_if_active("Town.esp"), &[]);
        switch.sets_flags = vec![("town".to_owned(), "on".to_owned())];
        let mut town_step = step(
            "Town extras",
            Selection::Any,
            vec![option("Market", Vec::new(), &[])],
        );
        town_step.visible = Some(Condition::All(vec![Condition::Flag {
            name: "town".to_owned(),
            value: "on".to_owned(),
        }]));
        let facts = Facts {
            plugins: vec![plugin("Skyrim.esm", &[])],
            installers: vec![hub(
                vec![step("Start", Selection::Any, vec![switch]), town_step],
                vec![
                    chosen("Start", "Open Town version"),
                    chosen("Town extras", "Market"),
                ],
            )],
            ..Facts::default()
        };
        let context = Context::new(&facts, &mallet_core::NoModSource);
        let [unfit] = context.removal().unfit.as_slice() else {
            panic!("expected one installer");
        };
        let names: Vec<_> = unfit
            .untick
            .iter()
            .map(|option| option.option.as_str())
            .collect();
        assert_eq!(names, ["Open Town version", "Market"]);
    }

    #[test]
    fn a_folder_of_patches_and_what_the_installer_put_in_by_itself_are_known() {
        let mut folder = option("Town patches", Vec::new(), &[]);
        folder.installs = vec![FileInstall {
            source: "Patches/Town".to_owned(),
            destination: String::new(),
            folder: true,
        }];
        let mut installer = hub(
            vec![step("Patches", Selection::Any, vec![folder])],
            vec![chosen("Patches", "Town patches")],
        );
        installer.archive_plugins = vec![
            "Patches/Town/Hub - Town.esp".to_owned(),
            "Patches/Town/Optional/Hub - Town Extra.esp".to_owned(),
            "Patches/Other/Hub - Other.esp".to_owned(),
            "Patches/Auto/Hub - Fort.esp".to_owned(),
        ];
        installer.conditional = vec![ConditionalInstall {
            condition: Condition::All(vec![Condition::File {
                file: "Fort.esp".to_owned(),
                state: FileState::Active,
            }]),
            installs: vec![FileInstall {
                source: "Patches/Auto".to_owned(),
                destination: String::new(),
                folder: true,
            }],
        }];
        let facts = Facts {
            plugins: vec![
                plugin("Skyrim.esm", &[]),
                plugin("Hub - Town.esp", &["Skyrim.esm", "Town.esp"]),
                plugin("Hub - Fort.esp", &["Skyrim.esm", "Fort.esp"]),
            ],
            installers: vec![installer],
            ..Facts::default()
        };
        let context = Context::new(&facts, &mallet_core::NoModSource);
        let removal = context.removal();
        assert!(removal.origin("Hub - Town.esp").is_some());
        assert!(removal.origin("Hub - Town Extra.esp").is_none());
        let [unfit] = removal.unfit.as_slice() else {
            panic!("expected one installer, got {:?}", removal.unfit);
        };
        assert_eq!(unfit.untick.len(), 1);
        assert_eq!(unfit.plugins, ["Hub - Town.esp", "Hub - Fort.esp"]);
        assert_eq!(unfit.masters, ["Town.esp", "Fort.esp"]);
    }

    #[test]
    fn a_mod_that_is_only_a_patch_for_what_went_is_switched_off() {
        let facts = Facts {
            plugins: vec![
                plugin("Skyrim.esm", &[]),
                plugin(
                    "Town - Fort patch.esp",
                    &["Skyrim.esm", "Town.esp", "Fort.esp"],
                ),
                plugin("Town - Fort patch extra.esp", &["Town - Fort patch.esp"]),
                plugin("Mine.esp", &["Skyrim.esm", "Gone.esp"]),
                plugin("Mine - Base.esp", &["Skyrim.esm"]),
            ],
            ..Facts::default()
        };
        let manager = Manager {
            owners: vec![
                ("Town - Fort patch.esp", "Town Fort Patch"),
                ("Town - Fort patch extra.esp", "Town Fort Patch"),
                ("Mine.esp", "Mine"),
                ("Mine - Base.esp", "Mine"),
            ],
            switched_off: Vec::new(),
        };
        let findings = run_all(&Context::new(&facts, &manager));
        let missing = of_kind(&findings, "plugins.master-missing");
        let [first, second] = missing[..] else {
            panic!("expected two missing masters, got {missing:?}");
        };
        let (patch, mine) = if first.args["plugin"] == ArgValue::from("Mine.esp") {
            (second, first)
        } else {
            (first, second)
        };
        // Every plugin of the patch mod loses a master: switch it off.
        assert_eq!(patch.args["wayOut"], ArgValue::from("patch-mod"));
        assert_eq!(
            patch.actions,
            [Action::DisableMod {
                mod_ref: mod_ref("Town Fort Patch")
            }]
        );
        assert_eq!(patch.args["gone"], ArgValue::from("Town.esp"));
        // A mod with a plugin that still works: only the plugin goes.
        assert_eq!(mine.args["wayOut"], ArgValue::from("plugin"));
        assert_eq!(
            mine.actions,
            [
                Action::DisablePlugins {
                    plugins: vec!["Mine.esp".to_owned()]
                },
                Action::DisableMod {
                    mod_ref: mod_ref("Mine")
                },
            ]
        );
    }

    #[test]
    fn plugins_of_files_and_folders_are_named_by_file() {
        let installs = [
            FileInstall {
                source: "a/One.esp".to_owned(),
                destination: String::new(),
                folder: false,
            },
            FileInstall {
                source: "a/two.bin".to_owned(),
                destination: "Two.ESM".to_owned(),
                folder: false,
            },
            FileInstall {
                source: "a/Three.esp".to_owned(),
                destination: "textures".to_owned(),
                folder: false,
            },
            FileInstall {
                source: String::new(),
                destination: String::new(),
                folder: true,
            },
        ];
        assert_eq!(
            plugins_of(&installs, &["Top.esl".to_owned(), "deep/No.esp".to_owned()]),
            ["One.esp", "Two.ESM", "Top.esl"]
        );
    }
}
