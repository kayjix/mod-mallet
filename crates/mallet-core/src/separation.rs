//! Moving groups of objects that stand inside each other apart.
//!
//! Where two mods build into each other, hiding one side is not the only
//! way out: the smaller side, with what stands on it and in it, can be set
//! down a little further away. The engine groups what belongs together,
//! looks for free places around the original one and answers with a few
//! variants, each as moves the plugin of moves can carry (ADR 0060).
//! Nothing here is written; accepting a variant records ordinary moves.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;
use crate::moves::MovedPaths;

/// What the engine proposes for two sides that stand in each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeparationProposals {
    /// The worldspace the objects stand in.
    pub place: String,
    /// The two sides' groups, in the order the sides were asked about:
    /// what each takes along.
    pub groups: Vec<SeparatedGroup>,
    /// Which of the groups the variants move, by its number in
    /// [`Self::groups`]; none where nothing could be proposed.
    pub moving: Option<u32>,
    /// Why there is no variant, where there is none.
    pub none: Option<NoProposal>,
    /// The variants, the best first.
    pub variants: Vec<SeparationVariant>,
    /// How the places tried fared: why there are few variants or none.
    pub tried: PlacesTried,
}

/// How many places were tried for the moving group, and what stopped the
/// rest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlacesTried {
    /// How many places were looked at.
    pub total: u32,
    /// Not on ground that suits the group: a boat needs water of the same
    /// height, a house dry land that is not too steep.
    pub ground: u32,
    /// Standing in other objects, by their boxes or by their models.
    pub objects: u32,
    /// Standing in front of a door or over a pier or a road.
    pub ways: u32,
}

/// What one side takes along: the parts of the collision and what is held
/// up only by them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeparatedGroup {
    /// The mod's plugin the group counts as, in lower case.
    pub plugin: String,
    /// Every object of the group, the parts of the collision first.
    pub objects: Vec<ObjectRef>,
    /// What the group stands on.
    pub ground: GroundKind,
    /// How many objects of others it touches: the more it is tied into
    /// its surroundings, the less it is the one to move.
    pub touching: u32,
    /// How many of its objects the game relies on (persistent or part of
    /// the distant view): a group with such an object stays.
    pub anchored: u32,
    /// How wide it is along its longer side seen from above, in game units.
    pub extent: u32,
}

/// What a group stands on, and so where it can be set down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum GroundKind {
    /// It floats: the land under it lies below the water's surface.
    Water,
    /// It stands on land.
    Land,
    /// The land or the water under it is not known: it only slides.
    Unknown,
}

/// Why no variant could be proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum NoProposal {
    /// The objects are inside a closed space: only the outside is searched.
    Interior,
    /// The setup could not be read here.
    NotRead,
    /// None of the objects asked about stands where it was said to.
    NothingFound,
    /// Both groups hold an object the game relies on.
    Anchored,
    /// No free place was found around the group.
    NoFreePlace,
}

/// Which way a variant sets the group down, in words the window names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum VariantKind {
    /// The best place overall, usually the nearest.
    Nearest,
    /// To the left of the line from the other group to this one.
    Left,
    /// To the right of that line.
    Right,
    /// Turned by at least a quarter of a right angle.
    Turned,
}

/// A thing to mind about a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum VariantNote {
    /// The group goes over the border of its cell.
    CrossesCell,
    /// The land under the new place is not level with where it stood, so a
    /// part of the group may float or sink a little.
    UnevenGround,
    /// The land or the water there is not known: the height is kept.
    GroundNotKnown,
    /// The group ends up near a door or a way it did not stand near before.
    NearWay,
    /// Some of the paths characters walk on are cut or lead nowhere after
    /// the move (see [`SeparationVariant::paths`]).
    PathsCut,
}

/// One way to set the group down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SeparationVariant {
    /// Which way it goes.
    pub kind: VariantKind,
    /// How good it is, 0 to 100.
    pub score: u32,
    /// How far the group's middle goes, in game units.
    pub distance: u32,
    /// How far the group turns about the upright axis, in degrees,
    /// clockwise seen from above.
    pub turn: i32,
    /// What to mind.
    pub notes: Vec<VariantNote>,
    /// Where each object of the group goes: one move per object.
    pub moves: Vec<ProposedMove>,
    /// What the move does to the paths characters walk on, where it was
    /// asked (ADR 0096); the window asks again for the one it shows.
    pub paths: Option<MovedPaths>,
}

/// One object of a group moved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProposedMove {
    /// The object.
    pub object: ObjectRef,
    /// Where it stands now, in whole game units.
    pub from: [i32; 3],
    /// How far it goes east, north and up.
    pub offset: [i32; 3],
    /// How far it turns about the upright axis through its own origin, in
    /// whole degrees, as for [`crate::moves::ObjectMove::turn`].
    pub turn: i32,
    /// How the game turns it about the upright axis now, in degrees.
    pub heading_from: i32,
    /// How it is turned after the move, in degrees.
    pub heading_to: i32,
}
