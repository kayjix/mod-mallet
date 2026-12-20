//! The catalogue of everything Mod Mallet can report.
//!
//! Every kind of finding is declared here once. The declaration fixes its
//! identifier, how severe and how certain it is, and which arguments its
//! message takes. The texts live in the `mallet-messages` crate, which checks
//! that every kind listed in [`ALL`] has a complete entry in every language.
//!
//! To add a kind: declare a constant, add it to [`ALL`], write its messages,
//! then run `cargo xtask gen` to refresh the reference documentation.

use crate::{Confidence, Severity};

/// The fixed properties of one kind of finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindInfo {
    /// Stable identifier, `area.what-is-wrong`. Never reuse or rename one:
    /// people's "ignore" decisions refer to it.
    pub id: &'static str,
    /// How much findings of this kind matter.
    pub severity: Severity,
    /// How sure Mod Mallet is about findings of this kind.
    pub confidence: Confidence,
    /// The message arguments every finding of this kind carries.
    pub args: &'static [&'static str],
}

/// A script extender plugin was switched off because it was built for a
/// different version of the game.
pub const EXTENDER_PLUGIN_INCOMPATIBLE: KindInfo = KindInfo {
    id: "extender.plugin-incompatible",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["file", "gameVersion"],
};

/// A script extender plugin was not loaded for a reason Mod Mallet has no
/// dedicated kind for.
pub const EXTENDER_PLUGIN_NOT_LOADED: KindInfo = KindInfo {
    id: "extender.plugin-not-loaded",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["file", "reason"],
};

/// A DLL in the script extender's plugin directory is not a plugin.
pub const EXTENDER_PLUGIN_NO_VERSION_DATA: KindInfo = KindInfo {
    id: "extender.plugin-no-version-data",
    severity: Severity::Info,
    confidence: Confidence::Certain,
    args: &["file"],
};

/// The script extender has no library for the version the game is in now,
/// so the game cannot start with it and none of its plugins load
/// (ADR 0079).
pub const VERSIONS_EXTENDER_LACKS_GAME: KindInfo = KindInfo {
    id: "versions.extender-lacks-game",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &[
        "extender",
        "gameVersion",
        "extenderVersion",
        "newest",
        "plugins",
    ],
};

/// The Address Library, which most script extender plugins find the
/// game's code through, has no file for the version the game is in now
/// (ADR 0079).
pub const VERSIONS_ADDRESS_LIBRARY_LACKS_GAME: KindInfo = KindInfo {
    id: "versions.address-library-lacks-game",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["gameVersion", "count", "examples"],
};

/// The Address Library is not installed, while script extender plugins
/// find the game's code through it (ADR 0079).
pub const VERSIONS_ADDRESS_LIBRARY_MISSING: KindInfo = KindInfo {
    id: "versions.address-library-missing",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["count", "examples"],
};

/// A script extender plugin was built for other versions of the game than
/// the one it is in now, so the script extender switches it off
/// (ADR 0079).
pub const VERSIONS_PLUGIN_WRONG_GAME: KindInfo = KindInfo {
    id: "versions.plugin-wrong-game",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &[
        "file",
        "gameVersion",
        "builtFor",
        "confirmed",
        "update",
        "updateKnown",
    ],
};

/// A script extender plugin was built for newer versions of the game than
/// the one it is in, usually by an update of its mod for a game update
/// the setup does not have yet (ADR 0079).
pub const VERSIONS_PLUGIN_NEEDS_NEWER_GAME: KindInfo = KindInfo {
    id: "versions.plugin-needs-newer-game",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["file", "gameVersion", "builtFor", "confirmed"],
};

/// A script extender plugin was built for the game before version 1.6
/// and is not loaded by the script extender of later versions
/// (ADR 0079).
pub const VERSIONS_PLUGIN_BEFORE_ANNIVERSARY: KindInfo = KindInfo {
    id: "versions.plugin-before-anniversary",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["file", "gameVersion", "update", "updateKnown"],
};

/// A script extender plugin needs a newer script extender than the one
/// installed (ADR 0079).
pub const VERSIONS_PLUGIN_NEEDS_NEWER_EXTENDER: KindInfo = KindInfo {
    id: "versions.plugin-needs-newer-extender",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &["file", "required", "extenderVersion"],
};

/// A plugin builds on plugins whose mods were updated since the last scan,
/// while its own mod was not: a patch made for the earlier version may no
/// longer fit (ADR 0079).
pub const VERSIONS_MASTER_UPDATED: KindInfo = KindInfo {
    id: "versions.master-updated",
    severity: Severity::Warning,
    confidence: Confidence::Hint,
    args: &["plugin", "mod", "count", "masters"],
};

/// LOOT warns about the versions of the game or its script extender, in
/// its own words (ADR 0079).
pub const VERSIONS_LOOT_WARNING: KindInfo = KindInfo {
    id: "versions.loot-warning",
    severity: Severity::Warning,
    confidence: Confidence::Hint,
    args: &["count", "messages"],
};

/// Characters whose face files and winning record describe different
/// faces.
pub const NPCS_FACE_MISMATCH: KindInfo = KindInfo {
    id: "npcs.face-mismatch",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &[
        "count",
        "examples",
        "winnerPlugin",
        "facePlugin",
        "faceOrigin",
        "faceMod",
    ],
};

/// A mod's installer would now tick options that were not installed.
pub const INSTALLER_OPTIONS_NOW_RECOMMENDED: KindInfo = KindInfo {
    id: "installer.options-now-recommended",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["mod", "count", "examples"],
};

/// Options chosen in a mod's installer no longer fit the setup: they are
/// patches for a mod that is no longer active, or they put in a plugin
/// whose master is gone. Running the installer again without them fixes
/// it.
pub const INSTALLER_OPTIONS_NO_LONGER_FIT: KindInfo = KindInfo {
    id: "installer.options-no-longer-fit",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &[
        "mod",
        "count",
        "examples",
        "needs",
        "needCount",
        "plugins",
        "pluginCount",
        "gone",
        "stuckCount",
        "reinstall",
    ],
};

/// An active plugin builds on a plugin that is not installed.
///
/// `wayOut` names the way Mod Mallet recommends first: `reinstall` (the
/// mod's installer leaves the patch out), `patch-mod` (the whole mod is
/// only a patch for what is missing), `plugin` (switch off only this
/// plugin) or `none`; `wayOutMod` the mod that way acts on. `gone` is what was removed: the mod that has the
/// missing master, or the master itself.
pub const PLUGINS_MASTER_MISSING: KindInfo = KindInfo {
    id: "plugins.master-missing",
    severity: Severity::Error,
    confidence: Confidence::Certain,
    args: &[
        "plugin",
        "count",
        "masters",
        "wayOut",
        "wayOutMod",
        "options",
        "masterMods",
        "masterPage",
        "gone",
    ],
};

/// A plugin that a tool generated from the load order was made before the
/// load order last changed.
pub const PLUGINS_GENERATED_OUTDATED: KindInfo = KindInfo {
    id: "plugins.generated-outdated",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["plugin", "tool", "count", "examples"],
};

/// The LOOT masterlist says an active plugin needs a file that is not in
/// the game.
pub const PLUGINS_REQUIREMENT_MISSING: KindInfo = KindInfo {
    id: "plugins.requirement-missing",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["plugin", "count", "files"],
};

/// The LOOT masterlist says an active plugin cannot be used together with
/// a file that is in the game.
pub const PLUGINS_INCOMPATIBLE: KindInfo = KindInfo {
    id: "plugins.incompatible",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["plugin", "other"],
};

/// The LOOT masterlist knows this exact version of a plugin to delete
/// objects or navigation meshes of the game that a cleaning tool restores.
pub const PLUGINS_NEEDS_CLEANING: KindInfo = KindInfo {
    id: "plugins.needs-cleaning",
    severity: Severity::Warning,
    confidence: Confidence::Certain,
    args: &["plugin", "identical", "deleted", "navmeshes", "utility"],
};

/// The LOOT masterlist knows this exact version of a plugin to contain
/// unchanged copies of records, and nothing worse.
pub const PLUGINS_IDENTICAL_RECORDS: KindInfo = KindInfo {
    id: "plugins.identical-records",
    severity: Severity::Info,
    confidence: Confidence::Certain,
    args: &["plugin", "count", "utility"],
};

/// LOOT warns about an active plugin in this setup, in its own words.
pub const PLUGINS_LOOT_WARNING: KindInfo = KindInfo {
    id: "plugins.loot-warning",
    severity: Severity::Warning,
    confidence: Confidence::Hint,
    args: &["plugin", "count", "messages"],
};

/// LOOT has a note about an active plugin in this setup, in its own words.
pub const PLUGINS_LOOT_NOTE: KindInfo = KindInfo {
    id: "plugins.loot-note",
    severity: Severity::Info,
    confidence: Confidence::Hint,
    args: &["plugin", "count", "messages"],
};

/// Two mods place the same object at almost the same spot.
pub const OBJECTS_DUPLICATED: KindInfo = KindInfo {
    id: "objects.duplicated",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["first", "second", "count", "examples"],
};

/// Most of one plugin's objects stand in another plugin as well: the one is
/// part of the other.
pub const PLUGINS_CONTAINED: KindInfo = KindInfo {
    id: "plugins.contained",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &[
        "plugin",
        "pluginFile",
        "container",
        "count",
        "total",
        "dependentCount",
        "dependents",
    ],
};

/// Objects of two mods stand largely inside each other.
pub const OBJECTS_OVERLAPPING: KindInfo = KindInfo {
    id: "objects.overlapping",
    severity: Severity::Warning,
    confidence: Confidence::Hint,
    args: &["first", "second", "count", "examples"],
};

/// Objects of two mods whose models touch or cut a little into each other.
pub const OBJECTS_TOUCHING: KindInfo = KindInfo {
    id: "objects.touching",
    severity: Severity::Info,
    confidence: Confidence::Hint,
    args: &["first", "second", "count", "examples"],
};

/// Doors of two mods, or twice of one, stand on almost the same spot: the
/// player sees one flicker through the other or opens the wrong one, and
/// characters may use a door that leads elsewhere (ADR 0067).
pub const DOORS_STACKED: KindInfo = KindInfo {
    id: "doors.stacked",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["first", "second", "count", "examples"],
};

/// Doors the user merged into one by hand that can no longer be merged: a
/// mod moved one away, it now leads elsewhere, or it is gone. The door the
/// merge hid stays hidden, and nothing that used it is led to the other
/// one any more (ADR 0067). `reason` is the first pair's, as
/// `DoorRefusal` names it.
pub const DOORS_MERGE_REFUSED: KindInfo = KindInfo {
    id: "doors.merge-refused",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["first", "second", "count", "examples", "reason"],
};

/// Meshes of a mod are in the format of another game or of another edition
/// of this one. A note and a hint: many such meshes work, and well-kept
/// mods ship hundreds of them; they are a lead when something crashes or
/// stays invisible.
pub const MESHES_MADE_FOR_OTHER_GAME: KindInfo = KindInfo {
    id: "meshes.made-for-other-game",
    severity: Severity::Info,
    confidence: Confidence::Hint,
    args: &["count", "skinned", "madeFor", "examples"],
};

/// Meshes of a mod name textures that nothing in the game provides. A
/// hint: a mesh that is shown looks wrong, but a mod may bring meshes the
/// game never shows. `list` holds every missing texture, one per line, with
/// the meshes that name it after a tab. `offCount` counts the missing
/// textures that mods installed but switched off bring, `offMods` names
/// those mods (ADR 0056).
pub const MESHES_TEXTURE_MISSING: KindInfo = KindInfo {
    id: "meshes.texture-missing",
    severity: Severity::Warning,
    confidence: Confidence::Hint,
    args: &["meshes", "count", "examples", "list", "offCount", "offMods"],
};

/// Replacement meshes no longer use textures that a texture mod replaces.
pub const MESHES_RETEXTURE_BYPASSED: KindInfo = KindInfo {
    id: "meshes.retexture-bypassed",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["count", "examples", "meshOrigin", "meshMod", "textureMod"],
};

/// Loose files replace files inside another mod's archive.
pub const ASSETS_LOOSE_OVER_ARCHIVE: KindInfo = KindInfo {
    id: "assets.loose-over-archive",
    severity: Severity::Info,
    confidence: Confidence::Certain,
    args: &[
        "count",
        "meshes",
        "textures",
        "examples",
        "winnerOrigin",
        "winnerMod",
        "archive",
        "archiveMod",
    ],
};

/// An archive replaces files inside another mod's archive.
pub const ASSETS_ARCHIVE_OVER_ARCHIVE: KindInfo = KindInfo {
    id: "assets.archive-over-archive",
    severity: Severity::Info,
    confidence: Confidence::Certain,
    args: &[
        "count",
        "meshes",
        "textures",
        "examples",
        "winnerArchive",
        "winnerOrigin",
        "winnerMod",
        "archive",
        "archiveMod",
    ],
};

/// A file of the setup could not be read.
pub const SETUP_FILE_UNREADABLE: KindInfo = KindInfo {
    id: "setup.file-unreadable",
    severity: Severity::Warning,
    confidence: Confidence::Certain,
    args: &["file", "reason"],
};

/// The load order could not be determined, so most checks did not run.
pub const SETUP_LOAD_ORDER_UNKNOWN: KindInfo = KindInfo {
    id: "setup.load-order-unknown",
    severity: Severity::Warning,
    confidence: Confidence::Certain,
    args: &["reason"],
};

/// A later plugin replaces navigation meshes that an earlier plugin
/// changed, without having been made with it. A note, not a warning: large
/// setups have dozens of these, and most only show as a character taking a
/// detour.
pub const NAVMESHES_CHANGES_UNDONE: KindInfo = KindInfo {
    id: "navmeshes.changes-undone",
    severity: Severity::Info,
    confidence: Confidence::Likely,
    args: &["winner", "loser", "count", "places"],
};

/// A later plugin replaces navigation meshes in which an earlier plugin
/// connects doors that mods add, and its version does not connect them.
pub const NAVMESHES_DOOR_CUT_OFF: KindInfo = KindInfo {
    id: "navmeshes.door-cut-off",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["winner", "loser", "count", "places"],
};

/// A later plugin replaces navigation meshes an earlier plugin changed,
/// and with its version characters no longer reach or use places they did
/// with the earlier one's: a door, a bed, a work place, a place cut off
/// (ADR 0097).
pub const NAVMESHES_PATHS_BROKEN: KindInfo = KindInfo {
    id: "navmeshes.paths-broken",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["winner", "loser", "count", "places"],
};

/// Two plugins laid paths over each other in one place: triangles of two
/// different navigation meshes, both used, lie on the same floor one over
/// the other without a link between them, so the game takes one of them
/// at each spot. One of the two is a mod; the other may be the game.
pub const NAVMESHES_PATHS_STACKED: KindInfo = KindInfo {
    id: "navmeshes.paths-stacked",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["first", "second", "game", "count", "places"],
};

/// A mod placed objects that stand on the paths characters walk, or that
/// carry ground to walk on, without laying paths there itself: the game's
/// paths run through its walls, and its ground has none (ADR 0118).
/// `unmeasured` counts the objects too large to measure, whose floor the
/// square metres leave out.
pub const NAVMESHES_OBJECTS_WITHOUT_PATHS: KindInfo = KindInfo {
    id: "navmeshes.objects-without-paths",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &[
        "plugin",
        "count",
        "objects",
        "metres",
        "places",
        "unmeasured",
    ],
};

/// The paths of one place are damaged: some triangles lie buried in the
/// ground, inside a solid object or in the air with nothing under them.
/// Mod Mallet's own audit of the paths
/// (not the game's) finds them; it never counts against the health of a
/// setup (the findings are notes). The subject is the place, never a form
/// id.
pub const NAVMESHES_PATHS_DAMAGED: KindInfo = KindInfo {
    id: "navmeshes.paths-damaged",
    severity: Severity::Info,
    confidence: Confidence::Likely,
    args: &["place", "buried", "inside", "floating", "islands"],
};

/// The recent crash reports, summed up.
pub const CRASHES_RECENT: KindInfo = KindInfo {
    id: "crashes.recent",
    severity: Severity::Info,
    confidence: Confidence::Certain,
    args: &["count", "days", "last", "examples"],
};

/// Recent crashes happened inside a program file that a mod brings.
pub const CRASHES_IN_DLL: KindInfo = KindInfo {
    id: "crashes.in-dll",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &["file", "count", "last"],
};

/// Crash reports name records, meshes or program files of a mod near the
/// crash.
pub const CRASHES_MOD_INVOLVED: KindInfo = KindInfo {
    id: "crashes.mod-involved",
    severity: Severity::Warning,
    confidence: Confidence::Hint,
    args: &["count", "last", "examples"],
};

/// Every kind, in the order the reference documentation lists them.
pub const ALL: &[KindInfo] = &[
    EXTENDER_PLUGIN_INCOMPATIBLE,
    EXTENDER_PLUGIN_NOT_LOADED,
    EXTENDER_PLUGIN_NO_VERSION_DATA,
    VERSIONS_EXTENDER_LACKS_GAME,
    VERSIONS_ADDRESS_LIBRARY_LACKS_GAME,
    VERSIONS_ADDRESS_LIBRARY_MISSING,
    VERSIONS_PLUGIN_WRONG_GAME,
    VERSIONS_PLUGIN_NEEDS_NEWER_GAME,
    VERSIONS_PLUGIN_BEFORE_ANNIVERSARY,
    VERSIONS_PLUGIN_NEEDS_NEWER_EXTENDER,
    VERSIONS_MASTER_UPDATED,
    VERSIONS_LOOT_WARNING,
    PLUGINS_MASTER_MISSING,
    PLUGINS_GENERATED_OUTDATED,
    PLUGINS_REQUIREMENT_MISSING,
    PLUGINS_INCOMPATIBLE,
    PLUGINS_NEEDS_CLEANING,
    PLUGINS_IDENTICAL_RECORDS,
    PLUGINS_LOOT_WARNING,
    PLUGINS_LOOT_NOTE,
    NPCS_FACE_MISMATCH,
    INSTALLER_OPTIONS_NOW_RECOMMENDED,
    INSTALLER_OPTIONS_NO_LONGER_FIT,
    PLUGINS_CONTAINED,
    OBJECTS_DUPLICATED,
    OBJECTS_OVERLAPPING,
    OBJECTS_TOUCHING,
    DOORS_STACKED,
    DOORS_MERGE_REFUSED,
    NAVMESHES_PATHS_BROKEN,
    NAVMESHES_DOOR_CUT_OFF,
    NAVMESHES_CHANGES_UNDONE,
    NAVMESHES_PATHS_STACKED,
    NAVMESHES_OBJECTS_WITHOUT_PATHS,
    NAVMESHES_PATHS_DAMAGED,
    MESHES_MADE_FOR_OTHER_GAME,
    MESHES_TEXTURE_MISSING,
    MESHES_RETEXTURE_BYPASSED,
    ASSETS_LOOSE_OVER_ARCHIVE,
    ASSETS_ARCHIVE_OVER_ARCHIVE,
    SETUP_FILE_UNREADABLE,
    CRASHES_IN_DLL,
    CRASHES_MOD_INVOLVED,
    CRASHES_RECENT,
    SETUP_LOAD_ORDER_UNKNOWN,
    MODS_COLLIDES_WIDELY,
    MODS_MOSTLY_OVERRIDDEN,
    MODS_DUPLICATES_ANOTHER,
    PATCH_HIDES_WALKWAY,
    PLUGINS_SWITCHED_OFF_LOADED,
    PLUGINS_SWITCHED_OFF_LEFT_BEHIND,
    PLUGINS_GAME_REWROTE_LOAD_ORDER,
    PLUGINS_STRAY_IN_DATA,
];

/// A mod whose placed objects collide with many spots of other mods: a
/// suggestion to remove it, or to let it lose against them everywhere
/// (ADR 0043).
pub const MODS_COLLIDES_WIDELY: KindInfo = KindInfo {
    id: "mods.collides-widely",
    severity: Severity::Info,
    confidence: Confidence::Hint,
    args: &[
        "mod",
        "count",
        "clearCount",
        "modCount",
        "others",
        "objects",
        "total",
        "interiors",
        "interiorObjects",
        "lootCount",
        "loot",
        "dependentCount",
        "dependentModCount",
        "dependents",
        "dependentPlugins",
        "dependentModIds",
        "assetCount",
        "assetUsers",
    ],
};

/// A mod most of whose content does not reach the game, because mods
/// loaded later replace it: a suggestion to remove it (ADR 0043).
pub const MODS_MOSTLY_OVERRIDDEN: KindInfo = KindInfo {
    id: "mods.mostly-overridden",
    severity: Severity::Info,
    confidence: Confidence::Hint,
    args: &["mod", "total", "surviving", "percent", "overriders"],
};

/// A mod whose placed objects another mod places as well, largely at the
/// same places: a suggestion to keep only one of the two (ADR 0043).
pub const MODS_DUPLICATES_ANOTHER: KindInfo = KindInfo {
    id: "mods.duplicates-another",
    severity: Severity::Info,
    confidence: Confidence::Hint,
    args: &[
        "mod",
        "other",
        "count",
        "total",
        "patchCount",
        "patches",
        "otherPatchCount",
        "otherPatches",
        "lootCount",
        "loot",
    ],
};

/// Mod Mallet's patch hides objects that the paths characters walk on run
/// over (ADR 0051).
pub const PATCH_HIDES_WALKWAY: KindInfo = KindInfo {
    id: "patch.hides-walkway",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &[
        "plugin",
        "count",
        "objects",
        "places",
        "placeCount",
        "triangles",
        "navmeshes",
        // What characters reach only over the hidden objects (ADR 0059).
        "unreachable",
        "unreachableNames",
        "longer",
    ],
};

/// The plugin of a mod the mod manager keeps switched off is loaded all the
/// same: the manager has not deployed since, or a copy it did not put
/// there is still in the data directory (ADR 0061).
pub const PLUGINS_SWITCHED_OFF_LOADED: KindInfo = KindInfo {
    id: "plugins.switched-off-but-loaded",
    severity: Severity::Warning,
    confidence: Confidence::Certain,
    args: &[
        "plugin",
        "mod",
        "deployed",
        "fileCount",
        "fileList",
        "files",
        "dependentCount",
        "dependents",
        // Every plugin that would lose a master, with its mod (ADR 0073).
        "dependentPlugins",
        "dependentModIds",
    ],
};

/// A mod the mod manager keeps switched off left files in the data
/// directory that the mod manager did not put there, though the game no
/// longer loads its plugin (ADR 0073).
pub const PLUGINS_SWITCHED_OFF_LEFT_BEHIND: KindInfo = KindInfo {
    id: "plugins.switched-off-left-behind",
    severity: Severity::Info,
    confidence: Confidence::Certain,
    args: &["plugin", "mod", "fileCount", "files", "fileList"],
};

/// The game rewrote the list of active plugins at its last start and
/// switched plugins off that the mod manager had on, most often because a
/// plugin they need is not loaded (ADR 0089).
pub const PLUGINS_GAME_REWROTE_LOAD_ORDER: KindInfo = KindInfo {
    id: "plugins.game-rewrote-load-order",
    severity: Severity::Warning,
    confidence: Confidence::Likely,
    args: &[
        "game",
        "manager",
        "count",
        "plugins",
        "pluginList",
        // One line per plugin, in the order of pluginList: what it needs.
        "needs",
        "cause",
        "masters",
        "masterCount",
        "masterMods",
        "masterModCount",
    ],
};

/// A plugin the game loads that lies in the game's Data folder although no
/// mod manager put it there: a copy left from before the mod manager, or
/// put there by hand.
pub const PLUGINS_STRAY_IN_DATA: KindInfo = KindInfo {
    id: "plugins.stray-in-data",
    severity: Severity::Info,
    confidence: Confidence::Likely,
    args: &[
        "plugin",
        "fileCount",
        "files",
        "fileList",
        "twin",
        "twinCount",
    ],
};

/// Looks a kind up by its identifier.
pub fn find(id: &str) -> Option<&'static KindInfo> {
    ALL.iter().find(|kind| kind.id == id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn identifiers_are_unique() {
        let unique: HashSet<_> = ALL.iter().map(|kind| kind.id).collect();
        assert_eq!(unique.len(), ALL.len());
    }

    #[test]
    fn identifiers_follow_the_naming_scheme() {
        for kind in ALL {
            let (area, what) = kind
                .id
                .split_once('.')
                .unwrap_or_else(|| panic!("{} has no area", kind.id));
            for part in [area, what] {
                assert!(!part.is_empty(), "{} has an empty part", kind.id);
                assert!(
                    part.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                    "{} must be lower-case kebab-case",
                    kind.id
                );
            }
        }
    }

    #[test]
    fn find_returns_the_declared_kind() {
        assert_eq!(
            find("extender.plugin-incompatible"),
            Some(&EXTENDER_PLUGIN_INCOMPATIBLE)
        );
        assert_eq!(find("does.not-exist"), None);
    }
}
