//! "Mallet your world", the first milestone: who placed the things characters
//! walk to in one place, whose paths serve them, which mod overrode the
//! mesh and what that override is for, and the repairs of one place chosen
//! by the user (dissolve what lies buried, graft an earlier mod's paths
//! back into an override made for no reason).
//!
//! Nothing here reads or writes anything; the analyses fill
//! [`PlaceProvenance`] and the engine checks and writes a [`WorldChoice`].

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;
use crate::path_build::RelayProposal;
use crate::paths_between::PathLocation;
use crate::reach::DestinationKind;

/// The prefix of the patch choices about a place: `pathworld:<place key>`
/// (see [`place_key`]) holds the JSON of a [`WorldChoice`].
pub const PATHWORLD_PREFIX: &str = "pathworld:";

/// The version of the detection of buried triangles, of slits over roads and
/// of the provenance rules. A choice stores the fingerprint of the place made
/// with it, so a change of the rules makes every stored choice old.
pub const WORLD_VERSION: u32 = 4;

/// The key of a place for choices and caches: the worldspace and the cell
/// outside (`tamriel|42,-23`), `cell:` and the internal name inside. Lower
/// case, never a form ID or a load position.
pub fn place_key(location: &PathLocation) -> String {
    match location {
        PathLocation::Exterior { world, x, y } => format!("{}|{x},{y}", world.to_lowercase()),
        PathLocation::Interior { cell } => format!("cell:{}", cell.to_lowercase()),
    }
}

/// What the user chose to have done in one place, as the patch carries it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldChoice {
    /// The cell.
    pub location: PathLocation,
    /// The fingerprint of the place when the choice was made (see the
    /// engine's `path_world` module): the repair is refused when the plugin
    /// is written if the place reads otherwise by then.
    pub fingerprint: String,
    /// The steps, in the order they are made.
    pub steps: Vec<WorldStep>,
}

impl WorldChoice {
    /// The key the choice is kept under in the patch.
    pub fn key(&self) -> String {
        format!("{PATHWORLD_PREFIX}{}", place_key(&self.location))
    }
}

/// One thing done in a place.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum WorldStep {
    /// The triangles that lie buried under the land are cut out of the
    /// paths of every mesh of the cell that has some. They keep their
    /// numbers; nothing leads onto them or away from them.
    Dissolve,
    /// The narrow slits in the paths over roads are closed: two edges of one
    /// mesh that face each other across at most 160 units, over a road, where
    /// the ground between is walkable.
    Slits {
        /// How many slits the check found to close; the write refuses the
        /// place as changed where it finds another number then.
        closed: u32,
    },
    /// The paths of an earlier mod are grafted back into the mesh a later
    /// mod overrode for no reason, with the obstacle check of the
    /// provenance.
    Graft {
        /// The mesh, as in [`crate::paths_between::PathConflict::navmesh`].
        navmesh: String,
        /// The plugin whose paths are grafted.
        loser: String,
    },
    /// Paths are laid anew over a box (west, south, east, north, in game
    /// units): where cutting what lies buried leaves ground bare that
    /// characters can walk on, the paths of the region are made again from the
    /// world above ([`crate::path_build::PathRelay`]). Made together with the
    /// cut, as the thorough style of the module does; the patch writes the
    /// region as a repair of its own kind, read back and proved as every
    /// region laid anew is.
    Relay {
        /// The box of the region.
        within: [i32; 4],
    },
}

/// What an override of a mesh is for (concept 3 and 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum OverrideClass {
    /// It changes little or nothing and its version serves nothing of its
    /// own: made as a precaution, as when a mod saves the game's mesh
    /// again.
    Preventive,
    /// It lays paths its own version alone serves, or places things only
    /// its version reaches.
    OwnPaths,
    /// Both the override and the version it overrode serve something of
    /// their own.
    Mixed,
}

/// One place characters walk to and who had a hand in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServedPlace {
    /// The reference, by the plugin that first placed it.
    pub object: ObjectRef,
    /// What kind of place it is.
    pub kind: DestinationKind,
    /// Its name, where known.
    pub name: Option<String>,
    /// The plugin that placed it first, in lower case.
    pub placed_by: String,
    /// The plugin whose version of it the game uses.
    pub moved_by: String,
    /// Where it stands, in whole game units.
    pub position: [i32; 3],
}

/// What an override changed against the version it was made from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverrideChange {
    /// Triangles the override has that its base does not.
    pub added: u32,
    /// Triangles its base has that it does not.
    pub removed: u32,
    /// Triangles it leads nowhere from that its base led on from.
    pub cut: u32,
    /// How many triangles its base has.
    pub base_triangles: u32,
    /// Doors its version connects that its base's does not.
    pub doors: u32,
    /// Things the overriding plugin placed within 512 units of what it
    /// changed.
    pub objects_near: u32,
    /// Whether its changes are no more than a version of the game itself
    /// differs from its base by, or few.
    pub few: bool,
}

/// One earlier mod's paths and what only they serve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoserServes {
    /// The plugin.
    pub plugin: String,
    /// What only its version of the mesh serves (`S_X`).
    pub serves: Vec<ServedPlace>,
}

/// The provenance of one mesh with an override.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathProvenance {
    /// The mesh, as in [`crate::paths_between::PathConflict::navmesh`].
    pub navmesh: String,
    /// The plugin whose version the game uses (`Y`).
    pub winner: String,
    /// The version the winner was made from (`B`), if found.
    pub base: Option<String>,
    /// What the override is for; `None` where there is no mod before the
    /// winner that it was made without.
    pub class: Option<OverrideClass>,
    /// What it changed.
    pub change: OverrideChange,
    /// What only the winner's version serves (`S_Y`).
    pub winner_serves: Vec<ServedPlace>,
    /// Each earlier mod the winner was made without, and what only its
    /// version serves.
    pub losers: Vec<LoserServes>,
}

/// The provenance of two plugins' meshes laid over each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StackProvenance {
    /// One plugin that laid the paths, as in [`crate::paths_between::PathStack`].
    pub first: String,
    /// The other.
    pub second: String,
    /// Whether the second is one of the game's own plugins.
    pub game: bool,
    /// What only the first's meshes serve: characters reach it with them
    /// and not without them.
    pub first_serves: Vec<ServedPlace>,
    /// What only the second's meshes serve.
    pub second_serves: Vec<ServedPlace>,
    /// How many places near the stack characters reach with either
    /// plugin's meshes alone: nothing depends on one of the two there.
    pub redundant: u32,
}

/// How many of the things characters walk to in a place a plugin placed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlacerCount {
    /// The plugin that placed them first, in lower case.
    pub plugin: String,
    /// How many.
    pub count: u32,
}

/// Which of the two ways two plugins' paths meet a place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceCase {
    /// A later mod overrode a mesh an earlier mod changed.
    BetweenMods,
    /// Two plugins laid meshes of their own over each other.
    Stacked,
    /// Both.
    Both,
    /// Neither: nothing is contested and nothing lies over anything.
    Neither,
}

/// What `world_provenance` finds in one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlaceProvenance {
    /// The cell.
    pub location: PathLocation,
    /// Who placed what characters walk to there (cell and its eight
    /// neighbours), most first.
    pub placed: Vec<PlacerCount>,
    /// Each mesh of the cell with more than one version.
    pub meshes: Vec<PathProvenance>,
    /// Each pair of plugins whose meshes lie over each other here.
    pub stacks: Vec<StackProvenance>,
    /// Which case the place is.
    pub case: PlaceCase,
}

/// Why a triangle is left alone (concept v2, rules 2 and 4): something hangs
/// on it that a cut would break.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ProtectedReason {
    /// Characters step through a door on it.
    Door,
    /// An edge leads to a neighbouring mesh, or one leads here.
    Link,
    /// It lies right next to a door.
    NearDoor,
    /// It lies within reach of a place characters walk to: a door, a bed,
    /// an idle or map marker.
    Place,
    /// It lies within reach of a placed activator or trigger box.
    Activator,
    /// It lies within reach of where a placed character starts.
    NpcStart,
    /// It lies within reach of a spawn, X or heading marker.
    Marker,
    /// It is a net on the sea floor under the water: for swimming.
    Swim,
    /// It lies not far under dry ground characters can walk on that has no
    /// other paths: characters are led over that ground by it, and a cut
    /// would leave the ground without paths (the thorough style lays it
    /// anew).
    GroundAbove,
}

/// How many triangles are left alone for one reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProtectedCount {
    /// Why.
    pub reason: ProtectedReason,
    /// How many triangles.
    pub triangles: u32,
}

/// What the triangles under the land of one mesh come to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuriedCount {
    /// The mesh, as in [`crate::paths_between::PathConflict::navmesh`].
    pub navmesh: String,
    /// How many triangles it has.
    pub triangles: u32,
    /// How many lie more than 64 units under the land.
    pub buried: u32,
    /// Of those, how many are left alone because an object carries them.
    pub carried: u32,
    /// Of those, how many are left alone because doors, places characters
    /// walk to or other meshes hang on them.
    pub protected: u32,
    /// The same triangles by why each is left alone, strongest reason first:
    /// a refused cut is told with its reason, never dropped silently.
    #[serde(default)]
    pub protected_by: Vec<ProtectedCount>,
    /// How many are left alone because the paths would then lose a place.
    pub needed: u32,
    /// How many are left alone because it could not be proved that the paths
    /// lose no place: the mesh was not among the paths the proof was made
    /// on. Not judged, and not the same as needed.
    #[serde(default)]
    pub unproved: u32,
    /// How many are dissolved.
    pub dissolved: u32,
    /// How many lie under the land and were not judged: what stands near
    /// them could not all be read, so nothing of them is cut for a guess.
    #[serde(default)]
    pub uncertain: u32,
    /// The triangles dissolved, by their corners, to draw (at most a few
    /// hundred).
    #[serde(default)]
    pub cut: Vec<[[i32; 3]; 3]>,
    /// How many triangles hang in the air with nothing holding them. They are
    /// cut, or left alone, as the buried ones are, and count in
    /// [`Self::protected`], [`Self::needed`] and [`Self::dissolved`] but not in
    /// [`Self::buried`].
    #[serde(default)]
    pub floating: u32,
}

/// The graft of an earlier mod's paths into a mesh a later mod overrode
/// for no reason, as far as it is checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldGraft {
    /// The mesh, as in [`crate::paths_between::PathConflict::navmesh`].
    pub navmesh: String,
    /// What the override is for: only a preventive one is checked for a
    /// graft; any other is told as refused (the later mod really changes the
    /// paths there).
    pub class: OverrideClass,
    /// What the check says: a graft with the plugin it grafts and what it
    /// restores, or why none is made.
    pub fix: crate::paths_between::PathFix,
    /// The triangles of the winner's version the graft takes out, to draw.
    #[serde(default)]
    pub removed: Vec<[[i32; 3]; 3]>,
    /// The triangles of the earlier mod's paths the graft brings back, to
    /// draw.
    #[serde(default)]
    pub added: Vec<[[i32; 3]; 3]>,
}

/// What the holes in the paths over the roads of one place come to: the slits
/// that are closed, and the holes over roads that are left alone, by why.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlitCount {
    /// How many slits (at most 160 units wide) are closed.
    pub closed: u32,
    /// How many holes over roads are left because they are wider than a
    /// slit.
    pub left_wide: u32,
    /// How many are left because they lie over water.
    pub left_water: u32,
    /// How many are left because a door is there.
    pub left_door: u32,
    /// How many are left because a place characters walk to or start from
    /// lies near.
    pub left_anchor: u32,
    /// How many are left because something solid stands there, the floor is
    /// steep or far from the land, or other paths lie over it.
    pub left_blocked: u32,
    /// How many open edges of the paths over roads were not looked at at
    /// all, because one mesh has more of them than are looked at or the
    /// edge is too long: a hole at one of them is neither closed nor in the
    /// counts above.
    #[serde(default)]
    pub unseen_edges: u32,
    /// The triangles that close the slits, to draw (at most a few hundred).
    #[serde(default)]
    pub laid: Vec<[[i32; 3]; 3]>,
    /// The middle of each hole over a road that is left alone, to mark where
    /// (at most a few hundred).
    #[serde(default)]
    pub left_at: Vec<[i32; 3]>,
}

impl SlitCount {
    /// How many holes over roads are left alone, for whatever reason.
    #[must_use]
    pub fn left(&self) -> u32 {
        self.left_wide
            .saturating_add(self.left_water)
            .saturating_add(self.left_door)
            .saturating_add(self.left_anchor)
            .saturating_add(self.left_blocked)
    }
}

/// What one place offers in "Mallet your world": who placed what and whose
/// paths serve it, the triangles that lie buried, the graft that is safe,
/// and the choice that makes both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldCheck {
    /// The cell.
    pub location: PathLocation,
    /// The fingerprint of the place as it was read.
    pub fingerprint: String,
    /// Who placed what, and whose paths serve it.
    pub provenance: PlaceProvenance,
    /// The buried triangles of each mesh of the cell.
    pub buried: Vec<BuriedCount>,
    /// The grafts of the preventive overrides.
    pub grafts: Vec<WorldGraft>,
    /// The slits in the paths over roads, closed or left.
    #[serde(default)]
    pub slits: SlitCount,
    /// What laying the bare ground of the cut anew would do (the thorough
    /// style only): the box, the paths taken out and laid, the places lost,
    /// the tier. `None` where the style is minimal or nothing would be laid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayProposal>,
    /// What choosing the place does, `None` where nothing is to be done.
    pub choice: Option<WorldChoice>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_key_has_no_form_id_and_no_case() {
        let outside = PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 42,
            y: -23,
        };
        assert_eq!(place_key(&outside), "tamriel|42,-23");
        let inside = PathLocation::Interior {
            cell: "RiftenStables".to_owned(),
        };
        assert_eq!(place_key(&inside), "cell:riftenstables");
        let choice = WorldChoice {
            location: outside,
            fingerprint: "0".to_owned(),
            steps: vec![WorldStep::Dissolve],
        };
        assert_eq!(choice.key(), "pathworld:tamriel|42,-23");
    }

    #[test]
    fn a_choice_round_trips_through_json() {
        let choice = WorldChoice {
            location: PathLocation::Interior {
                cell: "Hall".to_owned(),
            },
            fingerprint: "ab".to_owned(),
            steps: vec![
                WorldStep::Dissolve,
                WorldStep::Slits { closed: 3 },
                WorldStep::Graft {
                    navmesh: "skyrim.esm:0F33C4".to_owned(),
                    loser: "X.esp".to_owned(),
                },
            ],
        };
        let json = serde_json::to_string(&choice).unwrap_or_default();
        let back: Result<WorldChoice, _> = serde_json::from_str(&json);
        assert_eq!(back.ok(), Some(choice));
    }
}
