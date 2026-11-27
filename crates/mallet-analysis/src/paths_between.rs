//! Whether the paths two mods break for each other can be repaired safely,
//! one navigation mesh at a time (ADR 0093).
//!
//! A plugin that changes a navigation mesh replaces it whole. Where the
//! version the game uses (the winner's) was made without an earlier mod's
//! version (a loser's), what the loser changed is gone. Two repairs are
//! checked here; everything else is refused with its reason:
//!
//! - **Take back**: the winner's version carries the paths both were made
//!   from (the *base*) unchanged, so the loser's version can be written as
//!   it is. Doors the winner took out stay out. No link to a neighbouring
//!   mesh that works today may break.
//! - **Doors**: a door the loser added, which no mesh the game uses
//!   connects, lies on a triangle the winner has with the same three
//!   corners; the door entry is added to that triangle.
//!
//! Triangles are the same across versions when their three corners are
//! (as in [`crate::paths_origin`]); versions number them differently.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};
use mallet_core::paths_between::PathFixRefusal;

/// A triangle by its three corners, in a fixed order.
type Key = [[i32; 3]; 3];

/// What can be done for one mesh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fix {
    /// The loser's version, as `after`, replaces the winner's.
    TakeBack {
        /// The loser, by its place among the versions.
        loser: usize,
        /// The door entries of the loser's version left out because the
        /// winner took those doors out: triangle (in the loser's
        /// numbering) and door.
        doors_out: Vec<(u32, RecordId)>,
    },
    /// The winner's version with door entries added, as `after`.
    Doors {
        /// The loser whose doors they are, by its place among the
        /// versions.
        loser: usize,
        /// Each door: the triangle in the winner's numbering, the triangle
        /// in the loser's, and the door.
        doors: Vec<(u32, u32, RecordId)>,
    },
    /// Nothing is repaired.
    Refused(PathFixRefusal),
}

/// The check of one mesh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The winner, by its place among the versions; `None` if there were
    /// none.
    pub winner: Option<usize>,
    /// What can be done.
    pub fix: Fix,
    /// The mesh as the repair leaves it, the version the game would use;
    /// `None` when refused.
    pub after: Option<NavmeshShape>,
    /// The doors the losers' versions connect that no mesh the game uses
    /// does now: those the repair is for.
    pub lost_doors: Vec<RecordId>,
}

impl Plan {
    fn refused(winner: Option<usize>, reason: PathFixRefusal, lost_doors: Vec<RecordId>) -> Self {
        Self {
            winner,
            fix: Fix::Refused(reason),
            after: None,
            lost_doors,
        }
    }
}

/// What the check knows about the plugins.
pub struct Plugins<'a> {
    /// Whether the first plugin builds on the second: has it among its
    /// masters, directly or through other masters. Names as the versions
    /// spell them.
    pub builds_on: &'a dyn Fn(&str, &str) -> bool,
    /// Whether a plugin comes with the game: its changes are the paths
    /// everybody else starts from, never a loser's.
    pub official: &'a dyn Fn(&str) -> bool,
}

/// Checks one mesh. `versions` are every plugin's version of it, in load
/// order, the last the one the game uses (Mod Mallet's own copies left
/// out). `neighbours` are the versions the game uses of the meshes around,
/// for the links between them. `connected` tells whether a mesh the game
/// uses connects a door, to leave doors alone that characters use
/// elsewhere.
pub fn plan(
    versions: &[&NavmeshShape],
    neighbours: &[&NavmeshShape],
    connected: &dyn Fn(&RecordId) -> bool,
    plugins: &Plugins<'_>,
) -> Plan {
    let Some((winner_index, earlier)) = versions.split_last() else {
        return Plan::refused(None, PathFixRefusal::NotRead, Vec::new());
    };
    let winner_at = Some(earlier.len());
    let winner = *winner_index;
    let losers: Vec<usize> = earlier
        .iter()
        .enumerate()
        .filter(|(_, version)| {
            !(plugins.official)(&version.plugin)
                && !(plugins.builds_on)(&winner.plugin, &version.plugin)
                && !version.plugin.eq_ignore_ascii_case(&winner.plugin)
        })
        .map(|(index, _)| index)
        .collect();
    let lost_doors = lost_doors(versions, &losers, connected);
    if losers.is_empty() {
        return Plan::refused(winner_at, PathFixRefusal::NothingLost, lost_doors);
    }
    // The loser that has every other loser's change.
    let name = |index: usize| {
        versions
            .get(index)
            .map_or("", |shape| shape.plugin.as_str())
    };
    let top = losers.iter().copied().rev().find(|&loser| {
        losers
            .iter()
            .all(|&other| other == loser || (plugins.builds_on)(name(loser), name(other)))
    });
    let Some(loser_at) = top else {
        let names = losers.iter().map(|&index| name(index).to_owned()).collect();
        return Plan::refused(
            winner_at,
            PathFixRefusal::Independent { losers: names },
            lost_doors,
        );
    };
    let Some(loser) = versions.get(loser_at).copied() else {
        return Plan::refused(winner_at, PathFixRefusal::NotRead, lost_doors);
    };
    // The version both were made from.
    let base = earlier.get(..loser_at).and_then(|before| {
        before.iter().rev().find(|version| {
            (plugins.builds_on)(&loser.plugin, &version.plugin)
                && (plugins.builds_on)(&winner.plugin, &version.plugin)
        })
    });
    let Some(base) = base.copied() else {
        return Plan::refused(winner_at, PathFixRefusal::NoBase, lost_doors);
    };

    let (base_keys, winner_keys) = (keys(base), keys(winner));
    let (winner_doors, base_doors) = (door_set(winner), door_set(base));
    if !loses_something(base, loser, winner) {
        return Plan::refused(winner_at, PathFixRefusal::NothingLost, lost_doors);
    }
    let unchanged = winner_keys.len() == base_keys.len()
        && winner_keys.keys().all(|key| base_keys.contains_key(key))
        && connections(winner) == connections(base)
        && winner_doors.is_subset(&base_doors);
    let mut refusal = PathFixRefusal::WinnerChanged;
    if unchanged {
        let after = taken_back(loser, &base_doors, &winner_doors);
        let today = holding(winner, neighbours);
        let then = holding(&after.0, neighbours);
        let broken = today.difference(&then).count();
        if broken == 0 {
            return Plan {
                winner: winner_at,
                fix: Fix::TakeBack {
                    loser: loser_at,
                    doors_out: after.1,
                },
                after: Some(after.0),
                lost_doors,
            };
        }
        refusal = PathFixRefusal::LinksWouldBreak {
            count: u32::try_from(broken).unwrap_or(u32::MAX),
        };
    }

    let doors = shared_doors(loser, winner, &winner_keys, &lost_doors);
    if doors.is_empty() {
        return Plan::refused(winner_at, refusal, lost_doors);
    }
    let mut after = winner.clone();
    after.used = true;
    for (at, _, door) in &doors {
        if !after.doors.contains(&(*at, door.clone())) {
            after.doors.push((*at, door.clone()));
        }
    }
    after.doors.sort_by_key(|(triangle, _)| *triangle);
    Plan {
        winner: winner_at,
        fix: Fix::Doors {
            loser: loser_at,
            doors,
        },
        after: Some(after),
        lost_doors,
    }
}

/// Whether `winner` lacks anything `loser` changed of `base`: a triangle it
/// added, one it took out, or a door it added.
fn loses_something(base: &NavmeshShape, loser: &NavmeshShape, winner: &NavmeshShape) -> bool {
    let (base_keys, loser_keys, winner_keys) = (keys(base), keys(loser), keys(winner));
    let (base_doors, winner_doors) = (door_set(base), door_set(winner));
    loser_keys
        .keys()
        .any(|key| !base_keys.contains_key(key) && !winner_keys.contains_key(key))
        || base_keys
            .keys()
            .any(|key| !loser_keys.contains_key(key) && winner_keys.contains_key(key))
        || loser
            .doors
            .iter()
            .any(|(_, door)| !base_doors.contains(door) && !winner_doors.contains(door))
}

/// The lost doors of `loser` that lie on a triangle `winner` has with the
/// same corners, where that triangle leads on: the triangle in the
/// winner's numbering, in the loser's, and the door.
fn shared_doors(
    loser: &NavmeshShape,
    winner: &NavmeshShape,
    winner_keys: &HashMap<Key, u32>,
    lost_doors: &[RecordId],
) -> Vec<(u32, u32, RecordId)> {
    loser
        .doors
        .iter()
        .filter(|(_, door)| lost_doors.contains(door))
        .filter_map(|(triangle, door)| {
            let key = key_of(loser, *triangle)?;
            let at = *winner_keys.get(&key)?;
            let leads_on = winner
                .edges
                .get(usize::try_from(at).ok()?)
                .is_some_and(|edges| edges.iter().any(|beyond| *beyond != Beyond::Nothing));
            leads_on.then(|| (at, *triangle, door.clone()))
        })
        .collect()
}

/// The doors that a loser's version connects, that no version before it
/// did (so a mod added them), that the winner does not connect, and that no
/// mesh the game uses connects.
fn lost_doors(
    versions: &[&NavmeshShape],
    losers: &[usize],
    connected: &dyn Fn(&RecordId) -> bool,
) -> Vec<RecordId> {
    let Some(winner) = versions.last() else {
        return Vec::new();
    };
    let winner_doors = door_set(winner);
    let mut lost: Vec<RecordId> = Vec::new();
    for &loser_at in losers {
        let Some(loser) = versions.get(loser_at) else {
            continue;
        };
        let before: BTreeSet<&RecordId> = versions
            .get(..loser_at)
            .into_iter()
            .flatten()
            .flat_map(|version| version.doors.iter().map(|(_, door)| door))
            .collect();
        for (_, door) in &loser.doors {
            if !before.contains(door)
                && !winner_doors.contains(door)
                && !connected(door)
                && !lost.contains(door)
            {
                lost.push(door.clone());
            }
        }
    }
    lost
}

/// The loser's version as it would be written: the doors the winner took
/// out of the base left out where the loser has them. Also returns the
/// entries left out.
fn taken_back(
    loser: &NavmeshShape,
    base_doors: &BTreeSet<RecordId>,
    winner_doors: &BTreeSet<RecordId>,
) -> (NavmeshShape, Vec<(u32, RecordId)>) {
    let mut after = loser.clone();
    after.used = true;
    let mut out = Vec::new();
    after.doors.retain(|(triangle, door)| {
        let keep = !base_doors.contains(door) || winner_doors.contains(door);
        if !keep {
            out.push((*triangle, door.clone()));
        }
        keep
    });
    (after, out)
}

/// The doors a version connects.
fn door_set(shape: &NavmeshShape) -> BTreeSet<RecordId> {
    shape.doors.iter().map(|(_, door)| door.clone()).collect()
}

/// The corners of a triangle in a fixed order, if it has them all.
fn key_of(shape: &NavmeshShape, triangle: u32) -> Option<Key> {
    let corners = shape.triangles.get(usize::try_from(triangle).ok()?)?;
    let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
    let mut key = [at(corners[0])?, at(corners[1])?, at(corners[2])?];
    key.sort_unstable();
    Some(key)
}

/// Each triangle by its corners, with its number.
fn keys(shape: &NavmeshShape) -> HashMap<Key, u32> {
    (0..shape.triangles.len())
        .filter_map(|index| {
            let number = u32::try_from(index).ok()?;
            Some((key_of(shape, number)?, number))
        })
        .collect()
}

/// What lies beyond an edge, independent of the numbering of the mesh's
/// own triangles.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Across {
    Nothing,
    Triangle(Option<Key>),
    Link(RecordId, u32),
}

/// The edges of a triangle by their two corners, each with what lies beyond.
type Sides = Vec<([[i32; 3]; 2], Across)>;

/// How the triangles of a version hang together: for each triangle, by its
/// corners, what lies beyond each of its edges, by the edge's corners.
fn connections(shape: &NavmeshShape) -> BTreeMap<Key, Sides> {
    let mut out = BTreeMap::new();
    for (index, edges) in shape.edges.iter().enumerate() {
        let Some(number) = u32::try_from(index).ok() else {
            continue;
        };
        let (Some(key), Some(corners)) = (key_of(shape, number), shape.triangles.get(index)) else {
            continue;
        };
        let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
        let mut sides = Vec::new();
        for (edge, beyond) in edges.iter().enumerate() {
            let (Some(from), Some(to)) = (
                corners.get(edge).copied().and_then(at),
                corners.get((edge + 1) % 3).copied().and_then(at),
            ) else {
                continue;
            };
            let mut side = [from, to];
            side.sort_unstable();
            let across = match beyond {
                Beyond::Nothing => Across::Nothing,
                Beyond::Triangle(other) => Across::Triangle(key_of(shape, *other)),
                Beyond::Link { navmesh, triangle } => Across::Link(navmesh.clone(), *triangle),
            };
            sides.push((side, across));
        }
        sides.sort();
        out.insert(key, sides);
    }
    out
}

/// The links between `shape` and its `neighbours` that hold: the triangle
/// of `shape` (by its corners) links to the neighbour's triangle, and that
/// one links back to it by its number.
fn holding(shape: &NavmeshShape, neighbours: &[&NavmeshShape]) -> BTreeSet<(Key, RecordId, u32)> {
    let mut out = BTreeSet::new();
    for (index, edges) in shape.edges.iter().enumerate() {
        let Ok(number) = u32::try_from(index) else {
            continue;
        };
        for beyond in edges {
            let Beyond::Link { navmesh, triangle } = beyond else {
                continue;
            };
            let answered = neighbours
                .iter()
                .filter(|neighbour| neighbour.id == *navmesh && neighbour.id != shape.id)
                .any(|neighbour| {
                    neighbour
                        .edges
                        .get(usize::try_from(*triangle).unwrap_or(usize::MAX))
                        .is_some_and(|back| {
                            back.iter().any(|edge| {
                                matches!(edge, Beyond::Link { navmesh: to, triangle: at }
                                    if *to == shape.id && *at == number)
                            })
                        })
                });
            if let (true, Some(key)) = (answered, key_of(shape, number)) {
                out.insert((key, navmesh.clone(), *triangle));
            }
        }
    }
    out
}

/// The triangles of `from` whose corners `to` does not have, three corners
/// each: what changes between two versions, to draw.
pub fn triangles_not_in(from: &NavmeshShape, to: &NavmeshShape) -> Vec<Key> {
    let kept = keys(to);
    (0..from.triangles.len())
        .filter_map(|index| {
            let number = u32::try_from(index).ok()?;
            let corners = from.triangles.get(index)?;
            let key = key_of(from, number)?;
            if kept.contains_key(&key) {
                return None;
            }
            let at = |vertex: u32| from.vertices.get(usize::try_from(vertex).ok()?).copied();
            Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
        })
        .collect()
}

/// The triangles of `shape` with the given numbers, three corners each.
pub fn triangles_of(shape: &NavmeshShape, numbers: &[u32]) -> Vec<Key> {
    numbers
        .iter()
        .filter_map(|number| {
            let corners = shape.triangles.get(usize::try_from(*number).ok()?)?;
            let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
            Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::objects::Place;
    use proptest::prelude::*;

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    /// A strip of `count` squares, two triangles each, along x from
    /// `start`, each 100 units wide; numbered from the west.
    fn strip(plugin: &str, start: i32, count: i32) -> NavmeshShape {
        let mut vertices = Vec::new();
        for i in 0..=count {
            vertices.push([start + i * 100, 0, 0]);
            vertices.push([start + i * 100, 100, 0]);
        }
        let mut triangles = Vec::new();
        for i in 0..count {
            let a = u32::try_from(i * 2).unwrap();
            triangles.push([a, a + 2, a + 3]);
            triangles.push([a, a + 3, a + 1]);
        }
        let mut shape = NavmeshShape {
            id: id("skyrim.esm", 0x10),
            plugin: plugin.to_owned(),
            used: false,
            place: Place::Exterior {
                worldspace: id("skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices,
            triangles,
            edges: Vec::new(),
            doors: Vec::new(),
        };
        shape.edges = joined(&shape);
        shape
    }

    /// Edges joining triangles that share two corners.
    fn joined(shape: &NavmeshShape) -> Vec<[Beyond; 3]> {
        let corners = |t: &[u32; 3], e: usize| {
            let mut side = [t[e], t[(e + 1) % 3]];
            side.sort_unstable();
            side
        };
        shape
            .triangles
            .iter()
            .enumerate()
            .map(|(index, triangle)| {
                let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
                for (edge, slot) in edges.iter_mut().enumerate() {
                    let side = corners(triangle, edge);
                    if let Some(other) = shape
                        .triangles
                        .iter()
                        .enumerate()
                        .position(|(o, t)| o != index && (0..3).any(|e| corners(t, e) == side))
                    {
                        *slot = Beyond::Triangle(u32::try_from(other).unwrap());
                    }
                }
                edges
            })
            .collect()
    }

    fn plugins() -> (impl Fn(&str, &str) -> bool, impl Fn(&str) -> bool) {
        let builds_on = |plugin: &str, master: &str| {
            let plugin = plugin.to_lowercase();
            let master = master.to_lowercase();
            master == "skyrim.esm" || (plugin == "house extended.esp" && master == "house.esp")
        };
        let official = |plugin: &str| plugin.eq_ignore_ascii_case("Skyrim.esm");
        (builds_on, official)
    }

    fn check(versions: &[&NavmeshShape], neighbours: &[&NavmeshShape]) -> Plan {
        let (builds_on, official) = plugins();
        plan(
            versions,
            neighbours,
            &|_| false,
            &Plugins {
                builds_on: &builds_on,
                official: &official,
            },
        )
    }

    /// The game's strip; a house mod that takes out the last square and
    /// adds a door on a new triangle beyond; a later mod that only carries
    /// the game's strip.
    fn case() -> (NavmeshShape, NavmeshShape, NavmeshShape) {
        let game = strip("Skyrim.esm", 0, 3);
        let mut house = strip("House.esp", 0, 2);
        house.vertices.push([260, 50, 0]);
        house.triangles.push([4, 6, 5]);
        house.edges = joined(&house);
        house.doors.push((4, id("house.esp", 0x800)));
        let copy = strip("Copy.esp", 0, 3);
        (game, house, copy)
    }

    #[test]
    fn a_winner_that_only_copies_the_game_gives_the_loser_back() {
        let (game, house, copy) = case();
        let plan = check(&[&game, &house, &copy], &[]);
        assert_eq!(
            plan.fix,
            Fix::TakeBack {
                loser: 1,
                doors_out: Vec::new()
            }
        );
        assert_eq!(plan.lost_doors, vec![id("house.esp", 0x800)]);
        let after = plan.after.unwrap();
        assert!(after.used);
        assert_eq!(after.triangles, house.triangles);
        assert_eq!(after.doors, house.doors);
        // Drawn: the game's last square goes, the house's triangle comes.
        assert_eq!(triangles_not_in(&copy, &after).len(), 2);
        assert_eq!(triangles_not_in(&after, &copy).len(), 1);
    }

    #[test]
    fn doors_the_winner_took_out_stay_out() {
        let (mut game, mut house, mut copy) = case();
        let city_gate = id("skyrim.esm", 0x900);
        game.doors.push((0, city_gate.clone()));
        house.doors.push((0, city_gate.clone()));
        copy.doors.clear();
        let plan = check(&[&game, &house, &copy], &[]);
        assert_eq!(
            plan.fix,
            Fix::TakeBack {
                loser: 1,
                doors_out: vec![(0, city_gate)]
            }
        );
        assert_eq!(plan.after.unwrap().doors, vec![(4, id("house.esp", 0x800))]);
    }

    #[test]
    fn a_winner_that_adds_a_door_or_changes_the_paths_is_not_undone() {
        let (game, house, mut copy) = case();
        copy.doors.push((1, id("copy.esp", 0x801)));
        let plan = check(&[&game, &house, &copy], &[]);
        assert_eq!(plan.fix, Fix::Refused(PathFixRefusal::WinnerChanged));

        let (game, house, _) = case();
        let changed = strip("Copy.esp", 0, 4);
        let plan = check(&[&game, &house, &changed], &[]);
        assert_eq!(plan.fix, Fix::Refused(PathFixRefusal::WinnerChanged));
        assert_eq!(plan.after, None);
    }

    #[test]
    fn a_door_on_a_triangle_both_have_is_re_attached() {
        let (game, mut house, _) = case();
        // The house puts its door on the game's first triangle, which the
        // winner keeps but changes elsewhere.
        house.doors = vec![(0, id("house.esp", 0x800))];
        let mut winner = strip("Copy.esp", 0, 4);
        winner.triangles.swap(0, 1);
        winner.edges = joined(&winner);
        let plan = check(&[&game, &house, &winner], &[]);
        assert_eq!(
            plan.fix,
            Fix::Doors {
                loser: 1,
                doors: vec![(1, 0, id("house.esp", 0x800))]
            }
        );
        let after = plan.after.unwrap();
        assert_eq!(after.triangles, winner.triangles);
        assert_eq!(after.doors, vec![(1, id("house.esp", 0x800))]);
    }

    #[test]
    fn a_door_connected_elsewhere_or_of_the_game_is_not_lost() {
        let (game, house, copy) = case();
        let (builds_on, official) = plugins();
        let plan = plan(
            &[&game, &house, &copy],
            &[],
            &|door| *door == id("house.esp", 0x800),
            &Plugins {
                builds_on: &builds_on,
                official: &official,
            },
        );
        assert_eq!(plan.lost_doors, Vec::new());
        // The triangles are still lost: the repair is still offered.
        assert!(matches!(plan.fix, Fix::TakeBack { .. }));
    }

    #[test]
    fn several_mods_without_each_other_are_refused() {
        let (game, house, copy) = case();
        let mut other = strip("Farm.esp", 0, 2);
        other.vertices.push([260, -50, 0]);
        other.triangles.push([4, 6, 5]);
        other.edges = joined(&other);
        let plan = check(&[&game, &house, &other, &copy], &[]);
        assert_eq!(
            plan.fix,
            Fix::Refused(PathFixRefusal::Independent {
                losers: vec!["House.esp".to_owned(), "Farm.esp".to_owned()]
            })
        );
        // A mod made with the other is the one taken back.
        let mut extended = house.clone();
        extended.plugin = "House Extended.esp".to_owned();
        let plan = check(&[&game, &house, &extended, &copy], &[]);
        assert!(matches!(plan.fix, Fix::TakeBack { loser: 2, .. }));
    }

    #[test]
    fn nothing_lost_and_nothing_read_are_said() {
        let (game, house, _) = case();
        let mut keeps = house.clone();
        keeps.plugin = "Copy.esp".to_owned();
        assert_eq!(
            check(&[&game, &house, &keeps], &[]).fix,
            Fix::Refused(PathFixRefusal::NothingLost)
        );
        assert_eq!(check(&[], &[]).fix, Fix::Refused(PathFixRefusal::NotRead));
        // Without the game's version nothing says what both started from.
        let (_, house, copy) = case();
        assert_eq!(
            check(&[&house, &copy], &[]).fix,
            Fix::Refused(PathFixRefusal::NoBase)
        );
    }

    #[test]
    fn links_that_work_today_must_keep_working() {
        let (mut game, mut house, mut copy) = case();
        // The game's first triangle links to triangle 7 of a neighbour,
        // which links back to it.
        let link = Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 7,
        };
        for shape in [&mut game, &mut copy] {
            shape.edges[1][2] = link.clone();
        }
        let mut neighbour = strip("Skyrim.esm", -100, 4);
        neighbour.id = id("skyrim.esm", 0x11);
        neighbour.edges[7][1] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x10),
            triangle: 1,
        };
        // The house numbers that triangle 0: the neighbour's link back
        // lands elsewhere.
        house.triangles.swap(0, 1);
        house.edges = joined(&house);
        house.edges[0][2] = link.clone();
        let plan = check(&[&game, &house, &copy], &[&neighbour]);
        assert_eq!(
            plan.fix,
            Fix::Refused(PathFixRefusal::LinksWouldBreak { count: 1 })
        );
        // Numbered as the game numbers it, the link still holds.
        let (_, mut house, _) = case();
        house.edges[1][2] = link;
        let plan = check(&[&game, &house, &copy], &[&neighbour]);
        assert!(matches!(plan.fix, Fix::TakeBack { .. }));
    }

    fn arbitrary_shape(plugin: &'static str) -> impl Strategy<Value = NavmeshShape> {
        (
            prop::collection::vec(any::<[i8; 3]>(), 0..8),
            prop::collection::vec(any::<[u8; 3]>(), 0..8),
            prop::collection::vec(0u32..10, 0..24),
            prop::collection::vec((0u32..10, 0u32..3), 0..3),
        )
            .prop_map(move |(vertices, triangles, edges, doors)| {
                let mut shape = NavmeshShape {
                    id: id("skyrim.esm", 0x10),
                    plugin: plugin.to_owned(),
                    used: false,
                    place: Place::Interior {
                        cell: id("skyrim.esm", 0x20),
                    },
                    place_name: None,
                    vertices: vertices
                        .iter()
                        .map(|v| v.map(|value| i32::from(value) * 10))
                        .collect(),
                    triangles: triangles
                        .iter()
                        .map(|t| t.map(|value| u32::from(value % 9)))
                        .collect(),
                    edges: Vec::new(),
                    doors: doors
                        .iter()
                        .map(|(triangle, door)| (*triangle, id("house.esp", 0x800 + door)))
                        .collect(),
                };
                let mut numbers = edges.into_iter();
                shape.edges = shape
                    .triangles
                    .iter()
                    .map(|_| {
                        [0; 3].map(|_| match numbers.next() {
                            Some(9) => Beyond::Link {
                                navmesh: id("skyrim.esm", 0x11),
                                triangle: 1,
                            },
                            Some(number) => Beyond::Triangle(number),
                            None => Beyond::Nothing,
                        })
                    })
                    .collect();
                shape
            })
    }

    proptest! {
        #[test]
        fn never_panics_on_odd_meshes(
            game in arbitrary_shape("Skyrim.esm"),
            house in arbitrary_shape("House.esp"),
            winner in arbitrary_shape("Copy.esp"),
            neighbour in arbitrary_shape("Skyrim.esm"),
        ) {
            let plan = check(&[&game, &house, &winner], &[&neighbour]);
            if let Some(after) = &plan.after {
                let _ = triangles_not_in(&winner, after);
                let _ = triangles_not_in(after, &winner);
            }
            let _ = triangles_of(&winner, &[0, 1, 99]);
        }
    }
}
