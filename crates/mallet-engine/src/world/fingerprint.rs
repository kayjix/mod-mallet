//! What a cell's result depends on, as hashes (ADR 0124).
//!
//! The inputs are the navigation mesh versions by the plugin that wrote
//! them, the objects, the land, the places characters walk to, which plugin
//! wins each mesh, and the detector's version. No load position and no full
//! form ID goes in: reordering plugins without changing a winner changes
//! nothing, and a winner that changes counts as a changed input.

use std::collections::BTreeMap;

use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, PlacedAnchor, PlacedDestination};

use super::hash::{Hash128, Hasher128, unordered};
use super::snapshot::{Cell, CellData, OfficialLand, PlaceKey, WorldObject, WorldSnapshot};

/// The hashes of what is read about one cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct CellFingerprint {
    /// Every plugin's version of every navigation mesh of the cell.
    pub navmeshes: Hash128,
    /// The objects standing in the cell.
    pub objects: Hash128,
    /// The cell's land.
    pub land: Hash128,
    /// The places characters walk to in the cell.
    pub destinations: Hash128,
    /// The things no cut may come close to in the cell.
    #[serde(default)]
    pub anchors: Hash128,
    /// Which plugin's version each navigation mesh of the cell has in the
    /// game.
    pub winners: Hash128,
}

/// Which input of a cell changed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum InputKind {
    /// A plugin's version of a navigation mesh was added, removed or
    /// changed.
    Navmesh,
    /// An object was added, removed or changed.
    Objects,
    /// The land changed.
    Land,
    /// A door, furniture or marker characters walk to changed.
    Destinations,
    /// An activator, a character's start point or a marker changed.
    Anchors,
    /// A different plugin's version of a navigation mesh now wins.
    Winner,
    /// An object or the land in a neighbouring cell changed.
    Neighbours,
    /// The game alone has something else around the cell than when the
    /// damage there was judged: the setup's own side is the same.
    Official,
    /// The detector has a new version.
    Detector,
}

/// The offsets of the eight neighbours, in the order they are hashed.
const RING: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

fn hash_edge(hasher: &mut Hasher128, edge: &Beyond) {
    match edge {
        Beyond::Nothing => {
            hasher.number(0);
        }
        Beyond::Triangle(other) => {
            hasher.number(1).number(u64::from(*other));
        }
        Beyond::Link { navmesh, triangle } => {
            hasher
                .number(2)
                .text(&navmesh.to_string())
                .number(u64::from(*triangle));
        }
    }
}

/// The hash of one plugin's version of a navigation mesh. Whether it is the
/// version the game uses is not part of it (see [`CellFingerprint::winners`]).
#[must_use]
pub fn hash_navmesh(shape: &NavmeshShape) -> Hash128 {
    let mut hasher = Hasher128::new();
    hasher
        .text(&shape.id.to_string())
        .text(&shape.plugin.to_lowercase());
    hasher.number(shape.vertices.len() as u64);
    for vertex in &shape.vertices {
        for value in vertex {
            hasher.int(i64::from(*value));
        }
    }
    hasher.number(shape.triangles.len() as u64);
    for triangle in &shape.triangles {
        for value in triangle {
            hasher.number(u64::from(*value));
        }
    }
    for edges in &shape.edges {
        for edge in edges {
            hash_edge(&mut hasher, edge);
        }
    }
    hasher.number(shape.doors.len() as u64);
    for (triangle, door) in &shape.doors {
        hasher.number(u64::from(*triangle)).text(&door.to_string());
    }
    hasher.finish()
}

fn hash_object(object: &WorldObject) -> Hash128 {
    let placed = &object.object;
    let mut hasher = Hasher128::new();
    hasher
        .text(&placed.id.to_string())
        .text(&placed.plugin.to_lowercase())
        .text(&placed.base.to_string());
    for value in placed.position.iter().chain(&placed.rotation) {
        hasher.int(i64::from(*value));
    }
    hasher.int(i64::from(placed.scale));
    hasher.text(object.model.as_deref().unwrap_or(""));
    hasher.hash(object.model_identity);
    hasher.text(&format!("{:?}|{:?}", object.bounds, object.kind));
    hasher.number(u64::from(object.passable));
    hasher.finish()
}

fn hash_anchor(anchor: &PlacedAnchor) -> Hash128 {
    let mut hasher = Hasher128::new();
    hasher
        .text(&anchor.id.to_string())
        .text(&anchor.plugin.to_lowercase())
        .text(&format!("{:?}", anchor.kind));
    for value in anchor.position.iter().chain(&anchor.extent) {
        hasher.int(i64::from(*value));
    }
    hasher.finish()
}

fn hash_destination(destination: &PlacedDestination) -> Hash128 {
    let mut hasher = Hasher128::new();
    hasher
        .text(&destination.id.to_string())
        .text(&destination.plugin.to_lowercase())
        .text(&format!("{:?}", destination.kind));
    for value in destination.position {
        hasher.int(i64::from(value));
    }
    hasher.text(
        &destination
            .leads_to
            .as_ref()
            .map_or_else(String::new, ToString::to_string),
    );
    hasher.finish()
}

/// The objects the game alone has that the setup does not have as they
/// are, and the setup's that it does not have: they change a result as much
/// as the setup's own objects do.
fn hash_official_objects(data: &CellData) -> Vec<Hash128> {
    let Some(official) = &data.official else {
        return Vec::new();
    };
    let mut parts: Vec<Hash128> = official
        .removed
        .iter()
        .map(|id| {
            let mut hasher = Hasher128::new();
            hasher.text("official-removed").text(&id.to_string());
            hasher.finish()
        })
        .collect();
    parts.extend(official.added.iter().map(|object| {
        let mut hasher = Hasher128::new();
        hasher.text("official-added").hash(hash_object(object));
        hasher.finish()
    }));
    parts
}

/// The cell's land with the land of the game alone, where that differs.
fn land_with_official(data: &CellData) -> Hash128 {
    let Some(official) = &data.official else {
        return data.land;
    };
    let OfficialLand::Differs(ground) = &official.land else {
        return data.land;
    };
    let mut hasher = Hasher128::new();
    hasher.text("official-land").hash(data.land);
    match ground {
        Some(ground) => {
            hasher.number(1).number(ground.heights.len() as u64);
            for height in &ground.heights {
                hasher.int(i64::from(*height));
            }
            hasher.int(i64::from(ground.water.unwrap_or(i32::MIN)));
        }
        None => {
            hasher.number(0);
        }
    }
    hasher.finish()
}

/// The game alone's version of each navigation mesh of the cell, by plugin.
fn official_winners(data: &CellData) -> Vec<Hash128> {
    let Some(official) = &data.official else {
        return Vec::new();
    };
    official
        .meshes
        .iter()
        .filter_map(|slot| data.navmeshes.get(*slot))
        .map(|shape| {
            let mut hasher = Hasher128::new();
            hasher
                .text("official-winner")
                .text(&shape.id.to_string())
                .text(&shape.plugin.to_lowercase());
            hasher.finish()
        })
        .collect()
}

/// What the game alone has around `cell` that the judging of its damage
/// looks at: its own meshes' versions and, for the cell and the ring of
/// neighbours, the land and the objects the game has otherwise than the
/// setup. Zero where nothing of the game's side was read. The setup's own
/// side is in [`Fingerprints::effective`]; a result that holds damage is
/// kept under both, so a game's side that changed alone still makes the
/// cell be judged again.
#[must_use]
pub fn official_side(snapshot: &WorldSnapshot, place: &PlaceKey, cell: Cell) -> Hash128 {
    let reach = i32::from(!place.is_interior());
    let mut hasher = Hasher128::new();
    let mut any = false;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let near = (cell.0.saturating_add(dx), cell.1.saturating_add(dy));
            let Some(data) = snapshot.cell(place, near) else {
                hasher.number(0);
                continue;
            };
            if data.official.is_none() {
                hasher.number(1);
                continue;
            }
            any = true;
            hasher.number(2).hash(land_with_official(data));
            for part in hash_official_objects(data) {
                hasher.hash(part);
            }
            if near == cell {
                for winner in official_winners(data) {
                    hasher.hash(winner);
                }
            }
        }
    }
    if any {
        hasher.finish()
    } else {
        Hash128::default()
    }
}

impl CellFingerprint {
    /// The fingerprint of what was read for one cell.
    #[must_use]
    pub fn of(data: &CellData) -> Self {
        let versions = unordered(data.navmeshes.iter().map(hash_navmesh));
        let winners = unordered(
            data.navmeshes
                .iter()
                .filter(|shape| shape.used)
                .map(|shape| {
                    let mut hasher = Hasher128::new();
                    hasher
                        .text(&shape.id.to_string())
                        .text(&shape.plugin.to_lowercase());
                    hasher.finish()
                })
                .chain(official_winners(data)),
        );
        Self {
            navmeshes: versions,
            objects: unordered(
                data.objects
                    .iter()
                    .map(hash_object)
                    .chain(hash_official_objects(data)),
            ),
            land: land_with_official(data),
            destinations: unordered(data.destinations.iter().map(hash_destination)),
            anchors: unordered(data.anchors.iter().map(hash_anchor)),
            winners,
        }
    }

    /// Which inputs differ from `other`'s.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<InputKind> {
        let mut kinds = Vec::new();
        if self.navmeshes != other.navmeshes {
            kinds.push(InputKind::Navmesh);
        }
        if self.objects != other.objects {
            kinds.push(InputKind::Objects);
        }
        if self.land != other.land {
            kinds.push(InputKind::Land);
        }
        if self.destinations != other.destinations {
            kinds.push(InputKind::Destinations);
        }
        if self.anchors != other.anchors {
            kinds.push(InputKind::Anchors);
        }
        if self.winners != other.winners {
            kinds.push(InputKind::Winner);
        }
        kinds
    }
}

/// The fingerprints of every cell of a snapshot, and the hash that tells
/// whether a kept result is still good.
#[derive(Debug, Clone, Default)]
pub struct Fingerprints {
    cells: BTreeMap<(PlaceKey, Cell), CellFingerprint>,
}

impl Fingerprints {
    /// Hashes every cell of `snapshot`.
    #[must_use]
    pub fn of(snapshot: &WorldSnapshot) -> Self {
        let mut cells = BTreeMap::new();
        for (place, data) in &snapshot.places {
            for (cell, cell_data) in &data.cells {
                cells.insert((place.clone(), *cell), CellFingerprint::of(cell_data));
            }
        }
        Self { cells }
    }

    /// One cell's own fingerprint.
    #[must_use]
    pub fn cell(&self, place: &PlaceKey, cell: Cell) -> Option<&CellFingerprint> {
        self.cells.get(&(place.clone(), cell))
    }

    /// The hash a result of the cell is kept under: its own inputs, the
    /// objects and land of its ring of neighbours (the detector looks at
    /// them) and the detector's version.
    #[must_use]
    pub fn effective(&self, place: &PlaceKey, cell: Cell, detector: &str) -> Hash128 {
        let mut hasher = Hasher128::new();
        hasher.text(detector);
        let own = self.cell(place, cell).copied().unwrap_or_default();
        for part in [
            own.navmeshes,
            own.objects,
            own.land,
            own.destinations,
            own.anchors,
            own.winners,
        ] {
            hasher.hash(part);
        }
        hasher.hash(self.ring(place, cell));
        hasher.finish()
    }

    /// The hash of what the ring of neighbours around `cell` contributes.
    #[must_use]
    pub fn ring(&self, place: &PlaceKey, cell: Cell) -> Hash128 {
        let mut hasher = Hasher128::new();
        if !place.is_interior() {
            for (dx, dy) in RING {
                let neighbour = (cell.0.saturating_add(dx), cell.1.saturating_add(dy));
                match self.cell(place, neighbour) {
                    Some(fingerprint) => {
                        hasher
                            .number(1)
                            .hash(fingerprint.objects)
                            .hash(fingerprint.land)
                            .hash(fingerprint.anchors);
                    }
                    None => {
                        hasher.number(0);
                    }
                }
            }
        }
        hasher.finish()
    }
}
