//! Whether characters lose anything where a later plugin's navigation mesh
//! replaces an earlier mod's (ADR 0097).
//!
//! Most of the meshes that mods replace for each other still work: the
//! later version was made from the game's paths, the earlier mod changed a
//! few triangles beside a fence, and characters still get everywhere. Only
//! where something demonstrably breaks does a mesh need attention. So each
//! mesh is looked at twice with the paths around it: with the loser's
//! version, as its author made it, and with the version the game uses.
//! What characters reach in the first and not in the second is lost (ADR
//! 0059): a door no path leads through any more, a bed or work place whose
//! ground is gone, a place no way leads to.

use std::collections::{BTreeMap, HashMap};

use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{BetweenMods, NavmeshShape, PlacedDestination};
use mallet_core::facts::objects::Place;
use mallet_core::paths_between::{LostHow, LostPlace, PathFixRefusal, PathLocation, PathState};
use mallet_core::reach::Destination;
use mallet_core::walkway_repair::is_paths_plugin;

use crate::paths_between::{
    DoorAttach, Fix, Plan, Plugins, doors_plan, losers, lost_doors, plan, unchanged,
};
use crate::reachability::{Outcome, SpotState, door_check, reach_spots, reachability};

/// Game units per cell side.
const CELL: i32 = 4096;

/// What one mesh between mods does to the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnosis {
    /// Broken, or still working; never [`PathState::Repaired`], which only
    /// the versions tell.
    pub state: PathState,
    /// How many places each loser's version leads to that the game's does
    /// not, by the loser.
    pub lost_by: BTreeMap<String, usize>,
    /// Whether the check of ADR 0093 offers a repair.
    pub repairable: bool,
    /// The plugins whose versions are the same as the one before them,
    /// triangle for triangle and door for door: they saved the mesh again
    /// and changed nothing, so they are no losers.
    pub unchanged: Vec<String>,
}

impl Diagnosis {
    fn unchecked() -> Self {
        Self {
            state: PathState::Unchecked,
            lost_by: BTreeMap::new(),
            repairable: false,
            unchanged: Vec::new(),
        }
    }
}

/// The paths around the meshes between mods, sorted by cell, to look at
/// one mesh after the other.
pub struct Around<'a> {
    between: &'a BetweenMods,
    /// The versions in each outside cell, by worldspace (lower case) and
    /// cell, as places in [`BetweenMods::near`], in load order.
    outside: HashMap<(String, i32, i32), Vec<usize>>,
    /// The versions in each inside cell, by its internal name in lower
    /// case.
    inside: HashMap<String, Vec<usize>>,
    /// The destinations by the place they lie in and, outside, their cell.
    destinations: HashMap<(&'a Place, i32, i32), Vec<usize>>,
}

impl<'a> Around<'a> {
    /// Sorts what was read by cell.
    pub fn new(between: &'a BetweenMods) -> Self {
        let mut outside: HashMap<(String, i32, i32), Vec<usize>> = HashMap::new();
        let mut inside: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, shape) in between.near.navmeshes.iter().enumerate() {
            match shape.place_name.as_deref().and_then(PathLocation::parse) {
                Some(PathLocation::Exterior { world, x, y }) => outside
                    .entry((world.to_lowercase(), x, y))
                    .or_default()
                    .push(index),
                Some(PathLocation::Interior { cell }) => {
                    inside.entry(cell.to_lowercase()).or_default().push(index);
                }
                None => {}
            }
        }
        let mut destinations: HashMap<(&Place, i32, i32), Vec<usize>> = HashMap::new();
        for (index, destination) in between.destinations.iter().enumerate() {
            let cell = match destination.place {
                Place::Interior { .. } => (0, 0),
                Place::Exterior { .. } => (
                    cell_of(destination.position[0]),
                    cell_of(destination.position[1]),
                ),
            };
            destinations
                .entry((&destination.place, cell.0, cell.1))
                .or_default()
                .push(index);
        }
        Self {
            between,
            outside,
            inside,
            destinations,
        }
    }

    /// What the mesh `navmesh` at `location` does to the game: whether
    /// characters lose places with the version the game uses that a
    /// loser's version leads them to. `builds_on` tells whether the first
    /// plugin has the second among its masters, directly or not.
    // Each loser after the other, and a graft's proof.
    #[allow(clippy::too_many_lines)]
    pub fn diagnose(
        &self,
        navmesh: &RecordId,
        location: &PathLocation,
        builds_on: &dyn Fn(&str, &str) -> bool,
    ) -> Diagnosis {
        let near = self.near(location);
        let shapes = &self.between.near.navmeshes;
        let versions: Vec<&NavmeshShape> = near
            .iter()
            .filter_map(|index| shapes.get(*index))
            .filter(|shape| shape.id == *navmesh)
            .collect();
        let Some(winner) = versions.last().copied() else {
            return Diagnosis::unchecked();
        };
        let all: Vec<&NavmeshShape> = near.iter().filter_map(|index| shapes.get(*index)).collect();
        let neighbours = neighbours_of(&all, navmesh);
        let official = |plugin: &str| {
            self.between
                .official
                .iter()
                .any(|known| known.eq_ignore_ascii_case(plugin))
        };
        let connected = |door: &RecordId| {
            neighbours
                .iter()
                .any(|shape| shape.doors.iter().any(|(_, known)| known == door))
        };
        let plugins = Plugins {
            builds_on,
            official: &official,
        };
        let checked = plan(&versions, &neighbours, &connected, &plugins);
        let mut repairable = !matches!(checked.fix, Fix::Refused(_));

        let mut game: Vec<NavmeshShape> = neighbours.iter().map(|shape| (*shape).clone()).collect();
        let mut used = winner.clone();
        used.used = true;
        game.push(used);
        let destinations = self.destinations_near(winner, location);
        let destination_list: Vec<PlacedDestination> = destinations
            .iter()
            .filter_map(|index| self.between.destinations.get(*index).cloned())
            .collect();
        // A graft counts only where it brings something back and costs
        // nothing.
        if let (Fix::Graft { loser, .. }, Some(after)) = (&checked.fix, &checked.after)
            && let Some(loser) = versions.get(*loser)
        {
            let repaired = with_changed(&game, after, &checked.neighbours_after);
            let proof = prove(
                loser,
                &neighbours,
                &game,
                &repaired,
                &destination_list,
                &checked.lost_doors,
                location,
                &plugins,
            );
            repairable = !proof.restored.is_empty() && proof.newly_lost.is_empty();
        }
        // Doors count only where characters then walk through them.
        if matches!(checked.fix, Fix::Doors { .. }) {
            let (doors, _) = prove_doors(
                checked.clone(),
                &versions,
                &neighbours,
                &game,
                &destination_list,
                location,
                &plugins,
            );
            repairable = !matches!(doors.fix, Fix::Refused(_));
        }

        let losers: Vec<&NavmeshShape> = losers(&versions, &plugins)
            .into_iter()
            .filter_map(|index| versions.get(index).copied())
            .collect();
        let mut lost: Vec<LostPlace> = Vec::new();
        let mut lost_by: BTreeMap<String, usize> = BTreeMap::new();
        for loser in &losers {
            let found = lost_with(
                loser,
                &neighbours,
                &game,
                &destination_list,
                &checked.lost_doors,
                location,
                &plugins,
            );
            let mut count = 0;
            let mut counted: Vec<ObjectRef> = Vec::new();
            for place in found {
                if counted.contains(&place.destination.object) {
                    continue;
                }
                counted.push(place.destination.object.clone());
                count += 1;
                let known = lost
                    .iter()
                    .any(|other| other.destination.object == place.destination.object);
                if !known {
                    lost.push(place);
                }
            }
            if count > 0 {
                lost_by.insert(loser.plugin.clone(), count);
            }
        }
        let state = state_of(lost, &lost_by);
        Diagnosis {
            state,
            lost_by,
            repairable,
            unchanged: (0..versions.len().saturating_sub(1))
                .filter(|index| unchanged(&versions, *index))
                .filter_map(|index| versions.get(index))
                .map(|version| version.plugin.clone())
                .collect(),
        }
    }

    /// What still is lost at the mesh `navmesh`, whose version the game uses
    /// is Mod Mallet's plugin of paths `own`, read with that plugin: the
    /// places a loser's version leads to that characters do not reach with
    /// the repair, as the diagnosis counts them. Empty where the repair
    /// holds; `None` where the mesh or that version was not read.
    pub fn still_lost(
        &self,
        navmesh: &RecordId,
        location: &PathLocation,
        own: &str,
        builds_on: &dyn Fn(&str, &str) -> bool,
    ) -> Option<Vec<LostPlace>> {
        let shapes = &self.between.near.navmeshes;
        let all: Vec<&NavmeshShape> = self
            .near(location)
            .iter()
            .filter_map(|index| shapes.get(*index))
            .collect();
        let repaired = all.iter().copied().find(|shape| {
            shape.id == *navmesh && shape.used && shape.plugin.eq_ignore_ascii_case(own)
        })?;
        // The mesh's versions and the paths around as the mods make them.
        let versions: Vec<&NavmeshShape> = all
            .iter()
            .copied()
            .filter(|shape| shape.id == *navmesh && !is_paths_plugin(&shape.plugin))
            .collect();
        // The same meshes around as the diagnosis takes, each as the game
        // would use it without the plugin of paths.
        let around: Vec<NavmeshShape> = neighbours_of(&all, navmesh)
            .into_iter()
            .map(|shape| NavmeshShape {
                used: true,
                ..(*shape).clone()
            })
            .collect();
        let neighbours: Vec<&NavmeshShape> = around.iter().collect();
        // The paths the game uses, with the plugin of paths.
        let game: Vec<NavmeshShape> = all
            .iter()
            .filter(|shape| shape.used)
            .map(|shape| (*shape).clone())
            .collect();
        let official = |plugin: &str| {
            self.between
                .official
                .iter()
                .any(|known| known.eq_ignore_ascii_case(plugin))
        };
        let plugins = Plugins {
            builds_on,
            official: &official,
        };
        let connected = |door: &RecordId| {
            game.iter()
                .filter(|shape| shape.id != *navmesh)
                .any(|shape| shape.doors.iter().any(|(_, known)| known == door))
        };
        let losers = losers(&versions, &plugins);
        let doors = lost_doors(&versions, &losers, &connected);
        let destinations: Vec<PlacedDestination> = self
            .destinations_near(repaired, location)
            .iter()
            .filter_map(|index| self.between.destinations.get(*index).cloned())
            .collect();
        let mut lost: Vec<LostPlace> = Vec::new();
        for loser in losers.iter().filter_map(|index| versions.get(*index)) {
            for place in lost_with(
                loser,
                &neighbours,
                &game,
                &destinations,
                &doors,
                location,
                &plugins,
            ) {
                if !lost
                    .iter()
                    .any(|known| known.destination.object == place.destination.object)
                {
                    lost.push(place);
                }
            }
        }
        Some(lost)
    }

    /// The versions in the cell of `location` and, outside, the cells
    /// around it, in load order.
    fn near(&self, location: &PathLocation) -> Vec<usize> {
        let mut near: Vec<usize> = match location {
            PathLocation::Exterior { world, x, y } => {
                let world = world.to_lowercase();
                (-1..=1)
                    .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
                    .filter_map(|(dx, dy)| {
                        self.outside.get(&(
                            world.clone(),
                            x.saturating_add(dx),
                            y.saturating_add(dy),
                        ))
                    })
                    .flatten()
                    .copied()
                    .collect()
            }
            PathLocation::Interior { cell } => self
                .inside
                .get(&cell.to_lowercase())
                .cloned()
                .unwrap_or_default(),
        };
        near.sort_unstable();
        near.dedup();
        near
    }

    /// The destinations where `winner` lies: its cell inside, the cells
    /// around outside.
    fn destinations_near(&self, winner: &NavmeshShape, location: &PathLocation) -> Vec<usize> {
        let mut near: Vec<usize> = match location {
            PathLocation::Exterior { x, y, .. } => (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
                .filter_map(|(dx, dy)| {
                    self.destinations.get(&(
                        &winner.place,
                        x.saturating_add(dx),
                        y.saturating_add(dy),
                    ))
                })
                .flatten()
                .copied()
                .collect(),
            PathLocation::Interior { .. } => self
                .destinations
                .get(&(&winner.place, 0, 0))
                .cloned()
                .unwrap_or_default(),
        };
        near.sort_unstable();
        near
    }
}

/// What a repair of one mesh does to the places a loser's version leads to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proof {
    /// Places lost with the game's paths that characters reach again.
    pub restored: Vec<LostPlace>,
    /// Places still lost.
    pub still_lost: Vec<LostPlace>,
    /// Places characters reach with the game's paths and no longer would.
    pub newly_lost: Vec<RecordId>,
}

/// What changing the game's paths `before` into `after` does: which of the
/// places `loser`'s version leads to (among `neighbours`, the versions the
/// game uses of the meshes around) characters reach again, which stay
/// lost, and which places they reach today they would lose. Only places
/// the loser's author could know count as lost, as in the diagnosis.
// The repair's two sides and what is known about the plugins.
#[allow(clippy::too_many_arguments)]
pub fn prove(
    loser: &NavmeshShape,
    neighbours: &[&NavmeshShape],
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    destinations: &[PlacedDestination],
    lost_doors: &[RecordId],
    location: &PathLocation,
    plugins: &Plugins<'_>,
) -> Proof {
    let lost_before = lost_with(
        loser,
        neighbours,
        before,
        destinations,
        lost_doors,
        location,
        plugins,
    );
    let lost_after = lost_with(
        loser,
        neighbours,
        after,
        destinations,
        lost_doors,
        location,
        plugins,
    );
    let still = |place: &LostPlace| {
        lost_after
            .iter()
            .any(|other| other.destination.object == place.destination.object)
    };
    let mut restored: Vec<LostPlace> = Vec::new();
    for place in &lost_before {
        let counted = restored
            .iter()
            .any(|other| other.destination.object == place.destination.object);
        if !still(place) && !counted {
            restored.push(place.clone());
        }
    }
    let mut newly_lost: Vec<RecordId> = reachability(before, after, destinations)
        .reaches
        .iter()
        .filter(|reach| matches!(reach.outcome, Outcome::Gone | Outcome::CutOff))
        .filter_map(|reach| destinations.get(reach.destination))
        .map(|place| place.id.clone())
        .collect();
    newly_lost.sort();
    newly_lost.dedup();
    Proof {
        restored,
        still_lost: lost_after,
        newly_lost,
    }
}

/// Proves a plan that re-attaches doors (its other plans pass through
/// unchanged, without a proof). A door put on the triangle that now lies
/// where the loser's door triangle lay counts only where characters then
/// reach it and step through it; the others are left out. Then, as for a
/// graft, at least one lost place must be reached again and no place
/// characters reach today lost, else the plan is refused with the reason
/// the fuller repairs were refused for (or that it restores nothing).
/// `versions` are every version of the mesh in load order, `neighbours`
/// and `game` the versions the game uses around it, the latter with the
/// mesh itself.
// The plan's two sides and what is known about the plugins.
#[allow(clippy::too_many_arguments)]
pub fn prove_doors(
    plan: Plan,
    versions: &[&NavmeshShape],
    neighbours: &[&NavmeshShape],
    game: &[NavmeshShape],
    destinations: &[PlacedDestination],
    location: &PathLocation,
    plugins: &Plugins<'_>,
) -> (Plan, Option<Proof>) {
    let (Fix::Doors { doors, .. }, Some(after), Some(winner)) =
        (&plan.fix, &plan.after, versions.last().copied())
    else {
        return (plan, None);
    };
    let before = plan
        .refused_before
        .clone()
        .unwrap_or(PathFixRefusal::RestoresNothing);
    let repaired = with_changed(game, after, &plan.neighbours_after);
    let kept: Vec<DoorAttach> = doors
        .iter()
        .filter(|attach| {
            attach.same || {
                let check = door_check(&repaired, destinations, &attach.door);
                check.reached && check.through
            }
        })
        .cloned()
        .collect();
    let plan = if kept.len() == doors.len() {
        plan
    } else if kept.is_empty() {
        return (
            Plan::refused(plan.winner, before, plan.lost_doors.clone()),
            None,
        );
    } else {
        let mut fewer = doors_plan(
            plan.winner,
            winner,
            neighbours,
            kept,
            plan.lost_doors.clone(),
        );
        fewer.refused_before.clone_from(&plan.refused_before);
        fewer
    };
    let (Fix::Doors { doors, .. }, Some(after)) = (&plan.fix, &plan.after) else {
        return (plan, None);
    };
    let repaired = with_changed(game, after, &plan.neighbours_after);
    let mut losers: Vec<usize> = doors.iter().map(|attach| attach.loser).collect();
    losers.sort_unstable();
    losers.dedup();
    let mut proof = Proof::default();
    for at in losers {
        let Some(loser) = versions.get(at) else {
            continue;
        };
        let found = prove(
            loser,
            neighbours,
            game,
            &repaired,
            destinations,
            &plan.lost_doors,
            location,
            plugins,
        );
        proof.merge(found);
    }
    if !proof.newly_lost.is_empty() {
        let count = u32::try_from(proof.newly_lost.len()).unwrap_or(u32::MAX);
        return (
            Plan::refused(
                plan.winner,
                PathFixRefusal::WouldLose { count },
                plan.lost_doors,
            ),
            None,
        );
    }
    if proof.restored.is_empty() {
        return (Plan::refused(plan.winner, before, plan.lost_doors), None);
    }
    (plan, Some(proof))
}

impl Proof {
    /// Adds what another proof of the same repair found, each place once.
    pub fn merge(&mut self, other: Self) {
        let add = |list: &mut Vec<LostPlace>, place: LostPlace| {
            if !list
                .iter()
                .any(|known| known.destination.object == place.destination.object)
            {
                list.push(place);
            }
        };
        for place in other.restored {
            add(&mut self.restored, place);
        }
        for place in other.still_lost {
            add(&mut self.still_lost, place);
        }
        self.still_lost.retain(|place| {
            !self
                .restored
                .iter()
                .any(|known| known.destination.object == place.destination.object)
        });
        self.newly_lost.extend(other.newly_lost);
        self.newly_lost.sort();
        self.newly_lost.dedup();
    }
}

/// The meshes around `navmesh` among `all` (the versions read, in load
/// order), each as the mods make it: the version the game uses, or, where
/// that one is Mod Mallet's own plugin of paths, the last one before it. A
/// mesh none of whose versions the game uses, or that only the plugin of
/// paths has, is no neighbour. The diagnosis of a mesh and the check of its
/// repair both take their neighbours from here, so that they are the same.
fn neighbours_of<'a>(all: &[&'a NavmeshShape], navmesh: &RecordId) -> Vec<&'a NavmeshShape> {
    let mut chosen: Vec<&'a NavmeshShape> = Vec::new();
    let mut seen: Vec<&RecordId> = Vec::new();
    for shape in all.iter().copied().filter(|shape| shape.id != *navmesh) {
        if seen.contains(&&shape.id) {
            continue;
        }
        seen.push(&shape.id);
        let versions = || all.iter().copied().filter(|other| other.id == shape.id);
        let Some(used) = versions().find(|version| version.used) else {
            continue;
        };
        if !is_paths_plugin(&used.plugin) {
            chosen.push(used);
        } else if let Some(before) = versions().rfind(|version| !is_paths_plugin(&version.plugin)) {
            chosen.push(before);
        }
    }
    chosen
}

/// The versions the game uses in `game` with `after` and `changed` in place
/// of the versions of the same meshes.
pub fn with_changed(
    game: &[NavmeshShape],
    after: &NavmeshShape,
    changed: &[NavmeshShape],
) -> Vec<NavmeshShape> {
    let mut out: Vec<NavmeshShape> = game
        .iter()
        .filter(|shape| shape.id != after.id && !changed.iter().any(|other| other.id == shape.id))
        .cloned()
        .collect();
    let mut repaired = after.clone();
    repaired.used = true;
    out.push(repaired);
    out.extend(changed.iter().cloned());
    out
}

/// The places characters reach with `loser`'s version among
/// `neighbours` and not with the paths the `game` uses: the `lost_doors`
/// it leads through, and the destinations no way reaches any more.
///
/// Only a place the loser's author could know counts: one placed by the
/// loser, by a plugin it builds on, or by the game. A door the winner
/// placed and cut off in its own version, which the loser's older version
/// happens to reach, is the winner's own matter, not one between the two.
pub(crate) fn lost_with(
    loser: &NavmeshShape,
    neighbours: &[&NavmeshShape],
    game: &[NavmeshShape],
    destinations: &[PlacedDestination],
    lost_doors: &[RecordId],
    location: &PathLocation,
    plugins: &Plugins<'_>,
) -> Vec<LostPlace> {
    let known = |place: &PlacedDestination| {
        let by = place.id.plugin.as_str();
        by.eq_ignore_ascii_case(&loser.plugin)
            || (plugins.official)(by)
            || (plugins.builds_on)(&loser.plugin, by)
    };
    let mut as_loser: Vec<NavmeshShape> = neighbours.iter().map(|shape| (*shape).clone()).collect();
    let mut theirs = loser.clone();
    theirs.used = true;
    as_loser.push(theirs);
    let mut found = Vec::new();
    // Doors only the loser's version led through.
    for door in lost_doors {
        if !loser.doors.iter().any(|(_, known)| known == door) {
            continue;
        }
        let before = door_check(&as_loser, destinations, door);
        let after = door_check(game, destinations, door);
        if before.reached
            && !(after.reached && after.through)
            && let Some(place) = destinations
                .iter()
                .find(|destination| destination.id == *door)
            && known(place)
        {
            found.push(lost_place(LostHow::DoorUnused, place, location));
        }
    }
    let reached = reachability(&as_loser, game, destinations);
    let changed: Vec<(LostHow, &PlacedDestination)> = reached
        .reaches
        .iter()
        .filter_map(|reach| {
            let how = match reach.outcome {
                Outcome::Gone => LostHow::Gone,
                Outcome::CutOff => LostHow::CutOff,
                Outcome::Longer { .. } => return None,
            };
            Some((how, destinations.get(reach.destination)?))
        })
        .filter(|(_, place)| known(place))
        .collect();
    // Only what characters do not reach at all with the game's paths is
    // lost: a bed whose nearest path is now a step farther away is still
    // used.
    let spots: Vec<[f64; 3]> = changed
        .iter()
        .map(|(_, place)| place.position.map(f64::from))
        .collect();
    let now = reach_spots(game, destinations, &spots);
    for ((how, place), now) in changed.iter().zip(&now) {
        if now.state != SpotState::Reached {
            found.push(lost_place(*how, place, location));
        }
    }
    found
}

/// Broken with `lost`, the doors first, and the loser that loses most;
/// working where nothing is lost.
fn state_of(mut lost: Vec<LostPlace>, lost_by: &BTreeMap<String, usize>) -> PathState {
    lost.sort_by_key(|place| match place.how {
        LostHow::DoorUnused => 0,
        LostHow::CutOff => 1,
        LostHow::Gone => 2,
    });
    match lost_by
        .iter()
        .max_by_key(|(name, count)| (**count, std::cmp::Reverse((*name).clone())))
    {
        Some((loser, _)) => PathState::Broken {
            loser: loser.clone(),
            lost,
        },
        None => PathState::Works,
    }
}

/// The cell a coordinate lies in.
fn cell_of(unit: i32) -> i32 {
    unit.div_euclid(CELL)
}

/// A lost place as the report names it.
fn lost_place(how: LostHow, place: &PlacedDestination, location: &PathLocation) -> LostPlace {
    let cell = match location {
        PathLocation::Interior { cell } => cell.clone(),
        PathLocation::Exterior { world, .. } => format!(
            "{world} {},{}",
            cell_of(place.position[0]),
            cell_of(place.position[1])
        ),
    };
    LostPlace {
        how,
        destination: Destination {
            object: ObjectRef {
                plugin: place.id.plugin.clone(),
                local_id: place.id.local_id,
            },
            kind: place.kind,
            name: place.name.clone(),
            used_by: None,
            position: place.position,
            cell: Some(cell),
        },
    }
}

#[cfg(test)]
pub(crate) mod tests;
