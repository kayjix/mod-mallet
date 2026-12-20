//! What repairing the paths over hidden objects does, for the window to
//! show before the user chooses it (ADR 0058).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The prefix of the patch choices that repair a navigation mesh: the
/// choice `repair:<navmesh>`, with the mesh as in [`RepairedPaths::navmesh`],
/// asks for the repair of that mesh. A writer that does not know a prefix
/// leaves the choice alone.
pub const REPAIR_CHOICE_PREFIX: &str = "repair:";

/// The name of the plugin, and of the mod, that carries the repaired paths
/// (ADR 0058); the plugin is `Mod Mallet - Paths.esp`.
pub const PATHS_NAME: &str = "Mod Mallet - Paths";

/// The end of the name of every plugin of paths a patch brings, and whether
/// a plugin is one of them: defined once, with the other plugins of a patch.
pub use crate::patch::{PATHS_PLUGIN_END, is_paths_plugin};

/// The repairs of paths to write into the plugin of paths: where, and the
/// objects the patch hides, whose paths are repaired.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathRepairs {
    /// Each place with meshes to repair.
    pub places: Vec<RepairPlace>,
    /// Every object the patch hides. The repair of a place takes those
    /// that stand there, so that it is the same whichever choice asked
    /// for it.
    pub hidden: Vec<crate::ObjectRef>,
    /// Meshes whose paths between mods the user chose to repair (ADR
    /// 0093). Each is checked again when the plugin is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub between: Vec<crate::paths_between::PathFixChoice>,
    /// Edits of the paths the user made by hand (ADR 0098), in the order
    /// they were made. Each is checked again when the plugin is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<crate::path_edits::PathEdit>,
    /// Paths to build where a mod placed objects without any (ADR 0118),
    /// an experimental repair the user chose place by place. Each is
    /// built again when the plugin is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub builds: Vec<crate::path_build::PathBuild>,
    /// What the user chose for whole places in "Mallet your world": buried
    /// triangles dissolved, an earlier mod's paths grafted back. Each is
    /// checked again, against its fingerprint, when the plugin is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub world: Vec<crate::paths_world::WorldChoice>,
}

/// The meshes to repair in one place.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RepairPlace {
    /// The worldspace, or the interior cell by its editor ID.
    pub place: String,
    /// Outside, a point near the objects, in whole game units; inside,
    /// `None`.
    pub centre: Option<[i32; 2]>,
    /// The meshes chosen for repair there, as in [`RepairedPaths::navmesh`].
    pub navmeshes: Vec<String>,
    /// Whether every mesh there whose path the game uses runs over a hidden
    /// object is repaired, not only those chosen: a patch repairs the paths
    /// over what it hides by itself (ADR 0070).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every: bool,
    /// Door triangles there that are to name another door: those that
    /// named a door the patch hides because stacked doors were merged into
    /// the kept one (ADR 0067, ADR 0088). They are written into the plugin
    /// of paths with the repairs, in the same copies of the meshes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<DoorRelink>,
}

impl PathRepairs {
    /// Whether anything is to be written into the plugin of paths.
    pub fn wanted(&self) -> bool {
        !self.between.is_empty()
            || !self.edits.is_empty()
            || !self.builds.is_empty()
            || !self.world.is_empty()
            || self.places.iter().any(RepairPlace::wanted)
    }
}

impl RepairPlace {
    /// Whether anything is to be repaired or re-attached there.
    pub fn wanted(&self) -> bool {
        self.every || !self.navmeshes.is_empty() || !self.doors.is_empty()
    }

    /// What is refused when the place cannot be read: each mesh chosen
    /// there, and the place itself where every mesh was to be repaired or
    /// none is named, each as [`PathRefusal::NotRead`].
    pub fn not_read(&self) -> Vec<RefusedPath> {
        let mut names: Vec<&String> = self.navmeshes.iter().collect();
        if self.every || names.is_empty() {
            names.push(&self.place);
        }
        names
            .into_iter()
            .map(|name| RefusedPath {
                navmesh: name.clone(),
                reason: PathRefusal::NotRead,
            })
            .collect()
    }
}

/// A door triangle of a navigation mesh that is to name another door: a
/// path of the characters re-attached from a hidden door to the door kept
/// in its place (ADR 0088).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DoorRelink {
    /// The navigation mesh, by the plugin that first defined it.
    pub navmesh: crate::ObjectRef,
    /// The triangle, by its number in the mesh.
    pub triangle: u32,
    /// The door it names now: the one the patch hides.
    pub from: crate::ObjectRef,
    /// The door it is to name: the one that stays.
    pub to: crate::ObjectRef,
}

/// A mesh that was chosen for repair but is not repaired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RefusedPath {
    /// The mesh, as in [`RepairedPaths::navmesh`]; where a whole place is
    /// refused and no mesh of it is known, the place.
    pub navmesh: String,
    /// Why.
    pub reason: PathRefusal,
}

/// Why a mesh is not repaired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathRefusal {
    /// Nothing over hidden objects runs on it any more, or it was not
    /// found where the repair was asked for.
    NothingToRepair,
    /// The place it lies in could not be read, so nothing is known about
    /// the paths there: neither that they need a repair nor that they do
    /// not.
    NotRead,
    /// Its cell or worldspace has a field Mod Mallet does not know how to
    /// copy.
    UnknownField {
        /// The record type and the field, such as `CELL XCWT`.
        field: String,
    },
    /// Its cell or worldspace was not found, or names a plugin the patch
    /// cannot name.
    NotFound,
    /// The game is not one whose plugins Mod Mallet can write.
    UnsupportedGame,
    /// A repair between mods (ADR 0093) that the check refuses now.
    Between {
        /// Why.
        reason: crate::paths_between::PathFixRefusal,
    },
    /// Paths to build (ADR 0118) that cannot be built now.
    Build {
        /// Why.
        reason: crate::path_build::PathBuildRefusal,
    },
}

/// The navigation meshes the user chose to repair, from the window's patch
/// choices: the keys with [`REPAIR_CHOICE_PREFIX`] that have a value.
pub fn repair_choices<'a>(
    choices: impl IntoIterator<Item = (&'a String, &'a Option<String>)>,
) -> std::collections::BTreeSet<String> {
    choices
        .into_iter()
        .filter(|(_, value)| value.is_some())
        .filter_map(|(key, _)| key.strip_prefix(REPAIR_CHOICE_PREFIX))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_place_that_cannot_be_read_refuses_its_meshes_and_itself() {
        let mut place = RepairPlace {
            place: "MadeUpWorld".to_owned(),
            centre: Some([0, 0]),
            navmeshes: vec!["made.esp:000800".to_owned()],
            every: false,
            doors: Vec::new(),
        };
        let names = |place: &RepairPlace| -> Vec<String> {
            place
                .not_read()
                .into_iter()
                .map(|refused| {
                    assert_eq!(refused.reason, PathRefusal::NotRead);
                    refused.navmesh
                })
                .collect()
        };
        assert_eq!(names(&place), vec!["made.esp:000800".to_owned()]);
        // Every mesh there: the place is named too, no mesh being known.
        place.every = true;
        assert_eq!(
            names(&place),
            vec!["made.esp:000800".to_owned(), "MadeUpWorld".to_owned()]
        );
        // Only doors to re-attach.
        place.every = false;
        place.navmeshes.clear();
        assert_eq!(names(&place), vec!["MadeUpWorld".to_owned()]);
    }

    #[test]
    fn only_repair_choices_with_a_value_count() {
        let choices = BTreeMap::from([
            (
                "repair:skyrim.esm:102F4F".to_owned(),
                Some("repair".to_owned()),
            ),
            ("repair:skyrim.esm:1046FA".to_owned(), None),
            ("spot:abc".to_owned(), Some("A.esp".to_owned())),
        ]);
        assert_eq!(
            repair_choices(&choices).into_iter().collect::<Vec<_>>(),
            vec!["skyrim.esm:102F4F".to_owned()]
        );
    }
}

/// What repairing the paths over objects about to be hidden does: the
/// triangles of the paths taken out, and those laid on the ground below
/// instead.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WalkwayRepair {
    /// The worldspace or interior cell asked about.
    pub place: String,
    /// Each navigation mesh the repair changes.
    pub navmeshes: Vec<RepairedPaths>,
    /// How many areas of new paths are laid where the objects stood, each
    /// joined to the paths around.
    pub areas_laid: u32,
    /// How many of the objects that carried paths get none below them:
    /// characters go around them.
    pub bare_objects: u32,
    /// The doors characters could no longer step through, by plugin and
    /// number.
    pub lost_doors: Vec<String>,
}

/// One navigation mesh as the repair changes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RepairedPaths {
    /// The mesh, by the plugin that first defined it and its number there,
    /// such as `skyrim.esm:102F4F`.
    pub navmesh: String,
    /// The plugin of the version the game uses, which the repair copies.
    pub plugin: String,
    /// Where it lies, for people.
    pub cell: Option<String>,
    /// The triangles taken out, three corners each, in whole game units,
    /// in the coordinates of the worldspace or the cell.
    pub removed: Vec<[[i32; 3]; 3]>,
    /// The new triangles, likewise.
    pub added: Vec<[[i32; 3]; 3]>,
    /// The triangles carried along with moved objects, where they now
    /// stand (ADR 0096), likewise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<[[i32; 3]; 3]>,
    /// How many of the new triangles lie under water.
    pub water: u32,
    /// Whether the repaired record could be built from the plugin's own
    /// version; if not, the mesh cannot be repaired.
    pub writable: bool,
}
