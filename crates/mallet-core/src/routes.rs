//! The ways characters walk between the places that matter in an area, for
//! the paths mode of the 3D views (ADR 0106): from door to door, from a
//! door to a bed, a seat or a place of work, and along chains of linked
//! markers a guard patrols. Each is found over the navigation meshes the
//! game uses, and once more as the current choices leave them, so that a
//! way that gets longer, breaks or is new shows.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;

/// The ways in the cells around a point of a worldspace, or in an interior
/// cell.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AreaRoutes {
    /// The worldspace or interior cell asked about.
    pub place: String,
    /// The places the ways join. Ways name them by their place in this
    /// list.
    pub stops: Vec<RouteStop>,
    /// The ways, those between doors first.
    pub routes: Vec<AreaRoute>,
    /// How many places in view were left out: past the most that are
    /// joined, the farthest from the point.
    pub left_out: u32,
    /// Whether the current choices change the paths here at all; without,
    /// every way is as it is.
    pub changed: bool,
    /// How many regions of paths to build could not be worked out here: the
    /// ways are drawn as if those were not built.
    #[serde(default)]
    pub builds_failed: u32,
}

/// A place a way starts or ends at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteStop {
    /// The placed object.
    pub object: ObjectRef,
    /// What characters do there.
    pub kind: StopKind,
    /// Its name: the one players see, else the internal name of what is
    /// placed.
    pub name: Option<String>,
    /// Where it stands, in whole game units.
    pub position: [i32; 3],
}

/// What a place is, for the ways to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum StopKind {
    /// A door.
    Door,
    /// A place of the world map.
    MapMarker,
    /// A bed or a bedroll.
    Sleep,
    /// A seat, or a place to lean.
    Sit,
    /// A place of work: a forge, a chopping block, a table to cook or mix
    /// potions at.
    Work,
    /// Any other place to stand or do something.
    Other,
    /// A marker linked into a chain that characters walk along.
    Marker,
}

/// What a way joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RouteKind {
    /// Two doors, or places of the world map: the main ways of the area.
    Between,
    /// A door with a place nearby: the way to a bed, a seat or work.
    ToPlace,
    /// Two markers linked one after the other, as a guard patrols.
    Patrol,
}

/// What the current choices do to a way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RouteState {
    /// It stays as it is.
    Same,
    /// It gets much longer.
    Longer,
    /// No way is left.
    Broken,
    /// It leads where none led before.
    New,
}

/// One way characters walk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AreaRoute {
    /// What it joins.
    pub kind: RouteKind,
    /// Where it starts, by its place in [`AreaRoutes::stops`].
    pub from: u32,
    /// Where it ends, by its place in [`AreaRoutes::stops`].
    pub to: u32,
    /// What the current choices do to it.
    pub state: RouteState,
    /// The way as the game has it now, in metres; for a new way, as the
    /// choices make it.
    pub metres: u32,
    /// The way as the choices make it, in metres, where it differs.
    pub after_metres: Option<u32>,
    /// The way as the game has it now, as lines on the ground in whole
    /// game units; empty for a new way. A way through a door is broken
    /// into a line on each side.
    pub lines: Vec<Vec<[i32; 3]>>,
    /// The way as the choices make it, where it differs from now.
    pub after: Option<Vec<Vec<[i32; 3]>>>,
}
