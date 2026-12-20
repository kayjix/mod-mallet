//! Mod Mallet's texts.
//!
//! Findings carry no prose, only a kind and arguments (ADR 0007). This crate
//! turns them into sentences in the reader's language. Both the command line
//! and the desktop app go through it, so a finding reads the same everywhere.
//!
//! The texts are [Fluent](https://projectfluent.org) files under `locales/`,
//! one directory per language, compiled into the binary. English is the
//! source language. A test fails if any language lacks a message that
//! another one has, or if a kind declared in `mallet-core` has no texts.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use mallet_core::duel::{ModDuel, SuggestionReason, Topic};
use mallet_core::{
    Action, ActionOutcome, ActionStatus, ArgValue, Confidence, Finding, GameInfo, InstalledPatch,
    KindInfo, LoadedPlugin, LocationOrigin, LocationRole, ManagerChoice, ModInfo, OptionToTick,
    ScanLocation, ScanReport, Severity, Tool, ToolGroup, ToolNeed, ToolReason, ToolState, WorldMap,
};

/// The mod manager that knows the mod an action is about, if the action is
/// about a mod.
fn action_source(action: &Action) -> Option<&str> {
    match action {
        Action::ReinstallMod { mod_ref, .. }
        | Action::DisableMod { mod_ref }
        | Action::EnableMod { mod_ref } => Some(mod_ref.source.as_str()),
        Action::FileOverrides {
            leave_out, provide, ..
        } => leave_out
            .iter()
            .chain(provide)
            .next()
            .map(|mod_ref| mod_ref.source.as_str()),
        Action::HideObjects { .. }
        | Action::LoadAfter { .. }
        | Action::DisablePlugins { .. }
        | Action::Deploy
        | Action::EnablePlugins { .. }
        | Action::SortPlugins
        | Action::LoadLast { .. }
        | Action::StopLoadLast { .. }
        | Action::RemoveLoadAfter { .. } => None,
    }
}

/// The message of an action, its arguments, and the installer options it
/// names to tick.
fn action_message(
    action: &Action,
) -> (&'static str, Vec<(&'static str, ArgValue)>, &[OptionToTick]) {
    match action {
        Action::ReinstallMod {
            mod_ref,
            tick,
            untick,
        } if !untick.is_empty() => (
            "action-reinstall-mod-leave-out",
            vec![
                ("mod", ArgValue::from(mod_ref.name.as_str())),
                (
                    "count",
                    ArgValue::Number(i64::try_from(untick.len()).unwrap_or(i64::MAX)),
                ),
                (
                    "tickCount",
                    ArgValue::Number(i64::try_from(tick.len()).unwrap_or(i64::MAX)),
                ),
            ],
            tick,
        ),
        Action::ReinstallMod { mod_ref, tick, .. } => (
            "action-reinstall-mod",
            vec![("mod", ArgValue::from(mod_ref.name.as_str()))],
            tick,
        ),
        Action::HideObjects { patch } => ("action-hide-objects", patch_args(patch), &[]),
        Action::LoadAfter { plugin, after } => (
            "action-load-after",
            vec![
                ("plugin", ArgValue::from(plugin.as_str())),
                ("after", ArgValue::from(after.as_str())),
            ],
            &[],
        ),
        Action::DisableMod { mod_ref } => (
            "action-disable-mod",
            vec![("mod", ArgValue::from(mod_ref.name.as_str()))],
            &[],
        ),
        Action::DisablePlugins { plugins } => {
            ("action-disable-plugins", disable_plugins_args(plugins), &[])
        }
        Action::EnableMod { mod_ref } => (
            "action-enable-mod",
            vec![("mod", ArgValue::from(mod_ref.name.as_str()))],
            &[],
        ),
        Action::FileOverrides {
            files,
            leave_out,
            provide,
        } => {
            let (id, args) = file_overrides_args(files, leave_out, provide);
            (id, args, &[])
        }
        Action::Deploy => ("action-deploy", Vec::new(), &[]),
        Action::EnablePlugins { plugins } => {
            ("action-enable-plugins", disable_plugins_args(plugins), &[])
        }
        Action::SortPlugins => ("action-sort-plugins", Vec::new(), &[]),
        Action::LoadLast { plugins, .. } => ("action-load-last", own_plugins_args(plugins), &[]),
        Action::StopLoadLast { plugins } => {
            ("action-stop-load-last", own_plugins_args(plugins), &[])
        }
        Action::RemoveLoadAfter { plugin, after } => (
            "action-remove-load-after",
            vec![
                ("plugin", ArgValue::from(plugin.as_str())),
                ("after", ArgValue::from(after.as_str())),
            ],
            &[],
        ),
    }
}

/// The arguments of keeping a patch's own plugins last (ADR 0116): the
/// first of them, and how many.
fn own_plugins_args(plugins: &[String]) -> Vec<(&'static str, ArgValue)> {
    vec![
        (
            "plugin",
            ArgValue::from(plugins.first().map_or("", String::as_str)),
        ),
        (
            "count",
            ArgValue::Number(i64::try_from(plugins.len()).unwrap_or(i64::MAX)),
        ),
    ]
}

/// The arguments of switching plugins off: the plugin the action is about,
/// and those that build on it (ADR 0073).
fn disable_plugins_args(plugins: &[String]) -> Vec<(&'static str, ArgValue)> {
    let (first, others) = plugins
        .split_first()
        .map_or(("", &[][..]), |(first, others)| (first.as_str(), others));
    vec![
        ("plugin", ArgValue::from(first)),
        (
            "otherCount",
            ArgValue::Number(i64::try_from(others.len()).unwrap_or(i64::MAX)),
        ),
        ("others", ArgValue::from(others.join(", ").as_str())),
    ]
}

/// The text and arguments of deciding whose copies of files reach the game
/// (ADR 0054): one mod's, the archives', or as before.
fn file_overrides_args(
    files: &[String],
    leave_out: &[mallet_core::ModRef],
    provide: &[mallet_core::ModRef],
) -> (&'static str, Vec<(&'static str, ArgValue)>) {
    let id = match (leave_out.is_empty(), provide.first()) {
        (true, _) => "action-file-overrides-reset",
        (false, Some(_)) => "action-file-overrides",
        (false, None) => "action-file-overrides-archives",
    };
    let winner = provide.first().map_or("", |mod_ref| mod_ref.name.as_str());
    (
        id,
        vec![
            ("mod", ArgValue::from(winner)),
            (
                "count",
                ArgValue::Number(i64::try_from(files.len()).unwrap_or(i64::MAX)),
            ),
        ],
    )
}
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

mod share;

pub use share::RenderedShare;

/// A language Mod Mallet can speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    /// English, the source language.
    #[default]
    En,
    /// German.
    De,
}

impl Locale {
    /// Every supported language.
    pub const ALL: [Self; 2] = [Self::En, Self::De];

    /// The language code, for example `de`.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
        }
    }

    /// Finds the supported language for a tag such as `de`, `de-DE` or
    /// `en_US.UTF-8`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let language = tag
            .split(['-', '_', '.'])
            .next()?
            .trim()
            .to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|locale| locale.code() == language)
    }

    /// The Fluent sources of this language.
    fn sources(self) -> [&'static str; 2] {
        match self {
            Self::En => [
                include_str!("../locales/en/findings.ftl"),
                include_str!("../locales/en/ui.ftl"),
            ],
            Self::De => [
                include_str!("../locales/de/findings.ftl"),
                include_str!("../locales/de/ui.ftl"),
            ],
        }
    }
}

/// The texts that describe a kind of finding in general.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindText {
    /// One line naming the problem.
    pub title: String,
    /// What the problem is and why it matters.
    pub explanation: String,
    /// What to do about it.
    pub remedy: String,
}

/// A finding together with its texts in one language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedFinding {
    /// The finding itself.
    pub finding: Finding,
    /// One line naming the problem.
    pub title: String,
    /// This finding in a few words, for a list in which each finding has
    /// one line.
    pub headline: String,
    /// What exactly is wrong in this setup.
    pub summary: String,
    /// What the problem is and why it matters.
    pub explanation: String,
    /// What to do about it.
    pub remedy: String,
    /// The severity in words.
    pub severity_label: String,
    /// The confidence in words.
    pub confidence_label: String,
    /// What can be done about the finding, in words.
    pub actions: Vec<RenderedAction>,
}

/// An action together with its texts in one language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedAction {
    /// The action itself, to hand back when the user chooses it.
    pub action: Action,
    /// A few words for a button.
    pub label: String,
    /// What will happen, in a sentence or two.
    pub description: String,
    /// The options to tick, each with the page it is on in words.
    pub guide: Vec<RenderedTick>,
    /// The options a reinstall leaves out, each with the page it is on in
    /// words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leave_out: Vec<RenderedTick>,
}

/// An option to tick in an installer, with its page in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedTick {
    /// The option and where it is.
    pub tick: OptionToTick,
    /// The page, such as "Page 5 of 7".
    pub page_label: String,
}

/// What became of an action, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedOutcome {
    /// The outcome itself.
    pub outcome: ActionOutcome,
    /// What happened and what to do next.
    pub message: String,
}

/// How things stand between Mod Mallet and the mod manager, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedLink {
    /// Whether the link is installed in the mod manager.
    pub installed: bool,
    /// Whether the mod manager is answering through it.
    pub running: bool,
    /// Whether the mod manager has to be restarted to load the installed
    /// version of the link.
    pub restart_needed: bool,
    /// The state in a sentence.
    pub message: String,
    /// Why the link exists and what it does, for asking the user before
    /// installing it.
    pub explanation: String,
}

/// A duel between two mods, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedDuel {
    /// The duel itself.
    pub duel: ModDuel,
    /// Each topic as a few words, such as "34 faces", in the duel's order.
    pub topic_labels: Vec<String>,
    /// Why the suggested side is suggested, if one is.
    pub suggestion: Option<String>,
    /// What each of the duel's resolutions does in the game, in the same
    /// order as `duel.resolutions`, worded for the mod manager the report
    /// names: for Mod Organizer 2 the step to take there (ADR 0115).
    #[serde(default)]
    pub resolution_steps: Vec<String>,
    /// For each side whose pick hands nothing to the mod manager, why: it
    /// already wins in the game, or the decision can only be recorded.
    #[serde(default)]
    pub no_step: [Option<String>; 2],
}

/// A program or file the setup needs, with its name and purpose in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedTool {
    /// The tool itself.
    pub tool: Tool,
    /// Its name.
    pub name: String,
    /// What it is for, in a sentence or two.
    pub purpose: String,
    /// Its state in a word or two.
    pub state_label: String,
    /// How much the setup depends on it, in a word.
    pub need_label: String,
    /// Which tool brings it along, in words, if one does.
    pub provided_label: Option<String>,
    /// Why it is in that state, for a tooltip, where the state alone does
    /// not say it.
    #[serde(default)]
    pub reason_label: Option<String>,
}

/// Everything the setup needs besides its mods, in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedToolbox {
    /// The tools, in the order they were looked at.
    pub tools: Vec<RenderedTool>,
    /// How many of them want the user's attention.
    pub attention: u32,
}

/// A place the scan looked at, with its role and origin in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedLocation {
    /// The place itself.
    pub location: ScanLocation,
    /// What the place is for.
    pub role_label: String,
    /// How Mod Mallet came to look there.
    pub origin_label: String,
}

/// The places a scan reads, in words, for showing them before anything is
/// read and for changing them later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedPlaces {
    /// Whether the user has agreed to these places before.
    pub confirmed: bool,
    /// The places, each with its role and origin in words. A place with an
    /// empty path could not be found and has to be named by the user.
    pub places: Vec<RenderedLocation>,
    /// The mod managers Mod Mallet can read, and which one the places are
    /// for (ADR 0064). Filled in by the caller, which knows the machine.
    #[serde(default)]
    pub managers: ManagerChoice,
}

/// A scan report together with its texts in one language.
///
/// This is what the desktop app receives. Its JSON form is described by
/// `schemas/rendered-report.schema.json`, which is generated from this type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderedReport {
    /// The language of the texts.
    pub locale: Locale,
    /// When the scan ran, in seconds since 1970-01-01 UTC.
    pub scanned_at: u64,
    /// The game that was scanned.
    pub game: GameInfo,
    /// How many script extender plugins were examined.
    pub extender_plugins_checked: u32,
    /// How many active plugins were read.
    pub plugins_checked: u32,
    /// How many archives were read.
    pub archives_checked: u32,
    /// How many mod installers were read.
    pub installers_checked: u32,
    /// How many replacement meshes were compared with the mesh they
    /// replace.
    pub meshes_checked: u32,
    /// The places the scan looked at.
    pub locations: Vec<RenderedLocation>,
    /// What the mod manager knows about the installed mods.
    pub mods: Vec<ModInfo>,
    /// Where mods place objects, and where they collide.
    pub map: WorldMap,
    /// Whether Base Object Swapper, which patches need, is installed.
    pub object_swapper: bool,
    /// Mod Mallet's patch as it is in the game now, if there is one.
    pub installed_patch: Option<InstalledPatch>,
    /// The mods for the game's Unreal Engine side (ADR 0065).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreal_paks: Vec<mallet_core::UnrealPak>,
    /// What two mods disagree about, pair by pair.
    pub duels: Vec<RenderedDuel>,
    /// The plugins of mods the mod manager keeps switched off, whose
    /// collisions and decisions wait until the mod is on again (ADR 0061).
    #[serde(default)]
    pub switched_off_plugins: Vec<mallet_core::SwitchedOffPlugin>,
    /// The active plugins in load order, each with the plugins it needs.
    #[serde(default)]
    pub load_order: Vec<LoadedPlugin>,
    /// What changed in the versions since an earlier scan, and what of it
    /// no longer fits (ADR 0079).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_changes: Option<mallet_core::VersionChanges>,
    /// The navigation meshes behind the findings about paths between mods
    /// (ADR 0093).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path_conflicts: Vec<mallet_core::paths_between::PathConflict>,
    /// The places where two plugins laid paths over each other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path_stacks: Vec<mallet_core::paths_between::PathStack>,
    /// The places where a mod placed objects without paths (ADR 0118).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlaid_paths: Vec<mallet_core::path_build::UnlaidPaths>,
    /// The pairs of doors merged by hand that can no longer be merged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub door_merges_refused: Vec<mallet_core::RefusedDoorMerge>,
    /// The plugins active plugins need that are not loaded, with the mod
    /// that has each: what removing or switching off a mod left behind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_masters: Vec<mallet_core::MissingMaster>,
    /// The trouble each mod makes and the pairs that meet at many places
    ///.
    #[serde(default, skip_serializing_if = "mallet_core::TroubleReport::is_empty")]
    pub trouble: mallet_core::TroubleReport,
    /// The findings with their texts, most severe first.
    pub findings: Vec<RenderedFinding>,
}

/// The texts of one language.
pub struct Messages {
    locale: Locale,
    bundle: FluentBundle<FluentResource>,
}

impl Messages {
    /// Loads the texts of `locale`.
    pub fn new(locale: Locale) -> Self {
        Self::load(locale).0
    }

    /// Loads the texts and also returns everything that is wrong with them.
    /// Production code ignores the problems; the tests insist on none.
    fn load(locale: Locale) -> (Self, Vec<String>) {
        let language: LanguageIdentifier = locale.code().parse().unwrap_or_default();
        let mut bundle = FluentBundle::new(vec![language]);
        // Fluent wraps arguments in invisible direction marks by default.
        // They help in mixed left-to-right and right-to-left text but break
        // copying a file name out of a terminal.
        bundle.set_use_isolating(false);

        let mut problems = Vec::new();
        for source in locale.sources() {
            let resource = match FluentResource::try_new(source.to_owned()) {
                Ok(resource) => resource,
                Err((resource, errors)) => {
                    problems.extend(errors.iter().map(|error| format!("{error:?}")));
                    resource
                }
            };
            if let Err(errors) = bundle.add_resource(resource) {
                problems.extend(errors.iter().map(|error| format!("{error:?}")));
            }
        }
        (Self { locale, bundle }, problems)
    }

    /// The language of these texts.
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// The text of message `id` with `args` filled in.
    ///
    /// A message that does not exist yields its own id, so a gap shows up as
    /// an odd word in the output instead of a crash.
    pub fn text(&self, id: &str, args: &[(&str, ArgValue)]) -> String {
        let args: Vec<_> = args.iter().map(|(name, value)| (*name, value)).collect();
        self.format(id, None, &args).0
    }

    /// The general texts of a kind of finding.
    pub fn kind(&self, kind: &KindInfo) -> KindText {
        self.kind_by_id(kind.id)
    }

    /// The severity in words.
    pub fn severity(&self, severity: Severity) -> String {
        let id = match severity {
            Severity::Error => "severity-error",
            Severity::Warning => "severity-warning",
            Severity::Info => "severity-info",
        };
        self.text(id, &[])
    }

    /// The confidence in words.
    pub fn confidence(&self, confidence: Confidence) -> String {
        let id = match confidence {
            Confidence::Certain => "confidence-certain",
            Confidence::Likely => "confidence-likely",
            Confidence::Hint => "confidence-hint",
        };
        self.text(id, &[])
    }

    /// Puts a finding into words.
    pub fn render(&self, finding: &Finding) -> RenderedFinding {
        self.render_for(finding, None)
    }

    /// Puts a finding into words, with its actions worded for the mod
    /// manager `manager` (`vortex`, `mo2`) if it is known.
    pub fn render_for(&self, finding: &Finding, manager: Option<&str>) -> RenderedFinding {
        let KindText {
            title,
            explanation,
            remedy,
        } = self.kind_by_id(&finding.kind);
        let args: Vec<_> = finding
            .args
            .iter()
            .map(|(name, value)| (name.as_str(), value))
            .collect();
        let id = message_id(&finding.kind);
        let (summary, _) = self.format(&id, Some("summary"), &args);
        let (headline, _) = self.format(&id, Some("headline"), &args);

        RenderedFinding {
            finding: finding.clone(),
            title,
            headline,
            summary,
            explanation,
            remedy,
            severity_label: self.severity(finding.severity),
            confidence_label: self.confidence(finding.confidence),
            actions: finding
                .actions
                .iter()
                .map(|action| self.render_action_for(action, manager))
                .collect(),
        }
    }

    /// Puts an action into words.
    pub fn render_action(&self, action: &Action) -> RenderedAction {
        self.render_action_for(action, None)
    }

    /// Puts an action into words for the mod manager `manager` (`vortex`,
    /// `mo2`), or for the one that knows the action's mod. Mod Organizer
    /// takes no requests, so for it the words say what to do there by hand
    /// (ADR 0064).
    pub fn render_action_for(&self, action: &Action, manager: Option<&str>) -> RenderedAction {
        let by_hand = manager == Some(mallet_core::managers::MOD_ORGANIZER)
            || action_source(action) == Some(mallet_core::managers::MOD_ORGANIZER);
        let (id, args, ticks) = action_message(action);
        let args: Vec<_> = args.iter().map(|(name, value)| (*name, value)).collect();
        let id = if by_hand {
            format!("{id}-mo2")
        } else {
            id.to_owned()
        };
        let rendered_ticks = |options: &[OptionToTick]| -> Vec<RenderedTick> {
            options
                .iter()
                .map(|tick| RenderedTick {
                    tick: tick.clone(),
                    page_label: self.text(
                        "guide-page",
                        &[
                            ("page", ArgValue::Number(i64::from(tick.page))),
                            ("pages", ArgValue::Number(i64::from(tick.pages))),
                        ],
                    ),
                })
                .collect()
        };
        RenderedAction {
            action: action.clone(),
            label: self.format(&id, None, &args).0,
            description: self.format(&id, Some("description"), &args).0,
            guide: rendered_ticks(ticks),
            leave_out: match action {
                Action::ReinstallMod { untick, .. } => rendered_ticks(untick),
                _ => Vec::new(),
            },
        }
    }

    /// Puts the outcome of an action into words.
    pub fn render_outcome(&self, outcome: &ActionOutcome) -> RenderedOutcome {
        let id = match outcome.status {
            ActionStatus::Started => "outcome-started",
            ActionStatus::Installing => "outcome-installing",
            ActionStatus::Applied => "outcome-applied",
            ActionStatus::Deploying => "outcome-deploying",
            ActionStatus::LinkMissing => "outcome-link-missing",
            ActionStatus::ManagerNotRunning => "outcome-manager-not-running",
            ActionStatus::NoAnswer => "outcome-no-answer",
            ActionStatus::WrongGame => "outcome-wrong-game",
            ActionStatus::UnknownMod => "outcome-unknown-mod",
            ActionStatus::ArchiveMissing => "outcome-archive-missing",
            ActionStatus::Unsupported => "outcome-unsupported",
            ActionStatus::Failed => "outcome-failed",
            // A patch was written for the user to install.
            ActionStatus::ByHand if outcome.detail.is_some() => "outcome-by-hand-patch",
            ActionStatus::ByHand => "outcome-by-hand",
        };
        let detail = ArgValue::from(outcome.detail.as_deref().unwrap_or("?"));
        RenderedOutcome {
            outcome: outcome.clone(),
            message: self.text(id, &[("detail", detail)]),
        }
    }

    /// Puts the state of the link to the mod manager into words.
    pub fn render_link(
        &self,
        installed: bool,
        running: bool,
        restart_needed: bool,
    ) -> RenderedLink {
        let id = match (installed, running) {
            (true, true) if restart_needed => "link-restart-needed",
            (true, true) => "link-ready",
            (true, false) => "link-not-running",
            // Not the current version, yet something answers: another
            // version is installed.
            (false, true) => "link-other-version",
            (false, false) => "link-missing",
        };
        RenderedLink {
            installed,
            running,
            restart_needed,
            message: self.text(id, &[]),
            explanation: self.text("link-explanation", &[]),
        }
    }

    /// Puts a duel between two mods into words.
    pub fn render_duel(&self, duel: &ModDuel, manager: Option<&str>) -> RenderedDuel {
        let topic_id = |topic: Topic| match topic {
            Topic::Faces => "faces",
            Topic::Textures => "textures",
            Topic::Meshes => "meshes",
            Topic::Objects => "objects",
            Topic::Contained => "contained",
            Topic::Files => "files",
        };
        let topic_labels = duel
            .topics
            .iter()
            .map(|topic| {
                self.text(
                    &format!("duel-topic-{}", topic_id(topic.topic)),
                    &[("count", ArgValue::Number(i64::from(topic.count)))],
                )
            })
            .collect();
        let suggestion = duel.suggestion.as_ref().map(|suggestion| {
            let [first, second] = &duel.sides;
            let (winner, other) = if suggestion.side == 0 {
                (first, second)
            } else {
                (second, first)
            };
            let names = [
                ("winner", ArgValue::from(winner.name.as_str())),
                ("other", ArgValue::from(other.name.as_str())),
            ];
            match suggestion.reason {
                SuggestionReason::BuiltOn => self.text("duel-suggest-built-on", &names),
                SuggestionReason::TechnicalFiles => self.text("duel-suggest-technical", &names),
                SuggestionReason::Specialist => {
                    let subject = self.text(
                        &format!(
                            "duel-subject-{}",
                            topic_id(suggestion.topic.unwrap_or(Topic::Objects))
                        ),
                        &[],
                    );
                    let [winner, other] = names;
                    self.text(
                        "duel-suggest-specialist",
                        &[winner, other, ("subject", ArgValue::from(subject.as_str()))],
                    )
                }
            }
        });
        let resolution_steps = duel
            .resolutions
            .iter()
            .map(|resolution| self.duel_step(duel, resolution, manager))
            .collect();
        let no_step = [0u8, 1].map(|side| {
            if duel
                .resolutions
                .iter()
                .any(|resolution| resolution.side == side)
            {
                return None;
            }
            let name = duel
                .sides
                .get(usize::from(side))
                .map_or("", |found| found.name.as_str());
            // Placed objects go into the patch, which the window says.
            let about_files: Vec<_> = duel
                .topics
                .iter()
                .filter(|topic| !matches!(topic.topic, Topic::Objects | Topic::Contained))
                .collect();
            if about_files.is_empty() {
                return None;
            }
            let wins_already = about_files.iter().all(|topic| topic.winning == Some(side));
            Some(self.text(
                if wins_already {
                    "duel-pick-wins-already"
                } else {
                    "duel-pick-recorded"
                },
                &[("name", ArgValue::from(name))],
            ))
        });
        RenderedDuel {
            duel: duel.clone(),
            topic_labels,
            suggestion,
            resolution_steps,
            no_step,
        }
    }

    /// What one resolution of a duel does, in a sentence: in the words of
    /// the duel where Mod Mallet knows them, else the action's own.
    fn duel_step(
        &self,
        duel: &ModDuel,
        resolution: &mallet_core::duel::DuelResolution,
        manager: Option<&str>,
    ) -> String {
        let by_hand = manager == Some(mallet_core::managers::MOD_ORGANIZER)
            || action_source(&resolution.action) == Some(mallet_core::managers::MOD_ORGANIZER);
        let suffix = if by_hand { "-mo2" } else { "" };
        let winner = duel
            .sides
            .get(usize::from(resolution.side))
            .map_or("", |side| side.name.as_str());
        match &resolution.action {
            Action::FileOverrides {
                files,
                leave_out,
                provide,
            } if provide.is_empty() && !leave_out.is_empty() => {
                let losers: Vec<&str> = leave_out
                    .iter()
                    .map(|mod_ref| {
                        duel.sides
                            .iter()
                            .find(|side| side.mod_ref.as_ref() == Some(mod_ref))
                            .map_or(mod_ref.name.as_str(), |side| side.name.as_str())
                    })
                    .collect();
                self.text(
                    &format!("duel-step-leave-out{suffix}"),
                    &[
                        ("winner", ArgValue::from(winner)),
                        ("loser", ArgValue::from(losers.join(", ").as_str())),
                        (
                            "count",
                            ArgValue::Number(i64::try_from(files.len()).unwrap_or(i64::MAX)),
                        ),
                    ],
                )
            }
            Action::LoadAfter { plugin, after } => self.text(
                &format!("duel-step-load-after{suffix}"),
                &[
                    ("plugin", ArgValue::from(plugin.as_str())),
                    ("after", ArgValue::from(after.as_str())),
                ],
            ),
            other => self.render_action_for(other, manager).description,
        }
    }

    /// Puts what the setup needs besides its mods into words.
    pub fn render_toolbox(&self, tools: &[Tool]) -> RenderedToolbox {
        let rendered: Vec<RenderedTool> = tools
            .iter()
            .map(|tool| RenderedTool {
                tool: tool.clone(),
                // A modding tool of the mod manager goes by the name the
                // manager shows, which is the one the user knows it by.
                name: match (&tool.label, tool.group) {
                    (Some(label), ToolGroup::ModTool) => label.clone(),
                    _ => self.text(&format!("tool-{}-name", tool.id), &[]),
                },
                purpose: self.text(
                    &format!(
                        "tool-{}-purpose",
                        if tool.id.starts_with("vortex-tool-") {
                            "vortex-tool"
                        } else {
                            tool.id.as_str()
                        }
                    ),
                    &[],
                ),
                state_label: self.text(
                    match tool.state {
                        ToolState::Ready => "tool-state-ready",
                        ToolState::Missing => "tool-state-missing",
                        ToolState::Outdated => "tool-state-outdated",
                        ToolState::Stopped => "tool-state-stopped",
                    },
                    &[],
                ),
                need_label: self.text(
                    match tool.need {
                        ToolNeed::Required => "tool-need-required",
                        ToolNeed::Recommended => "tool-need-recommended",
                        ToolNeed::Optional => "tool-need-optional",
                    },
                    &[],
                ),
                provided_label: tool.provided_by.as_ref().map(|provider| {
                    let provider = self.text(&format!("tool-{provider}-name"), &[]);
                    self.text(
                        "tool-provided-by",
                        &[("tool", ArgValue::from(provider.as_str()))],
                    )
                }),
                reason_label: tool.reason.map(|reason| {
                    let key = match reason {
                        ToolReason::FilesOlder => "tool-reason-files-older",
                        ToolReason::FilesNewer => "tool-reason-files-newer",
                        ToolReason::FilesDiffer => "tool-reason-files-differ",
                        ToolReason::RestartNeeded => "tool-reason-restart-needed",
                    };
                    self.text(
                        key,
                        &[
                            (
                                "installed",
                                ArgValue::from(tool.version.as_deref().unwrap_or("?")),
                            ),
                            (
                                "running",
                                ArgValue::from(tool.running_version.as_deref().unwrap_or("?")),
                            ),
                        ],
                    )
                }),
            })
            .collect();
        let attention = tools.iter().filter(|tool| tool.wants_attention()).count();
        RenderedToolbox {
            tools: rendered,
            attention: u32::try_from(attention).unwrap_or(u32::MAX),
        }
    }

    /// Puts a place the scan looked at into words.
    pub fn render_location(&self, location: &ScanLocation) -> RenderedLocation {
        let role = match location.role {
            LocationRole::GameDir => "location-game-dir",
            LocationRole::PluginList => "location-plugin-list",
            LocationRole::ExtenderLog => "location-extender-log",
            LocationRole::ManagerState => "location-manager-state",
            LocationRole::Downloads => "location-downloads",
            LocationRole::Unpacker => "location-unpacker",
            LocationRole::DeploymentManifest => "location-deployment-manifest",
            LocationRole::Masterlist => "location-masterlist",
            LocationRole::CrashLogs => "location-crash-logs",
            LocationRole::ModStaging => "location-mod-staging",
            LocationRole::ManagerInstance => "location-manager-instance",
            LocationRole::ManagerMods => "location-manager-mods",
        };
        let origin = match location.origin {
            LocationOrigin::Given => "origin-given",
            LocationOrigin::Registry => "origin-registry",
            LocationOrigin::Standard => "origin-standard",
            LocationOrigin::Steam => "origin-steam",
            LocationOrigin::Gog => "origin-gog",
            LocationOrigin::Manager => "origin-manager",
            LocationOrigin::ManagerSettings => "origin-manager-settings",
        };
        RenderedLocation {
            location: location.clone(),
            role_label: self.text(role, &[]),
            origin_label: self.text(origin, &[]),
        }
    }

    /// Puts the places a scan would read into words.
    pub fn render_places(&self, confirmed: bool, places: &[ScanLocation]) -> RenderedPlaces {
        RenderedPlaces {
            confirmed,
            places: places
                .iter()
                .map(|place| self.render_location(place))
                .collect(),
            managers: ManagerChoice::default(),
        }
    }

    /// Puts a whole report into words.
    pub fn render_report(&self, report: &ScanReport) -> RenderedReport {
        RenderedReport {
            locale: self.locale,
            scanned_at: report.scanned_at,
            game: report.game.clone(),
            extender_plugins_checked: report.extender_plugins_checked,
            plugins_checked: report.plugins_checked,
            archives_checked: report.archives_checked,
            installers_checked: report.installers_checked,
            meshes_checked: report.meshes_checked,
            locations: report
                .locations
                .iter()
                .map(|location| self.render_location(location))
                .collect(),
            findings: report
                .findings
                .iter()
                .map(|finding| self.render_for(finding, report.manager.as_deref()))
                .collect(),
            mods: report.mods.clone(),
            map: report.map.clone(),
            object_swapper: report.object_swapper,
            installed_patch: report.installed_patch.clone(),
            unreal_paks: report.unreal_paks.clone(),
            switched_off_plugins: report.switched_off_plugins.clone(),
            duels: {
                // The mod manager knows the proper names; deployments only
                // know folders.
                let names: std::collections::HashMap<&str, &str> = report
                    .mods
                    .iter()
                    .map(|info| (info.mod_ref.id.as_str(), info.mod_ref.name.as_str()))
                    .collect();
                report
                    .duels
                    .iter()
                    .map(|duel| {
                        let mut duel = duel.clone();
                        for side in &mut duel.sides {
                            if let Some(name) = side
                                .mod_ref
                                .as_ref()
                                .and_then(|mod_ref| names.get(mod_ref.id.as_str()))
                            {
                                side.name = (*name).to_owned();
                            }
                        }
                        self.render_duel(&duel, report.manager.as_deref())
                    })
                    .collect()
            },
            load_order: report.load_order.clone(),
            version_changes: report.version_changes.clone(),
            path_conflicts: report.path_conflicts.clone(),
            path_stacks: report.path_stacks.clone(),
            unlaid_paths: report.unlaid_paths.clone(),
            door_merges_refused: report.door_merges_refused.clone(),
            missing_masters: report.missing_masters.clone(),
            trouble: with_proper_names(&report.trouble, &report.mods),
        }
    }

    fn kind_by_id(&self, kind_id: &str) -> KindText {
        let id = message_id(kind_id);
        KindText {
            title: self.format(&id, None, &[]).0,
            explanation: self.format(&id, Some("explanation"), &[]).0,
            remedy: self.format(&id, Some("remedy"), &[]).0,
        }
    }

    /// Formats a message or one of its attributes. Returns the text and
    /// everything that went wrong while producing it.
    fn format(
        &self,
        id: &str,
        attribute: Option<&str>,
        args: &[(&str, &ArgValue)],
    ) -> (String, Vec<String>) {
        let name = attribute.map_or_else(|| id.to_owned(), |attribute| format!("{id}.{attribute}"));

        let Some(message) = self.bundle.get_message(id) else {
            return (name.clone(), vec![format!("message `{name}` is missing")]);
        };
        let pattern = match attribute {
            None => message.value(),
            Some(attribute) => message.get_attribute(attribute).map(|found| found.value()),
        };
        let Some(pattern) = pattern else {
            return (name.clone(), vec![format!("message `{name}` is missing")]);
        };

        let mut fluent_args = FluentArgs::new();
        for (arg_name, value) in args {
            let value = match value {
                ArgValue::Text(text) => FluentValue::from(text.as_str()),
                ArgValue::Number(number) => FluentValue::from(*number),
            };
            fluent_args.set(*arg_name, value);
        }

        let mut errors = Vec::new();
        let text = self
            .bundle
            .format_pattern(pattern, Some(&fluent_args), &mut errors)
            .into_owned();
        let problems = errors
            .iter()
            .map(|error| format!("message `{name}`: {error:?}"))
            .collect();
        (text, problems)
    }
}

/// The Fluent message id of a kind: Fluent ids cannot contain dots.
/// The trouble report with the names the mod manager shows for the mods:
/// deployments only know folders (as for duels).
fn with_proper_names(
    trouble: &mallet_core::TroubleReport,
    mods: &[mallet_core::ModInfo],
) -> mallet_core::TroubleReport {
    let names: std::collections::HashMap<&str, &str> = mods
        .iter()
        .map(|info| (info.mod_ref.id.as_str(), info.mod_ref.name.as_str()))
        .collect();
    let rename = |mod_ref: &mut mallet_core::ModRef| {
        if let Some(name) = names.get(mod_ref.id.as_str()) {
            (*name).clone_into(&mut mod_ref.name);
        }
    };
    let mut renamed = trouble.clone();
    for each in &mut renamed.mods {
        rename(&mut each.mod_ref);
        for partner in &mut each.partners {
            rename(&mut partner.mod_ref);
        }
    }
    for pair in &mut renamed.pairs {
        for mod_ref in &mut pair.mods {
            rename(mod_ref);
        }
    }
    renamed
}

fn message_id(kind_id: &str) -> String {
    kind_id.replace('.', "-")
}

/// The arguments of the action that installs a patch: its name, and what
/// it hides, moves and repairs (ADR 0070).
fn patch_args(patch: &mallet_core::Patch) -> Vec<(&'static str, ArgValue)> {
    let number = |count: usize| ArgValue::Number(i64::try_from(count).unwrap_or(i64::MAX));
    let moved = patch.moves.as_ref().map_or(0, |moves| moves.moves.len());
    let paths = patch.repairs.as_ref().map_or(0, |repairs| {
        repairs.places.iter().filter(|place| place.wanted()).count()
    });
    vec![
        ("name", ArgValue::from(patch.name.as_str())),
        ("count", number(patch.objects().len())),
        ("moved", number(moved)),
        ("paths", number(paths)),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use mallet_core::{GamePath, Subject, kinds};

    use super::*;

    #[test]
    fn a_tool_that_needs_an_update_says_why_in_both_languages() {
        let tool = Tool::new("mallet-link", ToolNeed::Recommended, ToolState::Outdated)
            .with_version(Some("0.13.1".to_owned()))
            .with_running_version(Some("0.13.0".to_owned()))
            .with_reason(Some(ToolReason::RestartNeeded));
        for locale in [Locale::En, Locale::De] {
            let rendered = Messages::new(locale).render_toolbox(std::slice::from_ref(&tool));
            let reason = rendered.tools[0].reason_label.clone().unwrap_or_default();
            assert!(
                reason.contains("0.13.0") && reason.contains("0.13.1"),
                "{reason}"
            );
        }
    }

    /// The ids of all messages and attributes in a Fluent source, as
    /// `message` and `message.attribute`. Good enough for comparing catalogs;
    /// it is not a Fluent parser.
    fn entries(source: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut current = String::new();
        for line in source.lines() {
            let Some((before_equals, _)) = line.split_once('=') else {
                continue;
            };
            let name = before_equals.trim();
            let is_identifier = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
            if !is_identifier {
                continue;
            }
            if line.starts_with(char::is_whitespace) {
                if let Some(attribute) = name.strip_prefix('.') {
                    found.insert(format!("{current}.{attribute}"));
                }
            } else {
                name.clone_into(&mut current);
                found.insert(current.clone());
            }
        }
        found
    }

    fn all_entries(locale: Locale) -> BTreeSet<String> {
        locale.sources().into_iter().flat_map(entries).collect()
    }

    fn sample_finding() -> Finding {
        Finding::new(
            &kinds::EXTENDER_PLUGIN_INCOMPATIBLE,
            Subject::File {
                path: GamePath::new("data/skse/plugins/old.dll"),
            },
        )
        .with_arg("file", "Old.dll")
        .with_arg("gameVersion", "1.7.104")
    }

    #[test]
    fn every_catalog_loads_without_problems() {
        for locale in Locale::ALL {
            let (_, problems) = Messages::load(locale);
            assert!(problems.is_empty(), "{}: {problems:?}", locale.code());
        }
    }

    #[test]
    fn every_language_has_the_same_messages() {
        let english = all_entries(Locale::En);
        assert_ne!(english, BTreeSet::new());
        for locale in Locale::ALL {
            let other = all_entries(locale);
            let missing: Vec<_> = english.difference(&other).collect();
            let extra: Vec<_> = other.difference(&english).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{}: missing {missing:?}, not in English {extra:?}",
                locale.code()
            );
        }
    }

    #[test]
    fn every_kind_has_complete_texts_in_every_language() {
        for locale in Locale::ALL {
            let messages = Messages::new(locale);
            for kind in kinds::ALL {
                let id = message_id(kind.id);
                let placeholder = ArgValue::from("x");
                let args: Vec<_> = kind.args.iter().map(|name| (*name, &placeholder)).collect();

                let checks = [
                    messages.format(&id, None, &[]),
                    messages.format(&id, Some("explanation"), &[]),
                    messages.format(&id, Some("remedy"), &[]),
                    messages.format(&id, Some("summary"), &args),
                    messages.format(&id, Some("headline"), &args),
                ];
                for (text, problems) in checks {
                    assert!(
                        problems.is_empty(),
                        "{} in {}: {problems:?}",
                        kind.id,
                        locale.code()
                    );
                    assert_ne!(text.trim(), "");
                }
            }
        }
    }

    /// A group that needs an option and has no other to choose: the texts
    /// must not promise a reinstall that cannot leave it out.
    #[test]
    fn stuck_installer_options_do_not_promise_a_reinstall() {
        let text = |locale, part: &str, reinstall: i64, stuck: i64| {
            let messages = Messages::new(locale);
            let values = [
                ("mod", ArgValue::from("Hub")),
                ("count", ArgValue::Number(1)),
                ("examples", ArgValue::from("A › B › C")),
                ("needs", ArgValue::from("")),
                ("needCount", ArgValue::Number(0)),
                ("plugins", ArgValue::from("")),
                ("pluginCount", ArgValue::Number(0)),
                ("gone", ArgValue::from("")),
                ("stuckCount", ArgValue::Number(stuck)),
                ("reinstall", ArgValue::Number(reinstall)),
            ];
            let args: Vec<_> = values.iter().map(|(name, value)| (*name, value)).collect();
            let (text, problems) = messages.format(
                &message_id(kinds::INSTALLER_OPTIONS_NO_LONGER_FIT.id),
                Some(part),
                &args,
            );
            assert!(problems.is_empty(), "{problems:?}");
            text
        };
        for (locale, promise) in [(Locale::En, "Reinstall"), (Locale::De, "Neuinstallation")] {
            let stuck = text(locale, "summary", 0, 1);
            assert!(!stuck.contains(promise), "{}: {stuck}", locale.code());
            // Where a reinstall does help, the text still says so.
            let fine = text(locale, "summary", 1, 0);
            assert!(fine.contains(promise), "{fine}");
            // Part of the options can be left out: it is said, and so is the rest.
            let partly = text(locale, "summary", 1, 1);
            assert!(partly.contains(promise), "{partly}");
        }
    }

    #[test]
    fn a_finding_is_put_into_words() {
        let rendered = Messages::new(Locale::En).render(&sample_finding());
        assert_eq!(
            rendered.title,
            "Script extender plugin does not support this game version"
        );
        assert_eq!(
            rendered.summary,
            "Old.dll was switched off because it was not built for game version 1.7.104."
        );
        assert_eq!(
            rendered.headline,
            "Old.dll does not support game version 1.7.104"
        );
        assert_eq!(rendered.severity_label, "Error");
        assert_eq!(rendered.confidence_label, "certain");
        assert_ne!(rendered.explanation, "");
        assert_ne!(rendered.remedy, "");
    }

    #[test]
    fn the_same_finding_reads_differently_in_german() {
        let rendered = Messages::new(Locale::De).render(&sample_finding());
        assert_eq!(
            rendered.summary,
            "Old.dll wurde abgeschaltet, weil es nicht für die Spielversion 1.7.104 gebaut ist."
        );
        assert_eq!(rendered.severity_label, "Fehler");
    }

    #[test]
    fn actions_and_their_outcomes_are_put_into_words_in_every_language() {
        let action = Action::ReinstallMod {
            mod_ref: mallet_core::ModRef {
                source: "vortex".to_owned(),
                id: "Patch Hub 1.0".to_owned(),
                name: "Patch Hub".to_owned(),
            },
            tick: vec![OptionToTick {
                page: 5,
                pages: 7,
                step: "Patches".to_owned(),
                group: "Cities".to_owned(),
                option: "City Overhaul".to_owned(),
                index: 2,
                description: String::new(),
            }],
            untick: Vec::new(),
        };
        let leave_out = Action::ReinstallMod {
            mod_ref: mallet_core::ModRef {
                source: "vortex".to_owned(),
                id: "Patch Hub 1.0".to_owned(),
                name: "Patch Hub".to_owned(),
            },
            tick: Vec::new(),
            untick: vec![OptionToTick {
                page: 2,
                pages: 7,
                step: "Patches".to_owned(),
                group: "Cities".to_owned(),
                option: "Open City".to_owned(),
                index: 1,
                description: String::new(),
            }],
        };
        let statuses = [
            ActionStatus::Started,
            ActionStatus::LinkMissing,
            ActionStatus::ManagerNotRunning,
            ActionStatus::NoAnswer,
            ActionStatus::WrongGame,
            ActionStatus::UnknownMod,
            ActionStatus::ArchiveMissing,
            ActionStatus::Unsupported,
            ActionStatus::Failed,
        ];
        for locale in Locale::ALL {
            let messages = Messages::new(locale);

            let rendered = messages.render_action(&action);
            assert!(!rendered.label.contains("action-"), "{}", rendered.label);
            assert!(rendered.description.contains("Patch Hub"));
            for manager in [None, Some("mo2")] {
                let left = messages.render_action_for(&leave_out, manager);
                assert!(left.label.contains("Patch Hub"), "{}", left.label);
                assert!(!left.description.contains('{'), "{}", left.description);
                assert_eq!(left.leave_out.len(), 1);
                assert!(left.leave_out[0].page_label.contains('2'));
            }

            for status in statuses {
                let outcome = ActionOutcome {
                    status,
                    detail: Some("disk full".to_owned()),
                };
                let message = messages.render_outcome(&outcome).message;
                assert!(!message.starts_with("outcome-"), "{message}");
                assert!(!message.contains('{'), "{message}");
            }
            assert!(
                messages
                    .render_outcome(&ActionOutcome {
                        status: ActionStatus::Failed,
                        detail: Some("disk full".to_owned()),
                    })
                    .message
                    .contains("disk full")
            );

            let page = &messages.render_action(&action).guide[0].page_label;
            assert!(page.contains('5') && page.contains('7'), "{page}");
            assert!(!page.starts_with("guide-"), "{page}");

            for (installed, running, restart) in [
                (true, true, false),
                (true, true, true),
                (true, false, false),
                (false, false, false),
                (false, true, false),
            ] {
                let link = messages.render_link(installed, running, restart);
                assert!(!link.message.starts_with("link-"), "{}", link.message);
                assert!(!link.explanation.starts_with("link-"));
            }
        }
    }

    #[test]
    fn a_finding_brings_its_actions_in_words() {
        let finding = sample_finding().with_action(Action::ReinstallMod {
            mod_ref: mallet_core::ModRef {
                source: "vortex".to_owned(),
                id: "Patch Hub 1.0".to_owned(),
                name: "Patch Hub".to_owned(),
            },
            tick: Vec::new(),
            untick: Vec::new(),
        });
        let rendered = Messages::new(Locale::En).render(&finding);
        assert_eq!(rendered.actions.len(), 1);
        assert_eq!(rendered.actions[0].label, "Reinstall in Vortex");
        assert_eq!(rendered.actions[0].action, finding.actions[0]);
    }

    /// Mod Organizer takes no requests: its actions say what to click
    /// there (ADR 0064).
    #[test]
    fn actions_for_mod_organizer_say_what_to_do_there() {
        let flora = mallet_core::ModRef {
            source: "mo2".to_owned(),
            id: "Flora Mod".to_owned(),
            name: "Flora Mod".to_owned(),
        };
        let load_after = Action::LoadAfter {
            plugin: "Grass.esp".to_owned(),
            after: "Old.esp".to_owned(),
        };
        let overrides = Action::FileOverrides {
            files: vec!["meshes/fern.nif".to_owned()],
            leave_out: Vec::new(),
            provide: vec![flora.clone()],
        };
        for locale in Locale::ALL {
            let messages = Messages::new(locale);
            // By the mod's manager, or by the manager of the report.
            let disable = messages.render_action(&Action::DisableMod {
                mod_ref: flora.clone(),
            });
            let rule = messages.render_action_for(&load_after, Some("mo2"));
            let reset = messages.render_action_for(&overrides, None);
            for rendered in [&disable, &rule, &reset] {
                assert!(
                    rendered.description.contains("Mod Organizer"),
                    "{rendered:?}"
                );
                assert!(!rendered.description.contains("Vortex"), "{rendered:?}");
            }
            assert!(disable.label.contains("Flora Mod"));
            let vortex_rule = messages.render_action_for(&load_after, Some("vortex"));
            assert!(vortex_rule.description.contains("Vortex"));

            let outcome = messages.render_outcome(&ActionOutcome::new(ActionStatus::ByHand));
            assert!(outcome.message.contains("Mod Organizer"));
            let patch = messages.render_outcome(&ActionOutcome {
                status: ActionStatus::ByHand,
                detail: Some(r"C:\patches\patch.zip".to_owned()),
            });
            assert!(
                patch.message.contains(r"C:\patches\patch.zip"),
                "{}",
                patch.message
            );
        }
    }

    /// Switching plugins off names the plugin and what builds on it, for
    /// Vortex and, by hand, for Mod Organizer (ADR 0073).
    #[test]
    fn switching_plugins_off_names_what_goes_with_them() {
        let action = Action::DisablePlugins {
            plugins: vec![
                "Citizens.esp".to_owned(),
                "Lights - Citizens.esp".to_owned(),
            ],
        };
        let alone = Action::DisablePlugins {
            plugins: vec!["Citizens.esp".to_owned()],
        };
        for locale in Locale::ALL {
            let messages = Messages::new(locale);
            let vortex = messages.render_action_for(&action, Some("vortex"));
            assert!(vortex.label.contains("Citizens.esp"), "{vortex:?}");
            assert!(vortex.description.contains("Vortex"), "{vortex:?}");
            assert!(
                vortex.description.contains("Lights - Citizens.esp"),
                "{vortex:?}"
            );
            let by_hand = messages.render_action_for(&action, Some("mo2"));
            assert!(by_hand.description.contains("Mod Organizer"), "{by_hand:?}");
            assert!(!by_hand.description.contains("Vortex"), "{by_hand:?}");
            let single = messages.render_action_for(&alone, Some("vortex"));
            assert!(!single.description.contains("Lights"), "{single:?}");
        }
    }

    #[test]
    fn counts_choose_singular_or_plural() {
        let messages = Messages::new(Locale::En);
        assert_eq!(
            messages.text("report-plugins-checked", &[("count", ArgValue::Number(1))]),
            "1 script extender plugin checked"
        );
        assert_eq!(
            messages.text("report-plugins-checked", &[("count", ArgValue::Number(46))]),
            "46 script extender plugins checked"
        );
    }

    #[test]
    fn an_unknown_message_yields_its_id() {
        let messages = Messages::new(Locale::En);
        assert_eq!(messages.text("no-such-message", &[]), "no-such-message");
    }

    #[test]
    fn a_finding_of_an_unknown_kind_still_renders() {
        let mut finding = sample_finding();
        finding.kind = "retired.kind".to_owned();
        let rendered = Messages::new(Locale::En).render(&finding);
        assert_eq!(rendered.title, "retired-kind");
    }

    #[test]
    fn language_tags_are_matched_by_their_language_part() {
        assert_eq!(Locale::from_tag("de"), Some(Locale::De));
        assert_eq!(Locale::from_tag("de-DE"), Some(Locale::De));
        assert_eq!(Locale::from_tag("en_US.UTF-8"), Some(Locale::En));
        assert_eq!(Locale::from_tag("fr"), None);
        assert_eq!(Locale::from_tag(""), None);
    }

    #[test]
    fn a_report_serializes_with_its_locale_code() {
        let json = serde_json::to_value(Locale::De).unwrap();
        assert_eq!(json, "de");
    }

    /// A duel about the files of a loose mod over an archive mod, and of
    /// an archive that wins by its plugin's place.
    fn file_duel(source: &str) -> ModDuel {
        let side = |name: &str| mallet_core::duel::DuelSide {
            mod_ref: Some(mallet_core::ModRef {
                source: source.to_owned(),
                id: name.to_owned(),
                name: name.to_owned(),
            }),
            name: name.to_owned(),
            plugins: Vec::new(),
        };
        let flora = side("Flora Mod");
        ModDuel {
            id: "duel:a|b".to_owned(),
            sides: [flora.clone(), side("Grass Mod")],
            topics: vec![mallet_core::duel::DuelTopic {
                topic: Topic::Textures,
                count: 2,
                winning: Some(0),
            }],
            findings: Vec::new(),
            files: Vec::new(),
            suggestion: None,
            resolutions: vec![
                mallet_core::duel::DuelResolution {
                    side: 1,
                    finding: mallet_core::FindingId::derive(
                        "assets.x",
                        &mallet_core::Subject::Setup,
                    ),
                    action: Action::FileOverrides {
                        files: vec!["textures/a.dds".to_owned(), "textures/b.dds".to_owned()],
                        leave_out: flora.mod_ref.into_iter().collect(),
                        provide: Vec::new(),
                    },
                },
                mallet_core::duel::DuelResolution {
                    side: 1,
                    finding: mallet_core::FindingId::derive(
                        "assets.y",
                        &mallet_core::Subject::Setup,
                    ),
                    action: Action::LoadAfter {
                        plugin: "Grass.esp".to_owned(),
                        after: "Flora.esp".to_owned(),
                    },
                },
            ],
        }
    }

    /// What a pick does is said before it is made, in the words of the
    /// mod manager (ADR 0115).
    #[test]
    fn a_duel_says_what_each_pick_does_in_the_game() {
        for locale in Locale::ALL {
            let messages = Messages::new(locale);
            let rendered = messages.render_duel(&file_duel("vortex"), Some("vortex"));
            assert_eq!(rendered.resolution_steps.len(), 2);
            assert!(
                rendered.resolution_steps[0].contains("Vortex"),
                "{rendered:?}"
            );
            assert!(
                rendered.resolution_steps[0].contains("Flora Mod"),
                "{rendered:?}"
            );
            assert!(
                rendered.resolution_steps[0].contains("Grass Mod"),
                "{rendered:?}"
            );
            assert!(
                rendered.resolution_steps[1].contains("Grass.esp"),
                "{rendered:?}"
            );
            // Flora wins already and has nothing to hand on; Grass has.
            assert!(
                rendered.no_step[0]
                    .as_ref()
                    .is_some_and(|text| text.contains("Flora Mod"))
            );
            assert_eq!(rendered.no_step[1], None);

            let by_hand = messages.render_duel(&file_duel("mo2"), Some("mo2"));
            for step in &by_hand.resolution_steps {
                assert!(step.contains("Mod Organizer"), "{step}");
                assert!(!step.contains("Vortex"), "{step}");
            }
        }
    }

    #[test]
    fn a_pick_that_nothing_can_carry_out_says_it_is_only_recorded() {
        let mut duel = file_duel("vortex");
        duel.resolutions.clear();
        let rendered = Messages::new(Locale::En).render_duel(&duel, Some("vortex"));
        assert!(
            rendered.no_step[1]
                .as_ref()
                .is_some_and(|text| text.contains("only recorded")),
            "{rendered:?}"
        );
    }

    #[test]
    fn deploying_is_offered_and_answered_in_every_language() {
        for locale in Locale::ALL {
            let messages = Messages::new(locale);
            let action = messages.render_action(&Action::Deploy);
            assert!(action.label.contains("Vortex"), "{action:?}");
            let by_hand = messages.render_action_for(&Action::Deploy, Some("mo2"));
            assert!(!by_hand.description.contains("Vortex"), "{by_hand:?}");
            let outcome = messages.render_outcome(&ActionOutcome::new(ActionStatus::Deploying));
            assert!(outcome.message.contains("Vortex"), "{outcome:?}");
            let old = messages.render_outcome(&ActionOutcome::new(ActionStatus::Unsupported));
            assert!(old.message.contains("Vortex"), "{old:?}");
        }
    }

    #[test]
    fn patch_housekeeping_is_said_in_every_language() {
        let own = vec!["My Patch - Mod Mallet Paths.esp".to_owned()];
        let actions = [
            Action::EnablePlugins {
                plugins: vec!["Citizens.esp".to_owned()],
            },
            Action::SortPlugins,
            Action::LoadLast {
                plugins: own.clone(),
                except: vec!["DynDOLOD.esp".to_owned()],
            },
            Action::StopLoadLast {
                plugins: own.clone(),
            },
            Action::RemoveLoadAfter {
                plugin: "Faces.esp".to_owned(),
                after: "College.esp".to_owned(),
            },
        ];
        for locale in Locale::ALL {
            let messages = Messages::new(locale);
            for action in &actions {
                for manager in [None, Some("mo2")] {
                    let rendered = messages.render_action_for(action, manager);
                    assert!(!rendered.label.is_empty(), "{rendered:?}");
                    assert!(!rendered.description.is_empty(), "{rendered:?}");
                    assert!(!rendered.label.contains('{'), "{rendered:?}");
                    assert!(!rendered.description.contains('{'), "{rendered:?}");
                }
            }
            let last = messages.render_action(&actions[2]);
            assert!(
                last.label.contains("My Patch - Mod Mallet Paths.esp"),
                "{last:?}"
            );
        }
    }

    #[test]
    fn the_trouble_report_shows_the_names_of_the_mod_manager() {
        let named = |name: &str| mallet_core::ModRef {
            source: "vortex".to_owned(),
            id: "lux".to_owned(),
            name: name.to_owned(),
        };
        let info = mallet_core::ModInfo {
            mod_ref: named("Lux Via"),
            enabled: true,
            version: None,
            newer_version: None,
            author: None,
            page: None,
        };
        let trouble = mallet_core::TroubleReport {
            mods: Vec::new(),
            pairs: vec![mallet_core::PairTrouble {
                mods: [
                    named("lux_via_folder"),
                    mallet_core::ModRef {
                        id: "other".to_owned(),
                        ..named("other")
                    },
                ],
                plugins: [Vec::new(), Vec::new()],
                spots: 5,
                cells: 1,
                regions: 1,
                passages: 0,
                hotspots: Vec::new(),
            }],
        };
        let shown = with_proper_names(&trouble, &[info]);
        assert_eq!(
            shown.pairs.first().map(|pair| pair.mods[0].name.as_str()),
            Some("Lux Via")
        );
        assert_eq!(
            shown.pairs.first().map(|pair| pair.mods[1].name.as_str()),
            Some("other")
        );
    }
}
