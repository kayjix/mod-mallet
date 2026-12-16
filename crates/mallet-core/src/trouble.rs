//! The trouble report of mods (ADR 0120): what one mod does to the rest of
//! a setup, in numbers, with a short grade and the key of one reason.
//!
//! Like findings, the report carries no prose: the window words the grade
//! and the reason in the user's language.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{ModRef, SpotLocation};

/// How much trouble a mod makes, the worst last so that grades sort.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum TroubleGrade {
    /// Nothing that needs a decision.
    #[default]
    Fine,
    /// A few places, or files lost to other mods.
    Minor,
    /// Many places, or a path that characters lose.
    Notable,
    /// Widespread: the mod fights with others nearly everywhere it builds.
    Severe,
}

/// The one reason that weighs most in a mod's grade, as a key the window
/// words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TroubleReason {
    /// No reason: the mod makes no trouble.
    #[default]
    None,
    /// Paths that characters lose because of this mod's meshes.
    BreaksPaths,
    /// A large share of the objects the mod places collide.
    MostlyInConflict,
    /// The collisions are spread over many regions of the world.
    SpreadWide,
    /// It collides with many other mods.
    ManyMods,
    /// Many of its files lose against other mods' files.
    LosesFiles,
    /// Many collisions in not many regions.
    ManyPlaces,
    /// A few places only.
    FewPlaces,
}

/// A place where a mod collides, for a heat map: one cell of the world, or
/// one closed space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Hotspot {
    /// The cell or interior.
    pub location: SpotLocation,
    /// How many collision spots lie there.
    pub spots: u32,
    /// The point of the first of them, in game units: east, north and
    /// height, where known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[i32; 3]>,
}

/// Another mod that a mod collides with, and in how many spots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TroublePartner {
    /// The other mod.
    #[serde(rename = "mod")]
    pub mod_ref: ModRef,
    /// How many spots they share.
    pub spots: u32,
}

/// The trouble one mod makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModTrouble {
    /// The mod.
    #[serde(rename = "mod")]
    pub mod_ref: ModRef,
    /// Its plugins that take part, by file name.
    pub plugins: Vec<String>,
    /// The short grade.
    pub grade: TroubleGrade,
    /// What weighs most in it.
    pub reason: TroubleReason,
    /// A number to sort mods of the same grade by: larger is more trouble.
    pub score: u32,
    /// How many collision spots the mod takes part in.
    pub spots: u32,
    /// With how many other mods it collides.
    pub other_mods: u32,
    /// In how many cells of the world outside and closed spaces.
    pub cells: u32,
    /// In how many regions: blocks of 8 by 8 cells outside.
    pub regions: u32,
    /// In how many closed spaces.
    pub interiors: u32,
    /// How many meshes of paths of other mods the mod's meshes undo, so
    /// that characters lose places.
    pub broken_paths: u32,
    /// How many of its own records (placed objects, characters) other mods
    /// override that do not build on them.
    pub overridden_records: u32,
    /// How many files it loses against other mods (textures, meshes, faces,
    /// other files).
    pub lost_files: u32,
    /// How many objects the mod places.
    pub placed: u32,
    /// How many of them take part in a collision.
    pub in_conflict: u32,
    /// The share of its objects in a collision, in thousandths.
    pub conflict_permille: u32,
    /// The mods it collides with most, the most spots first, at most five.
    pub partners: Vec<TroublePartner>,
    /// Where it collides most, the most spots first, for a heat map.
    pub hotspots: Vec<Hotspot>,
}

/// Two mods that meet at many places: the basis of the questions per pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PairTrouble {
    /// The two mods, sorted by name so that the pair does not depend on
    /// the load order.
    pub mods: [ModRef; 2],
    /// Their plugins that meet, by file name, in the order of the mods.
    pub plugins: [Vec<String>; 2],
    /// How many collision spots they share.
    pub spots: u32,
    /// In how many cells and closed spaces.
    pub cells: u32,
    /// In how many regions: blocks of 8 by 8 cells outside.
    pub regions: u32,
    /// How many passages, where they build the same thing twice.
    pub passages: u32,
    /// Where they meet most, for a heat map.
    pub hotspots: Vec<Hotspot>,
}

/// What a scan says about the trouble mods make.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TroubleReport {
    /// The mods that have anything to report, the most trouble first.
    pub mods: Vec<ModTrouble>,
    /// The pairs that meet at many places, the most spots first.
    pub pairs: Vec<PairTrouble>,
}

impl TroubleReport {
    /// Whether there is nothing to report.
    pub fn is_empty(&self) -> bool {
        self.mods.is_empty() && self.pairs.is_empty()
    }
}
