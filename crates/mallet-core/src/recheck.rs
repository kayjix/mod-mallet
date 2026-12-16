//! What the setup watcher tells a shell: nothing changed, something is
//! still changing, or something changed and this much is to be read again
//! (ADR 0120).
//!
//! Like a finding, this carries no prose: the shell words it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A place whose content the watcher compares from one look to the next.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeSource {
    /// The list of active plugins, by its content.
    PluginList,
    /// Which mods the mod manager has installed and which are switched on.
    ModSet,
    /// What the mod manager records about the mods otherwise: versions,
    /// newest versions, tools.
    ManagerRecords,
    /// The mod manager's list of deployed files.
    Deployment,
    /// What lies directly in the game's data directory, apart from the
    /// files of patches.
    DataDir,
    /// The files in the data directory that make up Mod Mallet's patches.
    Patches,
    /// The folder the mod manager keeps the mods in.
    Staging,
    /// The script extender's log.
    ExtenderLog,
    /// The list of rules the plugins are checked against.
    Masterlist,
    /// The files of another mod manager's profile.
    ManagerFiles,
}

/// A part of the last report that can be read again without a full scan.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum RecheckPart {
    /// The patches Mod Mallet wrote, as the game has them now, and the
    /// findings that depend on the objects they hide.
    Patches,
    /// What the mod manager says: which mod brings which file, the mods'
    /// records, and everything the analyses derive from it.
    Manager,
    /// The list of active plugins and LOOT's rules about them, when the
    /// same plugins are active in the same order: what depends on them is
    /// rebuilt. If the plugins are not the same, the check ends and the
    /// setup is scanned in full.
    Plugins,
}

/// How much is to be read again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum RecheckPlan {
    /// The change does not touch what a report says.
    Nothing,
    /// Only these parts of the last report are read again.
    Targeted {
        /// The parts, in the order they are read.
        parts: Vec<RecheckPart>,
    },
    /// The whole setup is scanned again.
    Full,
}

/// What the watcher found at one look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum WatchPoll {
    /// Nothing changed since the last report, or what changed needs no
    /// re-check.
    Idle,
    /// Something changed and has not been quiet for long enough, or the
    /// mod manager is deploying.
    Settling,
    /// Something changed and has been quiet: time to read again.
    Due {
        /// How much to read.
        plan: RecheckPlan,
        /// What changed.
        changed: Vec<ChangeSource>,
    },
}
