//! Paths that hang in the air and paths on the sea floor ("Mallet your world",
//! nonsense meshes, 2026-12-19).
//!
//! Two more kinds of paths that serve nothing, found the way buried ones are
//! and left alone for the same reasons:
//!
//! - **Floating**: every corner and the middle of a triangle lie more than
//!   [`FLOATING_ABOVE`] over the land and the water of their cell and no object
//!   holds it: no floor of a model under or beside it ([`held`]), no door, no
//!   link, nothing characters walk to or start from within reach. The city
//!   walls of Windhelm, Solitude's arch and the ledges on mountains are held
//!   by models (a floor of the world is no land), and the game has some paths in
//!   the air of its own that nothing leads to; only what a mod made or changed
//!   is offered (the audit compares with the game alone).
//! - **On the sea floor**: a net under the water that lies within
//!   [`SWIM_DEPTH`] of the land is for swimming. It is never cut, whoever made
//!   it ([`swim_guard`]); only paths far under the sea floor, parked there by a
//!   mod (the paths of Dawnguard around Castle Volkihar moved to 30,000 units
//!   under), are buried.
//!
//! Which triangles hang is known without the objects ([`hanging`]); which of
//! them an object holds is known with them ([`floating`]).

use std::collections::BTreeSet;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};
use mallet_core::facts::objects::Place;

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::navmesh_audit::{Reason, distance_to};
use crate::walkways::{Ground, Hidden, Surface};

use super::{Buried, DOOR_RADIUS, PLACE_HEIGHT, PROTECT_RADIUS, Protection, anchor_point, flat};

/// How far over the land and the water, in game units, all of a triangle must
/// lie to hang in the air.
pub const FLOATING_ABOVE: f64 = 300.0;

/// How far to the side of a triangle in the air, in game units, an object
/// still holds it.
pub const HELD_REACH: f64 = 96.0;

/// How far over the top of an object, in game units, a triangle may hang and
/// still be held by it.
pub const HELD_ABOVE: f64 = 192.0;

/// How far under the land, in game units, a net under the water may lie and
/// still be one on the sea floor, for swimming. Deeper is parked.
pub const SWIM_DEPTH: f64 = 1000.0;

/// How far from the paths in the air, in game units, the objects are looked at
/// that may hold them: the models of mountains and city walls are large and
/// stand far from the places that rest on them.
pub const HELD_LOOKS: f64 = 4096.0;

/// The worldspaces underground, whose land is no floor to measure against.
const UNDERGROUND_WORLDS: &[&str] = &["Blackreach"];

/// Whether the mesh lies in a world underground by the name its place gives.
fn is_underground(shape: &NavmeshShape) -> bool {
    shape
        .place_name
        .as_deref()
        .and_then(|place| place.rsplit_once(' '))
        .is_some_and(|(world, _)| {
            UNDERGROUND_WORLDS
                .iter()
                .any(|known| world.eq_ignore_ascii_case(known))
        })
}

/// What the triangles in the air of one mesh come to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Floating {
    /// How many triangles hang in the air with nothing holding them.
    pub floating: usize,
    /// How many hang over the ground but are held by an object.
    pub held: usize,
    /// The objects that hold them, by their place in the list asked, with how
    /// many triangles each holds first.
    pub holders: std::collections::BTreeMap<usize, usize>,
    /// How many hang in the air in the game's own version of the mesh too:
    /// the game's, never offered.
    pub game_own: usize,
    /// The triangles to cut, by number.
    pub candidates: Vec<u32>,
    /// The triangles left alone, with the strongest reason each.
    pub refused: Vec<(u32, Reason)>,
    /// The triangles that only a link keeps.
    pub pending: Vec<u32>,
}

/// The triangles of the mesh at `mesh` whose every corner and middle lie more
/// than [`FLOATING_ABOVE`] over the land and the water of their cell, by
/// number: those that may hang in the air, before the objects are asked.
/// Interiors, worlds underground and triangles over land that was not read
/// have none.
#[must_use]
pub fn hanging(near: &NearHidden, mesh: usize) -> Vec<u32> {
    let Some(shape) = near.navmeshes.get(mesh).filter(|shape| shape.used) else {
        return Vec::new();
    };
    let Place::Exterior { worldspace } = &shape.place else {
        return Vec::new();
    };
    if is_underground(shape) {
        return Vec::new();
    }
    let ground = Ground::new(near);
    let mut out = Vec::new();
    for (number, triangle) in (0u32..).zip(&shape.triangles) {
        let Some(corners) = mesh_corners(shape, *triangle) else {
            continue;
        };
        let middle = triangle_middle(&corners);
        let high = [corners[0], corners[1], corners[2], middle]
            .iter()
            .all(|point| {
                ground
                    .height(worldspace, point[0], point[1])
                    .is_some_and(|land| {
                        let floor = ground
                            .water(worldspace, point[0], point[1])
                            .map_or(land, |water| water.max(land));
                        point[2] - floor > FLOATING_ABOVE
                    })
            });
        if high {
            out.push(number);
        }
    }
    out
}

/// Whether a surface holds a triangle with these points: it lies under or
/// beside one of them (within [`HELD_REACH`]) and the point is not more than
/// [`HELD_ABOVE`] over its top.
pub(crate) fn held(surfaces: &[(usize, Surface)], points: &[Point; 4]) -> Option<usize> {
    surfaces.iter().find_map(|(at, surface)| {
        let (least, most) = surface.bounds();
        points
            .iter()
            .any(|point| {
                surface.covers(point[0], point[1], HELD_REACH)
                    && point[2] >= least[2] - HELD_REACH
                    && point[2] <= most[2] + HELD_ABOVE
            })
            .then_some(*at)
    })
}

/// The triangles of the mesh at `mesh` that hang in the air with `objects`
/// (the objects that stand around, with their models) asked, and what becomes
/// of them: cut, or left alone where a door, a link, a place characters walk to
/// or something that triggers something hangs on them ([`Protection`]).
/// What the game's own version of the mesh has in the air too is the game's:
/// `is_official` tells its plugins, and it is counted and never offered.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn floating(
    near: &NearHidden,
    mesh: usize,
    objects: &[Hidden<'_>],
    protection: &Protection<'_>,
    is_official: &dyn Fn(&str) -> bool,
) -> Floating {
    let mut out = Floating::default();
    let hanging = hanging(near, mesh);
    let Some(shape) = near.navmeshes.get(mesh).filter(|_| !hanging.is_empty()) else {
        return out;
    };
    if is_official(&shape.plugin) {
        out.game_own = hanging.len();
        return out;
    }
    let known: BTreeSet<[[i32; 3]; 3]> = near
        .navmeshes
        .iter()
        .filter(|other| other.id == shape.id && is_official(&other.plugin))
        .flat_map(|other| {
            (0u32..)
                .zip(&other.triangles)
                .map(move |(_, triangle)| (other, triangle))
        })
        .filter_map(|(other, triangle)| sorted_corners(other, *triangle))
        .collect();
    let surfaces: Vec<(usize, Surface)> = objects
        .iter()
        .enumerate()
        .filter_map(|(at, object)| Some((at, Surface::of(object)?)))
        .collect();
    let door_numbers: BTreeSet<u32> = shape.doors.iter().map(|(number, _)| *number).collect();
    let door_middles: Vec<Point> = shape
        .doors
        .iter()
        .filter_map(|(number, _)| {
            let corners = shape.triangles.get(usize::try_from(*number).ok()?)?;
            Some(triangle_middle(&mesh_corners(shape, *corners)?))
        })
        .collect();
    let linked_to: BTreeSet<u32> = near
        .navmeshes
        .iter()
        .filter(|other| other.used && other.id != shape.id)
        .flat_map(|other| other.edges.iter().flatten())
        .filter_map(|beyond| match beyond {
            Beyond::Link { navmesh, triangle } if *navmesh == shape.id => Some(*triangle),
            _ => None,
        })
        .collect();
    for number in hanging {
        let Some(corners) = usize::try_from(number)
            .ok()
            .and_then(|index| shape.triangles.get(index))
            .and_then(|triangle| mesh_corners(shape, *triangle))
        else {
            continue;
        };
        if shape
            .triangles
            .get(usize::try_from(number).unwrap_or(usize::MAX))
            .and_then(|triangle| sorted_corners(shape, *triangle))
            .is_some_and(|key| known.contains(&key))
        {
            out.game_own += 1;
            continue;
        }
        let middle = triangle_middle(&corners);
        let points = [corners[0], corners[1], corners[2], middle];
        if let Some(holder) = held(&surfaces, &points) {
            out.held += 1;
            *out.holders.entry(holder).or_default() += 1;
            continue;
        }
        out.floating += 1;
        let leads_on = shape
            .edges
            .get(usize::try_from(number).unwrap_or(usize::MAX))
            .is_some_and(|edges| {
                edges
                    .iter()
                    .any(|beyond| matches!(beyond, Beyond::Link { .. }))
            });
        let mut why: Vec<Reason> = Vec::new();
        if door_numbers.contains(&number) {
            why.push(Reason::Door);
        }
        if leads_on {
            why.push(Reason::Linked);
        }
        if linked_to.contains(&number) {
            why.push(Reason::LinkedTo);
        }
        if door_middles
            .iter()
            .any(|door| flat(*door, middle) <= DOOR_RADIUS)
        {
            why.push(Reason::NextToDoor);
        }
        if protection.points.iter().any(|point| {
            flat(*point, middle) <= PROTECT_RADIUS && (point[2] - middle[2]).abs() <= PLACE_HEIGHT
        }) {
            why.push(Reason::Place);
        }
        why.extend(
            protection
                .anchors
                .iter()
                .filter(|anchor| distance_to(&corners, anchor_point(anchor)) <= anchor.radius())
                .map(|anchor| Reason::Near(anchor.kind)),
        );
        match why.iter().copied().min() {
            Some(reason) => {
                out.refused.push((number, reason));
                if why
                    .iter()
                    .all(|reason| matches!(reason, Reason::Linked | Reason::LinkedTo))
                {
                    out.pending.push(number);
                }
            }
            None => out.candidates.push(number),
        }
    }
    out
}

/// The corners of a triangle, in a fixed order, to tell it from another.
fn sorted_corners(shape: &NavmeshShape, triangle: [u32; 3]) -> Option<[[i32; 3]; 3]> {
    let at = |corner: u32| shape.vertices.get(usize::try_from(corner).ok()?).copied();
    let mut corners = [at(triangle[0])?, at(triangle[1])?, at(triangle[2])?];
    corners.sort_unstable();
    Some(corners)
}

/// Takes the triangles of a net on the sea floor out of what is to be cut: a
/// triangle whose middle lies under the water of its cell and not more than
/// [`SWIM_DEPTH`] under the land is for swimming ([`Reason::Water`]), whoever
/// made it. Deeper ones are parked and stay as they are.
///
/// That holds for the triangles only a link keeps too ([`Buried::pending`]):
/// one of the sea floor no longer waits for its far side, so
/// [`super::parts::dead_parts`] cannot free it, and what leads onto it across
/// a border stays with it. It is then left alone for swimming, not for its
/// link, and is told so: the link was only why it waited. The guard is
/// therefore asked last, after everything that fills the two lists. Returns
/// how many triangles were taken out of them.
pub fn swim_guard(near: &NearHidden, mesh: usize, found: &mut Buried) -> usize {
    let Some(shape) = near.navmeshes.get(mesh).filter(|shape| shape.used) else {
        return 0;
    };
    let Place::Exterior { worldspace } = &shape.place else {
        return 0;
    };
    let ground = Ground::new(near);
    let mut kept = Vec::with_capacity(found.candidates.len());
    let mut taken = 0;
    for number in std::mem::take(&mut found.candidates) {
        if swims(&ground, worldspace, shape, number) {
            found.refused.push((number, Reason::Water));
            found.protected += 1;
            taken += 1;
        } else {
            kept.push(number);
        }
    }
    found.candidates = kept;
    // A triangle only a link keeps is among the protected ones already: it
    // stops waiting to be freed, and its reason is the water from now on (a
    // link is all that was told of it, since nothing else keeps it).
    let (swimming, waiting): (Vec<u32>, Vec<u32>) = std::mem::take(&mut found.pending)
        .into_iter()
        .partition(|number| swims(&ground, worldspace, shape, *number));
    found.pending = waiting;
    for (number, reason) in &mut found.refused {
        if matches!(reason, Reason::Linked | Reason::LinkedTo) && swimming.contains(number) {
            *reason = Reason::Water;
        }
    }
    taken + swimming.len()
}

/// Whether the triangle `number` of `shape` belongs to a net on the sea
/// floor: its middle lies under the water of its cell and not more than
/// [`SWIM_DEPTH`] under the land. A triangle that cannot be read, or whose
/// land was not read, does not.
fn swims(ground: &Ground<'_>, world: &RecordId, shape: &NavmeshShape, number: u32) -> bool {
    usize::try_from(number)
        .ok()
        .and_then(|index| shape.triangles.get(index))
        .and_then(|triangle| mesh_corners(shape, *triangle))
        .map(|corners| triangle_middle(&corners))
        .is_some_and(|middle| {
            ground
                .water(world, middle[0], middle[1])
                .is_some_and(|water| middle[2] < water)
                && ground
                    .height(world, middle[0], middle[1])
                    .is_some_and(|land| land - middle[2] <= SWIM_DEPTH)
        })
}

/// Puts what [`floating`] found into what was found of the same mesh as buried:
/// the triangles to cut, the reasons and the links that alone keep one.
pub fn merge(found: &mut Buried, floating: &Floating) {
    found.candidates.extend(&floating.candidates);
    found.candidates.sort_unstable();
    found.candidates.dedup();
    found.pending.extend(&floating.pending);
    found.pending.sort_unstable();
    found.pending.dedup();
    found.refused.extend(floating.refused.iter().copied());
    found.refused.sort_unstable_by_key(|(number, _)| *number);
    found.protected += floating.refused.len();
}

#[cfg(test)]
#[allow(clippy::assert_is_empty)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::models::ModelMesh;
    use mallet_core::facts::navmeshes::GroundCell;
    use mallet_core::facts::objects::{Bounds, PlacedObject};
    use proptest::prelude::*;

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn world() -> RecordId {
        id("skyrim.esm", 0x3C)
    }

    fn land(height: i32, water: Option<i32>) -> GroundCell {
        GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![height; 33 * 33],
            water,
        }
    }

    /// A mesh of one square of two triangles, 100 units wide, at height `z`.
    fn square(number: u32, plugin: &str, z: i32) -> NavmeshShape {
        NavmeshShape {
            id: id("skyrim.esm", number),
            plugin: plugin.to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: world(),
            },
            place_name: Some("Tamriel 0,0".to_owned()),
            vertices: vec![[100, 100, z], [200, 100, z], [200, 200, z], [100, 200, z]],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            edges: vec![
                [Beyond::Triangle(1), Beyond::Nothing, Beyond::Nothing],
                [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
            ],
            doors: Vec::new(),
        }
    }

    fn near(shapes: Vec<NavmeshShape>, height: i32, water: Option<i32>) -> NearHidden {
        NearHidden {
            navmeshes: shapes,
            ground: vec![land(height, water)],
        }
    }

    fn nothing() -> Protection<'static> {
        Protection::default()
    }

    fn mod_only(plugin: &str) -> bool {
        plugin.eq_ignore_ascii_case("Skyrim.esm")
    }

    fn rock(position: [i32; 3]) -> (PlacedObject, Bounds) {
        (
            PlacedObject {
                id: id("rocks.esp", 0x800),
                plugin: "Rocks.esp".to_owned(),
                base: id("rocks.esp", 0x801),
                place: Place::Exterior {
                    worldspace: world(),
                },
                position,
                rotation: [0; 3],
                scale: 1000,
                persistent: false,
                large: false,
                moved: None,
            },
            Bounds {
                min: [-300, -300, -50],
                max: [300, 300, 50],
            },
        )
    }

    #[test]
    fn a_path_high_over_the_land_hangs_and_one_close_over_it_does_not() {
        let high = near(vec![square(0x10, "Mod.esp", 800)], 0, None);
        assert_eq!(hanging(&high, 0), vec![0, 1]);
        let low = near(vec![square(0x10, "Mod.esp", 200)], 0, None);
        assert!(hanging(&low, 0).is_empty());
    }

    #[test]
    fn over_the_water_means_over_its_surface_and_the_land_under_it_does_not_count() {
        // Land at the sea floor, water at 0: a path at 200 lies on the sea,
        // one at 800 hangs over it.
        let sea = near(vec![square(0x10, "Mod.esp", 200)], -5000, Some(0));
        assert!(hanging(&sea, 0).is_empty());
        let air = near(vec![square(0x10, "Mod.esp", 800)], -5000, Some(0));
        assert_eq!(hanging(&air, 0).len(), 2);
    }

    #[test]
    fn nothing_hangs_where_the_land_is_not_known_or_inside() {
        let mut shape = square(0x10, "Mod.esp", 800);
        let nowhere = NearHidden {
            navmeshes: vec![shape.clone()],
            ground: Vec::new(),
        };
        assert!(hanging(&nowhere, 0).is_empty());
        shape.place = Place::Interior {
            cell: id("mod.esp", 0x20),
        };
        assert!(hanging(&near(vec![shape], 0, None), 0).is_empty());
    }

    #[test]
    fn no_floor_is_judged_in_a_world_underground() {
        let mut shape = square(0x10, "Mod.esp", 800);
        shape.place_name = Some("Blackreach 0,0".to_owned());
        assert!(hanging(&near(vec![shape], 0, None), 0).is_empty());
    }

    #[test]
    fn paths_in_the_air_that_nothing_holds_are_cut() {
        let found = floating(
            &near(vec![square(0x10, "Mod.esp", 800)], 0, None),
            0,
            &[],
            &nothing(),
            &mod_only,
        );
        assert_eq!(found.floating, 2);
        assert_eq!(found.candidates, vec![0, 1]);
        assert!(found.refused.is_empty());
    }

    #[test]
    fn an_object_with_a_floor_under_the_paths_holds_them() {
        let (object, bounds) = rock([150, 150, 780]);
        let hidden = [Hidden {
            object: &object,
            mesh: None::<&ModelMesh>,
            bounds: Some(&bounds),
            kind: None,
        }];
        let found = floating(
            &near(vec![square(0x10, "Mod.esp", 800)], 0, None),
            0,
            &hidden,
            &nothing(),
            &mod_only,
        );
        assert_eq!(found.floating, 0);
        assert_eq!(found.held, 2);
        assert!(found.candidates.is_empty());
        assert_eq!(found.holders.get(&0), Some(&2));
    }

    #[test]
    fn an_object_far_to_the_side_or_far_below_holds_nothing() {
        for position in [[5000, 150, 780], [150, 150, 100]] {
            let (object, bounds) = rock(position);
            let hidden = [Hidden {
                object: &object,
                mesh: None::<&ModelMesh>,
                bounds: Some(&bounds),
                kind: None,
            }];
            let found = floating(
                &near(vec![square(0x10, "Mod.esp", 800)], 0, None),
                0,
                &hidden,
                &nothing(),
                &mod_only,
            );
            assert_eq!(found.floating, 2, "{position:?}");
        }
    }

    #[test]
    fn what_hangs_on_a_floating_path_keeps_it() {
        // A door on the first triangle.
        let mut with_door = square(0x10, "Mod.esp", 800);
        with_door.doors.push((0, id("skyrim.esm", 0x99)));
        let found = floating(
            &near(vec![with_door], 0, None),
            0,
            &[],
            &nothing(),
            &mod_only,
        );
        assert_eq!(found.floating, 2);
        assert!(found.candidates.is_empty());
        assert_eq!(found.refused.len(), 2);
        // A place characters walk to within reach.
        let points = [[150.0, 150.0, 800.0]];
        let protection = Protection {
            points: &points,
            anchors: &[],
        };
        let found = floating(
            &near(vec![square(0x10, "Mod.esp", 800)], 0, None),
            0,
            &[],
            &protection,
            &mod_only,
        );
        assert!(found.candidates.is_empty());
        assert_eq!(found.refused.len(), 2);
    }

    #[test]
    fn a_link_alone_keeps_a_triangle_waiting() {
        let mut linked = square(0x10, "Mod.esp", 800);
        linked.edges[0][1] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 4,
        };
        let found = floating(&near(vec![linked], 0, None), 0, &[], &nothing(), &mod_only);
        assert_eq!(found.candidates, vec![1]);
        assert_eq!(found.pending, vec![0]);
    }

    #[test]
    fn what_the_game_has_in_the_air_is_never_offered() {
        // The game's own version.
        let own = near(vec![square(0x10, "Skyrim.esm", 800)], 0, None);
        let found = floating(&own, 0, &[], &nothing(), &mod_only);
        assert_eq!(found.game_own, 2);
        assert!(found.candidates.is_empty());
        // A mod's re-save with the same corners is the game's too; a moved
        // corner is the mod's.
        let game = square(0x10, "Skyrim.esm", 800);
        let mut saved = square(0x10, "Mod.esp", 800);
        let mut moved = game.clone();
        moved.used = false;
        saved.used = true;
        let same = near(vec![moved.clone(), saved.clone()], 0, None);
        let found = floating(&same, 1, &[], &nothing(), &mod_only);
        assert_eq!(found.game_own, 2);
        assert!(found.candidates.is_empty());
        if let Some(corner) = saved.vertices.get_mut(2) {
            corner[2] = 900;
        }
        let changed = near(vec![moved, saved], 0, None);
        let found = floating(&changed, 1, &[], &nothing(), &mod_only);
        assert!(found.game_own < 2);
        assert!(!found.candidates.is_empty());
    }

    #[test]
    fn a_net_on_the_sea_floor_is_never_cut_but_one_parked_far_under_is() {
        // Sea floor at -5000, water at 0: a net at -4900 is for swimming.
        let mut shallow = Buried {
            candidates: vec![0, 1],
            ..Buried::default()
        };
        let swimming = near(vec![square(0x10, "Mod.esp", -5100)], -5000, Some(0));
        assert_eq!(swim_guard(&swimming, 0, &mut shallow), 2);
        assert!(shallow.candidates.is_empty());
        assert_eq!(shallow.protected, 2);
        assert!(
            shallow
                .refused
                .iter()
                .all(|(_, reason)| *reason == Reason::Water)
        );
        // Parked 25,000 units under the sea floor.
        let mut parked = Buried {
            candidates: vec![0, 1],
            ..Buried::default()
        };
        let far = near(vec![square(0x10, "Mod.esp", -30000)], -5000, Some(0));
        assert_eq!(swim_guard(&far, 0, &mut parked), 0);
        assert_eq!(parked.candidates, vec![0, 1]);
        // Under dry land the guard does nothing.
        let mut dry = Buried {
            candidates: vec![0, 1],
            ..Buried::default()
        };
        let buried = near(vec![square(0x10, "Mod.esp", -500)], 0, None);
        assert_eq!(swim_guard(&buried, 0, &mut dry), 0);
    }

    /// Two meshes whose first triangles lead onto each other across a border,
    /// at height `z`, with what [`super::super::buried`] would find in each
    /// where nothing but the link holds the first triangle.
    fn linked_pair(z: i32) -> (Vec<NavmeshShape>, Vec<Buried>) {
        let mut shapes = vec![square(0x10, "Mod.esp", z), square(0x11, "Mod.esp", z)];
        let ids: Vec<RecordId> = shapes.iter().map(|shape| shape.id.clone()).collect();
        for (shape, other) in shapes.iter_mut().zip(ids.iter().rev()) {
            shape.edges[0][1] = Beyond::Link {
                navmesh: other.clone(),
                triangle: 0,
            };
        }
        let found = Buried {
            triangles: 2,
            buried: 2,
            protected: 1,
            candidates: vec![1],
            refused: vec![(0, Reason::Linked)],
            pending: vec![0],
            ..Buried::default()
        };
        (shapes, vec![found.clone(), found])
    }

    /// What is cut in the end of `shapes` with `founds`, by mesh.
    fn cut_in_the_end(
        shapes: &[NavmeshShape],
        founds: &[Buried],
    ) -> std::collections::BTreeMap<RecordId, BTreeSet<u32>> {
        let list: Vec<crate::paths_buried::parts::PartMesh<'_>> = shapes
            .iter()
            .zip(founds)
            .map(|(shape, buried)| crate::paths_buried::parts::PartMesh { shape, buried })
            .collect();
        crate::paths_buried::parts::dead_parts(&list).cut
    }

    #[test]
    fn a_net_on_the_sea_floor_that_only_a_link_keeps_is_not_freed_across_a_border() {
        // Sea floor at -5000, water at 0, the nets 100 under the sea floor.
        let (shapes, mut founds) = linked_pair(-5100);
        // Without the guard the two triangles free each other: the hole.
        assert_eq!(
            cut_in_the_end(&shapes, &founds)
                .values()
                .map(BTreeSet::len)
                .sum::<usize>(),
            4
        );
        let sea = near(shapes.clone(), -5000, Some(0));
        for (mesh, found) in founds.iter_mut().enumerate() {
            assert_eq!(swim_guard(&sea, mesh, found), 2);
            assert!(found.candidates.is_empty());
            assert!(found.pending.is_empty());
            // Both are still told as left alone, each once, and for
            // swimming: the link was only why they waited.
            assert_eq!(found.protected, 2);
            assert_eq!(found.refused.len(), 2);
            assert!(
                found
                    .refused
                    .iter()
                    .all(|(_, reason)| *reason == Reason::Water),
                "{:?}",
                found.refused
            );
        }
        // Nothing of the sea floor is in the final cut.
        assert!(cut_in_the_end(&shapes, &founds).is_empty());
    }

    #[test]
    fn parked_paths_far_under_the_sea_floor_are_still_freed_across_a_border() {
        let (shapes, mut founds) = linked_pair(-30000);
        let sea = near(shapes.clone(), -5000, Some(0));
        for (mesh, found) in founds.iter_mut().enumerate() {
            assert_eq!(swim_guard(&sea, mesh, found), 0);
        }
        let cut = cut_in_the_end(&shapes, &founds);
        assert_eq!(cut.values().map(BTreeSet::len).sum::<usize>(), 4);
    }

    #[test]
    fn what_stays_for_swimming_keeps_what_leads_onto_it_across_a_border() {
        // One mesh on the sea floor, its neighbour parked far under it: the
        // parked triangle that leads onto the net stays with it.
        let (mut shapes, mut founds) = linked_pair(-30000);
        if let Some(shape) = shapes.first_mut() {
            for corner in &mut shape.vertices {
                corner[2] = -5100;
            }
        }
        let sea = near(shapes.clone(), -5000, Some(0));
        for (mesh, found) in founds.iter_mut().enumerate() {
            swim_guard(&sea, mesh, found);
        }
        let cut = cut_in_the_end(&shapes, &founds);
        assert_eq!(cut.get(&id("skyrim.esm", 0x10)), None);
        assert_eq!(cut.get(&id("skyrim.esm", 0x11)), Some(&BTreeSet::from([1])));
    }

    #[test]
    fn what_hangs_joins_what_is_buried() {
        let mut found = Buried {
            candidates: vec![5],
            protected: 1,
            refused: vec![(3, Reason::Door)],
            ..Buried::default()
        };
        let air = Floating {
            candidates: vec![1, 5],
            refused: vec![(2, Reason::Place)],
            pending: vec![7],
            ..Floating::default()
        };
        merge(&mut found, &air);
        assert_eq!(found.candidates, vec![1, 5]);
        assert_eq!(found.pending, vec![7]);
        assert_eq!(found.refused.len(), 2);
        assert_eq!(found.protected, 2);
    }

    proptest! {
        #[test]
        fn nothing_panics_on_any_soup_of_triangles(
            vertices in proptest::collection::vec((-3000i32..3000, -3000i32..3000, -3000i32..3000), 0..12),
            triangles in proptest::collection::vec((0u32..16, 0u32..16, 0u32..16), 0..12),
            water in proptest::option::of(-3000i32..3000),
        ) {
            let mut shape = square(0x10, "Mod.esp", 0);
            shape.vertices = vertices.iter().map(|(x, y, z)| [*x, *y, *z]).collect();
            shape.triangles = triangles.iter().map(|(a, b, c)| [*a, *b, *c]).collect();
            shape.edges = vec![[Beyond::Triangle(99), Beyond::Nothing, Beyond::Nothing]; 3];
            let world = near(vec![shape], 0, water);
            let mut found = Buried { candidates: vec![0, 1, 2, 77], ..Buried::default() };
            let _ = floating(&world, 0, &[], &nothing(), &mod_only);
            let _ = hanging(&world, 0);
            let _ = swim_guard(&world, 0, &mut found);
        }
    }
}
