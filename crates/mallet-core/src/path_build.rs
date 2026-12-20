//! Paths for objects a mod placed without laying any (ADR 0118).
//!
//! Many mods place buildings, walls, rocks or platforms in the world without
//! changing the navigation mesh under them. The game's paths then run
//! through their walls, and ground they add has no paths: characters walk
//! into walls or cannot reach places. The scan finds such places
//! ([`UnlaidPaths`]); on the user's click Mod Mallet builds paths there, an
//! experimental repair ([`PathBuild`], [`PathBuildCheck`]): the triangles
//! the objects stand in are taken out and the ground around them, and what
//! characters can walk on of the objects, is laid anew and joined to the
//! paths around. The user's choice is kept as `pathbuild:<key>`, with the
//! JSON of the [`PathBuild`], and carried into the patch's plugin of paths.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;
use crate::paths_between::PathLocation;

/// The start of the key of a choice to build paths: `pathbuild:<key>`,
/// with [`PathBuild::key`]; its value is the JSON of the [`PathBuild`].
pub const PATHBUILD_PREFIX: &str = "pathbuild:";

/// A place where a mod placed objects that stand on the paths characters
/// walk, or that carry ground characters could walk on, without laying
/// any paths there itself. What the finding `navmeshes.objects-without-paths`
/// is about, one place and mod at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnlaidPaths {
    /// Where it lies, for people: the cell's internal name, or the
    /// worldspace and the cell's grid position outside.
    pub place: String,
    /// Where it lies, for reading it again.
    pub location: PathLocation,
    /// The mod that placed the objects, as the load order spells it.
    pub plugin: String,
    /// Its objects there that stand on paths or carry ground without
    /// paths, sorted.
    pub objects: Vec<ObjectRef>,
    /// How many triangles of the paths its objects stand in.
    pub blocked: u32,
    /// How much ground those triangles cover, in square metres, rounded up.
    pub blocked_square_metres: u32,
    /// How much ground on its objects characters could walk on and no
    /// path covers, joined to the paths around, in square metres.
    pub ground_square_metres: u32,
    /// How many of its objects there were too large to look at for ground
    /// without paths: what they carry is not known, which is not the same
    /// as carrying none. They are among `objects`.
    #[serde(default)]
    pub unmeasured: u32,
    /// The triangles its objects stand in, by their corners, to draw (at
    /// most a few hundred).
    pub triangles: Vec<[[i32; 3]; 3]>,
    /// The finding about the mod it belongs to.
    pub finding: String,
}

impl UnlaidPaths {
    /// The choice that builds paths for this place.
    pub fn build(&self) -> PathBuild {
        PathBuild {
            location: self.location.clone(),
            plugin: self.plugin.clone(),
            objects: self.objects.clone(),
            relay: None,
        }
    }
}

/// Paths to build for the objects one mod placed in one place without
/// paths (ADR 0118): the value of a `pathbuild:` choice.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathBuild {
    /// Where.
    pub location: PathLocation,
    /// The mod that placed the objects.
    pub plugin: String,
    /// Its objects there, as the scan found them.
    pub objects: Vec<ObjectRef>,
    /// Set where the paths of the place are laid anew after the patch (package
    /// 2C) instead of built for a mod's objects: `objects` are then the
    /// objects in conflict, which say where the region lies, and `plugin`
    /// stays empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<PathRelay>,
}

/// The world a region is laid anew for: as it looks after the patch. When the
/// patch is written, the objects it really hides and moves take the place
/// of these; they are what the check before it was made with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathRelay {
    /// The objects the patch hides: they stand nowhere in the new world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<ObjectRef>,
    /// The objects the patch moves: they stand at their new place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<crate::moves::ObjectMove>,
    /// A box that belongs to the region besides the objects' own (west,
    /// south, east, north, in game units): where two nets lie over each other
    /// or a mesh was replaced, there may be no object to say where.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<[i32; 4]>,
}

impl PathBuild {
    /// The key of its choice without [`PATHBUILD_PREFIX`]: the mod and the
    /// place, in lower case, so that one choice stands for one place of
    /// one mod.
    pub fn key(&self) -> String {
        let place = match &self.location {
            PathLocation::Exterior { world, x, y } => format!("{world} {x},{y}"),
            PathLocation::Interior { cell } => cell.clone(),
        };
        let owner = if self.relay.is_some() {
            "relay"
        } else {
            self.plugin.as_str()
        };
        format!("{owner}|{place}").to_lowercase()
    }
}

/// What building paths for a place would do, checked on the setup as it
/// is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathBuildCheck {
    /// The build checked.
    pub build: PathBuild,
    /// Why it cannot be built; `None` where it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<PathBuildRefusal>,
    /// How many triangles of the paths around are taken out: the objects
    /// stand in them.
    pub taken_out: u32,
    /// How many new triangles are laid.
    pub laid: u32,
    /// How much ground the new triangles cover, in square metres.
    pub laid_square_metres: u32,
    /// How many places of new triangles join the paths around.
    pub joined: u32,
    /// The meshes that change, as in
    /// [`crate::walkway_repair::RepairedPaths::navmesh`], sorted.
    pub navmeshes: Vec<String>,
    /// The places characters walk to that they reach only with the new
    /// paths, by name.
    pub reached: Vec<String>,
    /// The places characters reach today, through the objects, and no
    /// longer with the new paths, by name.
    pub lost: Vec<String>,
    /// The triangles taken out, by their corners, to draw.
    pub removed_triangles: Vec<[[i32; 3]; 3]>,
    /// The new triangles, by their corners, to draw.
    pub added_triangles: Vec<[[i32; 3]; 3]>,
    /// How many navigation meshes are made new, for cells that had none (ADR
    /// 0119).
    #[serde(default)]
    pub new_meshes: u32,
    /// How many of the triangles taken out lay inside a building (a
    /// foundation, a wall): paths nobody can walk, cut out with the rest.
    #[serde(default)]
    pub inside_buildings: u32,
    /// How far the result can be trusted, where the generator made it
    /// (ADR 0119); `None` where nothing is made by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<PathBuildQuality>,
    /// What was done about corners where new paths met others at a point
    /// only, where there were any (laid anew by the generator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joints: Option<PathBuildJoints>,
    /// How many stretches of new paths lie on something the patch moves and
    /// join nothing: nobody walks onto them from the paths around (the deck
    /// of a boat moved out of a step's reach of the pier).
    #[serde(default)]
    pub apart: u32,
    /// How many steps were laid from the paths around onto new paths on
    /// something the patch moves: where a character steps across the gap
    /// between a pier and the deck beside it.
    #[serde(default)]
    pub steps_across: u32,
    /// How many edges the nets of new triangles could not be made to have:
    /// open edges of the paths around, where the new triangles then do not
    /// join them, and edges of the outline of new ground, where they then
    /// do not follow it. Not a count of faults (floors over each other
    /// cross seen from above), but where new paths do not join, this is a
    /// likely cause.
    #[serde(default)]
    pub unkept_edges: u32,
}

/// The corners where new paths and the paths around them, or two stretches
/// of new paths, met at a point only, and what was done about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathBuildJoints {
    /// How many corners there were.
    pub found: u32,
    /// How many triangles were laid in the gaps to join them.
    pub laid: u32,
    /// How many corners stay joined at the corner only: the floor between is
    /// not walkable, something solid stands there, or the gap is too wide.
    pub left: u32,
    /// Of those left, how many because the floor between is too steep.
    #[serde(default)]
    pub steep: u32,
    /// Of those left, how many because something solid stands in the gap.
    #[serde(default)]
    pub solid: u32,
    /// Of those left, how many because the gap is too wide for a triangle.
    #[serde(default)]
    pub wide: u32,
    /// Of those left, how many because other paths lie over the gap.
    #[serde(default)]
    pub covered: u32,
    /// Of those left, how many because the triangle in the gap would be a
    /// splinter or turn the wrong way.
    #[serde(default)]
    pub misshapen: u32,
    /// Of those left, how many because the paths beside the gap could not
    /// be read.
    #[serde(default)]
    pub unread: u32,
    /// Of those left, how many because the paths around the corner have no
    /// open edges facing each other to lay a triangle on.
    #[serde(default)]
    pub closed_in: u32,
}

/// How far paths the generator made can be trusted (ADR 0119): from the
/// checks that need no reference. Automatic keeps only *good* results,
/// asks about *okay* ones and never keeps *experimental* ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PathQualityTier {
    /// Covers the walkable ground, keeps its distance from walls and reaches
    /// every door and map marker there.
    Good,
    /// Covers most of it and reaches most doors and markers.
    Okay,
    /// Anything else.
    Experimental,
}

/// The checks behind a [`PathQualityTier`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathBuildQuality {
    /// The tier the checks give.
    pub tier: PathQualityTier,
    /// How much of the walkable ground the new paths cover, in percent.
    pub coverage: u32,
    /// How much of what the new triangles cover is ground at their height,
    /// away from walls, in percent.
    pub clearance: u32,
    /// The doors and map markers of the place that characters reach over the
    /// paths with the new ones.
    pub reached: u32,
    /// The doors and map markers of the place the new paths are to reach.
    pub of: u32,
    /// How many places characters reach today and no longer with the new
    /// paths.
    #[serde(default)]
    pub lost: u32,
    /// How many of the proofs that characters reach the doors and markers
    /// (or keep the ways through the region) rest on old paths that were
    /// given back: reached with them, not without. 0 where the new paths
    /// stand on their own.
    #[serde(default)]
    pub leans_on_old: u32,
}

impl PathBuildQuality {
    /// The result of the checks: *good* where the paths cover at least 85 %
    /// of the ground, at least 90 % of what they cover is ground away from
    /// walls, every door and marker is reached and no place that characters
    /// reach today is lost; *okay* from 65 %, 80 % and two thirds of the doors
    /// and markers (a place lost is for the user to judge); else *experimental*.
    /// Only doors and markers that the old paths reached count: one they did not
    /// reach either proves nothing. With none near the new paths the engine
    /// counts the ways through the region that stay whole instead (`reached` and
    /// `of` then count those); where it can prove neither (`of` is 0) the
    /// result is *okay* at best, whatever the paths are like.
    pub fn rate(coverage: u32, clearance: u32, reached: u32, of: u32, lost: u32) -> Self {
        let all_reached = reached >= of;
        let most_reached = reached.saturating_mul(3) >= of.saturating_mul(2);
        let tier = if coverage >= 85 && clearance >= 90 && all_reached && lost == 0 && of > 0 {
            PathQualityTier::Good
        } else if coverage >= 65 && clearance >= 80 && most_reached {
            PathQualityTier::Okay
        } else {
            PathQualityTier::Experimental
        };
        Self {
            tier,
            coverage,
            clearance,
            reached,
            of,
            lost,
            leans_on_old: 0,
        }
    }

    /// The same, saying how many proofs rest on old paths that were given back.
    #[must_use]
    pub fn leaning_on_old(mut self, proofs: u32) -> Self {
        self.leans_on_old = proofs;
        self
    }
}

/// Why paths cannot be built for a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathBuildRefusal {
    /// The game is one Mod Mallet writes no plugins for.
    OtherGame,
    /// The place, its paths or its objects could not be read.
    NotRead,
    /// The game starts with the objects switched off (by their own flag or by
    /// an enable parent that is): a quest or a script brings them in later,
    /// and there is nothing to build paths for at the start.
    SwitchedOff,
    /// The objects stand on no paths and carry no ground to lay: nothing
    /// to do.
    NothingToDo,
    /// The place is too large to build at once.
    TooLarge,
    /// Nothing new would join the paths around: characters could not get
    /// onto it.
    NothingJoins,
    /// Another repair of the patch writes one of the meshes it changes.
    MeshTaken,
    /// A changed mesh cannot be copied into the plugin of paths.
    NotCopied,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiers_follow_the_checks() {
        assert_eq!(
            PathBuildQuality::rate(90, 95, 3, 3, 0).tier,
            PathQualityTier::Good
        );
        assert_eq!(
            PathBuildQuality::rate(90, 95, 2, 3, 0).tier,
            PathQualityTier::Okay
        );
        assert_eq!(
            PathBuildQuality::rate(70, 85, 3, 3, 0).tier,
            PathQualityTier::Okay
        );
        assert_eq!(
            PathBuildQuality::rate(50, 95, 3, 3, 0).tier,
            PathQualityTier::Experimental
        );
        assert_eq!(
            PathBuildQuality::rate(90, 95, 0, 3, 0).tier,
            PathQualityTier::Experimental
        );
        // Nothing to reach proves nothing: okay at best.
        assert_eq!(
            PathBuildQuality::rate(90, 95, 0, 0, 0).tier,
            PathQualityTier::Okay
        );
        // A place lost keeps the result from being good.
        assert_eq!(
            PathBuildQuality::rate(95, 95, 3, 3, 1).tier,
            PathQualityTier::Okay
        );
    }

    #[test]
    fn the_key_names_the_mod_and_the_place_in_lower_case() {
        let build = PathBuild {
            location: PathLocation::Exterior {
                world: "Tamriel".into(),
                x: 3,
                y: -4,
            },
            plugin: "Some Mod.esp".into(),
            objects: Vec::new(),
            relay: None,
        };
        assert_eq!(build.key(), "some mod.esp|tamriel 3,-4");
        let inside = PathBuild {
            location: PathLocation::Interior {
                cell: "WhiterunBreezehome".into(),
            },
            ..build
        };
        assert_eq!(inside.key(), "some mod.esp|whiterunbreezehome");
    }
}

/// What laying a place with no safe repair anew would do, ready to offer
/// first: the choice that keeps it and its check with the generator's tier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RelayProposal {
    /// The choice, `pathbuild:relay|<place>` (see [`PathBuild::key`]).
    pub build: PathBuild,
    /// What the relay does, checked on the setup as it is.
    pub check: PathBuildCheck,
    /// The tier of the result, `None` where the generator rated nothing or
    /// refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<PathQualityTier>,
    /// Whether the relay is worth offering before the path tools: it can be
    /// made, and is rated *good* or *okay*.
    pub offer_first: bool,
}

impl RelayProposal {
    /// The proposal for a `build` and its `check`.
    pub fn new(build: PathBuild, check: PathBuildCheck) -> Self {
        let tier = check.quality.as_ref().map(|quality| quality.tier);
        let offer_first = check.refusal.is_none()
            && matches!(tier, Some(PathQualityTier::Good | PathQualityTier::Okay));
        Self {
            build,
            check,
            tier,
            offer_first,
        }
    }
}
