//! Actions: what can be done about a finding.
//!
//! Mod Mallet does not change a setup itself (ADR 0005). An action is a
//! request to the tool that owns the thing to be changed, started by the
//! user. A finding lists the actions that would address it; whoever shows
//! the finding offers them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ModRef;

/// Something that can be done about a finding.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Action {
    /// Run a mod's installer again in the mod manager, so that the user can
    /// choose options that were not offered or not chosen before.
    ReinstallMod {
        /// The mod to reinstall.
        #[serde(rename = "mod")]
        mod_ref: ModRef,
        /// The options to tick in the installer, in the order the installer
        /// shows them. Empty if the reinstall is not about particular
        /// options.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tick: Vec<OptionToTick>,
        /// The options chosen last time that are to be left out this time,
        /// such as a patch for a mod that is gone. Empty if every earlier
        /// choice still fits.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        untick: Vec<OptionToTick>,
    },
    /// Hide placed objects in the game, through a patch that the mod
    /// manager installs: each object is swapped for an invisible marker
    /// while the game runs. Removing the patch brings them back. Its parts
    /// can be left out in its installer (ADR 0053). The patch is a mod of
    /// its own and also brings its moves and repaired paths (ADR 0070).
    HideObjects {
        /// The patch, with the objects to hide in its parts.
        patch: Box<crate::Patch>,
    },
    /// Load a plugin after another one, through a rule in the mod
    /// manager's plugin list, so that its version of what both change wins.
    /// The rule can be removed there again.
    LoadAfter {
        /// The plugin that is to win.
        plugin: String,
        /// The plugin it is to load after.
        after: String,
    },
    /// Switch a mod off in the mod manager's profile in use. Switching it on
    /// again there undoes it.
    DisableMod {
        /// The mod to switch off.
        #[serde(rename = "mod")]
        mod_ref: ModRef,
    },
    /// Switch plugins off in the mod manager's list of plugins, so that the
    /// game no longer loads them, nor the archives of their names (ADR
    /// 0073). The list holds every plugin in the data directory, also those
    /// the mod manager did not install, such as a copy left behind by a mod
    /// that is switched off. Nothing is deleted; switching them on there
    /// again undoes it.
    DisablePlugins {
        /// The plugins by file name: the one the finding is about first,
        /// then those that build on it and would lose their master.
        plugins: Vec<String>,
    },
    /// Switch a mod on that is installed in the mod manager but switched
    /// off in the profile in use. Switching it off again there undoes it.
    EnableMod {
        /// The mod to switch on.
        #[serde(rename = "mod")]
        mod_ref: ModRef,
    },
    /// Decide whose copies of some loose files reach the game, through the
    /// mod manager's file overrides (ADR 0054): the mods in `leave_out` no
    /// longer deploy the files, those in `provide` deploy them again. With
    /// every mod in `leave_out` but one, that one's copies win; with every
    /// mod in `leave_out`, the copies in the archives show. Removing the
    /// overrides in the mod manager undoes it.
    FileOverrides {
        /// The files, below the data directory (`meshes/...`).
        files: Vec<String>,
        /// The mods that are to leave the files out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        leave_out: Vec<ModRef>,
        /// The mods that are to deploy the files again.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        provide: Vec<ModRef>,
    },
    /// Have the mod manager deploy, so that the changes waiting in it reach
    /// the game's folder: a switched-off mod's files go, overrides and
    /// rules take effect (ADR 0115). A mod manager that shows the game its
    /// mods while it runs, as Mod Organizer 2, has nothing to deploy.
    Deploy,
    /// Switch plugins on in the mod manager's list of plugins: what takes
    /// [`Action::DisablePlugins`] back (ADR 0116).
    EnablePlugins {
        /// The plugins by file name.
        plugins: Vec<String>,
    },
    /// Have the mod manager sort the plugins, as its own "Sort now" does
    /// with LOOT, keeping the rules it has (ADR 0116). A sort is not taken
    /// back: the mod manager sorts the same way whenever it is asked.
    SortPlugins,
    /// Keep Mod Mallet's own plugins of a patch after every other plugin
    /// that is switched on, through rules in the mod manager's plugin
    /// list, so that no plugin loaded later undoes what they carry (ADR
    /// 0116). [`Action::StopLoadLast`] takes the rules back.
    LoadLast {
        /// The patch's plugins of moves and paths, by file name.
        plugins: Vec<String>,
        /// Plugins that stay later all the same: those a tool such as
        /// DynDOLOD made from the whole load order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<String>,
    },
    /// Take back the rules that keep Mod Mallet's own plugins last.
    StopLoadLast {
        /// The patch's plugins of moves and paths, by file name.
        plugins: Vec<String>,
    },
    /// Take back a rule of [`Action::LoadAfter`].
    RemoveLoadAfter {
        /// The plugin the rule was about.
        plugin: String,
        /// The plugin it was to load after.
        after: String,
    },
}

/// A placed object, by the plugin that placed it first and its number in
/// that plugin. Unlike a form ID as the game shows it, this does not
/// depend on the load order.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub struct ObjectRef {
    /// The plugin's file name.
    pub plugin: String,
    /// The object's number in that plugin.
    pub local_id: u32,
}

/// An option of a mod's installer, with where to find it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptionToTick {
    /// The page of the installer the option is on, counting from 1, among
    /// the pages the installer shows with the choices made so far.
    pub page: u32,
    /// How many pages the installer shows.
    pub pages: u32,
    /// The title of the page.
    pub step: String,
    /// The title of the group of options on the page.
    pub group: String,
    /// The title of the option.
    pub option: String,
    /// The position of the option in its group, counting from 0, in the
    /// order the installer shows them.
    #[serde(default)]
    pub index: u32,
    /// What the installer says about the option, in the mod author's words.
    pub description: String,
}

/// What became of an action.
///
/// An action that was *started* is in the hands of the mod manager from
/// then on: the user may still have to go through a dialog there, and may
/// cancel it. Mod Mallet learns the result from the next scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ActionStatus {
    /// The mod manager took the request and has begun.
    Started,
    /// The mod manager is installing the patch Mod Mallet wrote.
    Installing,
    /// The mod manager has made the change; it may still ask to deploy.
    Applied,
    /// The mod manager has begun to deploy; the game's folder changes when
    /// it is done (ADR 0115).
    Deploying,
    /// The link between Mod Mallet and the mod manager is not installed.
    LinkMissing,
    /// The mod manager is not running, or the link in it is not answering.
    ManagerNotRunning,
    /// The mod manager took too long to answer.
    NoAnswer,
    /// The mod manager is managing a different game at the moment.
    WrongGame,
    /// The mod manager does not know the mod.
    UnknownMod,
    /// The archive the mod was installed from is no longer there.
    ArchiveMissing,
    /// The mod manager's link is of a version that does not know this
    /// request.
    Unsupported,
    /// Something else went wrong; see [`ActionOutcome::detail`].
    Failed,
    /// The mod manager cannot be asked from outside, Mod Organizer 2: the
    /// user makes the change there by hand, as the action's description
    /// says (ADR 0064).
    ByHand,
}

/// The result of asking for an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActionOutcome {
    /// What became of the action.
    pub status: ActionStatus,
    /// Technical detail for a failure, in the words of whatever failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl ActionOutcome {
    /// An outcome without further detail.
    pub fn new(status: ActionStatus) -> Self {
        Self {
            status,
            detail: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_serializes_with_its_type_and_mod() {
        let action = Action::ReinstallMod {
            mod_ref: ModRef {
                source: "vortex".to_owned(),
                id: "Patch Hub 1.0".to_owned(),
                name: "Patch Hub".to_owned(),
            },
            tick: Vec::new(),
            untick: Vec::new(),
        };
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(json["type"], "reinstall-mod");
        // Nothing to tick is not written, and reads back as nothing.
        assert!(json.get("tick").is_none());
        assert_eq!(json["mod"]["id"], "Patch Hub 1.0");
        assert_eq!(serde_json::from_value::<Action>(json).unwrap(), action);
    }

    #[test]
    fn an_outcome_leaves_out_missing_detail() {
        let json =
            serde_json::to_value(ActionOutcome::new(ActionStatus::ManagerNotRunning)).unwrap();
        assert_eq!(json["status"], "manager-not-running");
        assert!(json.get("detail").is_none());
    }
}
