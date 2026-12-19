//! What the window and the engine tell each other about a run of "Mallet
//! your world" (ADR 0124): what the user chose, how far the run is, and
//! what it found, place by place. Only data; the engine fills it and the
//! window shows it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::paths_between::{PathLocation, PathStack};
use crate::paths_world::WorldCheck;

/// Which places a run looks at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum WorldScopeChoice {
    /// The places mods touched: cells where a mod adds a version of the
    /// paths or places solid things, and the places the scan found
    /// something at.
    Touched,
    /// The cells around one place.
    Area {
        /// The middle.
        location: PathLocation,
        /// How many cells around it, in every direction (1 to 8).
        radius: u32,
    },
    /// Every cell with paths of the main world (milestone 1: Tamriel).
    Whole,
}

/// How far a run goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorldStyle {
    /// Only dissolving buried triangles and grafting back what a mod
    /// overrode for no reason.
    #[default]
    Minimal,
    /// Every step of the ladder. Not built yet: a run asked for it is
    /// refused.
    Thorough,
}

/// How many cores a run may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorldCores {
    /// Two.
    Few,
    /// Half of them. The default.
    #[default]
    Half,
    /// All of them; only when the user asks.
    All,
}

/// What the user asked of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldRunRequest {
    /// Which places.
    pub scope: WorldScopeChoice,
    /// How far.
    #[serde(default)]
    pub style: WorldStyle,
    /// How many cores.
    #[serde(default)]
    pub cores: WorldCores,
    /// The places the last scan found something at (paths between mods,
    /// paths over each other): they are looked at whatever the scope says
    /// when it is not an area.
    #[serde(default)]
    pub known: Vec<PathLocation>,
    /// The places where paths lie over each other, as the scan found
    /// them; the checks of the places need them.
    #[serde(default)]
    pub stacks: Vec<PathStack>,
}

/// What a run is expected to cost, before it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldEstimate {
    /// About how many cells it judges.
    pub cells: u32,
    /// How many threads it works on.
    pub threads: u32,
    /// About how many seconds it takes.
    pub seconds: u32,
    /// Whether the number of cells is known from an earlier run or the
    /// scope (false: a guess).
    pub known: bool,
}

/// Where a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WorldPhase {
    /// No run.
    #[default]
    Idle,
    /// Reading the setup.
    Reading,
    /// Looking at the cells.
    Looking,
    /// Checking what can be done in the places found.
    Checking,
    /// Done.
    Finished,
    /// Stopped by the user; what was done is kept.
    Stopped,
}

/// How far a run is, for the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldProgress {
    /// Where it is.
    pub phase: WorldPhase,
    /// Whether the workers wait.
    pub paused: bool,
    /// Places or cells looked at so far (cells while looking, places while
    /// checking).
    pub done: u32,
    /// Of how many.
    pub total: u32,
    /// Places found so far that something can be done at.
    pub found: u32,
}

/// What became of a place.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum WorldGroup {
    /// A step passed its check: the place can be repaired.
    Repairable,
    /// The paths there are on purpose or hang on doors and places
    /// characters walk to: nothing is touched.
    Intentional,
    /// A model or the land could not be read: nothing is cut.
    NotJudged,
    /// Nothing the milestone can do is safe there.
    Unrepairable,
}

/// One place a run found something at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldPlace {
    /// Where it lies.
    pub location: PathLocation,
    /// The key of the place, as the patch keeps it (no form id, no case).
    pub key: String,
    /// The name for people: the cell's name, or the worldspace and the
    /// cell's column and row.
    pub name: String,
    /// What became of it.
    pub group: WorldGroup,
    /// How many triangles lie buried.
    pub buried: u32,
    /// How many of them a repair dissolves.
    pub dissolved: u32,
    /// How many lie inside objects.
    pub inside: u32,
    /// How many could not be judged.
    pub not_judged: u32,
    /// How many of the buried triangles are left alone because something
    /// hangs on them (doors, links, places, activators, where characters
    /// start, markers).
    #[serde(default)]
    pub protected: u32,
    /// How many slits in the paths over roads a repair closes here.
    #[serde(default)]
    pub slits: u32,
    /// How many triangles hang in the air here with nothing holding them.
    #[serde(default)]
    pub floating: u32,
    /// How many paths an earlier mod's version brings back.
    pub grafted: u32,
    /// Why a graft of an earlier mod's paths is refused here, where one was
    /// checked and refused.
    #[serde(default)]
    pub graft_refusal: Option<crate::paths_between::PathFixRefusal>,
    /// Whether an override of a later mod pushed other paths out for no
    /// reason here.
    pub displaced: bool,
    /// Whether the thorough style lays paths anew here, over the ground the
    /// cut leaves bare.
    #[serde(default)]
    pub relay: bool,
    /// The fingerprint of the place when it was looked at; a change since
    /// is what "changed since" means.
    pub fingerprint: String,
}

/// How a run ended and what it found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldResults {
    /// How far it got.
    pub progress: WorldProgress,
    /// The places, by their key.
    pub places: Vec<WorldPlace>,
    /// How many cells could not be judged at all (no result).
    pub failed: u32,
    /// How many places were left out because a run checks only so many; they
    /// were found but not looked at.
    pub skipped: u32,
    /// How many places the last scan's setup changed at since they were
    /// looked at (known only after a check).
    pub changed: u32,
    /// What the run judged, found, left alone and did not judge: the count of
    /// what is not done yet.
    #[serde(default)]
    pub coverage: WorldCoverage,
}

/// What a run covered and what it did not, in counts: nothing here is
/// prose, the window turns each number into a chip and a tooltip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldCoverage {
    /// How many cells the run judged.
    pub cells: u32,
    /// How many cells of the worlds it looked at have paths the game uses,
    /// judged or not (0: not known).
    pub cells_with_paths: u32,
    /// How many triangles of the paths the game uses it looked at.
    pub triangles: u32,
    /// Triangles found buried under the land, or parked under the sea floor.
    pub buried: u32,
    /// Triangles found in the air with nothing holding them.
    pub floating: u32,
    /// Triangles found inside solid objects: found, no repair yet.
    pub inside: u32,
    /// Gaps in the paths over roads a repair closes.
    pub slits: u32,
    /// Of the damaged triangles, those a cut leaves alone because something
    /// hangs on them.
    pub protected: u32,
    /// Damaged triangles the game's own paths have too: never touched.
    pub game_own: u32,
    /// Small islands of paths: counted, no repair yet.
    pub islands: u32,
    /// Triangles that lie where a model could not be read: not judged.
    pub unread: u32,
    /// Whether the scope reached every cell of the main world.
    pub whole: bool,
}

/// Everything of the module the window reads, as one type for the
/// generated schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldModuleTypes {
    /// What the user asks.
    pub request: WorldRunRequest,
    /// What it costs.
    pub estimate: WorldEstimate,
    /// What it found.
    pub results: WorldResults,
    /// What one place offers.
    pub check: Option<WorldCheck>,
}

impl WorldGroup {
    /// Decides the group of a place from what its check found: the counts
    /// of what lies buried and why it is left, what was not judged, and
    /// whether the check made a choice at all. Pure; the engine and the
    /// tests share it.
    ///
    /// - A choice with steps: repairable.
    /// - Nothing buried is dissolved because objects carry it or doors and
    ///   places characters walk to hang on it, and nothing is needed:
    ///   intentional.
    /// - Anything not judged without a choice: not judged.
    /// - Otherwise: unrepairable.
    #[must_use]
    pub fn decide(
        has_choice: bool,
        buried: u32,
        carried_or_protected: u32,
        needed: u32,
        inside: u32,
        not_judged: u32,
        refused_graft: bool,
    ) -> Self {
        if has_choice {
            Self::Repairable
        } else if needed > 0 || refused_graft {
            Self::Unrepairable
        } else if buried > 0 && carried_or_protected >= buried {
            Self::Intentional
        } else if not_judged > 0 {
            Self::NotJudged
        } else if buried == 0 && inside == 0 {
            Self::Intentional
        } else {
            Self::Unrepairable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_makes_a_place_repairable() {
        assert_eq!(
            WorldGroup::decide(true, 10, 2, 0, 0, 0, false),
            WorldGroup::Repairable
        );
    }

    #[test]
    fn what_is_carried_or_protected_is_left_on_purpose() {
        assert_eq!(
            WorldGroup::decide(false, 4, 4, 0, 0, 0, false),
            WorldGroup::Intentional
        );
    }

    #[test]
    fn a_place_the_paths_need_cannot_be_repaired() {
        assert_eq!(
            WorldGroup::decide(false, 4, 0, 3, 0, 0, false),
            WorldGroup::Unrepairable
        );
        assert_eq!(
            WorldGroup::decide(false, 0, 0, 0, 0, 0, true),
            WorldGroup::Unrepairable
        );
    }

    #[test]
    fn an_unread_model_is_not_judged() {
        assert_eq!(
            WorldGroup::decide(false, 0, 0, 0, 0, 5, false),
            WorldGroup::NotJudged
        );
    }

    #[test]
    fn a_place_with_nothing_wrong_is_left_as_it_is_and_one_inside_an_object_is_not_repairable() {
        assert_eq!(
            WorldGroup::decide(false, 0, 0, 0, 0, 0, false),
            WorldGroup::Intentional
        );
        assert_eq!(
            WorldGroup::decide(false, 0, 0, 0, 3, 0, false),
            WorldGroup::Unrepairable
        );
    }

    #[test]
    fn buried_triangles_that_are_neither_left_nor_needed_cannot_be_repaired() {
        assert_eq!(
            WorldGroup::decide(false, 4, 1, 0, 0, 0, false),
            WorldGroup::Unrepairable
        );
    }
}
