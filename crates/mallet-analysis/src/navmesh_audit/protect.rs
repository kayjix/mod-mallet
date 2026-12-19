//! The triangles no repair may touch (concept v2, section 5, rules 2 and 4).
//!
//! What hangs on a triangle of a navigation mesh: the door characters walk
//! through, the links to the meshes of the cells next to it, and the things
//! characters walk to or start from. Nothing here cuts or moves anything;
//! it only tells, as data, which triangles a repair must leave alone and
//! why, so that a repair can refuse before it cuts.
//!
//! The things characters walk to are the doors, furniture, idle markers and
//! map markers the game's destinations give, plus what the
//! collector of placed things adds ([`anchors_of_placed`]): placed activators, the start points of placed
//! characters, spawn markers and the objects an AI package names. Each
//! protects the triangles within a radius around it ([`AnchorKind::radius`]).

use std::collections::BTreeMap;

use mallet_core::facts::navmeshes::{
    Beyond, NavmeshShape, PlacedAnchor, PlacedAnchorKind, PlacedDestination,
};
use mallet_core::facts::objects::Place;
use mallet_core::paths_world::ProtectedReason;
use mallet_core::reach::DestinationKind;

use crate::contact::Point;
use crate::geometry::mesh_corners;

/// How far from a door triangle a triangle is still protected, in game
/// units (about two metres).
pub const NEXT_TO_DOOR: f64 = 128.0;

/// The radius around a door or a piece of furniture inside which triangles
/// are protected, in game units.
pub const TARGET_RADIUS: f64 = 128.0;

/// The radius around an activator, a character's start point, a marker or
/// an object an AI package names inside which triangles are protected, in
/// game units (about four metres).
pub const TRIGGER_RADIUS: f64 = 256.0;

/// What kind of thing characters walk to or start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorKind {
    /// A door.
    Door,
    /// A bed, a chair, a work station.
    Furniture,
    /// A placed activator: a lever, a button, a switch.
    Activator,
    /// Where a placed character starts.
    NpcStart,
    /// A marker where creatures or characters appear.
    SpawnMarker,
    /// A marker of the world map, or one that sends characters on a
    /// journey.
    TravelMarker,
    /// A marker where characters stand or do something.
    IdleMarker,
    /// An object a quest, a script or an AI package names.
    PackageTarget,
}

impl AnchorKind {
    /// The distance around such a thing inside which triangles are
    /// protected, in game units.
    #[must_use]
    pub fn radius(self) -> f64 {
        match self {
            Self::Door | Self::Furniture => TARGET_RADIUS,
            _ => TRIGGER_RADIUS,
        }
    }
}

/// A thing characters walk to or start from, with where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    /// What it is.
    pub kind: AnchorKind,
    /// Where it stands, in whole game units, in the coordinates of its
    /// worldspace or cell.
    pub position: [i32; 3],
    /// How far its own size reaches around [`Self::position`], in game
    /// units: half the box a trigger fires on; 0 for a point. Added to the
    /// radius of its kind.
    pub reach: i32,
}

impl Anchor {
    /// An anchor that is a point.
    #[must_use]
    pub fn point(kind: AnchorKind, position: [i32; 3]) -> Self {
        Self {
            kind,
            position,
            reach: 0,
        }
    }

    /// The distance around it inside which triangles are protected: the
    /// radius of its kind and the reach of its size.
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.kind.radius() + f64::from(self.reach.max(0))
    }
}

/// The anchors the destinations of the game's paths give for `place`:
/// doors, furniture, idle markers, map markers and objects something uses.
#[must_use]
pub fn anchors_of(destinations: &[PlacedDestination], place: &Place) -> Vec<Anchor> {
    destinations
        .iter()
        .filter(|destination| &destination.place == place)
        .map(|destination| Anchor {
            reach: 0,
            kind: match destination.kind {
                DestinationKind::Door => AnchorKind::Door,
                DestinationKind::Furniture => AnchorKind::Furniture,
                DestinationKind::IdleMarker => AnchorKind::IdleMarker,
                DestinationKind::MapMarker => AnchorKind::TravelMarker,
                DestinationKind::Used => AnchorKind::PackageTarget,
            },
            position: destination.position,
        })
        .collect()
}

/// The anchors of the placed activators, characters' start points and
/// markers ([`PlacedAnchor`]) that stand in `place`. A trigger box reaches
/// as far as its size does around its middle, seen square to the axes:
/// the horizontal diagonal or the height, whichever is more.
#[must_use]
pub fn anchors_of_placed(placed: &[PlacedAnchor], place: &Place) -> Vec<Anchor> {
    placed
        .iter()
        .filter(|anchor| &anchor.place == place)
        .map(|anchor| {
            let [x, y, z] = anchor.extent.map(|half| f64::from(half.max(0)));
            Anchor {
                kind: match anchor.kind {
                    PlacedAnchorKind::Activator => AnchorKind::Activator,
                    PlacedAnchorKind::NpcStart => AnchorKind::NpcStart,
                    PlacedAnchorKind::SpawnMarker => AnchorKind::SpawnMarker,
                    PlacedAnchorKind::Marker => AnchorKind::TravelMarker,
                },
                position: anchor.position,
                reach: reach_of(x.hypot(y).max(z)),
            }
        })
        .collect()
}

/// The most a trigger box adds to the radius of its anchor, in game units
/// (a quarter of a cell): the real setup has boxes half a world wide that
/// would keep every cut of several cells, and what a cut must not break is
/// what stands near the paths, not the whole area something may trigger in.
pub const MOST_REACH: f64 = 1024.0;

/// A reach in whole game units, rounded up and held to [`MOST_REACH`].
#[allow(clippy::cast_possible_truncation)]
fn reach_of(reach: f64) -> i32 {
    // Clamped, so the conversion cannot overflow; not a number becomes 0.
    if reach.is_nan() {
        0
    } else {
        reach.ceil().clamp(0.0, MOST_REACH) as i32
    }
}

/// Why a triangle is protected, the strongest reason first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// Characters step through a door here.
    Door,
    /// An edge leads to a triangle of a neighbouring mesh.
    Linked,
    /// A triangle of a neighbouring mesh of the same cell leads here.
    LinkedTo,
    /// Within [`NEXT_TO_DOOR`] of a door triangle.
    NextToDoor,
    /// Within reach of a place characters walk to: a door, a bed, an idle or
    /// map marker of the game's destinations.
    Place,
    /// A net under the water, on the sea floor: for swimming.
    Water,
    /// Within the radius of a thing characters walk to or start from.
    Near(AnchorKind),
    /// Not far under dry ground characters can walk on that has no other
    /// paths: the paths that lead whoever walks there
    /// ([`crate::paths_buried::SERVES_WITHIN`]).
    GroundAbove,
}

impl Reason {
    /// The reason as the results tell it, to people: what hangs on the
    /// triangle, in a handful of words.
    #[must_use]
    pub fn told(self) -> ProtectedReason {
        match self {
            Self::Door => ProtectedReason::Door,
            Self::Linked | Self::LinkedTo => ProtectedReason::Link,
            Self::NextToDoor => ProtectedReason::NearDoor,
            Self::GroundAbove => ProtectedReason::GroundAbove,
            Self::Place => ProtectedReason::Place,
            Self::Water => ProtectedReason::Swim,
            Self::Near(kind) => match kind {
                AnchorKind::Door | AnchorKind::Furniture | AnchorKind::PackageTarget => {
                    ProtectedReason::Place
                }
                AnchorKind::Activator => ProtectedReason::Activator,
                AnchorKind::NpcStart => ProtectedReason::NpcStart,
                AnchorKind::SpawnMarker | AnchorKind::TravelMarker | AnchorKind::IdleMarker => {
                    ProtectedReason::Marker
                }
            },
        }
    }
}

/// The protected triangles of the meshes of one cell, by mesh and number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Protection {
    meshes: Vec<BTreeMap<u32, Reason>>,
}

impl Protection {
    /// The triangles of `meshes` that hang on something, given the things
    /// characters walk to or start from in `anchors`.
    #[must_use]
    pub fn of(meshes: &[NavmeshShape], anchors: &[Anchor]) -> Self {
        Self::of_triangles(meshes, anchors, |_, _| true)
    }

    /// As [`Self::of`], looking at the distance to the anchors and the doors
    /// only for the triangles `asked` says yes to (by mesh and number):
    /// doors and links are always told, the distances are the costly part.
    #[must_use]
    pub fn of_triangles(
        meshes: &[NavmeshShape],
        anchors: &[Anchor],
        asked: impl Fn(usize, u32) -> bool,
    ) -> Self {
        let mut protection = Self {
            meshes: meshes.iter().map(|_| BTreeMap::new()).collect(),
        };
        // Doors and links.
        let mut door_triangles: Vec<(usize, [Point; 3])> = Vec::new();
        for (slot, shape) in meshes.iter().enumerate() {
            for (triangle, _) in &shape.doors {
                protection.add(slot, *triangle, Reason::Door);
                if let Some(corners) = corners_of(shape, *triangle) {
                    door_triangles.push((slot, corners));
                }
            }
            for (number, edges) in (0u32..).zip(&shape.edges) {
                for edge in edges {
                    let Beyond::Link { navmesh, triangle } = edge else {
                        continue;
                    };
                    protection.add(slot, number, Reason::Linked);
                    for (other, target) in meshes.iter().enumerate() {
                        if other != slot && &target.id == navmesh {
                            protection.add(other, *triangle, Reason::LinkedTo);
                        }
                    }
                }
            }
        }
        // What lies near.
        for (slot, shape) in meshes.iter().enumerate() {
            for (number, triangle) in (0u32..).zip(&shape.triangles) {
                if !asked(slot, number) {
                    continue;
                }
                let Some(corners) = mesh_corners(shape, *triangle) else {
                    continue;
                };
                if door_triangles
                    .iter()
                    .any(|(_, door)| flat_gap(&corners, door) <= NEXT_TO_DOOR)
                {
                    protection.add(slot, number, Reason::NextToDoor);
                }
                for anchor in anchors {
                    if distance_to(&corners, anchor_point(anchor)) <= anchor.radius() {
                        protection.add(slot, number, Reason::Near(anchor.kind));
                    }
                }
            }
        }
        protection
    }

    /// Notes that triangle `triangle` of mesh `slot` is protected for
    /// `reason`, keeping the strongest reason.
    fn add(&mut self, slot: usize, triangle: u32, reason: Reason) {
        if let Some(map) = self.meshes.get_mut(slot) {
            map.entry(triangle)
                .and_modify(|known| *known = (*known).min(reason))
                .or_insert(reason);
        }
    }

    /// Why triangle `triangle` of mesh `mesh` (its place in the list the
    /// protection was made of) is protected, if it is.
    #[must_use]
    pub fn reason(&self, mesh: usize, triangle: u32) -> Option<Reason> {
        self.meshes.get(mesh)?.get(&triangle).copied()
    }

    /// Whether the triangle is protected.
    #[must_use]
    pub fn is_protected(&self, mesh: usize, triangle: u32) -> bool {
        self.reason(mesh, triangle).is_some()
    }

    /// The protected triangles of a mesh with their reasons, by number.
    pub fn triangles(&self, mesh: usize) -> impl Iterator<Item = (u32, Reason)> + '_ {
        self.meshes
            .get(mesh)
            .into_iter()
            .flatten()
            .map(|(number, reason)| (*number, *reason))
    }

    /// How many triangles are protected, over all meshes.
    #[must_use]
    pub fn count(&self) -> usize {
        self.meshes.iter().map(BTreeMap::len).sum()
    }
}

fn corners_of(shape: &NavmeshShape, number: u32) -> Option<[Point; 3]> {
    let triangle = shape.triangles.get(usize::try_from(number).ok()?)?;
    mesh_corners(shape, *triangle)
}

fn anchor_point(anchor: &Anchor) -> Point {
    anchor.position.map(f64::from)
}

/// How far `point` lies from a triangle: across the ground seen from above,
/// and beyond the heights of its corners, put together.
pub(crate) fn distance_to(corners: &[Point; 3], point: Point) -> f64 {
    let flat = flat_distance_to(corners, point[0], point[1]);
    let low = corners.iter().map(|c| c[2]).fold(f64::MAX, f64::min);
    let high = corners.iter().map(|c| c[2]).fold(f64::MIN, f64::max);
    let up = if point[2] < low {
        low - point[2]
    } else if point[2] > high {
        point[2] - high
    } else {
        0.0
    };
    flat.hypot(up)
}

/// How far `x`, `y` lies from a triangle seen from above: 0 inside it.
// a, b, c are the corners.
#[allow(clippy::many_single_char_names)]
pub(crate) fn flat_distance_to(corners: &[Point; 3], x: f64, y: f64) -> f64 {
    let [a, b, c] = *corners;
    let side = |from: Point, to: Point| {
        (to[0] - from[0]) * (y - from[1]) - (to[1] - from[1]) * (x - from[0])
    };
    let (s1, s2, s3) = (side(a, b), side(b, c), side(c, a));
    if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) {
        return 0.0;
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(from, to)| {
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let length = dx * dx + dy * dy;
            let along = if length < 1e-9 {
                0.0
            } else {
                (((x - from[0]) * dx + (y - from[1]) * dy) / length).clamp(0.0, 1.0)
            };
            (x - from[0] - along * dx).hypot(y - from[1] - along * dy)
        })
        .fold(f64::MAX, f64::min)
}

/// How far two triangles lie apart seen from above: the least distance of
/// a corner of one to the other, or 0 where their middles or corners lie
/// inside each other. An approximation that never takes a close pair for a
/// distant one by more than the size of the smaller triangle's side.
fn flat_gap(first: &[Point; 3], second: &[Point; 3]) -> f64 {
    first
        .iter()
        .map(|corner| flat_distance_to(second, corner[0], corner[1]))
        .chain(
            second
                .iter()
                .map(|corner| flat_distance_to(first, corner[0], corner[1])),
        )
        .fold(f64::MAX, f64::min)
}
