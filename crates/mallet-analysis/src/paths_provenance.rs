//! Who placed what characters walk to in a place, whose navigation mesh
//! serves it, and what a later mod's override of a mesh is for ("Mallet
//! your world", milestone 1).
//!
//! Where a later plugin (`Y`, the winner) overrides a mesh an earlier mod
//! (`X`) changed, the paths characters use are Y's. Two questions decide
//! whether anything is wrong and what may be done about it:
//!
//! - what does only X's version serve (`S_X`: places characters reach with
//!   X's paths and not with Y's, among those X's author could know), and
//! - what does only Y's version serve (`S_Y`: the same with the roles
//!   swapped)?
//!
//! Y's override is *preventive* where it serves nothing of its own and
//! changes little against the version it was made from (it saved the game's
//! mesh again, or moved a vertex), *own paths* where it serves places or
//! doors only its version reaches or changes much, and *mixed* where both
//! sides serve something. Only a preventive override is repaired by
//! grafting X's paths back, and only after [`obstacle_violations`] found
//! that none of the restored triangles runs through an object or a hole the
//! override respected.
//!
//! The same questions are asked of two plugins' meshes laid over each other
//! ([`stack_provenance`]): what do the first's meshes serve alone, what the
//! second's.

use std::collections::BTreeSet;

use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{NavmeshShape, PlacedDestination};
use mallet_core::paths_between::{LostPlace, PathLocation};
use mallet_core::paths_world::{
    LoserServes, OverrideChange, OverrideClass, PathProvenance, PlacerCount, ServedPlace,
    StackProvenance,
};
use mallet_core::walkway_repair::is_paths_plugin;

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::paths_between::{Plugins, losers, triangles_not_in};
use crate::paths_graft::{Buckets, Graft, in_the_way};
use crate::paths_lost::lost_with;
use crate::paths_origin::origins;
use crate::reachability::{SpotState, spots_reached};
use crate::walkways::{Hidden, Surface};

/// The fewest triangles an override may change and still be taken for a
/// precaution.
const FEW_AT_LEAST: usize = 8;

/// The share of the base's triangles, in hundredths, an override may change
/// and still be taken for a precaution.
const FEW_PERCENT: usize = 5;

/// How near, seen from above in game units, a thing the overriding plugin
/// placed must lie to a change to belong to it.
const OBJECT_NEAR: f64 = 512.0;

/// How far from a stack's triangles, in game units, the places counted
/// for it lie.
const STACK_NEAR: f64 = 1024.0;

/// What the provenance of one mesh is made from.
pub struct MeshInput<'a> {
    /// Every plugin's version of the mesh in load order, the last the one
    /// the game uses.
    pub versions: &'a [&'a NavmeshShape],
    /// The versions the game uses of the meshes around.
    pub neighbours: &'a [&'a NavmeshShape],
    /// The places characters walk to around.
    pub destinations: &'a [PlacedDestination],
    /// Where the mesh lies.
    pub location: &'a PathLocation,
    /// Where the winner's plugin placed things, in game units.
    pub winner_objects: &'a [Point],
    /// What is known of the plugins.
    pub plugins: &'a Plugins<'a>,
    /// Whether a mesh the game uses connects a door.
    pub connected: &'a dyn Fn(&RecordId) -> bool,
}

/// Counts what one plugin placed of `destinations`, most first.
pub fn placers(destinations: &[PlacedDestination]) -> Vec<PlacerCount> {
    let mut counts: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for destination in destinations {
        let count = counts
            .entry(destination.id.plugin.to_lowercase())
            .or_default();
        *count = count.saturating_add(1);
    }
    let mut list: Vec<PlacerCount> = counts
        .into_iter()
        .map(|(plugin, count)| PlacerCount { plugin, count })
        .collect();
    list.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.plugin.cmp(&b.plugin)));
    list
}

/// A place characters walk to, with who placed it and whose version of it
/// the game uses.
fn served(destination: &PlacedDestination) -> ServedPlace {
    ServedPlace {
        object: ObjectRef {
            plugin: destination.id.plugin.clone(),
            local_id: destination.id.local_id,
        },
        kind: destination.kind,
        name: destination.name.clone(),
        placed_by: destination.id.plugin.to_lowercase(),
        moved_by: destination.plugin.to_lowercase(),
        position: destination.position,
    }
}

/// The destinations behind `places`, each once, in a fixed order.
fn served_of(places: &[LostPlace], destinations: &[PlacedDestination]) -> Vec<ServedPlace> {
    let mut out: Vec<ServedPlace> = Vec::new();
    for place in places {
        let found = destinations.iter().find(|destination| {
            destination.id.plugin == place.destination.object.plugin
                && destination.id.local_id == place.destination.object.local_id
        });
        let Some(found) = found else { continue };
        let one = served(found);
        if !out.iter().any(|known| known.object == one.object) {
            out.push(one);
        }
    }
    out.sort_by(|a, b| {
        (&a.object.plugin, a.object.local_id).cmp(&(&b.object.plugin, b.object.local_id))
    });
    out
}

/// What the override `winner` changed against `base`, in numbers.
fn change_of(
    versions: &[&NavmeshShape],
    base: &NavmeshShape,
    winner: &NavmeshShape,
    base_at: usize,
    objects: &[Point],
    plugins: &Plugins<'_>,
) -> OverrideChange {
    let added_keys = triangles_not_in(winner, base);
    let removed_keys = triangles_not_in(base, winner);
    let cut = origins(&[base, winner], None).taken_out.len();
    let base_doors: BTreeSet<&RecordId> = base.doors.iter().map(|(_, door)| door).collect();
    let doors = winner
        .doors
        .iter()
        .filter(|(_, door)| !base_doors.contains(door))
        .count();
    // Things the overriding plugin placed near what it changed.
    let middles: Vec<Point> = added_keys
        .iter()
        .chain(&removed_keys)
        .map(|key| {
            triangle_middle(&key.map(|corner| {
                [
                    f64::from(corner[0]),
                    f64::from(corner[1]),
                    f64::from(corner[2]),
                ]
            }))
        })
        .collect();
    let near = objects
        .iter()
        .filter(|object| {
            middles
                .iter()
                .any(|middle| (middle[0] - object[0]).hypot(middle[1] - object[1]) <= OBJECT_NEAR)
        })
        .count();
    let threshold = FEW_AT_LEAST.max(base.triangles.len() * FEW_PERCENT / 100);
    let against_base = added_keys.len() + removed_keys.len() + cut;
    // A version of the game's that differs from the base by as little.
    let like_official = versions.iter().enumerate().any(|(at, version)| {
        at != base_at
            && (plugins.official)(&version.plugin)
            && triangles_not_in(winner, version).len() + triangles_not_in(version, winner).len()
                == 0
    });
    let count = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    OverrideChange {
        added: count(added_keys.len()),
        removed: count(removed_keys.len()),
        cut: count(cut),
        base_triangles: count(base.triangles.len()),
        doors: count(doors),
        objects_near: count(near),
        few: against_base <= threshold || like_official,
    }
}

/// The class of an override that serves `winner_serves` and whose earlier
/// versions serve `loser_serves` (concept, section 3).
pub fn classify(
    change: &OverrideChange,
    winner_serves: usize,
    loser_serves: usize,
) -> OverrideClass {
    let own = winner_serves > 0 || change.doors > 0 || change.objects_near > 0 || !change.few;
    match (own, loser_serves > 0) {
        (false, _) => OverrideClass::Preventive,
        (true, true) => OverrideClass::Mixed,
        (true, false) => OverrideClass::OwnPaths,
    }
}

/// The provenance of one mesh: `None` where the version the game uses is
/// one of the game's own plugins or Mod Mallet's, or the mesh has only one
/// version.
pub fn provenance(input: &MeshInput<'_>) -> Option<PathProvenance> {
    let (winner, earlier) = input.versions.split_last()?;
    let winner: &NavmeshShape = winner;
    if earlier.is_empty()
        || (input.plugins.official)(&winner.plugin)
        || is_paths_plugin(&winner.plugin)
    {
        return None;
    }
    let loser_at = losers(input.versions, input.plugins);
    // What the winner was made from: the last version before it that is
    // the game's own or one it builds on.
    let base_at = earlier.iter().rposition(|version| {
        (input.plugins.official)(&version.plugin)
            || (input.plugins.builds_on)(&winner.plugin, &version.plugin)
    });
    let base_at = base_at.unwrap_or(0);
    let base: &NavmeshShape = earlier.get(base_at)?;
    let change = change_of(
        input.versions,
        base,
        winner,
        base_at,
        input.winner_objects,
        input.plugins,
    );

    let doors_of = |shape: &NavmeshShape| -> Vec<RecordId> {
        shape
            .doors
            .iter()
            .map(|(_, door)| door.clone())
            .filter(|door| !(input.connected)(door))
            .collect()
    };
    let game_with = |version: &NavmeshShape| -> Vec<NavmeshShape> {
        let mut out: Vec<NavmeshShape> = input
            .neighbours
            .iter()
            .map(|shape| (*shape).clone())
            .collect();
        let mut used = version.clone();
        used.used = true;
        out.push(used);
        out
    };
    let mut winner_places: Vec<LostPlace> = Vec::new();
    let mut loser_serves: Vec<LoserServes> = Vec::new();
    let game_now = game_with(winner);
    for &at in &loser_at {
        let Some(loser) = input.versions.get(at).copied() else {
            continue;
        };
        // S_X: what only the loser's version serves.
        let theirs = lost_with(
            loser,
            input.neighbours,
            &game_now,
            input.destinations,
            &doors_of(loser),
            input.location,
            input.plugins,
        );
        loser_serves.push(LoserServes {
            plugin: loser.plugin.clone(),
            serves: served_of(&theirs, input.destinations),
        });
        // S_Y: the same with the roles swapped.
        let mine = lost_with(
            winner,
            input.neighbours,
            &game_with(loser),
            input.destinations,
            &doors_of(winner),
            input.location,
            input.plugins,
        );
        for place in mine {
            if !winner_places
                .iter()
                .any(|known| known.destination.object == place.destination.object)
            {
                winner_places.push(place);
            }
        }
    }
    let winner_serves = served_of(&winner_places, input.destinations);
    let loser_total: usize = loser_serves.iter().map(|each| each.serves.len()).sum();
    let class = (!loser_at.is_empty()).then(|| classify(&change, winner_serves.len(), loser_total));
    Some(PathProvenance {
        navmesh: winner.id.to_string(),
        winner: winner.plugin.clone(),
        base: Some(base.plugin.clone()),
        class,
        change,
        winner_serves,
        losers: loser_serves,
    })
}

/// What two plugins' meshes lie over each other in: of `used`, the versions
/// the game uses around, those whose mesh `first` or `second` first defined
/// serve what characters walk to near `triangles` when they reach it with
/// them and not without them.
pub fn stack_provenance(
    used: &[NavmeshShape],
    destinations: &[PlacedDestination],
    first: &str,
    second: &str,
    game: bool,
    triangles: &[[[i32; 3]; 3]],
) -> StackProvenance {
    let near: Vec<&PlacedDestination> = destinations
        .iter()
        .filter(|destination| {
            triangles.iter().flatten().any(|corner| {
                let (dx, dy) = (
                    f64::from(corner[0] - destination.position[0]),
                    f64::from(corner[1] - destination.position[1]),
                );
                dx.hypot(dy) <= STACK_NEAR
            })
        })
        .collect();
    let owned: Vec<PlacedDestination> = near
        .iter()
        .map(|destination| (*destination).clone())
        .collect();
    let spots: Vec<Point> = owned
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect();
    let all = spots_reached(used, &owned, &spots);
    let without = |plugin: &str| {
        let kept: Vec<&NavmeshShape> = used
            .iter()
            .filter(|shape| !shape.id.plugin.eq_ignore_ascii_case(plugin))
            .collect();
        spots_reached(kept, &owned, &spots)
    };
    let (no_first, no_second) = (without(first), without(second));
    let (mut first_serves, mut second_serves, mut redundant) = (Vec::new(), Vec::new(), 0u32);
    for (index, destination) in owned.iter().enumerate() {
        let reached = |states: &[SpotState]| states.get(index) == Some(&SpotState::Reached);
        if !reached(&all) {
            continue;
        }
        match (reached(&no_first), reached(&no_second)) {
            (false, true) => first_serves.push(served(destination)),
            (true, false) => second_serves.push(served(destination)),
            (true, true) => redundant = redundant.saturating_add(1),
            // Only both together reach it.
            (false, false) => {
                first_serves.push(served(destination));
                second_serves.push(served(destination));
            }
        }
    }
    StackProvenance {
        first: first.to_owned(),
        second: second.to_owned(),
        game,
        first_serves,
        second_serves,
        redundant,
    }
}

/// Why a restored triangle must not stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// It stands on, or a wall runs through, an object the override
    /// respected or placed.
    Object,
    /// It lies where the override took the base's paths out: a hole it
    /// kept on purpose.
    Hole,
}

/// A restored triangle that runs through something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Its number in the mesh as grafted.
    pub number: u32,
    /// Its number in the loser's version, if it is the loser's own;
    /// `None` for a triangle laid in a gap between the two borders.
    pub from_loser: Option<u32>,
    /// What it runs through.
    pub obstacle: Obstacle,
}

/// The triangles `graft` restores that run through an object the winner
/// respected or through a hole it made on purpose: the check of the
/// provenance, kept behind this one function so that the audit of
/// navigation meshes can take its place.
///
/// `objects` are the objects that stand there now, `made_with` the part of
/// them the loser's own paths were made with; `holes` the triangles of the
/// versions the winner was made from that it took out. A triangle an object
/// carries (the paths lie on it, as on a rock's top) is no violation.
/// `winner_triangles` is how many triangles the winner's version has: what
/// comes after them is the graft's.
pub fn obstacle_violations(
    graft: &Graft,
    winner_triangles: usize,
    objects: &[Hidden<'_>],
    made_with: &[Hidden<'_>],
    holes: &[[Point; 3]],
) -> Vec<Violation> {
    let surfaces: Vec<Surface> = objects.iter().filter_map(Surface::of).collect();
    let own_surfaces: Vec<Surface> = made_with.iter().filter_map(Surface::of).collect();
    let mut hole_buckets = Buckets::default();
    for hole in holes {
        hole_buckets.add(*hole);
    }
    let mut found = Vec::new();
    let first = u32::try_from(winner_triangles).unwrap_or(u32::MAX);
    for (number, triangle) in (0u32..).zip(&graft.after.triangles) {
        if number < first || graft.cut.iter().any(|(piece, _)| *piece == number) {
            continue;
        }
        let Some(corners) = mesh_corners(&graft.after, *triangle) else {
            continue;
        };
        let from_loser = graft
            .grafted
            .iter()
            .find(|(_, at)| *at == number)
            .map(|(from, _)| *from);
        let middle = triangle_middle(&corners);
        // The loser's own triangles were laid with its own objects; a
        // triangle laid in a gap is new ground that every object counts for.
        let against: Box<dyn Iterator<Item = &Surface>> = if from_loser.is_some() {
            Box::new(surfaces.iter())
        } else {
            Box::new(surfaces.iter().chain(&own_surfaces))
        };
        let blocked = against
            .filter(|surface| !surface.carries_anywhere(middle))
            .any(|surface| in_the_way(surface, corners));
        if blocked {
            found.push(Violation {
                number,
                from_loser,
                obstacle: Obstacle::Object,
            });
        } else if hole_buckets.overlaps(&corners) {
            found.push(Violation {
                number,
                from_loser,
                obstacle: Obstacle::Hole,
            });
        }
    }
    found
}

/// The triangles of `known` (the versions the winner was made from) that
/// `winner` does not have: the holes it made, by their corners.
pub fn holes_of(winner: &NavmeshShape, known: &[&NavmeshShape]) -> Vec<[Point; 3]> {
    let mut out = Vec::new();
    for version in known {
        for key in triangles_not_in(version, winner) {
            out.push(key.map(|corner| {
                [
                    f64::from(corner[0]),
                    f64::from(corner[1]),
                    f64::from(corner[2]),
                ]
            }));
        }
    }
    out
}

#[cfg(test)]
mod tests;
