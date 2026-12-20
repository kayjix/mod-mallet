//! Paths that two mods break for each other, and their repair (ADR 0093).
//!
//! A navigation mesh is replaced whole by every plugin that changes it, so
//! the last version wins. The scan lists the meshes where the winner was
//! made without an earlier mod's version ([`PathConflict`]); the window
//! asks the engine, one mesh at a time, whether that can be repaired
//! safely ([`PathFixCheck`]), and the user decides. A repair the user
//! chose travels in the patch as a [`PathFixChoice`] and is checked again
//! when the plugin of paths is written.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;
use crate::reach::ReachChange;

/// The prefix of the patch choices about a mesh between mods: the choice
/// `pathfix:<navmesh>`, with the mesh as in [`PathConflict::navmesh`],
/// holds [`PATHFIX_LEAVE`] or the JSON of a [`PathFixChoice`].
pub const PATHFIX_PREFIX: &str = "pathfix:";

/// The value of a `pathfix:` choice that leaves the mesh as the game has
/// it.
pub const PATHFIX_LEAVE: &str = "leave";

/// A navigation mesh whose version the game uses was made without an
/// earlier mod's version of it: what the findings `navmeshes.door-cut-off`
/// and `navmeshes.changes-undone` are about, one mesh at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathConflict {
    /// The mesh, by the plugin that first defined it and its number there,
    /// such as `skyrim.esm:0F33C4`.
    pub navmesh: String,
    /// Where it lies, for people: the internal name of its cell inside, or
    /// the worldspace and the cell's column and row outside.
    pub place: String,
    /// Where it lies, for reading it again.
    pub location: PathLocation,
    /// The plugin whose version the game uses.
    pub winner: String,
    /// The earlier plugins whose versions it undoes, in load order.
    pub losers: Vec<String>,
    /// How many doors that mods add a loser's version connects and no
    /// mesh the game uses does.
    pub doors_cut_off: u32,
    /// The finding about the winner and the loser it belongs to: the loser
    /// whose places are lost, else the first.
    pub finding: String,
    /// Every finding the mesh belongs to, [`Self::finding`] first: where
    /// something is lost, the one about the winner and each loser that
    /// loses something here; elsewhere, about the winner and each loser. A
    /// task about any of them opens this place, and the place is set aside
    /// once all of them are.
    #[serde(default)]
    pub findings: Vec<String>,
    /// What it does to the game (ADR 0097).
    #[serde(default)]
    pub state: PathState,
    /// Whether the check of ADR 0093 offers a repair, before the window
    /// asks whether its record can be written.
    #[serde(default)]
    pub repairable: bool,
}

/// A place where two plugins laid paths over each other: triangles of two
/// different meshes lie on the same floor, one over the other, without a
/// link between them. The game takes one of them at each spot, so
/// characters there may walk oddly, get stuck or take detours. What the
/// finding `navmeshes.paths-stacked` is about, one place and pair at a
/// time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathStack {
    /// Where it lies, for people, as in [`PathConflict::place`].
    pub place: String,
    /// Where it lies, for reading it again.
    pub location: PathLocation,
    /// One plugin that laid the paths, a mod; of two mods the first by
    /// name, so that the pair does not depend on the load order.
    pub first: String,
    /// The other plugin: a mod, or one of the game's own plugins.
    pub second: String,
    /// Whether [`Self::second`] is one of the game's own plugins: a mod
    /// laid paths over the game's.
    pub game: bool,
    /// The meshes whose triangles lie over each other, as in
    /// [`PathConflict::navmesh`], sorted.
    pub navmeshes: Vec<String>,
    /// How much ground the two cover twice, in square metres, rounded up.
    pub square_metres: u32,
    /// The triangles of [`Self::first`] that lie over the other's, by
    /// their corners, to draw (at most a few hundred).
    pub first_triangles: Vec<[[i32; 3]; 3]>,
    /// The triangles of [`Self::second`] that lie under or over them.
    pub second_triangles: Vec<[[i32; 3]; 3]>,
    /// The finding about the pair it belongs to.
    pub finding: String,
}

/// What a mesh between mods does to the game (ADR 0097): most of them
/// still work, only where characters demonstrably lose something does it
/// need attention.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathState {
    /// Characters no longer reach or use places they did with a loser's
    /// version.
    Broken {
        /// The loser whose places are lost.
        loser: String,
        /// What is lost, the doors first.
        lost: Vec<LostPlace>,
    },
    /// The paths differ, but characters reach everything they reached with
    /// the losers' versions.
    Works,
    /// The version the game uses is Mod Mallet's plugin of paths, made with
    /// the losers' versions: a repair in the game.
    Repaired {
        /// The plugin of paths.
        plugin: String,
        /// Whether the scan read the repair back with the paths around it
        /// and compared it with the losers' versions, as a winner's is.
        #[serde(default)]
        checked: bool,
        /// What characters still do not reach with the repair that a
        /// loser's version leads them to; empty where the repair is
        /// proven.
        #[serde(default)]
        lost: Vec<LostPlace>,
    },
    /// The paths around were not read, so nothing is known.
    #[default]
    Unchecked,
}

/// A place characters walk to that a loser's version leads to and the
/// version the game uses does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LostPlace {
    /// How it is lost.
    pub how: LostHow,
    /// The place.
    pub destination: crate::reach::Destination,
}

/// How a place is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LostHow {
    /// A door no path leads through any more: characters do not use it.
    DoorUnused,
    /// No way leads there any more.
    CutOff,
    /// What characters stood on to use it is gone.
    Gone,
}

/// Where a mesh lies.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathLocation {
    /// In a cell of a worldspace.
    Exterior {
        /// The worldspace's internal name.
        world: String,
        /// The cell's column.
        x: i32,
        /// The cell's row.
        y: i32,
    },
    /// In an interior cell.
    Interior {
        /// The cell's internal name.
        cell: String,
    },
}

impl PathLocation {
    /// The place as the engine's commands take it: the worldspace or the
    /// interior cell, and outside the middle of the cell, in game units.
    pub fn place_and_centre(&self) -> (&str, Option<[i32; 2]>) {
        match self {
            Self::Exterior { world, x, y } => (
                world,
                Some([
                    x.saturating_mul(CELL).saturating_add(CELL / 2),
                    y.saturating_mul(CELL).saturating_add(CELL / 2),
                ]),
            ),
            Self::Interior { cell } => (cell, None),
        }
    }

    /// Reads a place as the scan names it for people
    /// ([`crate::facts::navmeshes::NavmeshChange::place`]): `World x,y`
    /// outside, an internal name inside. Internal names have no spaces.
    pub fn parse(place: &str) -> Option<Self> {
        match place.rsplit_once(' ') {
            Some((world, grid)) => {
                let (x, y) = grid.split_once(',')?;
                Some(Self::Exterior {
                    world: world.to_owned(),
                    x: x.parse().ok()?,
                    y: y.parse().ok()?,
                })
            }
            None if !place.is_empty() => Some(Self::Interior {
                cell: place.to_owned(),
            }),
            None => None,
        }
    }
}

/// Game units per cell side.
const CELL: i32 = 4096;

/// The repair the user chose for one mesh, as the patch carries it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathFixChoice {
    /// The mesh, as in [`PathConflict::navmesh`].
    pub navmesh: String,
    /// Where it lies.
    pub location: PathLocation,
    /// The plugin whose paths are brought back. The repair is refused when
    /// the plugin is written if the check then names another one.
    pub loser: String,
}

/// What repairing one mesh would do, or why it is not repaired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathFix {
    /// The loser's version is written as it is: the winner's version only
    /// carries the paths both were made from.
    TakeBack {
        /// The plugin whose version is brought back.
        loser: String,
        /// The doors the winner took out that stay out, by the plugin that
        /// placed them.
        #[serde(rename = "doorsKeptOut")]
        doors_kept_out: Vec<ObjectRef>,
    },
    /// The earlier mod's own paths, where the winner has none, are added to
    /// the winner's version and joined to it; the winner's paths stay as
    /// they are.
    Graft {
        /// The plugin whose paths are grafted.
        loser: String,
        /// How many triangles are added.
        triangles: u32,
        /// The doors whose paths come along.
        doors: Vec<ObjectRef>,
        /// How many neighbouring meshes change with it, for the links
        /// between them.
        neighbours: u32,
        /// How many of the earlier mod's triangles are left out: where the
        /// winner has paths of its own there, where objects now stand, or
        /// where they would join nothing.
        #[serde(rename = "leftOut")]
        left_out: u32,
        /// How many of the lost places characters reach again.
        restored: u32,
    },
    /// Door entries of the losers are added to the triangles of the
    /// winner's version that have the same corners, or to the triangle, of
    /// the winner's or a neighbouring mesh, that now lies where the loser's
    /// door triangle lay.
    Doors {
        /// The plugin of the first door re-attached.
        loser: String,
        /// The doors.
        doors: Vec<ObjectRef>,
        /// How many of them go onto the triangle that now lies there rather
        /// than one with the loser's corners: each is walked through after
        /// the repair, or it is left out.
        #[serde(default)]
        moved: u32,
    },
    /// Nothing is repaired.
    Refused {
        /// Why.
        reason: PathFixRefusal,
    },
}

/// Why a mesh between mods is not repaired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathFixRefusal {
    /// The game is not one whose plugins Mod Mallet writes.
    UnsupportedGame,
    /// The mesh or its versions could not be read.
    NotRead,
    /// The winner's version already has what the losers changed.
    NothingLost,
    /// Several plugins changed it without each other's version.
    Independent {
        /// Those plugins.
        losers: Vec<String>,
    },
    /// No version was found that both the winner and the loser were made
    /// from.
    NoBase,
    /// The winner changed the paths there itself: both changes would
    /// have to be joined.
    WinnerChanged,
    /// In "Mallet your world": the later mod's version really changes the
    /// paths, so putting the earlier mod's back would undo what it built.
    OverrideChangesPaths,
    /// Taking the loser's version back would break links to neighbouring
    /// meshes that work today.
    LinksWouldBreak {
        /// How many.
        count: u32,
    },
    /// Mod Mallet's own repair over hidden objects changes the same mesh
    /// in this patch; that repair is kept.
    RepairedOverHidden,
    /// Its cell or worldspace cannot be copied into a plugin.
    NotCopied,
    /// Both mods laid the paths of the same place, each its own way: the
    /// earlier mod's own paths lie over the winner's.
    SamePlace,
    /// The earlier mod's own paths lie where objects other mods placed now
    /// stand.
    Blocked,
    /// What stands around the earlier mod's own paths could not be read in
    /// full (unreadable, too many objects or too wide a stretch): whether
    /// they would run through something is not known.
    ObjectsNotRead,
    /// The earlier mod's own paths would not meet the winner's anywhere.
    NotJoined,
    /// The mesh would have more triangles than it can number.
    TooLarge,
    /// With the earlier mod's paths grafted in, characters would still not
    /// reach anything that is lost.
    RestoresNothing,
    /// The graft would cost characters places they reach today.
    WouldLose {
        /// How many.
        count: u32,
    },
    /// Another repair of this patch changes a neighbouring mesh the graft
    /// has to change too; that repair is kept.
    NeighbourTaken,
    /// The repair was chosen for another mod's version of the mesh than
    /// the one a new check finds: the setup changed since.
    SetupChanged,
}

/// What the window asks about one mesh between mods, and the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathFixCheck {
    /// The mesh, as in [`PathConflict::navmesh`].
    pub navmesh: String,
    /// The plugin whose version the game uses.
    pub winner: String,
    /// What a repair would do, or why there is none.
    pub fix: PathFix,
    /// Triangles of the winner's version that the repair takes away, three
    /// corners each, in whole game units, in the coordinates of the
    /// worldspace or the cell.
    pub removed: Vec<[[i32; 3]; 3]>,
    /// Triangles the repair brings back, likewise.
    pub added: Vec<[[i32; 3]; 3]>,
    /// The doors the loser's version connects that no mesh the game uses
    /// does now, with whether characters reach and use them after the
    /// repair.
    pub doors: Vec<DoorAfter>,
    /// Places characters walk to whose way the repair changes (ADR 0059).
    pub reach: Vec<ReachChange>,
    /// The lost places characters reach again with the repair, proved on
    /// the paths around; empty where there is no repair.
    #[serde(default)]
    pub restores: Vec<LostPlace>,
    /// The lost places that stay lost with the repair.
    #[serde(default)]
    pub still_lost: Vec<LostPlace>,
    /// The meshes the repair writes, as in [`PathConflict::navmesh`]: the
    /// mesh, then the neighbouring meshes it changes too. Two repairs that
    /// write one mesh cannot both go into a patch.
    #[serde(default)]
    pub writes: Vec<String>,
}

/// A door the losers' paths connected, before and after the repair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DoorAfter {
    /// The placed door.
    pub door: ObjectRef,
    /// Its name, where known.
    pub name: Option<String>,
    /// Whether characters reach it and step through it with the repair.
    pub through: bool,
    /// Whether the way there leads through swimming triangles, no dry way
    /// does and the game's own paths did not reach it: characters swim to it,
    /// which still counts as reached.
    pub swimming: bool,
}

/// Every broken place between mods checked in full, and the repairs that
/// can be made safely: what "Repair all safe" offers, on the page of paths
/// and in the automatic mode of Step by step.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SafePathRepairs {
    /// The full check of each broken place, as the page asks for one
    /// place, in the order of the places given.
    pub checks: Vec<PathFixCheck>,
    /// The repairs offered, in the order the plugin of paths takes the
    /// meshes they write.
    pub offers: Vec<PathRepairOffer>,
}

/// One repair of paths offered for a list to tick. The shape is open to
/// every kind of repair of paths: each entry says what kind it is, which
/// places it is for, how safe it is, what it restores, which meshes it
/// writes, and the patch choice that keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathRepairOffer {
    /// What kind of repair.
    pub kind: PathRepairKind,
    /// The places it is for, the first the one it is named after.
    pub places: Vec<PathRepairPlace>,
    /// Whether it can be ticked in advance.
    pub safety: PathRepairSafety,
    /// The lost places characters reach again with it.
    pub restores: Vec<LostPlace>,
    /// The lost places that stay lost with it.
    pub still_lost: Vec<LostPlace>,
    /// The meshes it writes, as in [`PathConflict::navmesh`]. Two offers
    /// that write one mesh cannot both be kept.
    pub writes: Vec<String>,
    /// The patch choice that keeps it.
    pub decision: PathRepairDecision,
}

/// What kind of repair of paths an offer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PathRepairKind {
    /// A loser's version written again as it made it ([`PathFix::TakeBack`]).
    TakeBack,
    /// A loser's own paths grafted into the winner's ([`PathFix::Graft`]).
    Graft,
    /// Doors re-attached ([`PathFix::Doors`]).
    Doors,
    /// Paths built, as an experiment, for things a mod placed without any
    /// (ADR 0118). Offered from the scan's places without a check ahead:
    /// always to be looked at first, never ticked in advance, and never kept
    /// by Step by step's automatic mode.
    Build,
}

/// A place an offer is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathRepairPlace {
    /// The mesh, as in [`PathConflict::navmesh`].
    pub navmesh: String,
    /// Where it lies, for people, as in [`PathConflict::place`].
    pub place: String,
    /// Where it lies, for reading it again.
    pub location: PathLocation,
}

/// How safe an offered repair is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathRepairSafety {
    /// Checked and proved: something lost is reached again and nothing
    /// reached today is lost. Ticked in advance.
    Safe,
    /// Safe on its own, but it writes a mesh that an earlier offer of the
    /// list writes too: only one of the two can go into a patch. Not
    /// ticked.
    SharesMesh {
        /// The mesh the earlier offer is named after.
        with: String,
    },
    /// Offered, but to be looked at before it is kept. Not ticked.
    LookFirst,
}

/// The patch choice that keeps an offered repair: a key and its value, as
/// every choice of a patch is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathRepairDecision {
    /// The choice's key, such as `pathfix:<navmesh>`.
    pub key: String,
    /// Its value, such as the JSON of a [`PathFixChoice`].
    pub value: String,
}

/// What reading one written repair between mods back showed: the plugin
/// of paths read as the game will read it, with every other plugin, and
/// the places a loser's version leads to compared before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathProof {
    /// The mesh, as in [`PathConflict::navmesh`].
    pub navmesh: String,
    /// Where it lies.
    pub location: PathLocation,
    /// The plugin whose paths are brought back.
    pub loser: String,
    /// Whether the plugin of paths carries the repair: refused repairs and
    /// those left out because they read back otherwise are not.
    pub written: bool,
    /// Whether every mesh it writes reads back as planned: the same
    /// corners, triangles, edges, links and doors.
    pub as_planned: bool,
    /// The lost places characters reach with the plugin of paths.
    pub restored: Vec<LostPlace>,
    /// The lost places they still do not reach.
    pub still_lost: Vec<LostPlace>,
    /// How many places characters reach without the plugin and would not
    /// with it.
    pub newly_lost: u32,
    /// Whether the places characters walk to could be compared at all.
    /// Where not (the plugin could not be read back with the setup, or no
    /// mod's version of the mesh was found to compare with), the three
    /// fields above say nothing, and the repair is not proven.
    #[serde(default = "checked")]
    pub reach_checked: bool,
}

/// What a proof written before the field existed says: it was checked.
fn checked() -> bool {
    true
}

impl PathProof {
    /// Whether the read-back proves the repair: written as planned, the
    /// places compared, something lost reached again, nothing reached
    /// today lost.
    pub fn proven(&self) -> bool {
        self.written
            && self.as_planned
            && self.reach_checked
            && !self.restored.is_empty()
            && self.newly_lost == 0
    }
}

/// A patch written into Mod Mallet's own folder, with what reading its
/// plugin of paths back showed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WrittenPatch {
    /// The archive.
    pub path: String,
    /// One per repair between mods the patch asks for.
    pub path_proofs: Vec<PathProof>,
    /// One per repair of another kind the patch carries: paths over hidden
    /// objects, paths built, edits by hand and paths carried along with
    /// moved objects.
    #[serde(default)]
    pub repair_proofs: Vec<crate::repair_proof::RepairProof>,
    /// Where it decides the same thing as another patch written before, in
    /// another way (the game applies both).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clashes: Vec<crate::patch_clash::PatchClash>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_of_the_scan_are_read_back() {
        assert_eq!(
            PathLocation::parse("Tamriel 6,-26"),
            Some(PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 6,
                y: -26
            })
        );
        assert_eq!(
            PathLocation::parse("RiftenRatway01"),
            Some(PathLocation::Interior {
                cell: "RiftenRatway01".to_owned()
            })
        );
        assert_eq!(PathLocation::parse(""), None);
        assert_eq!(PathLocation::parse("Tamriel x,1"), None);
        let location = PathLocation::parse("Tamriel -1,2").unwrap();
        let (place, centre) = location.place_and_centre();
        assert_eq!(place, "Tamriel");
        assert_eq!(centre, Some([-2048, 10240]));
    }

    proptest::proptest! {
        #[test]
        fn reading_a_place_never_panics(place in ".{0,40}") {
            if let Some(location) = PathLocation::parse(&place) {
                let _ = location.place_and_centre();
            }
        }
    }
}
