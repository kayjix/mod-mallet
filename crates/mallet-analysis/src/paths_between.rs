//! Whether the paths two mods break for each other can be repaired safely,
//! one navigation mesh at a time (ADR 0093).
//!
//! A plugin that changes a navigation mesh replaces it whole. Where the
//! version the game uses (the winner's) was made without an earlier mod's
//! version (a loser's), what the loser changed is gone. Three repairs are
//! checked here; everything else is refused with its reason:
//!
//! - **Take back**: the winner's version carries the paths both were made
//!   from (the *base*) unchanged, so the loser's version can be written as
//!   it is. Doors the winner took out stay out; a door the winner added goes
//!   onto the same triangle of the loser's version. No link to a
//!   neighbouring mesh that works today may break. Where several mods
//!   changed the mesh without each other and the winner carries none of
//!   their changes, the one that changed most is taken back: the others'
//!   changes stay undone, as they are today.
//! - **Graft**: where the winner changed the paths itself, the loser's own
//!   triangles that lie where the winner has none (an upper floor, a yard)
//!   are added after the winner's and joined to them
//!   ([`crate::paths_graft`]).
//! - **Doors**: a door a loser added, which no mesh the game uses
//!   connects, gets its entry on the triangle the winner has with the same
//!   three corners, or else on the triangle that now lies where the
//!   loser's door triangle lay, in the winner's version or in a
//!   neighbouring mesh the game uses. The engine keeps such a door only
//!   where characters then walk through it ([`crate::paths_lost::prove_doors`]).
//!
//! Triangles are the same across versions when their three corners are
//! (as in [`crate::paths_origin`]); versions number them differently.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};
use mallet_core::paths_between::PathFixRefusal;

use crate::paths_graft::{self, Graft, GraftRefusal};
use crate::walkways::Hidden;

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
        /// The door entries the winner added to the base, carried onto the
        /// triangle of the loser's version with the same three corners:
        /// triangle in the loser's numbering, triangle in the winner's,
        /// door.
        doors_in: Vec<(u32, u32, RecordId)>,
    },
    /// The winner's version with door entries added, as `after`, and the
    /// neighbouring meshes some of them go into, in `neighbours_after`.
    Doors {
        /// The loser of the first door, by its place among the versions.
        loser: usize,
        /// Each door entry added.
        doors: Vec<DoorAttach>,
    },
    /// The loser's own paths grafted into the winner's version, as
    /// `after`, with the neighbouring meshes in `neighbours_after`.
    Graft {
        /// The loser, by its place among the versions.
        loser: usize,
        /// What is grafted.
        graft: Box<Graft>,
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
    /// The neighbouring meshes the repair changes too, as the game would
    /// use them: a graft, and doors attached there.
    pub neighbours_after: Vec<NavmeshShape>,
    /// The doors the losers' versions connect that no mesh the game uses
    /// does now: those the repair is for.
    pub lost_doors: Vec<RecordId>,
    /// Where a lesser repair is planned (doors), why the fuller ones were
    /// refused: the reason to give if that one is refused too.
    pub refused_before: Option<PathFixRefusal>,
}

impl Plan {
    /// A plan that repairs nothing, for `reason`.
    pub fn refused(
        winner: Option<usize>,
        reason: PathFixRefusal,
        lost_doors: Vec<RecordId>,
    ) -> Self {
        Self {
            winner,
            fix: Fix::Refused(reason),
            after: None,
            neighbours_after: Vec::new(),
            lost_doors,
            refused_before: None,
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
    plan_with(versions, neighbours, connected, plugins, Checks::PLAIN)
}

/// What else a check takes into account.
#[derive(Clone, Copy)]
pub struct Checks<'a> {
    /// Whether a graft may be planned.
    pub graft: bool,
    /// The objects placed there, each with the plugin whose version the
    /// game uses: a graft leaves out the loser's triangles on those placed
    /// or changed by a plugin other than the loser and those it builds on.
    pub objects: &'a [(Hidden<'a>, &'a str)],
    /// The loser's triangles, by their numbers there, a graft leaves out
    /// as if an object stood on them: those the provenance check found to
    /// run through what the winner respected.
    pub exclude: &'a [u32],
}

impl Checks<'_> {
    /// A graft without objects to look at.
    pub const PLAIN: Checks<'static> = Checks {
        graft: true,
        objects: &[],
        exclude: &[],
    };
}

/// As [`plan`], with the objects a graft must leave alone, or without a
/// graft.
#[allow(clippy::too_many_lines)]
pub fn plan_with(
    versions: &[&NavmeshShape],
    neighbours: &[&NavmeshShape],
    connected: &dyn Fn(&RecordId) -> bool,
    plugins: &Plugins<'_>,
    checks: Checks<'_>,
) -> Plan {
    let Some((winner_index, earlier)) = versions.split_last() else {
        return Plan::refused(None, PathFixRefusal::NotRead, Vec::new());
    };
    let winner_at = Some(earlier.len());
    let winner = *winner_index;
    let losers = losers(versions, plugins);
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
    let mut refusal = match top {
        None => {
            // Several mods changed it without each other. Where the winner
            // carries none of their changes, the one that changed most (the
            // latest of those that changed as much) can still be taken back
            // whole: the others' changes stay undone, as they are in the
            // game today. Only that one is tried: a small fix taken back in
            // its place would bring back nothing of what is lost.
            let most = losers
                .iter()
                .copied()
                .max_by_key(|&loser| (own_triangles(versions, loser, plugins), loser));
            if let Some(loser_at) = most
                && let Ok(plan) =
                    taken_back_plan(versions, loser_at, neighbours, plugins, &lost_doors)
            {
                return plan;
            }
            PathFixRefusal::Independent {
                losers: losers.iter().map(|&index| name(index).to_owned()).collect(),
            }
        }
        Some(loser_at) => {
            match taken_back_plan(versions, loser_at, neighbours, plugins, &lost_doors) {
                Ok(plan) => return plan,
                Err(None) => {
                    return Plan::refused(winner_at, PathFixRefusal::NothingLost, lost_doors);
                }
                Err(Some(reason)) => reason,
            }
        }
    };

    // The loser's own paths grafted into the winner's: the loser that has
    // every other's change, else each, the latest first.
    if checks.graft {
        let known: Vec<&NavmeshShape> = earlier
            .iter()
            .copied()
            .filter(|version| {
                (plugins.official)(&version.plugin)
                    || (plugins.builds_on)(&winner.plugin, &version.plugin)
            })
            .collect();
        let candidates: Vec<usize> =
            top.map_or_else(|| losers.iter().rev().copied().collect(), |at| vec![at]);
        let mut best: Option<(usize, Graft)> = None;
        let mut graft_reason: Option<GraftRefusal> = None;
        for loser_at in candidates {
            let Some(loser) = versions.get(loser_at).copied() else {
                continue;
            };
            // The objects the loser's paths were made with: its own and those
            // of the plugins it builds on.
            let made_with = |plugin: &str| {
                plugin.eq_ignore_ascii_case(&loser.plugin)
                    || (plugins.builds_on)(&loser.plugin, plugin)
            };
            let (mut own, mut objects): (Vec<Hidden<'_>>, Vec<Hidden<'_>>) =
                (Vec::new(), Vec::new());
            for (object, plugin) in checks.objects {
                let shape = Hidden {
                    object: object.object,
                    mesh: object.mesh,
                    bounds: object.bounds,
                    kind: None,
                };
                if made_with(plugin) {
                    own.push(shape);
                } else {
                    objects.push(shape);
                }
            }
            let excluded: std::collections::BTreeSet<u32> =
                checks.exclude.iter().copied().collect();
            match paths_graft::graft_excluding(
                winner,
                loser,
                &known,
                neighbours,
                &objects,
                &lost_doors,
                &own,
                &excluded,
            ) {
                Ok(graft) => {
                    if best
                        .as_ref()
                        .is_none_or(|(_, known)| graft.counts.grafted > known.counts.grafted)
                    {
                        best = Some((loser_at, graft));
                    }
                }
                Err((reason, _)) => {
                    graft_reason.get_or_insert(reason);
                }
            }
        }
        if let Some((loser_at, graft)) = best {
            return Plan {
                winner: winner_at,
                after: Some(graft.after.clone()),
                neighbours_after: graft.neighbours.clone(),
                fix: Fix::Graft {
                    loser: loser_at,
                    graft: Box::new(graft),
                },
                lost_doors,
                refused_before: None,
            };
        }
        if let Some(reason) = graft_reason.and_then(graft_refusal) {
            refusal = reason;
        }
    }

    // Doors: of every loser, the one with every other's change first, then
    // the latest first.
    let order: Vec<usize> = top
        .into_iter()
        .chain(losers.iter().rev().copied().filter(|at| Some(*at) != top))
        .collect();
    let doors = door_attachments(versions, &order, neighbours, &lost_doors);
    if doors.is_empty() {
        return Plan::refused(winner_at, refusal, lost_doors);
    }
    let mut plan = doors_plan(winner_at, winner, neighbours, doors, lost_doors);
    plan.refused_before = Some(refusal);
    plan
}

/// The plan that adds the door entries `doors` to the winner's version and
/// to the neighbouring meshes they go into; refused as nothing lost where
/// there are none.
pub fn doors_plan(
    winner_at: Option<usize>,
    winner: &NavmeshShape,
    neighbours: &[&NavmeshShape],
    doors: Vec<DoorAttach>,
    lost_doors: Vec<RecordId>,
) -> Plan {
    let Some(loser) = doors.first().map(|attach| attach.loser) else {
        return Plan::refused(winner_at, PathFixRefusal::NothingLost, lost_doors);
    };
    let add = |shape: &mut NavmeshShape, at: u32, door: &RecordId| {
        if !shape.doors.contains(&(at, door.clone())) {
            shape.doors.push((at, door.clone()));
        }
        shape.doors.sort_by_key(|(triangle, _)| *triangle);
    };
    let mut after = winner.clone();
    after.used = true;
    let mut neighbours_after: Vec<NavmeshShape> = Vec::new();
    for attach in &doors {
        match &attach.mesh {
            None => add(&mut after, attach.at, &attach.door),
            Some(mesh) => {
                if !neighbours_after.iter().any(|shape| shape.id == *mesh) {
                    let Some(shape) = neighbours.iter().find(|shape| shape.id == *mesh) else {
                        continue;
                    };
                    let mut copy = (*shape).clone();
                    copy.used = true;
                    neighbours_after.push(copy);
                }
                if let Some(shape) = neighbours_after.iter_mut().find(|shape| shape.id == *mesh) {
                    add(shape, attach.at, &attach.door);
                }
            }
        }
    }
    Plan {
        winner: winner_at,
        fix: Fix::Doors { loser, doors },
        after: Some(after),
        neighbours_after,
        lost_doors,
        refused_before: None,
    }
}

/// How far above or below the middle of a loser's door triangle the
/// triangle that now lies there may be, in game units: half a character's
/// height.
const DOOR_HEIGHT: f64 = 64.0;

/// One door entry a repair adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoorAttach {
    /// The mesh it goes into: `None` for the mesh checked (the winner's
    /// version), else a neighbouring mesh the game uses.
    pub mesh: Option<RecordId>,
    /// The triangle there, by its number.
    pub at: u32,
    /// The loser whose door it is, by its place among the versions.
    pub loser: usize,
    /// The door triangle in the loser's version.
    pub from: u32,
    /// The door.
    pub door: RecordId,
    /// Whether the triangle has the same three corners as the loser's door
    /// triangle; else it is the triangle that now lies where that one lay.
    pub same: bool,
}

/// Where the lost doors of the losers at `order` (places among
/// `versions`) can be attached: each on the triangle the winner has with
/// the same corners as the loser's door triangle, where that triangle leads
/// on; else, once per door, on the triangle that now lies where the loser's
/// lay: of the winner's version, else of a neighbouring mesh the game uses,
/// the one under the middle of the loser's triangle seen from above, within
/// half a character's height, that leads on and carries no door.
fn door_attachments(
    versions: &[&NavmeshShape],
    order: &[usize],
    neighbours: &[&NavmeshShape],
    lost_doors: &[RecordId],
) -> Vec<DoorAttach> {
    let Some(winner) = versions.last().copied() else {
        return Vec::new();
    };
    let winner_keys = keys(winner);
    let mut out: Vec<DoorAttach> = Vec::new();
    for &loser_at in order {
        let Some(loser) = versions.get(loser_at).copied() else {
            continue;
        };
        let mut doors: Vec<&RecordId> = loser
            .doors
            .iter()
            .map(|(_, door)| door)
            .filter(|door| lost_doors.contains(door))
            .collect();
        doors.sort();
        doors.dedup();
        for door in doors {
            if out.iter().any(|known| known.door == *door) {
                continue;
            }
            let entries: Vec<u32> = loser
                .doors
                .iter()
                .filter(|(_, known)| known == door)
                .map(|(triangle, _)| *triangle)
                .collect();
            let mut same = false;
            for from in &entries {
                let Some(at) = key_of(loser, *from).and_then(|key| winner_keys.get(&key).copied())
                else {
                    continue;
                };
                if leads_on(winner, at) {
                    out.push(DoorAttach {
                        mesh: None,
                        at,
                        loser: loser_at,
                        from: *from,
                        door: door.clone(),
                        same: true,
                    });
                    same = true;
                }
            }
            if same {
                continue;
            }
            let found = entries.iter().find_map(|from| {
                let middle = middle_of(loser, *from)?;
                lying_under(winner, middle)
                    .map(|at| (None, at, *from))
                    .or_else(|| {
                        neighbours
                            .iter()
                            .filter(|shape| shape.id != winner.id)
                            .find_map(|shape| {
                                lying_under(shape, middle)
                                    .map(|at| (Some(shape.id.clone()), at, *from))
                            })
                    })
            });
            if let Some((mesh, at, from)) = found {
                out.push(DoorAttach {
                    mesh,
                    at,
                    loser: loser_at,
                    from,
                    door: door.clone(),
                    same: false,
                });
            }
        }
    }
    out
}

/// Whether the triangle `at` of `shape` leads on: one of its edges leads
/// somewhere.
fn leads_on(shape: &NavmeshShape, at: u32) -> bool {
    usize::try_from(at)
        .ok()
        .and_then(|index| shape.edges.get(index))
        .is_some_and(|edges| edges.iter().any(|beyond| *beyond != Beyond::Nothing))
}

/// The middle of a triangle.
fn middle_of(shape: &NavmeshShape, triangle: u32) -> Option<[f64; 3]> {
    let [first, second, third] = corners_of(shape, triangle)?;
    Some(std::array::from_fn(|axis| {
        [first, second, third]
            .iter()
            .filter_map(|corner| corner.get(axis))
            .sum::<f64>()
            / 3.0
    }))
}

/// The corners of a triangle, as floats.
fn corners_of(shape: &NavmeshShape, triangle: u32) -> Option<[[f64; 3]; 3]> {
    let corners = shape.triangles.get(usize::try_from(triangle).ok()?)?;
    let at = |vertex: u32| {
        shape
            .vertices
            .get(usize::try_from(vertex).ok()?)
            .map(|corner| corner.map(f64::from))
    };
    Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
}

/// The triangle of `shape` under or over `point` seen from above, within
/// [`DOOR_HEIGHT`] of it, the nearest in height, that leads on and carries
/// no door: where a door entry can go.
fn lying_under(shape: &NavmeshShape, point: [f64; 3]) -> Option<u32> {
    let mut best: Option<(f64, u32)> = None;
    for index in 0..shape.triangles.len() {
        let Ok(number) = u32::try_from(index) else {
            continue;
        };
        if !leads_on(shape, number) || shape.doors.iter().any(|(triangle, _)| *triangle == number) {
            continue;
        }
        let Some(corners) = corners_of(shape, number) else {
            continue;
        };
        let Some(height) = height_at(&corners, point) else {
            continue;
        };
        let apart = (height - point[2]).abs();
        if apart <= DOOR_HEIGHT && best.is_none_or(|(known, _)| apart < known) {
            best = Some((apart, number));
        }
    }
    best.map(|(_, number)| number)
}

/// The height of the triangle `corners` at `point` seen from above, if the
/// point lies on it (a unit's leeway at the edges); `None` for a triangle
/// without area seen from above.
fn height_at(corners: &[[f64; 3]; 3], point: [f64; 3]) -> Option<f64> {
    let [[ax, ay, az], [bx, by, bz], [cx, cy, cz]] = *corners;
    let [px, py, _] = point;
    let area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
    if area.abs() < 1.0 {
        return None;
    }
    // The point's weights towards each corner.
    let to_a = ((bx - px) * (cy - py) - (cx - px) * (by - py)) / area;
    let to_b = ((cx - px) * (ay - py) - (ax - px) * (cy - py)) / area;
    let to_c = 1.0 - to_a - to_b;
    // A unit's leeway, as a share of the longest side.
    let longest = [
        (ax - bx).hypot(ay - by),
        (bx - cx).hypot(by - cy),
        (cx - ax).hypot(cy - ay),
    ]
    .into_iter()
    .fold(1.0_f64, f64::max);
    let leeway = -1.0 / longest;
    (to_a >= leeway && to_b >= leeway && to_c >= leeway)
        .then_some(to_a * az + to_b * bz + to_c * cz)
}

/// The losers among `versions` (every plugin's version of one mesh, in load
/// order, the last the one the game uses), by their place: the earlier
/// versions of mods the winner was made without. A version that is the
/// same as the one before it, triangle for triangle and door for door,
/// changed nothing and is no loser: a mod that saved the mesh again
/// unchanged loses nothing when it is replaced.
pub fn losers(versions: &[&NavmeshShape], plugins: &Plugins<'_>) -> Vec<usize> {
    let Some((winner, earlier)) = versions.split_last() else {
        return Vec::new();
    };
    earlier
        .iter()
        .enumerate()
        .filter(|(index, version)| {
            !(plugins.official)(&version.plugin)
                && !(plugins.builds_on)(&winner.plugin, &version.plugin)
                && !version.plugin.eq_ignore_ascii_case(&winner.plugin)
                && !unchanged(versions, *index)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Whether the version at `index` among `versions` (in load order) is the
/// same as the one before it, triangle for triangle and door for door: its
/// plugin saved the mesh again and changed nothing.
pub fn unchanged(versions: &[&NavmeshShape], index: usize) -> bool {
    match (
        index.checked_sub(1).and_then(|before| versions.get(before)),
        versions.get(index),
    ) {
        (Some(before), Some(version)) => same_paths(before, version),
        _ => false,
    }
}

/// Whether two versions of a mesh have the same triangles, by their
/// corners, and the same doors.
fn same_paths(a: &NavmeshShape, b: &NavmeshShape) -> bool {
    if a.triangles.len() != b.triangles.len() || door_set(a) != door_set(b) {
        return false;
    }
    let (a_keys, b_keys) = (keys(a), keys(b));
    a_keys.len() == b_keys.len() && a_keys.keys().all(|key| b_keys.contains_key(key))
}

/// Why a graft is refused, as the window says it; `None` where the loser
/// has nothing of its own, so that the reason found before stands.
fn graft_refusal(reason: GraftRefusal) -> Option<PathFixRefusal> {
    match reason {
        GraftRefusal::NothingOwn => None,
        GraftRefusal::Overlaps => Some(PathFixRefusal::SamePlace),
        GraftRefusal::Blocked => Some(PathFixRefusal::Blocked),
        GraftRefusal::NotJoined => Some(PathFixRefusal::NotJoined),
        GraftRefusal::TooLarge => Some(PathFixRefusal::TooLarge),
    }
}

/// Why the loser at `loser_at` among `versions` cannot be taken back, for
/// probes: `None` where it can, `Some(None)` where the winner lacks nothing
/// of it.
#[doc(hidden)]
pub fn why_not_taken_back(
    versions: &[&NavmeshShape],
    loser_at: usize,
    neighbours: &[&NavmeshShape],
    plugins: &Plugins<'_>,
) -> Option<Option<PathFixRefusal>> {
    taken_back_plan(versions, loser_at, neighbours, plugins, &[]).err()
}

/// The loser at `loser_at` among `versions` as it would be taken back,
/// whatever the check says, for probes that draw it: its version with the
/// links to `neighbours` made again, and the neighbours that change.
#[doc(hidden)]
pub fn taken_back_anyway(
    versions: &[&NavmeshShape],
    loser_at: usize,
    neighbours: &[&NavmeshShape],
) -> Option<(NavmeshShape, Vec<NavmeshShape>)> {
    let (winner, loser) = (versions.last().copied()?, versions.get(loser_at).copied()?);
    let mut after = loser.clone();
    after.used = true;
    let neighbours_after = relink(&mut after, winner, neighbours);
    Some((after, neighbours_after))
}

/// The links that hold today between the winner (the last of `versions`) and
/// `neighbours` and would not with the loser at `loser_at` taken back, for
/// probes: the two corners of the edge, the neighbour and its triangle.
#[doc(hidden)]
pub fn links_lost_taking_back(
    versions: &[&NavmeshShape],
    loser_at: usize,
    neighbours: &[&NavmeshShape],
) -> Vec<([[i32; 3]; 2], RecordId, u32)> {
    let pair_at = |shape: &NavmeshShape, number: u32, edge: usize| {
        pair_of(shape, number, edge).unwrap_or_default()
    };
    let (Some(winner), Some(loser)) = (versions.last().copied(), versions.get(loser_at).copied())
    else {
        return Vec::new();
    };
    let mut after = loser.clone();
    let neighbours_after = relink(&mut after, winner, neighbours);
    let now: Vec<&NavmeshShape> = neighbours
        .iter()
        .map(|shape| {
            neighbours_after
                .iter()
                .find(|changed| changed.id == shape.id)
                .unwrap_or(shape)
        })
        .collect();
    let today = holding(winner, neighbours);
    let then = holding(&after, &now);
    today
        .difference(&then)
        .map(|(mesh, number, edge)| {
            let pair = neighbours
                .iter()
                .find(|shape| shape.id == *mesh)
                .map_or_else(Default::default, |shape| pair_at(shape, *number, *edge));
            (pair, mesh.clone(), *number)
        })
        .collect()
}

/// Taking the loser at `loser_at` back (ADR 0093): the plan, or why not;
/// `Err(None)` where the winner lacks nothing of the loser's.
fn taken_back_plan(
    versions: &[&NavmeshShape],
    loser_at: usize,
    neighbours: &[&NavmeshShape],
    plugins: &Plugins<'_>,
    lost_doors: &[RecordId],
) -> Result<Plan, Option<PathFixRefusal>> {
    let (Some(winner), Some(loser)) = (versions.last().copied(), versions.get(loser_at).copied())
    else {
        return Err(Some(PathFixRefusal::NotRead));
    };
    let winner_at = Some(versions.len().saturating_sub(1));
    // The version both were made from.
    let base = versions.get(..loser_at).and_then(|before| {
        before.iter().rev().find(|version| {
            (plugins.builds_on)(&loser.plugin, &version.plugin)
                && (plugins.builds_on)(&winner.plugin, &version.plugin)
        })
    });
    let Some(base) = base.copied() else {
        return Err(Some(PathFixRefusal::NoBase));
    };
    let (base_keys, winner_keys) = (keys(base), keys(winner));
    let (winner_doors, base_doors) = (door_set(winner), door_set(base));
    if !loses_something(base, loser, winner) {
        return Err(None);
    }
    // Links into other meshes are not compared: a winner made with other
    // versions of the meshes around numbers them differently and changed no
    // path by that; the links of what is taken back are made again below.
    let unchanged = winner_keys.len() == base_keys.len()
        && winner_keys.keys().all(|key| base_keys.contains_key(key))
        && inner_connections(winner) == inner_connections(base);
    if !unchanged {
        return Err(Some(PathFixRefusal::WinnerChanged));
    }
    // A door the winner added to the base (its own, or one of a plugin it
    // builds on) goes onto the triangle of the loser's version with the same
    // three corners; where the loser changed that triangle the winner's
    // change cannot be kept, and nothing is taken back.
    let loser_keys = keys(loser);
    let loser_doors = door_set(loser);
    let mut doors_in: Vec<(u32, u32, RecordId)> = Vec::new();
    for (triangle, door) in &winner.doors {
        if base_doors.contains(door) || loser_doors.contains(door) {
            continue;
        }
        let at = key_of(winner, *triangle).and_then(|key| loser_keys.get(&key).copied());
        match at {
            Some(at) if leads_on(loser, at) => doors_in.push((at, *triangle, door.clone())),
            _ => return Err(Some(PathFixRefusal::WinnerChanged)),
        }
    }
    let mut after = taken_back(loser, &base_doors, &winner_doors);
    for (at, _, door) in &doors_in {
        after.0.doors.push((*at, door.clone()));
    }
    after.0.doors.sort_by_key(|(triangle, _)| *triangle);
    // The loser numbers its triangles its own way and was made with other
    // versions of the meshes around: the links between it and the meshes
    // the game uses are made again, on both sides.
    let neighbours_after = relink(&mut after.0, winner, neighbours);
    let now: Vec<&NavmeshShape> = neighbours
        .iter()
        .map(|shape| {
            neighbours_after
                .iter()
                .find(|changed| changed.id == shape.id)
                .unwrap_or(shape)
        })
        .collect();
    let broken = cut_off_by_lost_links(winner, &after.0, neighbours, &now);
    if broken > 0 {
        return Err(Some(PathFixRefusal::LinksWouldBreak {
            count: u32::try_from(broken).unwrap_or(u32::MAX),
        }));
    }
    Ok(Plan {
        winner: winner_at,
        fix: Fix::TakeBack {
            loser: loser_at,
            doors_out: after.1,
            doors_in,
        },
        after: Some(after.0),
        neighbours_after,
        lost_doors: lost_doors.to_vec(),
        refused_before: None,
    })
}

/// How many links that hold today between `winner` and its `neighbours`
/// are lost with `after` in its place (and the neighbours as `now`) in a
/// way that cuts paths off: the neighbour's triangle no longer leads onto
/// `after` there and no other way leads from it to `after` over the meshes
/// read. A link the loser's version has no other side for (a border it built
/// on, where the neighbour's triangle led onto ground that is gone) may go
/// where the triangle is still joined to the mesh another way.
fn cut_off_by_lost_links(
    winner: &NavmeshShape,
    after: &NavmeshShape,
    neighbours: &[&NavmeshShape],
    now: &[&NavmeshShape],
) -> usize {
    let today = holding(winner, neighbours);
    let then = holding(after, now);
    let lost: Vec<&(RecordId, u32, usize)> = today.difference(&then).collect();
    if lost.is_empty() {
        return 0;
    }
    // The meshes as they would be: `after` first, then the neighbours.
    let meshes: Vec<&NavmeshShape> = std::iter::once(after)
        .chain(now.iter().copied().filter(|shape| shape.id != after.id))
        .collect();
    let place: HashMap<&RecordId, usize> = meshes
        .iter()
        .enumerate()
        .map(|(index, shape)| (&shape.id, index))
        .collect();
    let leads_back = |from: usize, number: u32, to: usize, triangle: u32| {
        meshes.get(to).is_some_and(|shape| {
            shape.edges.get(triangle as usize).is_some_and(|edges| {
                edges.iter().any(|beyond| {
                    matches!(beyond, Beyond::Link { navmesh, triangle: at }
                            if place.get(navmesh) == Some(&from) && *at == number)
                })
            })
        })
    };
    // Everything one can walk to from the mesh taken back.
    let mut seen: Vec<Vec<bool>> = meshes
        .iter()
        .map(|shape| vec![false; shape.triangles.len()])
        .collect();
    let mut open: Vec<(usize, u32)> = Vec::new();
    for number in 0..u32::try_from(after.triangles.len()).unwrap_or(0) {
        if let Some(slot) = seen
            .first_mut()
            .and_then(|list| list.get_mut(number as usize))
        {
            *slot = true;
            open.push((0, number));
        }
    }
    while let Some((mesh, number)) = open.pop() {
        let Some(edges) = meshes
            .get(mesh)
            .and_then(|shape| shape.edges.get(number as usize))
        else {
            continue;
        };
        for beyond in edges {
            let next = match beyond {
                Beyond::Nothing => continue,
                Beyond::Triangle(other) => (mesh, *other),
                Beyond::Link { navmesh, triangle } => match place.get(navmesh) {
                    // A link counts where the other side leads back.
                    Some(&to) if leads_back(mesh, number, to, *triangle) => (to, *triangle),
                    _ => continue,
                },
            };
            if let Some(slot) = seen
                .get_mut(next.0)
                .and_then(|list| list.get_mut(next.1 as usize))
                && !*slot
            {
                *slot = true;
                open.push(next);
            }
        }
    }
    lost.iter()
        .filter(|(mesh, number, _)| {
            !place
                .get(mesh)
                .and_then(|index| seen.get(*index))
                .and_then(|list| list.get(*number as usize))
                .copied()
                .unwrap_or(false)
        })
        .count()
}

/// The two corners of an edge, in a fixed order.
type Pair = [[i32; 3]; 2];

/// The two corners of edge `edge` of triangle `number` of `shape`.
fn pair_of(shape: &NavmeshShape, number: u32, edge: usize) -> Option<Pair> {
    let corners = shape.triangles.get(usize::try_from(number).ok()?)?;
    let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
    let mut pair = [at(*corners.get(edge)?)?, at(*corners.get((edge + 1) % 3)?)?];
    pair.sort_unstable();
    Some(pair)
}

/// Sets what lies beyond edge `edge` of triangle `number` of `shape`.
fn set_edge(shape: &mut NavmeshShape, number: u32, edge: usize, beyond: Beyond) {
    if let Some(slot) = usize::try_from(number)
        .ok()
        .and_then(|index| shape.edges.get_mut(index))
        .and_then(|edges| edges.get_mut(edge))
    {
        *slot = beyond;
    }
}

/// A free edge of a mesh, as it runs.
#[derive(Clone, Copy)]
struct Border {
    number: u32,
    edge: usize,
    from: [f64; 3],
    to: [f64; 3],
}

/// How far, in game units, two border edges may lie apart seen from above
/// and still run along the same line.
const BORDER_APART: f64 = 2.0;

/// How far apart in height they may lie where they overlap: the corners of
/// two meshes on one border differ by a few units.
const BORDER_HEIGHT: f64 = 64.0;

/// The least length two border edges must share, in game units.
const BORDER_SHARED: f64 = 4.0;

/// The edges of `shape` that `wanted` picks, as they run.
fn borders(shape: &NavmeshShape, wanted: &dyn Fn(&Beyond) -> bool) -> Vec<Border> {
    let mut found = Vec::new();
    let at = |vertex: u32| {
        shape
            .vertices
            .get(usize::try_from(vertex).ok()?)
            .map(|corner| corner.map(f64::from))
    };
    for (number, (corners, edges)) in (0u32..).zip(shape.triangles.iter().zip(&shape.edges)) {
        for (edge, beyond) in edges.iter().enumerate() {
            if !wanted(beyond) {
                continue;
            }
            let (Some(from), Some(to)) = (
                corners.get(edge).copied().and_then(at),
                corners.get((edge + 1) % 3).copied().and_then(at),
            ) else {
                continue;
            };
            found.push(Border {
                number,
                edge,
                from,
                to,
            });
        }
    }
    found
}

/// How long the stretch is that two border edges share: they run along the
/// same line seen from above, in opposite directions (their triangles lie on
/// either side), at about the same height. `None` where they share none.
fn shared(one: &Border, other: &Border) -> Option<f64> {
    let along = [one.to[0] - one.from[0], one.to[1] - one.from[1]];
    let length = along[0].hypot(along[1]);
    let other_along = [other.to[0] - other.from[0], other.to[1] - other.from[1]];
    if length < 1e-6 || along[0] * other_along[0] + along[1] * other_along[1] >= 0.0 {
        return None;
    }
    // Where the other's ends lie along and beside this edge.
    let place = |point: [f64; 3]| {
        let offset = [point[0] - one.from[0], point[1] - one.from[1]];
        (
            (along[0] * offset[0] + along[1] * offset[1]) / length,
            (along[0] * offset[1] - along[1] * offset[0]).abs() / length,
        )
    };
    let (first, second) = (place(other.from), place(other.to));
    if first.1 > BORDER_APART || second.1 > BORDER_APART {
        return None;
    }
    let low = first.0.min(second.0).max(0.0);
    let high = first.0.max(second.0).min(length);
    let both = high - low;
    let least = BORDER_SHARED.min(length / 2.0);
    if both < least {
        return None;
    }
    // The heights of both in the middle of what they share.
    let middle = f64::midpoint(low, high);
    let own = one.from[2] + (one.to[2] - one.from[2]) * (middle / length);
    let span = second.0 - first.0;
    let theirs = if span.abs() < 1e-6 {
        other.from[2]
    } else {
        other.from[2] + (other.to[2] - other.from[2]) * ((middle - first.0) / span)
    };
    ((own - theirs).abs() <= BORDER_HEIGHT).then_some(both)
}

/// Makes the links between `after` (a loser's version, about to be the one
/// the game uses) and the `neighbours` (the versions the game uses of the
/// meshes around) again, on both sides, and returns the neighbours that
/// change by it. `winner` is the version the neighbours' links name today.
///
/// The game links two triangles of neighbouring meshes whose edges run along
/// the same line and share a stretch of it; their corners need not be the
/// same. Where one side named the other mesh across such an edge, each side
/// names the triangle of the other it shares the longest stretch with, as
/// the triangles are numbered now. Where no edge is shared, a neighbour's
/// link onto a triangle of the winner goes to the loser's triangle with the
/// same three corners, if that one names the neighbour too. A link that
/// finds no other side leads nowhere. Links into meshes that were not read
/// stay as they are.
#[allow(clippy::too_many_lines)]
fn relink(
    after: &mut NavmeshShape,
    winner: &NavmeshShape,
    neighbours: &[&NavmeshShape],
) -> Vec<NavmeshShape> {
    let own = after.id.clone();
    let mine = borders(after, &|beyond| !matches!(beyond, Beyond::Triangle(_)));
    let after_keys = keys(after);
    let mut changed: BTreeMap<usize, NavmeshShape> = BTreeMap::new();
    // The edges of the loser's version whose link is made.
    let mut done: BTreeSet<(u32, usize)> = BTreeSet::new();
    for (position, neighbour) in neighbours.iter().enumerate() {
        if neighbour.id == own {
            continue;
        }
        let names_me =
            |beyond: &Beyond| matches!(beyond, Beyond::Link { navmesh, .. } if *navmesh == own);
        let theirs = borders(neighbour, &|beyond| {
            *beyond == Beyond::Nothing || names_me(beyond)
        });
        if theirs.is_empty() {
            continue;
        }
        let mine_names_them = |shape: &NavmeshShape, border: &Border| {
            shape
                .edges
                .get(border.number as usize)
                .and_then(|edges| edges.get(border.edge))
                .is_some_and(
                    |there| matches!(there, Beyond::Link { navmesh, .. } if *navmesh == neighbour.id),
                )
        };
        let theirs_name_me = |border: &Border| {
            neighbour
                .edges
                .get(border.number as usize)
                .and_then(|edges| edges.get(border.edge))
                .is_some_and(names_me)
        };
        // Each edge with the edge across it shares most with, where one of
        // the two named the other mesh.
        let mut best_of_mine: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
        let mut best_of_theirs: BTreeMap<usize, (f64, usize)> = BTreeMap::new();
        for (at, one) in mine.iter().enumerate() {
            for (across, other) in theirs.iter().enumerate() {
                if !mine_names_them(after, one) && !theirs_name_me(other) {
                    continue;
                }
                let Some(both) = shared(one, other) else {
                    continue;
                };
                if best_of_mine.get(&at).is_none_or(|(known, _)| both > *known) {
                    best_of_mine.insert(at, (both, across));
                }
                if best_of_theirs
                    .get(&across)
                    .is_none_or(|(known, _)| both > *known)
                {
                    best_of_theirs.insert(across, (both, at));
                }
            }
        }
        for (at, (_, across)) in &best_of_mine {
            let (Some(one), Some(other)) = (mine.get(*at), theirs.get(*across)) else {
                continue;
            };
            done.insert((one.number, one.edge));
            set_edge(
                after,
                one.number,
                one.edge,
                Beyond::Link {
                    navmesh: neighbour.id.clone(),
                    triangle: other.number,
                },
            );
        }
        for (across, other) in theirs.iter().enumerate() {
            let Some(beyond) = neighbour
                .edges
                .get(other.number as usize)
                .and_then(|edges| edges.get(other.edge))
            else {
                continue;
            };
            let wanted = if let Some(one) = best_of_theirs
                .get(&across)
                .and_then(|(_, at)| mine.get(*at))
            {
                Beyond::Link {
                    navmesh: own.clone(),
                    triangle: one.number,
                }
            } else {
                let Beyond::Link { triangle, .. } = beyond else {
                    continue;
                };
                // By the triangle the link names: the loser's with the same
                // corners, on its edge that names this mesh.
                let found = key_of(winner, *triangle)
                    .and_then(|key| after_keys.get(&key).copied())
                    .and_then(|at| {
                        let side = after
                            .edges
                            .get(usize::try_from(at).ok()?)?
                            .iter()
                            .position(|there| {
                                matches!(there, Beyond::Link { navmesh, .. }
                                    if *navmesh == neighbour.id)
                            })?;
                        Some((at, side))
                    })
                    .filter(|found| !done.contains(found));
                if let Some((at, side)) = found {
                    done.insert((at, side));
                    set_edge(
                        after,
                        at,
                        side,
                        Beyond::Link {
                            navmesh: neighbour.id.clone(),
                            triangle: other.number,
                        },
                    );
                    Beyond::Link {
                        navmesh: own.clone(),
                        triangle: at,
                    }
                } else {
                    Beyond::Nothing
                }
            };
            if wanted != *beyond {
                let copy = changed.entry(position).or_insert_with(|| {
                    let mut copy = (*neighbour).clone();
                    copy.used = true;
                    copy
                });
                set_edge(copy, other.number, other.edge, wanted);
            }
        }
    }
    // What the loser's version still names of the meshes read and found no
    // other side for leads nowhere.
    let read: BTreeSet<&RecordId> = neighbours.iter().map(|shape| &shape.id).collect();
    for border in &mine {
        let dangles = after
            .edges
            .get(border.number as usize)
            .and_then(|edges| edges.get(border.edge))
            .is_some_and(|beyond| {
                matches!(beyond, Beyond::Link { navmesh, .. }
                    if *navmesh != own && read.contains(navmesh))
            });
        if dangles && !done.contains(&(border.number, border.edge)) {
            set_edge(after, border.number, border.edge, Beyond::Nothing);
        }
    }
    changed.into_values().collect()
}

/// How many triangles the loser at `loser_at` has that the version it was
/// made from (the latest earlier one it builds on) lacks: how much it changed.
fn own_triangles(versions: &[&NavmeshShape], loser_at: usize, plugins: &Plugins<'_>) -> usize {
    let Some(loser) = versions.get(loser_at).copied() else {
        return 0;
    };
    let base = versions.get(..loser_at).and_then(|before| {
        before
            .iter()
            .rev()
            .find(|version| (plugins.builds_on)(&loser.plugin, &version.plugin))
    });
    let Some(base) = base.copied() else {
        return loser.triangles.len();
    };
    let base_keys = keys(base);
    keys(loser)
        .keys()
        .filter(|key| !base_keys.contains_key(*key))
        .count()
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

/// The doors that a loser's version connects, that no version before it
/// did (so a mod added them), that the winner does not connect, and that no
/// mesh the game uses connects.
pub fn lost_doors(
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

/// How the triangles of a version hang together among themselves, links
/// into other meshes left out ([`connections`] with every link as nothing).
fn inner_connections(shape: &NavmeshShape) -> BTreeMap<Key, Sides> {
    let mut found = connections(shape);
    for sides in found.values_mut() {
        for (_, across) in sides.iter_mut() {
            if matches!(across, Across::Link(..)) {
                *across = Across::Nothing;
            }
        }
        sides.sort();
    }
    found
}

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

/// The links between `shape` and its `neighbours` that hold, by the
/// neighbour's side (its mesh, triangle and edge): the neighbour's edge links
/// onto a triangle of `shape`, and that triangle links back onto the
/// neighbour's.
fn holding(shape: &NavmeshShape, neighbours: &[&NavmeshShape]) -> BTreeSet<(RecordId, u32, usize)> {
    let mut out = BTreeSet::new();
    for neighbour in neighbours.iter().filter(|each| each.id != shape.id) {
        for (number, edges) in (0u32..).zip(&neighbour.edges) {
            for (edge, beyond) in edges.iter().enumerate() {
                let Beyond::Link { navmesh, triangle } = beyond else {
                    continue;
                };
                if *navmesh != shape.id {
                    continue;
                }
                let answered = shape
                    .edges
                    .get(usize::try_from(*triangle).unwrap_or(usize::MAX))
                    .is_some_and(|back| {
                        back.iter().any(|there| {
                            matches!(there, Beyond::Link { navmesh: to, triangle: at }
                                if *to == neighbour.id && *at == number)
                        })
                    });
                if answered {
                    out.insert((neighbour.id.clone(), number, edge));
                }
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

    /// Why the plan repairs nothing, or why it repairs only doors.
    fn why(plan: &Plan) -> Option<PathFixRefusal> {
        match &plan.fix {
            Fix::Refused(reason) => Some(reason.clone()),
            _ => plan.refused_before.clone(),
        }
    }

    /// As `check`, without a graft: the rules of taking back and doors.
    fn check_plain(versions: &[&NavmeshShape], neighbours: &[&NavmeshShape]) -> Plan {
        let (builds_on, official) = plugins();
        plan_with(
            versions,
            neighbours,
            &|_| false,
            &Plugins {
                builds_on: &builds_on,
                official: &official,
            },
            Checks {
                graft: false,
                objects: &[],
                exclude: &[],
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
                doors_out: Vec::new(),
                doors_in: Vec::new(),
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
                doors_out: vec![(0, city_gate)],
                doors_in: Vec::new(),
            }
        );
        assert_eq!(plan.after.unwrap().doors, vec![(4, id("house.esp", 0x800))]);
    }

    #[test]
    fn a_door_the_winner_added_goes_onto_the_same_triangle_of_the_loser() {
        let (game, mut house, mut copy) = case();
        // The house numbers its triangles its own way.
        house.triangles.swap(0, 1);
        house.edges = joined(&house);
        copy.doors.push((1, id("copy.esp", 0x801)));
        let plan = check_plain(&[&game, &house, &copy], &[]);
        assert_eq!(
            plan.fix,
            Fix::TakeBack {
                loser: 1,
                doors_out: Vec::new(),
                // The winner's triangle 1 is the house's triangle 0.
                doors_in: vec![(0, 1, id("copy.esp", 0x801))],
            }
        );
        let after = plan.after.unwrap();
        assert_eq!(after.triangles, house.triangles);
        assert_eq!(
            after.doors,
            vec![(0, id("copy.esp", 0x801)), (4, id("house.esp", 0x800))]
        );
    }

    #[test]
    fn a_winner_that_adds_a_door_or_changes_the_paths_is_not_undone() {
        let (game, house, mut copy) = case();
        // On a triangle of the game's last square, which the house took out.
        copy.doors.push((4, id("copy.esp", 0x801)));
        let plan = check_plain(&[&game, &house, &copy], &[]);
        assert_eq!(why(&plan), Some(PathFixRefusal::WinnerChanged));
        // The house's triangle lies where the winner has the game's last
        // square: no graft either.
        let plan = check(&[&game, &house, &copy], &[]);
        assert_eq!(why(&plan), Some(PathFixRefusal::SamePlace));

        let (game, house, _) = case();
        let changed = strip("Copy.esp", 0, 4);
        let plan = check_plain(&[&game, &house, &changed], &[]);
        assert_eq!(why(&plan), Some(PathFixRefusal::WinnerChanged));
        // The house's door lies on the winner's square there: only it comes
        // back.
        assert_eq!(
            plan.after.map(|after| after.doors),
            Some(vec![(5, id("house.esp", 0x800))])
        );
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
                doors: vec![DoorAttach {
                    mesh: None,
                    at: 1,
                    loser: 1,
                    from: 0,
                    door: id("house.esp", 0x800),
                    same: true,
                }]
            }
        );
        let after = plan.after.unwrap();
        assert_eq!(after.triangles, winner.triangles);
        assert_eq!(after.doors, vec![(1, id("house.esp", 0x800))]);
    }

    /// The game's strip with a door the house adds on its first triangle,
    /// and the winner's strip laid again `rise` units higher, so that none
    /// of its triangles has the house's corners.
    fn re_laid(rise: i32) -> (NavmeshShape, NavmeshShape, NavmeshShape) {
        let game = strip("Skyrim.esm", 0, 3);
        let mut house = strip("House.esp", 0, 3);
        house.doors = vec![(0, id("house.esp", 0x800))];
        let mut winner = strip("Copy.esp", 0, 3);
        for corner in &mut winner.vertices {
            corner[2] += rise;
        }
        (game, house, winner)
    }

    #[test]
    fn a_door_goes_to_the_triangle_that_now_lies_there() {
        let (game, house, winner) = re_laid(10);
        let plan = check(&[&game, &house, &winner], &[]);
        assert_eq!(
            plan.fix,
            Fix::Doors {
                loser: 1,
                doors: vec![DoorAttach {
                    mesh: None,
                    at: 0,
                    loser: 1,
                    from: 0,
                    door: id("house.esp", 0x800),
                    same: false,
                }]
            }
        );
        assert_eq!(plan.refused_before, Some(PathFixRefusal::WinnerChanged));
        assert_eq!(plan.after.unwrap().doors, vec![(0, id("house.esp", 0x800))]);
        // More than half a character's height away it is not the same floor.
        let (game, house, winner) = re_laid(100);
        let plan = check(&[&game, &house, &winner], &[]);
        assert_eq!(plan.fix, Fix::Refused(PathFixRefusal::WinnerChanged));
    }

    #[test]
    fn a_door_goes_into_the_mesh_that_now_lies_there() {
        // The winner moved its mesh far away; another mesh lies where the
        // house's door was.
        let (game, house, winner) = re_laid(10_000);
        let mut other = strip("Other.esp", 0, 3);
        other.id = id("other.esp", 0x900);
        other.used = true;
        let plan = check(&[&game, &house, &winner], &[&other]);
        let Fix::Doors { doors, .. } = &plan.fix else {
            panic!("{:?}", plan.fix);
        };
        assert_eq!(doors.len(), 1);
        assert_eq!(doors[0].mesh, Some(id("other.esp", 0x900)));
        assert!(!doors[0].same);
        assert_eq!(plan.after.unwrap().doors, Vec::new());
        assert_eq!(plan.neighbours_after.len(), 1);
        assert_eq!(
            plan.neighbours_after[0].doors,
            vec![(doors[0].at, id("house.esp", 0x800))]
        );
        // A triangle that already carries a door is left to it.
        other.doors = (0..6).map(|at| (at, id("other.esp", 0x901))).collect();
        let plan = check(&[&game, &house, &winner], &[&other]);
        assert!(matches!(plan.fix, Fix::Refused(_)));
    }

    #[test]
    fn doors_of_every_loser_come_back_where_they_made_their_changes_alone() {
        let (game, house, winner) = re_laid(10);
        let mut farm = strip("Farm.esp", 0, 3);
        farm.doors = vec![(4, id("farm.esp", 0x810))];
        let plan = check(&[&game, &house, &farm, &winner], &[]);
        let Fix::Doors { loser, doors } = &plan.fix else {
            panic!("{:?}", plan.fix);
        };
        // The latest loser first.
        assert_eq!(*loser, 2);
        let found: Vec<(usize, &RecordId)> = doors
            .iter()
            .map(|attach| (attach.loser, &attach.door))
            .collect();
        assert_eq!(
            found,
            vec![(2, &id("farm.esp", 0x810)), (1, &id("house.esp", 0x800))]
        );
        assert!(matches!(
            plan.refused_before,
            Some(PathFixRefusal::Independent { .. })
        ));
    }

    #[test]
    fn a_point_on_a_triangle_has_its_height() {
        let corners = [[0.0, 0.0, 0.0], [100.0, 0.0, 100.0], [0.0, 100.0, 0.0]];
        assert_eq!(height_at(&corners, [50.0, 25.0, 0.0]), Some(50.0));
        assert_eq!(height_at(&corners, [80.0, 80.0, 0.0]), None);
        // On the edge, with a unit's leeway.
        assert!(height_at(&corners, [50.5, 50.0, 0.0]).is_some());
        let flat = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [200.0, 0.0, 0.0]];
        assert_eq!(height_at(&flat, [50.0, 0.0, 0.0]), None);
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
    fn of_several_mods_without_each_other_the_one_that_changed_most_is_taken_back() {
        let (game, house, copy) = case();
        // A small fix by another mod: the first square laid a little higher.
        let mut fix = strip("Fix.esp", 0, 3);
        fix.vertices[0][2] += 8;
        // The house has one triangle of its own, the fix two: the fix's
        // version is the one taken back, the house's change stays undone.
        let plan = check_plain(&[&game, &fix, &house, &copy], &[]);
        assert!(
            matches!(plan.fix, Fix::TakeBack { loser: 1, .. }),
            "{:?}",
            plan.fix
        );
        // Only the one that changed most is tried. The winner adds a door
        // on the game's first triangle, which the fix laid anew: the fix
        // cannot be taken back, and the house, which could, is not.
        let mut with_door = copy.clone();
        with_door.doors.push((0, id("copy.esp", 0x901)));
        let plan = check_plain(&[&game, &house, &with_door], &[]);
        assert!(matches!(plan.fix, Fix::TakeBack { loser: 1, .. }));
        let plan = check_plain(&[&game, &fix, &house, &with_door], &[]);
        assert!(!matches!(plan.fix, Fix::TakeBack { .. }), "{:?}", plan.fix);
        // A house with more of its own is taken back instead, wherever it
        // stands in the load order.
        let mut large = house.clone();
        large.vertices.push([260, 150, 0]);
        large.vertices.push([360, 50, 0]);
        large.triangles.push([5, 6, 7]);
        large.triangles.push([6, 8, 7]);
        large.edges = joined(&large);
        for versions in [[&game, &fix, &large, &copy], [&game, &large, &fix, &copy]] {
            let plan = check_plain(&versions, &[]);
            let Fix::TakeBack { loser, .. } = plan.fix else {
                panic!("{:?}", plan.fix);
            };
            assert_eq!(versions[loser].plugin, "House.esp");
            assert_eq!(plan.after.unwrap().triangles, large.triangles);
        }
    }

    #[test]
    fn several_mods_without_each_other_are_refused_where_the_winner_changed_the_paths() {
        let (game, house, _) = case();
        let mut other = strip("Farm.esp", 0, 2);
        other.vertices.push([260, -50, 0]);
        other.triangles.push([4, 6, 5]);
        other.edges = joined(&other);
        // The winner laid a fourth square: it changed the paths itself.
        let copy = strip("Copy.esp", 0, 4);
        let plan = check_plain(&[&game, &house, &other, &copy], &[]);
        assert_eq!(
            why(&plan),
            Some(PathFixRefusal::Independent {
                losers: vec!["House.esp".to_owned(), "Farm.esp".to_owned()]
            })
        );
        let (game, house, copy) = case();
        // A mod made with the other is the one taken back.
        let mut extended = house.clone();
        extended.plugin = "House Extended.esp".to_owned();
        if let Some(corner) = extended.vertices.last_mut() {
            corner[2] += 8;
        }
        let plan = check(&[&game, &house, &extended, &copy], &[]);
        assert!(matches!(plan.fix, Fix::TakeBack { loser: 2, .. }));
    }

    #[test]
    fn a_mod_that_saved_the_paths_again_unchanged_is_no_loser() {
        let (game, house, copy) = case();
        let mut again = house.clone();
        again.plugin = "House Again.esp".to_owned();
        let (builds_on, official) = plugins();
        let plugins = Plugins {
            builds_on: &builds_on,
            official: &official,
        };
        assert_eq!(losers(&[&game, &house, &again, &copy], &plugins), vec![1]);
        // A copy of the game's own paths loses nothing either.
        let mut same = game.clone();
        same.plugin = "Resaved.esp".to_owned();
        assert_eq!(
            losers(&[&game, &same, &copy], &plugins),
            Vec::<usize>::new()
        );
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
            why(&check_plain(&[&house, &copy], &[])),
            Some(PathFixRefusal::NoBase)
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
        // The neighbour's link is made again onto the house's number.
        let plan = check_plain(&[&game, &house, &copy], &[&neighbour]);
        assert!(matches!(plan.fix, Fix::TakeBack { .. }), "{:?}", plan.fix);
        assert_eq!(plan.neighbours_after.len(), 1);
        assert_eq!(
            plan.neighbours_after[0].edges[7][1],
            Beyond::Link {
                navmesh: id("skyrim.esm", 0x10),
                triangle: 0,
            }
        );
        assert_eq!(plan.after.as_ref().unwrap().edges[0][2], link);
        // Numbered as the game numbers it, the link holds as it is and the
        // neighbour stays untouched.
        let (_, mut numbered, _) = case();
        numbered.edges[1][2] = link.clone();
        let plan = check(&[&game, &numbered, &copy], &[&neighbour]);
        assert!(matches!(plan.fix, Fix::TakeBack { .. }));
        assert_eq!(plan.neighbours_after.len(), 0);
        // A house that no longer names the neighbour there breaks the link,
        // the only way from the neighbour onto it: nothing is taken back.
        house.edges[0][2] = Beyond::Nothing;
        let plan = check_plain(&[&game, &house, &copy], &[&neighbour]);
        assert_eq!(
            why(&plan),
            Some(PathFixRefusal::LinksWouldBreak { count: 1 })
        );
        // With another way from the neighbour onto the house's version the
        // link may go: what lay beyond it is gone in that version.
        house.edges[2][0] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 6,
        };
        neighbour.edges[6][0] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x10),
            triangle: 2,
        };
        game.edges[2][0] = house.edges[2][0].clone();
        copy.edges[2][0] = house.edges[2][0].clone();
        let plan = check_plain(&[&game, &house, &copy], &[&neighbour]);
        assert!(matches!(plan.fix, Fix::TakeBack { .. }), "{:?}", plan.fix);
        let changed = &plan.neighbours_after[0];
        assert_eq!(changed.edges[7][1], Beyond::Nothing);
    }

    /// Two strips side by side that share the border at x = 0, linked there:
    /// the west one (the neighbour) and the east one (the mesh), as the game
    /// has them.
    fn bordering() -> (NavmeshShape, NavmeshShape) {
        let mut mesh = strip("Skyrim.esm", 0, 3);
        let mut neighbour = strip("Skyrim.esm", -100, 1);
        neighbour.id = id("skyrim.esm", 0x11);
        // The mesh's triangle 1 has the border from 0,100 to 0,0; the
        // neighbour's triangle 0 has it from 0,0 to 0,100.
        mesh.edges[1][2] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 0,
        };
        neighbour.edges[0][1] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x10),
            triangle: 1,
        };
        (mesh, neighbour)
    }

    #[test]
    fn a_loser_that_laid_the_border_triangle_anew_is_linked_by_the_shared_edge() {
        let (game, neighbour) = bordering();
        let mut copy = game.clone();
        copy.plugin = "Copy.esp".to_owned();
        // The house cuts the first square another way (the other diagonal)
        // and names the neighbour by a number of its own making.
        let mut house = game.clone();
        house.plugin = "House.esp".to_owned();
        house.triangles[0] = [0, 2, 1];
        house.triangles[1] = [2, 3, 1];
        house.edges = joined(&house);
        house.edges[0][2] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 9,
        };
        house.edges[3][0] = Beyond::Triangle(4);
        let plan = check_plain(&[&game, &house, &copy], &[&neighbour]);
        assert!(matches!(plan.fix, Fix::TakeBack { .. }), "{:?}", plan.fix);
        let after = plan.after.unwrap();
        // The house's triangle 0 holds the border now, and names the
        // neighbour's triangle as the game numbers it.
        assert_eq!(
            after.edges[0][2],
            Beyond::Link {
                navmesh: id("skyrim.esm", 0x11),
                triangle: 0,
            }
        );
        assert_eq!(plan.neighbours_after.len(), 1);
        assert_eq!(
            plan.neighbours_after[0].edges[0][1],
            Beyond::Link {
                navmesh: id("skyrim.esm", 0x10),
                triangle: 0,
            }
        );
    }

    #[test]
    fn a_winner_whose_links_alone_differ_from_the_game_changed_no_path() {
        let (game, neighbour) = bordering();
        let (_, mut house, _) = case();
        house.edges[1][2] = game.edges[1][2].clone();
        // The winner was made with another version of the neighbour: it
        // names another triangle there.
        let mut copy = game.clone();
        copy.plugin = "Copy.esp".to_owned();
        copy.edges[1][2] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 5,
        };
        let plan = check_plain(&[&game, &house, &copy], &[&neighbour]);
        assert!(matches!(plan.fix, Fix::TakeBack { .. }), "{:?}", plan.fix);
    }

    #[test]
    fn where_both_changed_the_paths_the_losers_own_are_grafted() {
        let game = strip("Skyrim.esm", 0, 3);
        // The house adds a triangle north of the first square, with its
        // door; the winner adds a square of its own in the east.
        let mut house = strip("House.esp", 0, 3);
        house.vertices.push([50, 180, 0]);
        house.triangles.push([3, 1, 8]);
        house.edges = joined(&house);
        house.doors.push((6, id("house.esp", 0x800)));
        let winner = strip("Copy.esp", 0, 4);
        let plan = check(&[&game, &house, &winner], &[]);
        let Fix::Graft { loser, graft } = &plan.fix else {
            panic!("{:?}", plan.fix);
        };
        assert_eq!(*loser, 1);
        assert_eq!(graft.grafted, vec![(6, 8)]);
        assert_eq!(graft.doors, vec![(8, 6, id("house.esp", 0x800))]);
        let after = plan.after.unwrap();
        assert_eq!(after.triangles.len(), 9);
        assert_eq!(after.triangles[..8], winner.triangles[..]);
        assert_eq!(plan.neighbours_after, Vec::new());
        // Without the graft, only the door could be re-attached, and it
        // lies on the new triangle.
        assert_eq!(
            check_plain(&[&game, &house, &winner], &[]).fix,
            Fix::Refused(PathFixRefusal::WinnerChanged)
        );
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
