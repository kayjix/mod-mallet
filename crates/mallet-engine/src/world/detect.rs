//! What the engine asks of a detector, and what it gets back (ADR 0124).
//!
//! The detection itself is a pure function of one cell: it reads nothing,
//! writes nothing and takes no clock, so that equal input gives equal
//! output and a result can be kept for as long as the input is the same.
//! The engine calls it for every cell, in parallel, with nothing but the
//! cell's own data and the objects in the cell and the ring of cells around
//! it (the halo). A detector must not depend on anything farther away: the
//! cache would not notice a change there.

use std::sync::Arc;

use mallet_analysis::navmesh_repair::Roads;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape, PlacedAnchor, PlacedDestination};
use mallet_core::facts::objects::{BaseKind, Bounds, PlacedObject};
use mallet_core::paths_world::ProtectedReason;

use super::snapshot::{Cell, PlaceKey};

/// One object near the cell, with the surface of its model.
#[derive(Debug, Clone)]
pub struct SolidObject<'a> {
    /// The reference.
    pub object: &'a PlacedObject,
    /// The model's surface, shared by every cell that uses the model, if
    /// the object stops characters and its model could be read.
    pub mesh: Option<Arc<ModelMesh>>,
    /// The box around the model, where known.
    pub bounds: Option<&'a Bounds>,
    /// What kind of object the base is.
    pub kind: Option<BaseKind>,
    /// Whether characters walk through it. Such objects are not solid.
    pub passable: bool,
    /// The model's path below the data directory, where the object has one.
    pub model: Option<&'a str>,
}

/// What the game alone has in the cell and its ring: the second scene a
/// detector judges against, so that damage the game itself has is not
/// blamed on a mod.
#[derive(Debug)]
pub struct OfficialInput<'a> {
    /// The versions of the navigation meshes of the cell that the game alone
    /// uses. A mesh a mod made is not among them.
    pub navmeshes: Vec<&'a NavmeshShape>,
    /// The cell's ground in the game alone, if it has land.
    pub ground: Option<&'a GroundCell>,
    /// The ground of the cells around, as the game alone has it, in a fixed
    /// order.
    pub ring_ground: Vec<&'a GroundCell>,
    /// The objects of the cell and its neighbours in the game alone, in a
    /// fixed order.
    pub objects: Vec<SolidObject<'a>>,
}

/// Everything a detector may look at for one cell.
#[derive(Debug)]
pub struct CellInput<'a> {
    /// Where the cell lies.
    pub place: &'a PlaceKey,
    /// The cell, as column and row (`(0, 0)` inside).
    pub cell: Cell,
    /// Every plugin's version of the navigation meshes of the cell, in load
    /// order; `used` marks the one the game uses.
    pub navmeshes: &'a [NavmeshShape],
    /// The cell's ground, if it has land.
    pub ground: Option<&'a GroundCell>,
    /// The ground of the cells around (outside: the ring of eight), in a
    /// fixed order: a path near the edge of the cell can lie over a
    /// neighbour's land.
    pub ring_ground: Vec<&'a GroundCell>,
    /// The roads painted into the land of the cell and the ring around it.
    pub roads: Roads,
    /// The places characters walk to in the cell.
    pub destinations: &'a [PlacedDestination],
    /// The things no cut may come close to in the cell and the ring of
    /// cells around it (activators, where characters start, markers), in a
    /// fixed order.
    pub anchors: Vec<&'a PlacedAnchor>,
    /// The objects in the cell and its neighbours, in a fixed order.
    pub objects: Vec<SolidObject<'a>>,
    /// The same cell in the game alone, where the reader looked at it.
    pub official: Option<OfficialInput<'a>>,
}

/// The classes of triangle a detector tells apart.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TriangleClass {
    /// Far below the ground, with nothing carrying it.
    Buried,
    /// Inside something solid that nothing carries.
    InObject,
    /// Part of an area that no door, link or other mesh leads out of.
    Island,
    /// Could not be judged (a model or the land could not be read).
    NotJudged,
    /// Hangs high in the air with nothing under or around it.
    Floating,
}

/// The triangles of one class in one navigation mesh version.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MeshTriangles {
    /// The navigation mesh, as `plugin:number` of the plugin that first
    /// defined it (never a load position).
    pub navmesh: String,
    /// The plugin of the version the triangles are in, in lower case.
    pub plugin: String,
    /// The triangles' numbers, ascending.
    pub triangles: Vec<u32>,
}

/// How many triangles of one class a cell has, and which.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClassHit {
    /// The class.
    pub class: TriangleClass,
    /// How many triangles.
    pub count: u32,
    /// Which, by mesh. Ordered by mesh, then plugin.
    pub meshes: Vec<MeshTriangles>,
}

/// How many of the damaged triangles of a cell a cut must leave alone for
/// one reason: they stay among what was found, and are told here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProtectedHit {
    /// Why.
    pub reason: ProtectedReason,
    /// How many triangles.
    pub count: u32,
}

/// What a detector found in one cell.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CellDetection {
    /// How many triangles of the version the game uses were looked at.
    pub judged: u32,
    /// Only the classes that were found, in the order of
    /// [`TriangleClass`].
    pub hits: Vec<ClassHit>,
    /// How many separate areas the walkable triangles form.
    pub components: u32,
    /// How many of them nothing leads out of.
    pub closed_components: u32,
    /// How many buried or inside triangles the game's own version of the
    /// mesh has too: not counted in [`Self::hits`], the game's and not a
    /// mod's.
    #[serde(default)]
    pub inherited: u32,
    /// Of the damaged triangles (buried, inside an object), those a cut must
    /// leave alone, by reason, in the order of [`ProtectedReason`]. A refused
    /// cut is told here and never dropped.
    #[serde(default)]
    pub protected: Vec<ProtectedHit>,
    /// How many slits in the paths over roads a repair closes: narrow gaps
    /// between two edges of one mesh where the ground between is walkable.
    #[serde(default)]
    pub slits: u32,
}

impl CellDetection {
    /// The triangles of `class`.
    #[must_use]
    pub fn count(&self, class: TriangleClass) -> u32 {
        self.hits
            .iter()
            .find(|hit| hit.class == class)
            .map_or(0, |hit| hit.count)
    }

    /// Whether anything was found that deserves a look.
    #[must_use]
    pub fn flagged(&self) -> bool {
        self.slits > 0
            || self
                .hits
                .iter()
                .any(|hit| hit.class != TriangleClass::Island && hit.count > 0)
    }
}

/// A detection of problems in one cell. See the module's rules.
pub trait CellDetector: Send + Sync {
    /// The detector's version. A change makes every kept result stale, so
    /// change it with every change of what [`Self::detect`] returns.
    fn version(&self) -> &str;

    /// Looks at one cell.
    fn detect(&self, input: &CellInput<'_>) -> CellDetection;
}
