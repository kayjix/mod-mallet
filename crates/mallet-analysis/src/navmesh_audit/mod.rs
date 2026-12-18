//! The audit of the paths of one cell: which triangles are damaged, and
//! which must never be touched ("Mallet your world", concept v2, sections 3
//! to 5 and 7).
//!
//! Nothing here reads a file or changes a mesh. For one cell it takes what
//! was read of it ([`CellInput`]: its meshes, the land, the objects with
//! the shapes of their models, the things characters walk to) and tells, per
//! mesh, which triangles fall into which class ([`CellAudit`]):
//!
//! - **buried**: the middle and every corner lie more than
//!   [`Rules::buried_below`] under the land, and no surface carries the
//!   triangle. The game's own paths often lie a little in the ground (16 to
//!   64 units); those are never flagged, only counted
//!   ([`MeshAudit::shallow`]) for the calibration against the game;
//! - **inside an object**: at least two of the middle and three points near
//!   the corners lie inside the solid a model's collision closes, and no
//!   surface carries the triangle ([`crate::walkways::Solids`] decides
//!   that);
//! - **carried**: it lies on a surface that carries it, a walkable stone or
//!   a model's floor: never buried and never inside;
//! - **not judged**: it lies where a solid object stands whose model could
//!   not be read. The answer is "unknown", never "healthy": nothing is cut
//!   there. Triangles whose land is not known are counted apart;
//! - **islands**: pieces no path leads to ([`islands`]), counted and compared
//!   with the official version of the cell.
//!
//! The rules a repair must obey are data it reads: [`Protection`] (the
//! triangles no repair may touch and why) and [`Obstacles`] (the holes that
//! are meant to be there). [`damaged_paths`] makes the one finding about a
//! place; it never counts against the health of a setup.
//!
//! The calibration against the game's own paths is in
//! `docs/src/features/paths.md`; [`Rules::default`] holds the values it
//! settled on.

mod classify;
mod finding;
mod holes;
mod index;
mod islands;
mod protect;
#[cfg(test)]
mod tests;

use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};
use mallet_core::facts::objects::Place;

pub use finding::{damaged_paths, exterior_key, interior_key};
pub use holes::{Hole, INTENTIONAL_SHARE, OBSTACLE_REACH, Obstacles, WOOD_RADIUS, WOOD_SHARE};
pub use islands::Island;
pub use protect::{
    Anchor, AnchorKind, NEXT_TO_DOOR, Protection, Reason, TARGET_RADIUS, TRIGGER_RADIUS, anchors_of,
};

use crate::walkways::{Hidden, Surface};
use classify::{Class, Judge, all_corners};

/// How far above a surface a path may lie and still stand on it, in game
/// units (the rule of [`crate::walkways`]).
const ABOVE: f64 = 48.0;
/// How far below a surface a path may lie and still stand on it.
const BELOW: f64 = 16.0;

/// The thresholds of the audit. Every number is a starting value that the
/// calibration against the game's own paths (see the book of the paths)
/// confirmed or changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// A triangle is buried when its middle and every corner lie more than
    /// this far under the land, in game units. The game's own paths lie a
    /// little in the ground in many places; 16 to 64 units is normal.
    pub buried_below: f64,
    /// Where the middle lies deeper than this under the land, the triangle
    /// is counted as shallow, for the calibration only.
    pub shallow_from: f64,
    /// An island is small up to this many triangles.
    pub island_most_triangles: usize,
    /// A door, a marker, furniture or another thing characters walk to
    /// within this distance of an island explains it, in game units.
    pub island_near: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            buried_below: 64.0,
            shallow_from: 16.0,
            island_most_triangles: 32,
            island_near: 128.0,
        }
    }
}

/// What was read of one cell.
pub struct CellInput<'a> {
    /// The cell: the worldspace outside, the cell inside. The objects and
    /// the land are those of this place.
    pub place: &'a Place,
    /// The meshes of the cell, the version the game uses of each, in a fixed
    /// order. The audit names them by their place in this list.
    pub meshes: &'a [NavmeshShape],
    /// The same meshes in the game's official version, where known: the
    /// yardstick for islands, which the game has on purpose.
    pub official: Option<&'a [NavmeshShape]>,
    /// The land of the cell, in the version the game uses. Cells next to it
    /// help for triangles on the border. Empty inside.
    pub ground: &'a [GroundCell],
    /// The objects in and around the cell with the shapes of their models,
    /// as far as they were read: only objects characters bump into belong
    /// here (those that are not passable).
    pub objects: &'a [Hidden<'a>],
    /// The things characters walk to or start from, in the cell and a
    /// little beyond it.
    pub anchors: &'a [Anchor],
    /// The thresholds.
    pub rules: &'a Rules,
}

/// What the audit found for one mesh.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeshAudit {
    /// The mesh, by its place in [`CellInput::meshes`].
    pub mesh: usize,
    /// How many triangles it has.
    pub triangles: usize,
    /// The buried triangles, by number.
    pub buried: Vec<u32>,
    /// The triangles inside a solid object, by number.
    pub inside: Vec<u32>,
    /// The triangles that lie where a solid object of an unread model
    /// stands, by number.
    pub not_judged: Vec<u32>,
    /// How many triangles a surface carries that would otherwise be buried
    /// or inside.
    pub carried: u32,
    /// How many triangles have their middle 16 to 64 units under the land:
    /// the game's normal, never flagged.
    pub shallow: u32,
    /// How many triangles have an unknown height of the land under them
    /// (outside only): the buried rule cannot judge them.
    pub no_land: u32,
    /// How many triangles are not made of existing corners: ignored.
    pub unreadable: u32,
}

/// What the audit found for a cell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CellAudit {
    /// One entry per mesh, in the order of [`CellInput::meshes`].
    pub meshes: Vec<MeshAudit>,
    /// The pieces of the meshes no path leads to, small or not.
    pub islands: Vec<Island>,
    /// How many small islands the official version has, where it is known.
    pub official_islands: Option<usize>,
}

impl CellAudit {
    /// How many triangles are buried.
    #[must_use]
    pub fn buried(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.buried.len()).sum()
    }

    /// How many triangles lie inside a solid object.
    #[must_use]
    pub fn inside(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.inside.len()).sum()
    }

    /// How many triangles lie where an unread model stands.
    #[must_use]
    pub fn not_judged(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.not_judged.len()).sum()
    }

    /// How many triangles there are.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.triangles).sum()
    }

    /// How many triangles lie 16 to 64 units under the land (normal).
    #[must_use]
    pub fn shallow(&self) -> usize {
        self.meshes
            .iter()
            .map(|mesh| usize::try_from(mesh.shallow).unwrap_or(usize::MAX))
            .sum()
    }

    /// The small islands that the official version does not have: all of
    /// them where the official version is not known.
    #[must_use]
    pub fn new_islands(&self) -> usize {
        self.islands
            .iter()
            .filter(|island| island.small && island.in_official != Some(true))
            .count()
    }

    /// How many small islands there are, official or not.
    #[must_use]
    pub fn small_islands(&self) -> usize {
        self.islands.iter().filter(|island| island.small).count()
    }

    /// Whether anything is damaged that a repair would act on: buried
    /// triangles or triangles inside an object. Islands are only counted.
    #[must_use]
    pub fn is_damaged(&self) -> bool {
        self.buried() + self.inside() > 0
    }
}

/// Audits one cell: sorts the triangles of its meshes into classes and
/// finds its islands. Never fails: what cannot be judged is said so, and
/// nonsense in the input (triangles with corners that do not exist, edges
/// beyond the triangles) is skipped.
#[must_use]
pub fn audit_cell(input: &CellInput<'_>) -> CellAudit {
    let judge = Judge::new(input.place, input.ground, input.objects, input.rules);
    let mut audit = CellAudit::default();
    for (slot, shape) in input.meshes.iter().enumerate() {
        let mut mesh = MeshAudit {
            mesh: slot,
            triangles: shape.triangles.len(),
            ..MeshAudit::default()
        };
        for (number, corners) in (0u32..).zip(all_corners(shape)) {
            let Some(corners) = corners else {
                mesh.unreadable += 1;
                continue;
            };
            let (class, notes) = judge.class(corners);
            mesh.no_land += u32::from(notes.no_land);
            mesh.shallow += u32::from(notes.shallow && class == Class::Healthy);
            match class {
                Class::Healthy => {}
                Class::Carried => mesh.carried += 1,
                Class::Buried => mesh.buried.push(number),
                Class::Inside => mesh.inside.push(number),
                Class::NotJudged => mesh.not_judged.push(number),
            }
        }
        audit.meshes.push(mesh);
        audit.islands.extend(islands::islands_of(
            slot,
            shape,
            input.anchors,
            input.rules.island_near,
            input.rules.island_most_triangles,
        ));
    }
    if let Some(official) = input.official {
        let mut known: Vec<Island> = Vec::new();
        for (slot, shape) in official.iter().enumerate() {
            known.extend(islands::islands_of(
                slot,
                shape,
                input.anchors,
                input.rules.island_near,
                input.rules.island_most_triangles,
            ));
        }
        audit.official_islands = Some(known.iter().filter(|island| island.small).count());
        for island in &mut audit.islands {
            island.in_official = Some(known.iter().any(|other| {
                (other.middle[0] - island.middle[0]).hypot(other.middle[1] - island.middle[1])
                    <= input.rules.island_near
            }));
        }
    }
    audit
}

/// The surface that can carry a path: a model's (collision, else drawn
/// shape) where it was read, else the box of an object that is solid within
/// its box.
fn surface_of_floor(hidden: &Hidden<'_>) -> Option<Surface> {
    match hidden.mesh {
        Some(_) => Surface::of(hidden),
        None => surface_of_unread_solid(hidden),
    }
}

/// The box of a solid object whose model was not read; `None` for an
/// object whose model was read, or whose box says nothing about its shape
/// (a tree's open crown).
fn surface_of_unread_solid(hidden: &Hidden<'_>) -> Option<Surface> {
    if hidden.mesh.is_some() || !hidden.kind.is_some_and(|kind| kind.box_is_solid()) {
        return None;
    }
    Surface::of(hidden)
}

/// The solid an object closes by the collision of its read model.
fn surface_of_collision(hidden: &Hidden<'_>) -> Option<Surface> {
    hidden.mesh?;
    Surface::of_collision(hidden)
}
