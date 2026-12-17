//! Patches of Mod Mallet: what they hide, in parts, and who made them.
//!
//! A patch carries no files of anybody's mod, only instructions, so anybody
//! may make one and pass it on. It is made of parts, each about the plugin
//! whose objects it changes, so that a setup takes only the parts that
//! apply to it (ADR 0053).

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;

/// The name a patch has until the user gives it another.
pub const DEFAULT_PATCH_NAME: &str = "Mod Mallet Patch";

/// The end of the name of every plugin of moves a patch brings (ADR 0070).
pub const MOVES_PLUGIN_END: &str = " - Mod Mallet Moves.esp";

/// The end of the name of every plugin of paths a patch brings (ADR 0070).
pub const PATHS_PLUGIN_END: &str = " - Mod Mallet Paths.esp";

/// Whether a plugin is one of Mod Mallet's plugins of moves: a patch's, or
/// the one plugin of moves written before patches were mods of their own.
pub fn is_moves_plugin(plugin: &str) -> bool {
    let lower = plugin.to_ascii_lowercase();
    lower.ends_with(&MOVES_PLUGIN_END.to_ascii_lowercase())
        || lower == format!("{}.esp", crate::moves::MOVES_NAME).to_ascii_lowercase()
}

/// Whether a plugin is one of Mod Mallet's plugins of paths: a patch's, or
/// the one plugin of paths written before patches were mods of their own.
pub fn is_paths_plugin(plugin: &str) -> bool {
    let lower = plugin.to_ascii_lowercase();
    lower.ends_with(&PATHS_PLUGIN_END.to_ascii_lowercase())
        || lower == format!("{}.esp", crate::walkway_repair::PATHS_NAME).to_ascii_lowercase()
}

/// Whether a plugin is one Mod Mallet wrote: a plugin of moves or of
/// paths. Such a plugin names as masters every plugin whose objects or
/// paths it changes; that says nothing about whether their authors knew
/// of each other.
pub fn is_own_plugin(plugin: &str) -> bool {
    is_moves_plugin(plugin) || is_paths_plugin(plugin)
}

/// A patch as it is made and passed on: what it hides, in parts, and,
/// since patches are mods of their own (ADR 0070), what it moves and which
/// paths it repairs, with the manifest that lets its decisions be read
/// back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    /// Its name. Patches with different names can be installed side by
    /// side; one with the same name replaces the one before.
    pub name: String,
    /// Who made it; `None` for the user's own. Plain text: nothing proves
    /// it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Its version, as its maker numbers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Its parts.
    pub parts: Vec<PatchPart>,
    /// What it moves, and the doors it merges (ADR 0060, 0067), written
    /// as its own plugin of moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves: Option<crate::moves::Moves>,
    /// The paths it repairs (ADR 0058), written as its own plugin of paths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repairs: Option<crate::walkway_repair::PathRepairs>,
    /// Its decisions, for reading it back into Mod Mallet (ADR 0070).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<PatchManifest>,
}

/// The version of the manifest's format that this Mod Mallet writes and
/// reads. A manifest of another format is refused, not guessed at.
pub const PATCH_MANIFEST_FORMAT: u32 = 1;

/// The file name of the manifest at the top of a patch's archive. The
/// installer does not copy it into the game.
pub const PATCH_MANIFEST_FILE: &str = "mod-mallet-patch.json";

/// Everything needed to rebuild a patch's decisions in Mod Mallet: carried
/// in its archive, so that a patch can be loaded, changed and installed
/// again, by its maker or anybody else (ADR 0070).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchManifest {
    /// The format of the manifest, [`PATCH_MANIFEST_FORMAT`] when written.
    pub format: u32,
    /// The patch's name.
    pub name: String,
    /// Who made it; `None` for a patch its maker kept for themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Its version, as its maker numbers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The decisions, by the keys the desktop app makes for them: a
    /// collision finding, a spot, an object, a move, a repaired navigation
    /// mesh, a duel, a version of a thing. The keys do not depend on the
    /// load order (ADR 0007).
    pub decisions: std::collections::BTreeMap<String, Option<String>>,
    /// The plugins the decisions are about, by file name.
    #[serde(default)]
    pub plugins: Vec<String>,
    /// The mods the decisions are about, by the names the maker's mod
    /// manager showed for them.
    #[serde(default)]
    pub mods: Vec<String>,
}

/// The user's patches for one game, as the window keeps them in the
/// settings (ADR 0070). The keys of decisions are the window's; the engine
/// keeps them as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchBook {
    /// The patches, in the order in which they count: on the same decision
    /// the later one wins.
    pub patches: Vec<BookPatch>,
    /// The identity of the patch new decisions go to, one of the user's
    /// own.
    pub active: String,
    /// The spots pinned to solve later, by their keys among the decisions
    /// (`pin:…`). A pin is no decision and belongs to no patch (ADR 0050).
    #[serde(default)]
    pub pins: Vec<String>,
    /// The parts the user said to leave as they are where they still
    /// collide after a decision, by the window's key of the object (ADR
    /// 0080). Like a pin, this is no decision and belongs to no patch: it
    /// changes nothing in the game, it only keeps the review from asking
    /// again.
    #[serde(default)]
    pub left_on_purpose: Vec<String>,
    /// Why objects hidden on their own were hidden, by the window's key of
    /// the object (ADR 0102): by hand, with what stood around a spot,
    /// together with an object picked with the magic wand, or left from a
    /// decision taken back for another object. A note beside the decisions, in no patch:
    /// it changes nothing in the game, it only lets an object say why it
    /// is hidden.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hidden_with: BTreeMap<String, HiddenWith>,
    /// The runs of Step by step's automatic mode, the latest last (ADR
    /// 0116): the journal its *Undo this run* reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<StepRun>,
    /// The answers to questions about a pair of mods, kept as rules with a
    /// region: after a new scan they are offered again for the
    /// places of that region that are open. A rule is no decision: it
    /// changes nothing in the game until the window applies it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pair_rules: Vec<PairRule>,
}

/// An answer to "which of these two mods here?", kept with the region it
/// was given for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PairRule {
    /// Its identity: the two mods and the region, which do not depend on
    /// the load order.
    pub id: String,
    /// The two mods, by the names the mod manager shows, sorted by name.
    pub mods: [String; 2],
    /// The mod to keep in the region; `None` to keep both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefer: Option<String>,
    /// The region by the window's key: `inside` for closed spaces,
    /// `world:<worldspace>|<place>` for the land around a city or town,
    /// `world:<worldspace>` where there is none.
    pub area: String,
    /// The worldspace it lies in, for people; `None` for closed spaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<String>,
    /// The city or town it lies around, for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<String>,
}

/// How an object hidden on its own came to be hidden (ADR 0102).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HiddenHow {
    /// By hand, on its own, picked in a 3D view.
    Hand,
    /// With one mod's objects around a spot of a collision.
    Around,
    /// Together with another object, as the magic wand or a selection took it along.
    Together,
    /// Left hidden when a decision was taken back for another object only.
    Decision,
}

/// Why one object hidden on its own was hidden (ADR 0102).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HiddenWith {
    /// How it came to be hidden.
    pub by: HiddenHow,
    /// What it was hidden with: the spot's or the decision's key, or the
    /// window's key of the object it was taken along with; empty by hand.
    pub key: String,
    /// The worldspace or interior cell it stands in, if the window knew.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Whether `place` is an interior cell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interior: bool,
    /// Where it stands, in whole game units, if the window knew.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[i32; 3]>,
}

/// One patch of the [`PatchBook`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BookPatch {
    /// Its identity, which stays when it is renamed.
    pub id: String,
    /// Its name, which names its archive and its mod.
    pub name: String,
    /// The name it was installed under, where it was renamed since: its
    /// mod, archive and installed files keep that name, so that it is found
    /// in the mod manager and written over the same mod, until that mod is
    /// gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_as: Option<String>,
    /// Who made it, if they said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Its version, as its maker numbers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The archive it was loaded from; `None` for a patch made here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded_from: Option<String>,
    /// Whether it is somebody else's: loaded, and not made one's own. The
    /// window never changes such a patch's decisions.
    #[serde(default)]
    pub foreign: bool,
    /// Whether the user switched it off: its decisions are kept but do not
    /// count.
    #[serde(default)]
    pub off: bool,
    /// Its decisions, by key, as in [`PatchManifest::decisions`].
    pub decisions: std::collections::BTreeMap<String, Option<String>>,
    /// The keys of its decisions that are unticked: kept, but not counted
    /// and not written.
    #[serde(default)]
    pub unticked: Vec<String>,
    /// What it was written against when it was last installed, to tell
    /// when it should be written again (ADR 0116); `None` before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<PatchWritten>,
    /// What the user found in the game when they went through the check
    /// list after writing it, by the place's key (the key of a place whose
    /// paths the patch repairs by itself, such as `cell:<editor id>` or
    /// `<world>|x,y`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub checks: std::collections::BTreeMap<String, PlaceCheck>,
}

/// What the user found at one place of a patch when they looked in the game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlaceCheck {
    /// Whether it was fine: `true`, or not fine: `false`.
    pub fine: bool,
    /// What the user wrote about it, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// When, in Unix milliseconds.
    pub at: u64,
    /// What the patch changed at that place when it was checked, as the
    /// window summarises it: a change since then makes the result stale.
    #[serde(default)]
    pub changes: String,
}

/// What a patch was written against: the setup as it was when the user
/// last installed it (ADR 0116). Its plugins of moves and paths copy the
/// winning versions of what they change, so a later change of the load
/// order or of a mod it is about can make them undo another mod's change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchWritten {
    /// When, in Unix seconds.
    pub at: u64,
    /// The plugins switched on then, in load order, without Mod Mallet's
    /// own.
    #[serde(default)]
    pub load_order: Vec<String>,
    /// The mods its decisions are about, with their versions then.
    #[serde(default)]
    pub mods: Vec<WrittenMod>,
    /// Whether it brought plugins of its own: only then does the load
    /// order matter.
    #[serde(default)]
    pub plugins: bool,
}

/// A mod a patch is about, with its version when the patch was written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WrittenMod {
    /// The mod's name as the mod manager shows it.
    pub name: String,
    /// Its version, as its author numbers it, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// One run of Step by step's automatic mode, kept so that one button takes
/// it back (ADR 0116): every decision it changed, and every request it
/// handed to the mod manager with the request that takes it back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StepRun {
    /// Its identity.
    pub id: String,
    /// When it started, in Unix seconds.
    pub at: u64,
    /// The patch its decisions went into, by identity.
    pub patch: String,
    /// The decisions it changed.
    #[serde(default)]
    pub decisions: Vec<RunDecision>,
    /// The requests it handed to the mod manager, in order.
    #[serde(default)]
    pub requests: Vec<RunRequest>,
    /// The pair rules it wrote, with what each replaced, so that taking the
    /// run back takes the rules back too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RunRule>,
    /// What it did to the patches' lists of unticked decisions, so that
    /// taking the run back restores them too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unticked: Vec<RunUnticked>,
    /// The health score before it, out of 100, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_before: Option<u32>,
    /// The health score after it, out of 100, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_after: Option<u32>,
    /// Whether it was taken back.
    #[serde(default)]
    pub undone: bool,
}

/// What a run did to one patch's list of unticked decisions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunUnticked {
    /// The patch, by identity.
    pub patch: String,
    /// Keys the run unticked.
    #[serde(default)]
    pub added: Vec<String>,
    /// Keys the run ticked again.
    #[serde(default)]
    pub removed: Vec<String>,
}

/// A pair rule a run wrote: its identity and the rule it replaced, if any.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunRule {
    /// The rule's identity, as in [`PairRule::id`].
    pub id: String,
    /// The rule of the same identity before the run; `None` if there was none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<PairRule>,
    /// The rule the run left, to see whether the user changed it since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<PairRule>,
}

/// A decision a run changed: its key, and its value before and after.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunDecision {
    /// The decision's key, as in [`BookPatch::decisions`].
    pub key: String,
    /// Whether the patch held the key before.
    #[serde(default)]
    pub had: bool,
    /// Its value before, where it held it.
    #[serde(default)]
    pub before: Option<String>,
    /// Its value after the run.
    #[serde(default)]
    pub after: Option<String>,
    /// Whether the run took the key out of the patch.
    #[serde(default)]
    pub removed: bool,
}

/// A request a run handed to the mod manager, with what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    /// The request.
    pub action: crate::action::Action,
    /// The request that takes it back; `None` where there is none, as for
    /// a sort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<crate::action::Action>,
    /// What became of it.
    pub status: crate::action::ActionStatus,
}

/// A patch read from an archive: its manifest if it has one, and what its
/// swap files hide, for an archive without one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadedPatch {
    /// The archive's file name, as the user picked it.
    pub archive: String,
    /// The manifest; `None` if the archive has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<PatchManifest>,
    /// The patch its swap files describe: name, author, version and parts.
    pub patch: Patch,
}

impl Patch {
    /// Every object the patch hides, each once, in a fixed order.
    pub fn objects(&self) -> Vec<ObjectRef> {
        self.parts
            .iter()
            .flat_map(|part| part.objects.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

/// One part of a patch: what it hides of one plugin, and the plugin that
/// was the reason, if any.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchPart {
    /// The plugin whose objects the part hides, by its file name.
    pub plugin: String,
    /// The plugin the part was decided against, as in a collision; `None`
    /// for objects hidden for their own sake. A part with one applies only
    /// where both plugins are active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<String>,
    /// The objects it hides.
    pub objects: Vec<ObjectRef>,
}

/// A patch of Mod Mallet that is in the game, with the parts of it that
/// were installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchInGame {
    /// The patch, with the parts that are installed. A patch written before
    /// patches had parts has one part per plugin, against none.
    pub patch: Patch,
    /// The mod its files belong to, if the mod manager knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<crate::ModRef>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_in_the_game_survive_the_settings_file() {
        let mut patch = BookPatch::default();
        // Settings written before the check list have none and read as none.
        let old: BookPatch = serde_json::from_str(r#"{"id":"p","name":"n","decisions":{}}"#)
            .expect("an older patch reads");
        assert!(old.checks.is_empty());
        patch.checks.insert(
            "cell:Riften".to_owned(),
            PlaceCheck {
                fine: false,
                note: Some("floats".to_owned()),
                at: 1_700_000_000_000,
                changes: "moved:1".to_owned(),
            },
        );
        let text = serde_json::to_string(&patch).expect("it writes");
        assert!(text.contains(r#""checks""#));
        let back: BookPatch = serde_json::from_str(&text).expect("it reads back");
        assert_eq!(back, patch);
        // An empty list is not written at all.
        let empty = serde_json::to_string(&BookPatch::default()).expect("it writes");
        assert!(!empty.contains("checks"));
    }

    #[test]
    fn objects_are_listed_once() {
        let object = |local_id| ObjectRef {
            plugin: "A.esp".to_owned(),
            local_id,
        };
        let patch = Patch {
            name: DEFAULT_PATCH_NAME.to_owned(),
            author: None,
            version: None,
            parts: vec![
                PatchPart {
                    plugin: "A.esp".to_owned(),
                    against: Some("B.esp".to_owned()),
                    objects: vec![object(2), object(1)],
                },
                PatchPart {
                    plugin: "A.esp".to_owned(),
                    against: None,
                    objects: vec![object(2)],
                },
            ],
            ..Patch::default()
        };
        assert_eq!(patch.objects(), [object(1), object(2)]);
    }
}
