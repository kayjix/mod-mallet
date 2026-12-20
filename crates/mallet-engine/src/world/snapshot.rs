//! What one big read of the setup holds, cut into cells (ADR 0124).
//!
//! The read is done once, on one thread. It may be added to between the
//! passes of a run (the game's side of the cells where damage was found,
//! `WorldReader::read_official`), always before the workers of the next
//! pass start; while workers run they only look at it, so any number of
//! threads can share it.

use std::collections::BTreeMap;
use std::fmt::Write;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape, PlacedAnchor, PlacedDestination};
use mallet_core::facts::objects::{BaseKind, Bounds, PlacedObject};

use super::hash::Hash128;

/// A cell, as column and row.
pub type Cell = (i32, i32);

/// Where a cell lies: a worldspace (`Tamriel`) or one interior cell. The
/// name is the one the game's files give, never a load position.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PlaceKey {
    /// Outside: a worldspace by its internal name.
    World(String),
    /// Inside: one cell by its editor ID.
    Interior(String),
}

impl PlaceKey {
    /// The name, without telling outside from inside.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::World(name) | Self::Interior(name) => name,
        }
    }

    /// Whether this is an interior cell, which is its own tile and has no
    /// neighbours.
    #[must_use]
    pub fn is_interior(&self) -> bool {
        matches!(self, Self::Interior(_))
    }

    /// A text that names the place in a file name: lower case letters,
    /// digits, `-` and `_`; anything else is spelt out. Names are compared
    /// without regard to case (the stem is lower case), as the game does, so
    /// two names that differ only in case share one.
    #[must_use]
    pub fn file_stem(&self) -> String {
        let (kind, name) = match self {
            Self::World(name) => ("w", name),
            Self::Interior(name) => ("i", name),
        };
        let mut stem = String::from(kind);
        stem.push('-');
        for character in name.to_lowercase().chars() {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                stem.push(character);
            } else {
                let _ = write!(stem, "~{:x}", u32::from(character));
            }
        }
        stem
    }
}

/// An object placed in or near a cell, with what the detection needs of its
/// base: the model to take the collision from, the box, the kind.
#[derive(Debug, Clone)]
pub struct WorldObject {
    /// The reference.
    pub object: PlacedObject,
    /// The model path of the base, only for an object that stops
    /// characters (the collision is taken from it).
    pub model: Option<String>,
    /// Which file the model is read from and how it looked (where, size,
    /// time), as a hash: a mesh replaced under the same name changes it.
    /// Zero where the reader could not tell.
    pub model_identity: Hash128,
    /// The box around the base's model, where known.
    pub bounds: Option<Bounds>,
    /// What kind of object the base is.
    pub kind: Option<BaseKind>,
    /// Whether characters walk through it.
    pub passable: bool,
}

/// How the land of a cell looks in the game alone, where that differs from
/// the setup's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OfficialLand {
    /// The same as the setup's: no mod changes the land here.
    #[default]
    Same,
    /// Different: the game alone has this land, or none (`None`) where a
    /// mod added the land.
    Differs(Option<GroundCell>),
}

/// What the game alone (the official plugins: the base game and what
/// ships with it, no mod) has in a cell, kept as the difference to what the
/// setup has, so that a cell no mod touches holds almost nothing. A
/// detector judges the cell a second time against it and leaves the damage
/// the game itself has out of what it reports.
#[derive(Debug, Clone, Default)]
pub struct OfficialCell {
    /// The navigation meshes the game alone uses, by their place in
    /// [`CellData::navmeshes`]: each mesh's version in the official plugins.
    /// A mesh a mod made has none.
    pub meshes: Vec<usize>,
    /// The land of the game alone.
    pub land: OfficialLand,
    /// The objects of the cell in the setup that the game alone does not
    /// have as they are: new, moved or changed by a mod.
    pub removed: Vec<RecordId>,
    /// The game's own version of the objects it has here and the setup has
    /// not as they are.
    pub added: Vec<WorldObject>,
}

/// Everything the read found for one cell.
#[derive(Debug, Clone, Default)]
pub struct CellData {
    /// Every plugin's version of the navigation meshes of the cell.
    pub navmeshes: Vec<NavmeshShape>,
    /// The cell's ground, if it has land.
    pub ground: Option<GroundCell>,
    /// A fingerprint of the cell's land, taken where it was read.
    pub land: Hash128,
    /// How much of each of the 33 by 33 points of the land is road, from 0
    /// to 255, where the cell has a road (southern row first).
    pub roads: Option<Vec<u8>>,
    /// The places characters walk to in the cell.
    pub destinations: Vec<PlacedDestination>,
    /// The things no cut may come close to that stand in the cell:
    /// activators, where characters start, markers.
    pub anchors: Vec<PlacedAnchor>,
    /// The objects standing in the cell.
    pub objects: Vec<WorldObject>,
    /// What the game alone has here, if the reader looked ([`OfficialCell`]).
    pub official: Option<OfficialCell>,
}

impl CellData {
    /// Whether the cell has a navigation mesh the game uses: the cells the
    /// engine judges.
    #[must_use]
    pub fn has_navmesh(&self) -> bool {
        self.navmeshes.iter().any(|shape| shape.used)
    }
}

/// The cells of one place.
#[derive(Debug, Clone, Default)]
pub struct PlaceData {
    /// By cell: the cells to judge and the ring of neighbours around them
    /// that are only read. Cells that hold nothing are not here.
    pub cells: BTreeMap<Cell, CellData>,
    /// The cells to judge, the ones the scope chose. Those of them without
    /// a navigation mesh are skipped.
    pub scope: std::collections::BTreeSet<Cell>,
    /// How many cells of the place have a navigation mesh the game uses,
    /// whichever of them the scope chose: what a run is a share of.
    pub with_paths: u32,
}

/// The result of one read of the setup, shared by every worker.
#[derive(Debug, Clone, Default)]
pub struct WorldSnapshot {
    /// By place.
    pub places: BTreeMap<PlaceKey, PlaceData>,
    /// A text that changes when a plugin was added, removed, replaced or
    /// reordered (the files' names, sizes and times in load order). Equal
    /// stamps mean that nothing was read differently, so a check can stop
    /// before reading.
    pub stamp: String,
    /// A rough number of bytes the snapshot holds, to cap the workers by
    /// memory.
    pub approx_bytes: u64,
}

impl WorldSnapshot {
    /// The data of a cell.
    #[must_use]
    pub fn cell(&self, place: &PlaceKey, cell: Cell) -> Option<&CellData> {
        self.places.get(place)?.cells.get(&cell)
    }
}
