//! The audit of the paths of one cell: which triangles are damaged, and
//! which must never be touched ("Mallet your world", concept v2, sections 3
//! to 5 and 7).
//!
//! Nothing here reads a file or changes a mesh. A tile of the world is read
//! once and its land and objects, with the shapes of their models, are put into
//! a [`Scene`] (built once, shared between threads, never changed by asking).
//! For one cell the audit then takes its meshes and the things characters walk
//! to ([`CellInput`]) and tells, per mesh, which triangles fall into which class ([`CellAudit`]):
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
//! triangles no repair may touch and why) and [`Scene::judge_hole`] (whether a
//! hole is meant to be there). [`damaged_paths`] makes the one finding about a
//! place; it never counts against the health of a setup.
//!
//! The calibration against the game's own paths is in
//! `docs/src/features/paths.md`; [`Rules::default`] holds the values it
//! settled on.

mod classify;
mod finding;
mod groups;
mod holes;
mod index;
mod islands;
mod official;
mod protect;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use mallet_core::facts::navmeshes::NavmeshShape;

pub use classify::Scene;
pub use finding::{damaged_paths, exterior_key, interior_key};
pub use holes::{Hole, INTENTIONAL_SHARE, OBSTACLE_REACH, WOOD_RADIUS, WOOD_SHARE};
pub use islands::Island;
pub(crate) use protect::distance_to;
pub use protect::{
    Anchor, AnchorKind, MOST_REACH, NEXT_TO_DOOR, Protection, Reason, TARGET_RADIUS,
    TRIGGER_RADIUS, anchors_of, anchors_of_placed,
};

use classify::{Class, all_corners};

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
    /// The land is drawn in triangles; the audit blends four points. On a
    /// slope the two differ by up to half the height between the four
    /// points, so this share of it is taken off the depth of a path under
    /// the land (0 for none).
    pub relief_share: f64,
    /// A triangle lies inside a solid object when at least this many of its
    /// middle and the three points near its corners do (1 to 4).
    pub inside_points: usize,
    /// An island is small up to this many triangles.
    pub island_most_triangles: usize,
    /// A door, a marker, furniture or another thing characters walk to
    /// within this distance of an island explains it, in game units.
    pub island_near: f64,
    /// A stretch of buried triangles (joined by shared edges) of at most
    /// this many triangles is a fleck, not damage ([`groups`]).
    pub fleck_most_triangles: usize,
    /// A triangle hangs in the air when every corner and its middle lie more
    /// than this far over the land and the water of their cell, in game units,
    /// and no object holds it ([`Scene`]).
    pub floating_above: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            buried_below: 128.0,
            shallow_from: 16.0,
            relief_share: 0.5,
            inside_points: 4,
            island_most_triangles: 32,
            island_near: 128.0,
            fleck_most_triangles: 3,
            floating_above: crate::paths_buried::floating::FLOATING_ABOVE,
        }
    }
}

/// What was read of one cell.
pub struct CellInput<'a> {
    /// The meshes of the cell, the version the game uses of each, in a fixed
    /// order. The audit names them by their place in this list.
    pub meshes: &'a [NavmeshShape],
    /// The same meshes in the game's official version, where known: the
    /// yardstick for islands, which the game has on purpose.
    pub official: Option<&'a [NavmeshShape]>,
    /// The things characters walk to or start from, in the cell and a
    /// little beyond it.
    pub anchors: &'a [Anchor],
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
    /// How deep each buried triangle lies: the least depth of its middle and
    /// corners under the land, in whole game units, in the order of
    /// [`Self::buried`]. Tells how far a threshold could be raised.
    pub buried_depths: Vec<i32>,
    /// The triangles inside a solid object, by number.
    pub inside: Vec<u32>,
    /// How many buried triangles are only flecks: stretches of a few
    /// triangles, not called damage.
    pub flecks: u32,
    /// The triangles that lie where a solid object of an unread model
    /// stands, by number.
    pub not_judged: Vec<u32>,
    /// The triangles that hang in the air with nothing under or around them,
    /// by number.
    pub floating: Vec<u32>,
    /// The buried triangles and those inside an object that a cut must leave
    /// alone, by number, with why (they are in [`Self::buried`] or
    /// [`Self::inside`] too): a door, a link, a place characters walk to, a
    /// placed activator, where a character starts, a marker.
    pub protected: Vec<(u32, Reason)>,
    /// How many triangles a surface carries that would otherwise be buried
    /// or inside.
    pub carried: u32,
    /// How many triangles have their middle 16 to 64 units under the land:
    /// the game's normal, never flagged.
    pub shallow: u32,
    /// How many triangles lie under the water of their cell: paths to swim
    /// on, not judged against the land.
    pub wet: u32,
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

    /// How many triangles a cut must leave alone, buried or inside an
    /// object.
    #[must_use]
    pub fn protected(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.protected.len()).sum()
    }

    /// How many damaged triangles a repair may cut: the buried and the
    /// inside ones without those it must leave alone.
    #[must_use]
    pub fn cuttable(&self) -> usize {
        (self.buried() + self.inside()).saturating_sub(self.protected())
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

    /// How many triangles hang in the air.
    #[must_use]
    pub fn floating(&self) -> usize {
        self.meshes.iter().map(|mesh| mesh.floating.len()).sum()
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

    /// Whether anything is flagged here: buried triangles, triangles
    /// inside an object or triangles in the air that nothing holds. A repair
    /// cuts only the first two ([`CellAudit::cuttable`]); the ones in the
    /// air are flagged and told, and left to the check of the place.
    /// Islands are only counted.
    #[must_use]
    pub fn is_damaged(&self) -> bool {
        self.meshes.iter().any(MeshAudit::is_damaged)
    }
}

/// Audits one cell: sorts the triangles of its meshes into classes and
/// finds its islands. Never fails: what cannot be judged is said so, and
/// nonsense in the input (triangles with corners that do not exist, edges
/// beyond the triangles) is skipped.
#[must_use]
pub fn audit_cell(scene: &Scene<'_>, input: &CellInput<'_>) -> CellAudit {
    let rules = scene.rules;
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
            let (class, notes) = scene.class(corners);
            mesh.no_land += u32::from(notes.no_land);
            mesh.wet += u32::from(notes.wet);
            mesh.shallow += u32::from(notes.shallow && class == Class::Healthy);
            match class {
                Class::Healthy => {}
                Class::Carried => mesh.carried += 1,
                Class::Buried => {
                    mesh.buried.push(number);
                    mesh.buried_depths.push(whole_depth(notes.least_depth));
                }
                Class::Inside => mesh.inside.push(number),
                Class::NotJudged => mesh.not_judged.push(number),
                Class::Floating => mesh.floating.push(number),
            }
        }
        groups::settle(shape, &mut mesh, rules);
        audit.meshes.push(mesh);
        audit.islands.extend(islands::islands_of(
            slot,
            shape,
            input.anchors,
            rules.island_near,
            rules.island_most_triangles,
        ));
    }
    refuse_protected(&mut audit, input);
    if let Some(official) = input.official {
        // A mesh only hides its own new islands, not those of its
        // neighbour: the official islands are matched by the mesh's record.
        let mut known: Vec<Island> = Vec::new();
        for (slot, shape) in official.iter().enumerate() {
            known.extend(islands::islands_of(
                slot,
                shape,
                input.anchors,
                rules.island_near,
                rules.island_most_triangles,
            ));
        }
        audit.official_islands = Some(known.iter().filter(|island| island.small).count());
        for island in &mut audit.islands {
            let record = input.meshes.get(island.mesh).map(|shape| &shape.id);
            island.in_official = Some(known.iter().any(|other| {
                official.get(other.mesh).map(|shape| &shape.id) == record
                    && (other.middle[0] - island.middle[0])
                        .hypot(other.middle[1] - island.middle[1])
                        <= rules.island_near
            }));
        }
    }
    audit
}

/// Notes, for every buried triangle and every triangle inside an object,
/// whether a cut must leave it alone and why ([`Protection`]): doors, links,
/// and everything within reach of an anchor. A refused cut stays in the
/// lists of what is damaged; it is only told apart, never dropped.
fn refuse_protected(audit: &mut CellAudit, input: &CellInput<'_>) {
    if audit
        .meshes
        .iter()
        .all(|mesh| mesh.buried.is_empty() && mesh.inside.is_empty())
    {
        return;
    }
    let damaged: Vec<BTreeSet<u32>> = audit
        .meshes
        .iter()
        .map(|mesh| mesh.buried.iter().chain(&mesh.inside).copied().collect())
        .collect();
    let protection = Protection::of_triangles(input.meshes, input.anchors, |slot, number| {
        damaged.get(slot).is_some_and(|set| set.contains(&number))
    });
    for (slot, mesh) in audit.meshes.iter_mut().enumerate() {
        mesh.protected = protection
            .triangles(slot)
            .filter(|(number, _)| damaged.get(slot).is_some_and(|set| set.contains(number)))
            .collect();
    }
}

/// A depth in whole game units, saturating.
#[allow(clippy::cast_possible_truncation)]
fn whole_depth(depth: Option<f64>) -> i32 {
    // Clamped, so the conversion cannot overflow; not a number becomes 0.
    depth.unwrap_or_default().round().clamp(-2.0e9, 2.0e9) as i32
}

/// Whether a model is only drawn and nobody bumps into it: effects (mist,
/// splashes, rapids), the sky and magic. Their boxes are big and stand over
/// the ground, so they must not be handed to the audit as solid objects; the
/// calibration found them to make up most of what could not be judged.
/// `model` is the path below the data directory, as the base objects give
/// it (lower case, `meshes/...`).
#[must_use]
pub fn is_drawn_only(model: &str) -> bool {
    ["meshes/effects/", "meshes/sky/", "meshes/magic/"]
        .iter()
        .any(|prefix| model.starts_with(prefix))
}

/// Whether a model is a piece of the architecture of a ruin, a fort or a
/// tomb seen from outside (`meshes/dungeons/`: Dwemer halls and facades,
/// Nordic towers, walls and dwellings). They are shells with passages: the
/// game's own paths run through their halls by design, so a path inside one
/// is not a path inside a solid. They still carry paths and stand in the way
/// of holes. Meant for objects placed outside; inside, the pieces are the
/// rooms themselves. `model` is the path below the data directory, as the
/// base objects give it (lower case).
#[must_use]
pub fn is_ruin_shell(model: &str) -> bool {
    model.starts_with("meshes/dungeons/")
}
