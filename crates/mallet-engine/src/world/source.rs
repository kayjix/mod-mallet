//! Where the snapshot of the world comes from (ADR 0124).

use std::collections::{BTreeMap, BTreeSet};

use super::snapshot::{Cell, PlaceKey, WorldSnapshot};

/// Which cells of a place to look at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CellChoice {
    /// These cells (those of them that have a navigation mesh).
    Cells(BTreeSet<Cell>),
    /// Every cell with a navigation mesh the game uses.
    WithNavmesh,
    /// The cells with a navigation mesh that a mod touches: it adds a
    /// version of the mesh, or places a solid object there.
    TouchedByMods,
}

/// What a run looks at.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldScope {
    /// By place.
    pub places: BTreeMap<PlaceKey, CellChoice>,
}

impl WorldScope {
    /// A scope of the given cells of one worldspace.
    #[must_use]
    pub fn cells(world: &str, cells: impl IntoIterator<Item = Cell>) -> Self {
        let mut scope = Self::default();
        scope.places.insert(
            PlaceKey::World(world.to_owned()),
            CellChoice::Cells(cells.into_iter().collect()),
        );
        scope
    }

    /// Adds interior cells (by editor ID) to the scope.
    #[must_use]
    pub fn with_interiors(mut self, names: impl IntoIterator<Item = String>) -> Self {
        for name in names {
            self.places.insert(
                PlaceKey::Interior(name),
                CellChoice::Cells(BTreeSet::from([(0, 0)])),
            );
        }
        self
    }
}

/// Reads the setup once, serially, for a whole run. This is the only part
/// of a run that is not parallel: it takes `&mut self` because the plugin
/// readers keep lazy caches.
pub trait WorldReader: Send {
    /// Everything about the cells of `scope` and the ring of cells around
    /// them, cut into cells. Which cells of a place are to be judged is
    /// [`super::snapshot::PlaceData::scope`].
    fn read(&mut self, scope: &WorldScope) -> WorldSnapshot;

    /// Adds what the game alone (the official plugins, no mod) has to the
    /// cells `wanted` of `snapshot` ([`super::snapshot::CellData::official`]),
    /// in one batch read of just those cells. A reader that has nothing to
    /// add, or whose snapshots carry it already, leaves `snapshot` as it is.
    /// Cells that have it are not read again.
    fn read_official(
        &mut self,
        _snapshot: &mut WorldSnapshot,
        _wanted: &BTreeMap<PlaceKey, BTreeSet<Cell>>,
    ) {
    }

    /// The stamp of the plugins as they are now, without reading them:
    /// the same text [`WorldSnapshot::stamp`] has after a read.
    fn stamp(&self) -> String;
}

/// A reader that hands out a snapshot it was given. For tests and tools.
#[derive(Debug, Clone, Default)]
pub struct FixedReader {
    /// What [`WorldReader::read`] returns.
    pub snapshot: WorldSnapshot,
    /// How many times it was read.
    pub reads: u32,
}

impl FixedReader {
    /// A reader of `snapshot`.
    #[must_use]
    pub fn new(snapshot: WorldSnapshot) -> Self {
        Self { snapshot, reads: 0 }
    }
}

impl WorldReader for FixedReader {
    fn read(&mut self, _scope: &WorldScope) -> WorldSnapshot {
        self.reads += 1;
        self.snapshot.clone()
    }

    fn stamp(&self) -> String {
        self.snapshot.stamp.clone()
    }
}
