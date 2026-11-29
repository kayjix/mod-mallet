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
        format!("{}|{}", self.plugin, place).to_lowercase()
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
}

/// Why paths cannot be built for a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathBuildRefusal {
    /// The game is one Mod Mallet writes no plugins for.
    OtherGame,
    /// The place, its paths or its objects could not be read.
    NotRead,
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
    fn the_key_names_the_mod_and_the_place_in_lower_case() {
        let build = PathBuild {
            location: PathLocation::Exterior {
                world: "Tamriel".into(),
                x: 3,
                y: -4,
            },
            plugin: "Some Mod.esp".into(),
            objects: Vec::new(),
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
