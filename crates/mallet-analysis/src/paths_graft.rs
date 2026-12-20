//! The paths an earlier mod added, grafted into the version of a
//! navigation mesh the game uses (the third repair between mods, after
//! taking a version back and re-attaching doors).
//!
//! Where a later plugin's mesh (the *winner*) was made without an earlier
//! mod's (the *loser*), and both changed it, neither version can simply be
//! taken: the winner's has its own paths, the loser's an upper floor or a
//! yard the winner lacks. The graft keeps the winner's mesh whole, with
//! every triangle at its number, and adds after them the loser's triangles
//! that lie where the winner has no paths:
//!
//! 1. Each of the loser's triangles is the *same* as one of the winner's
//!    (the same three corners), one a version the winner was made with had
//!    and the winner *took out* (never brought back), one that *overlaps*
//!    the winner's paths in another shape (seen from above, less than a
//!    character's height apart: the two mods changed the same place, which
//!    is not joined), or the loser's *own*.
//! 2. Of its own triangles, those over an object the loser's paths were not
//!    made with (one another plugin placed) are left out, as are pieces
//!    that would join nothing: a piece is taken when one of its edges meets
//!    an open edge of the winner's paths where the loser's paths went on, a
//!    link to a neighbouring mesh can be made, or a door leads onto it.
//! 3. Corners within [`WELD`] of one of the winner's are that corner. An
//!    edge the loser joined is joined to the winner's triangle with the same
//!    two corners where that edge leads nowhere, on both sides; otherwise it
//!    stays open.
//! 4. Links to neighbouring meshes are made on both sides where the
//!    neighbour's edge with the same corners leads nowhere or names a
//!    triangle of this mesh that does not have that edge (a link made for
//!    the loser's numbering). Links of neighbours into this mesh that name
//!    a triangle without that edge are renumbered to the one that has it.
//! 5. The loser's door entries on grafted triangles go with them; a lost
//!    door on a triangle both versions share is re-attached there.
//!
//! The neighbouring meshes changed are returned whole, with every triangle
//! at its number; only edges change. Whether characters then reach what
//! was lost, and lose nothing, is checked by the caller with the paths
//! around ([`crate::paths_lost::prove`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};

use crate::contact::Point;
use crate::geometry::mesh_corners;
use crate::tin::Tin;
use crate::walkways::{Hidden, Surface};

/// Corners closer than this, in game units, are one corner: the versions
/// of a mesh store the same corner with the same whole numbers, so this
/// only bridges rounding.
pub const WELD: f64 = 4.0;

/// Two surfaces less than this apart in height, in game units (about a
/// character's height), cannot both be walked on: where the loser's paths
/// lie over the winner's that close, the two mods changed the same place.
pub const CLEARANCE: f64 = 128.0;

/// How much of a triangle, in square game units, has to lie over another
/// for the two to overlap; triangles that only share an edge do not.
const MIN_OVERLAP: f64 = 16.0;

/// How far a corner of a grafted triangle may be moved onto a corner of
/// the border of the winner's paths, seen from above, in game units: where
/// the loser's paths went on beside the winner's, the two borders rarely
/// share corners. As far as the path tools snap an outline (ADR 0098).
pub const SNAP: f64 = 48.0;

/// How far in height such a corner may be moved, in game units.
const SNAP_HEIGHT: f64 = 64.0;

/// How far from a long edge of the winner's border, seen from above in
/// game units, the corners of a seam may lie for that edge to be split
/// where they meet it.
const ALONG: f64 = 24.0;

/// The shortest piece of an edge a split leaves, in game units.
const MIN_PIECE: f64 = 8.0;

/// The most corners of the winner's border one edge of the loser's may be
/// laid along.
const MOST_ALONG: usize = 16;

/// How far the border of the winner's paths may lie from an edge of the
/// loser's where they do not meet, for the gap between them to be filled,
/// seen from above, in game units (about 2.3 m): where the two mods moved a
/// wall or an opening a little.
pub const GAP: f64 = 160.0;

/// The steepest a gap between the two borders may rise or fall, in game
/// units up per unit across: 45 degrees, about what characters walk up
/// outside. Where the winner's ground lies higher or lower than the
/// loser's, as where one mod levelled a yard.
const STEEPEST: f64 = 1.0;

/// How far from a triangle of the loser's that runs through a model of
/// its own, seen from above in game units (about 1.8 m), the model's steep
/// parts are not taken for a wall: an opening and what frames it.
const CROSSED_NEAR: f64 = 128.0;

/// The most corners of the winner's border one gap may run along.
const MOST_ALONG_GAP: usize = 64;

/// The most edges of the loser's in one gap that is filled.
const MOST_IN_GAP: usize = 24;

/// The least twice-area, in square game units, of a triangle laid.
const MIN_TWICE_AREA: f64 = 2.0;

/// The side of the squares triangles and corners are sorted into.
const BUCKET: f64 = 256.0;

/// The most triangles and corners a mesh can have: they are numbered with
/// 16 bits, the highest number meaning none.
const MOST: usize = 0xFFFF;

/// A triangle by its three corners, in a fixed order.
type Key = [[i32; 3]; 3];

/// What the graft does with the loser's triangles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraftCounts {
    /// Triangles the winner has with the same corners.
    pub same: usize,
    /// Triangles of a version the winner was made with that the winner
    /// took out: never brought back.
    pub taken_out: usize,
    /// The loser's own triangles that lie over the winner's paths in
    /// another shape: the two changed the same place.
    pub overlapping: usize,
    /// The loser's own triangles over an object it was not made with.
    pub blocked: usize,
    /// The loser's own triangles in pieces that would join nothing.
    pub cut_off: usize,
    /// The triangles grafted.
    pub grafted: usize,
    /// Corners moved onto the border of the winner's paths.
    pub snapped: usize,
    /// Triangles laid in gaps between the two borders.
    pub filled: usize,
    /// Edges of the winner's border split where a seam runs along them.
    pub split: usize,
    /// Edges joined to the winner's paths.
    pub seams: usize,
    /// Edges the loser joined that stay open.
    pub open: usize,
    /// Links to neighbouring meshes made, kept or renumbered, each side
    /// counted.
    pub links: usize,
}

/// Why nothing is grafted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraftRefusal {
    /// The loser has no triangles of its own.
    NothingOwn,
    /// All of them lie over the winner's paths in another shape.
    Overlaps,
    /// All that do not lie over objects the loser's paths were not made
    /// with.
    Blocked,
    /// None of its pieces would join the winner's paths, a neighbour or a
    /// door.
    NotJoined,
    /// The mesh would have more triangles or corners than it can number.
    TooLarge,
}

/// A graft that can be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graft {
    /// The winner's version with the grafted triangles after its own,
    /// the seams joined and the doors attached: the version the game would
    /// use.
    pub after: NavmeshShape,
    /// The neighbouring meshes whose edges change, as the game would use
    /// them: the same triangles in the same order.
    pub neighbours: Vec<NavmeshShape>,
    /// Each grafted triangle: its number in the loser's version and in
    /// [`Self::after`].
    pub grafted: Vec<(u32, u32)>,
    /// Each piece added where an edge of the winner's border was split for a
    /// seam: its number in [`Self::after`] and the winner's triangle it was
    /// cut from, which keeps its number.
    pub cut: Vec<(u32, u32)>,
    /// The numbers in [`Self::after`] of the triangles laid in gaps between
    /// the two borders (they belong to neither version).
    pub filled: Vec<u32>,
    /// Each door attached: the triangle in [`Self::after`], the triangle in
    /// the loser's version, and the door.
    pub doors: Vec<(u32, u32, RecordId)>,
    /// What happened to the loser's triangles.
    pub counts: GraftCounts,
    /// The corners where the grafted pieces met the winner's paths or each
    /// other at a corner only, and what was done (see
    /// [`crate::navmesh_repair::Joints`]); the triangles laid there are in
    /// [`Self::filled`].
    pub joints: crate::navmesh_repair::Joints,
}

/// Grafts what `loser` added into `winner`. `known` are the versions the
/// winner was made with (what it took out of them is not brought back);
/// `neighbours` the versions the game uses of the meshes around; `objects`
/// the objects the loser's paths were not made with, which the grafted
/// triangles must not lie on, run into or run through (a wall); `lost_doors`
/// the doors no mesh the game uses connects, which are re-attached on
/// triangles both versions share; `made_with` the objects the loser's paths
/// were made with, which only the triangles laid in gaps, new ground the
/// loser never laid, must not run through either.
///
/// # Errors
///
/// Why nothing can be grafted, with what was found.
pub fn graft(
    winner: &NavmeshShape,
    loser: &NavmeshShape,
    known: &[&NavmeshShape],
    neighbours: &[&NavmeshShape],
    objects: &[Hidden<'_>],
    lost_doors: &[RecordId],
    made_with: &[Hidden<'_>],
) -> Result<Graft, (GraftRefusal, GraftCounts)> {
    graft_excluding(
        winner,
        loser,
        known,
        neighbours,
        objects,
        lost_doors,
        made_with,
        &BTreeSet::new(),
    )
}

/// As [`graft`], leaving out the triangles of the loser's `excluded` (by
/// their numbers there) as if an object stood on them: the provenance
/// check ([`crate::paths_provenance`]) names the ones that would run
/// through something the winner respected.
///
/// # Errors
///
/// Why nothing can be grafted, with what was found.
// The stages of the graft, one after the other, as the module describes.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub fn graft_excluding(
    winner: &NavmeshShape,
    loser: &NavmeshShape,
    known: &[&NavmeshShape],
    neighbours: &[&NavmeshShape],
    objects: &[Hidden<'_>],
    lost_doors: &[RecordId],
    made_with: &[Hidden<'_>],
    excluded: &BTreeSet<u32>,
) -> Result<Graft, (GraftRefusal, GraftCounts)> {
    let mut counts = GraftCounts::default();
    let winner_keys = keys(winner);
    let known_keys: BTreeSet<Key> = known
        .iter()
        .flat_map(|shape| keys(shape).into_keys())
        .collect();

    // What lies where the loser's own triangles would go: the winner's
    // paths, and the paths it took out of the versions it was made with.
    let mut occupied = Buckets::default();
    for number in 0..winner.triangles.len() {
        if let Some(corners) = corners_of(winner, number) {
            occupied.add(corners);
        }
    }
    for shape in known {
        for number in 0..shape.triangles.len() {
            let taken_out =
                key_of(shape, number).is_some_and(|key| !winner_keys.contains_key(&key));
            if let (true, Some(corners)) = (taken_out, corners_of(shape, number)) {
                occupied.add(corners);
            }
        }
    }

    // 1. Sort the loser's triangles.
    let mut same: HashMap<u32, u32> = HashMap::new();
    let mut own: BTreeSet<u32> = BTreeSet::new();
    for number in 0..loser.triangles.len() {
        let (Ok(at), Some(key)) = (u32::try_from(number), key_of(loser, number)) else {
            continue;
        };
        if let Some(theirs) = winner_keys.get(&key) {
            same.insert(at, *theirs);
            counts.same += 1;
        } else if known_keys.contains(&key) {
            counts.taken_out += 1;
        } else if corners_of(loser, number).is_some_and(|corners| occupied.overlaps(&corners)) {
            counts.overlapping += 1;
        } else if corners_of(loser, number)
            .is_none_or(|corners| turn(corners).abs() < MIN_TWICE_AREA)
        {
            // A triangle without area carries nobody.
            counts.cut_off += 1;
        } else {
            own.insert(at);
        }
    }
    if own.is_empty() {
        let reason = if counts.overlapping > 0 {
            GraftRefusal::Overlaps
        } else {
            GraftRefusal::NothingOwn
        };
        return Err((reason, counts));
    }

    // 2. Leave out what lies on, runs into or runs through objects it was
    //    not made with.
    let surfaces: Vec<Surface> = objects.iter().filter_map(Surface::of).collect();
    // The objects the loser's paths were made with count as walls for what
    // is laid in gaps, except near where its paths run through one: there
    // its model is not what stops a character (a gate's opening, a plant,
    // an overhang), while the rest of it, a wall along the yard, still is.
    let loser_corners: Vec<[Point; 3]> = (0..loser.triangles.len())
        .filter_map(|index| corners_of(loser, index))
        .collect();
    let own_surfaces: Vec<Surface> = made_with
        .iter()
        .filter_map(Surface::of)
        .filter_map(|surface| {
            let crossing: Vec<[Point; 3]> = loser_corners
                .iter()
                .filter(|corners| surface.crosses(**corners))
                .copied()
                .collect();
            if crossing.is_empty() {
                Some(surface)
            } else {
                surface.without_steep_near(&crossing, CROSSED_NEAR)
            }
        })
        .collect();
    own.retain(|number| {
        let blocked = excluded.contains(number)
            || usize::try_from(*number)
                .ok()
                .and_then(|index| corners_of(loser, index))
                .is_some_and(|corners| surfaces.iter().any(|surface| in_the_way(surface, corners)));
        if blocked {
            counts.blocked += 1;
        }
        !blocked
    });
    if own.is_empty() {
        return Err((GraftRefusal::Blocked, counts));
    }

    // 3. Corners on the winner's: within WELD of one, or, along a seam
    //    where the loser's paths went on, moved onto its border; where the
    //    seam runs along one long edge of the border, that edge is split.
    //    The winner's mesh is prepared in `base`: a split triangle keeps
    //    its number, its new pieces follow the winner's triangles.
    let weld = Welding::new(winner, loser);
    let mut base = winner.clone();
    let mut border = Border::new(&base);
    let mut cut: Vec<(u32, u32)> = Vec::new();
    let mut snapped: HashMap<u32, u32> = weld.to_winner.clone();
    let mut splits: HashMap<u32, (usize, Vec<u32>)> = HashMap::new();
    let mut joined_edges: BTreeSet<(u32, usize)> = BTreeSet::new();
    for number in &own {
        for (edge, (beyond, _)) in sides(loser, *number).iter().enumerate() {
            let Beyond::Triangle(other) = beyond else {
                continue;
            };
            if own.contains(other) {
                continue;
            }
            let Some(corners) = usize::try_from(*number)
                .ok()
                .and_then(|index| loser.triangles.get(index))
            else {
                continue;
            };
            let [a, b, _] = turned(corners, edge);
            let (Some(pa), Some(pb)) = (loser_point(loser, a), loser_point(loser, b)) else {
                continue;
            };
            let from = snapped
                .get(&a)
                .copied()
                .or_else(|| border.nearest(&base, pa));
            let to = snapped
                .get(&b)
                .copied()
                .or_else(|| border.nearest(&base, pb));
            let chain = from
                .zip(to)
                .and_then(|(from, to)| Some((from, to, border.chain(&base, from, to, pa, pb)?)));
            if let Some((from, to, chain)) = chain
                && !(chain.len() > 2 && splits.contains_key(number))
            {
                let mut trial = snapped.clone();
                trial.insert(a, from);
                trial.insert(b, to);
                let fan_ok =
                    chain.len() <= 2 || fan_keeps_turn(&base, loser, &trial, *number, edge, &chain);
                if fan_ok && keeps_shape(&base, loser, &own, &trial, &[a, b]) {
                    counts.snapped += [a, b]
                        .iter()
                        .filter(|corner| !snapped.contains_key(corner))
                        .count();
                    snapped = trial;
                    joined_edges.insert((*number, edge));
                    if chain.len() > 2 {
                        splits.insert(*number, (edge, chain));
                    }
                    continue;
                }
            }
            // Along one long edge of the border: split it where the seam
            // meets it.
            let mut trial_base = base.clone();
            let Some((at_a, at_b, pieces_cut)) = split_along(
                &mut trial_base,
                [pa, pb],
                [snapped.get(&a).copied(), snapped.get(&b).copied()],
            ) else {
                continue;
            };
            let mut trial = snapped.clone();
            trial.insert(a, at_a);
            trial.insert(b, at_b);
            if keeps_shape(&trial_base, loser, &own, &trial, &[a, b]) {
                counts.snapped += [a, b]
                    .iter()
                    .filter(|corner| !snapped.contains_key(corner))
                    .count();
                counts.split += 1;
                snapped = trial;
                base = trial_base;
                cut.extend(pieces_cut);
                border = Border::new(&base);
                joined_edges.insert((*number, edge));
            }
        }
    }

    // The triangles to add: the loser's own, those along a seam split into
    // a fan along the winner's border.
    let corner = |vertex: u32| match snapped.get(&vertex) {
        Some(theirs) => Corner::Winner(*theirs),
        None => Corner::Loser(vertex),
    };
    let mut seams_left: Vec<Seam> = Vec::new();
    for number in &own {
        let index = usize::try_from(*number).unwrap_or(usize::MAX);
        let (Some(corners), Some(beyond)) = (loser.triangles.get(index), loser.edges.get(index))
        else {
            continue;
        };
        for (edge, across) in beyond.iter().enumerate() {
            if let Beyond::Triangle(other) = across
                && !own.contains(other)
                && !joined_edges.contains(&(*number, edge))
            {
                seams_left.push(Seam {
                    triangle: *number,
                    across: *other,
                    from: turned(corners, edge)[0],
                    to: turned(corners, edge)[1],
                });
            }
        }
    }
    let mut loser_floor = Buckets::default();
    for number in 0..loser.triangles.len() {
        if let Some(corners) = corners_of(loser, number) {
            loser_floor.add(corners);
        }
    }
    // The winner's triangles at each corner of its border: whether its own
    // ground slopes on towards a seam.
    let mut ground: HashMap<[i64; 3], Vec<[Point; 3]>> = HashMap::new();
    for index in 0..base.triangles.len() {
        let (Some(numbers), Some(corners)) = (base.triangles.get(index), corners_of(&base, index))
        else {
            continue;
        };
        for (vertex, at) in numbers.iter().zip(corners) {
            if border.next.contains_key(vertex) {
                ground.entry(spot(at)).or_default().push(corners);
            }
        }
    }
    let gaps = Gaps {
        winner: &base,
        loser,
        border: &border,
        occupied: &occupied,
        loser_floor: &loser_floor,
        surfaces: &surfaces,
        own_surfaces: &own_surfaces,
        ground: &ground,
    };
    let mut fills: Vec<Part> = Vec::new();
    for line in seam_lines(&seams_left) {
        if let Some(filled) = gaps.fill(&line, &corner) {
            counts.filled += filled.len();
            fills.extend(filled);
        }
    }
    let mut parts: Vec<Part> = Vec::new();
    for number in &own {
        let index = usize::try_from(*number).unwrap_or(usize::MAX);
        let (Some(corners), Some(beyond)) = (loser.triangles.get(index), loser.edges.get(index))
        else {
            continue;
        };
        match splits.get(number) {
            Some((edge, chain)) => {
                let far = corner(turned(corners, *edge)[2]);
                let last = chain.len().saturating_sub(2);
                for (step, pair) in chain.windows(2).enumerate() {
                    let (Some(first), Some(second)) = (pair.first(), pair.get(1)) else {
                        continue;
                    };
                    let sibling = Beyond::Triangle(*number);
                    parts.push(Part {
                        origin: *number,
                        fill: false,
                        corners: [Corner::Winner(*first), Corner::Winner(*second), far],
                        beyond: [
                            turned(beyond, *edge)[0].clone(),
                            if step == last {
                                turned(beyond, *edge)[1].clone()
                            } else {
                                sibling.clone()
                            },
                            if step == 0 {
                                turned(beyond, *edge)[2].clone()
                            } else {
                                sibling
                            },
                        ],
                    });
                }
            }
            None => parts.push(Part {
                origin: *number,
                fill: false,
                corners: corners.map(corner),
                beyond: beyond.clone(),
            }),
        }
    }
    parts.extend(fills);
    let position = |at: Corner| -> Option<Point> {
        match at {
            Corner::Winner(vertex) => loser_point(&base, vertex),
            Corner::Loser(vertex) => loser_point(loser, vertex),
        }
    };
    let ends_of = |part: &Part, edge: usize| -> Option<[Point; 2]> {
        Some([
            position(*part.corners.get(edge)?)?,
            position(*part.corners.get((edge + 1) % 3)?)?,
        ])
    };
    let edges = EdgeIndex::new(&base);
    let seam_of = |shape: &NavmeshShape, part: &Part, edge: usize| -> Option<(u32, usize)> {
        let (Some(Corner::Winner(_)), Some(Corner::Winner(_))) =
            (part.corners.get(edge), part.corners.get((edge + 1) % 3))
        else {
            return None;
        };
        edges
            .find(shape, ends_of(part, edge)?)
            .filter(|(theirs, side)| open(shape, *theirs, *side))
    };
    let doors_on: BTreeSet<u32> = loser.doors.iter().map(|(triangle, _)| *triangle).collect();
    let neighbour_of = |id: &RecordId| {
        neighbours
            .iter()
            .copied()
            .find(|shape| shape.id == *id && shape.id != winner.id)
    };

    // 4. Pieces of the loser's own triangles, and which would join anything.
    let mut kept_origins: BTreeSet<u32> = BTreeSet::new();
    for piece in pieces(loser, &own) {
        let joins = parts
            .iter()
            .filter(|part| piece.binary_search(&part.origin).is_ok())
            .any(|part| {
                doors_on.contains(&part.origin)
                    || part
                        .beyond
                        .iter()
                        .enumerate()
                        .any(|(edge, beyond)| match beyond {
                            Beyond::Triangle(other) if !own.contains(other) => {
                                seam_of(&base, part, edge).is_some()
                            }
                            Beyond::Link { navmesh, triangle } => ends_of(part, edge)
                                .zip(neighbour_of(navmesh))
                                .and_then(|(ends, neighbour)| {
                                    linkable(neighbour, *triangle, ends, &base)
                                })
                                .is_some(),
                            _ => false,
                        })
            });
        if joins {
            kept_origins.extend(piece.iter().copied());
        } else {
            counts.cut_off += piece.len();
        }
    }
    parts.retain(|part| kept_origins.contains(&part.origin));
    if parts.is_empty() {
        return Err((GraftRefusal::NotJoined, counts));
    }

    // 5. Number the triangles and their corners after the winner's.
    let mut after = base.clone();
    after.used = true;
    let first = after.triangles.len();
    let mut new_vertex: HashMap<u32, u32> = HashMap::new();
    for part in &parts {
        let mut mapped = [0u32; 3];
        for (slot, at) in mapped.iter_mut().zip(part.corners) {
            *slot = match at {
                Corner::Winner(vertex) => vertex,
                Corner::Loser(vertex) => {
                    if let Some(known) = new_vertex.get(&vertex) {
                        *known
                    } else {
                        let Some(point) = usize::try_from(vertex)
                            .ok()
                            .and_then(|index| loser.vertices.get(index))
                        else {
                            return Err((GraftRefusal::NotJoined, counts));
                        };
                        let index = count_u32(after.vertices.len());
                        after.vertices.push(*point);
                        new_vertex.insert(vertex, index);
                        index
                    }
                }
            };
        }
        after.triangles.push(mapped);
        after
            .edges
            .push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
    }
    if after.triangles.len() >= MOST || after.vertices.len() >= MOST {
        return Err((GraftRefusal::TooLarge, counts));
    }
    counts.grafted = parts.len();
    let number_of = |index: usize| count_u32(first + index);
    let mut by_origin: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut filled_parts: Vec<usize> = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if part.fill {
            filled_parts.push(index);
        } else {
            by_origin.entry(part.origin).or_default().push(index);
        }
    }

    // 6. Join the edges: among themselves, to the winner's, to neighbours.
    let mut changed: BTreeMap<RecordId, NavmeshShape> = BTreeMap::new();
    for (index, part) in parts.iter().enumerate() {
        let at = number_of(index);
        for (edge, beyond) in part.beyond.iter().enumerate() {
            let (Some(u), Some(v)) = (part.corners.get(edge), part.corners.get((edge + 1) % 3))
            else {
                continue;
            };
            let facing = |other: &u32| {
                by_origin
                    .get(other)
                    .into_iter()
                    .flatten()
                    .chain(by_origin.get(&part.origin).into_iter().flatten())
                    .chain(&filled_parts)
                    .find(|candidate| {
                        **candidate != index
                            && parts.get(**candidate).is_some_and(|theirs| {
                                (0..3).any(|side| {
                                    theirs.corners.get(side) == Some(v)
                                        && theirs.corners.get((side + 1) % 3) == Some(u)
                                })
                            })
                    })
                    .map(|candidate| Beyond::Triangle(number_of(*candidate)))
            };
            let joined = match beyond {
                Beyond::Nothing => continue,
                Beyond::Triangle(other) if kept_origins.contains(other) => facing(other),
                Beyond::Triangle(other) if facing(other).is_some() => facing(other),
                Beyond::Triangle(_) => seam_of(&after, part, edge).map(|(theirs, side)| {
                    set_edge(&mut after, theirs, side, Beyond::Triangle(at));
                    counts.seams += 1;
                    Beyond::Triangle(theirs)
                }),
                Beyond::Link { navmesh, triangle } => {
                    let neighbour = changed
                        .get(navmesh)
                        .or_else(|| neighbour_of(navmesh))
                        .cloned();
                    neighbour
                        .zip(ends_of(part, edge))
                        .and_then(|(mut neighbour, ends)| {
                            let (theirs, side) = linkable(&neighbour, *triangle, ends, &after)?;
                            set_edge(
                                &mut neighbour,
                                theirs,
                                side,
                                Beyond::Link {
                                    navmesh: winner.id.clone(),
                                    triangle: at,
                                },
                            );
                            changed.insert(navmesh.clone(), neighbour);
                            counts.links += 2;
                            Some(Beyond::Link {
                                navmesh: navmesh.clone(),
                                triangle: theirs,
                            })
                        })
                }
            };
            match joined {
                Some(joined) => set_edge(&mut after, at, edge, joined),
                None => counts.open += 1,
            }
        }
    }

    // Links of neighbours into this mesh made for another numbering.
    let all_edges = EdgeIndex::new(&after);
    for neighbour in neighbours.iter().filter(|shape| shape.id != winner.id) {
        let mut shape = changed
            .get(&neighbour.id)
            .cloned()
            .unwrap_or_else(|| (*neighbour).clone());
        let mut renumbered = false;
        for index in 0..shape.triangles.len() {
            for (edge, (beyond, ends)) in sides(&shape, count_u32(index)).into_iter().enumerate() {
                let Beyond::Link { navmesh, triangle } = beyond else {
                    continue;
                };
                if navmesh != winner.id || has_edge(&after, triangle, ends) {
                    continue;
                }
                let back = Beyond::Link {
                    navmesh: shape.id.clone(),
                    triangle: count_u32(index),
                };
                let Some((theirs, side)) = all_edges.find(&after, ends).filter(|(t, s)| {
                    edge_of(&after, *t, *s).is_some_and(|b| *b == Beyond::Nothing || *b == back)
                }) else {
                    continue;
                };
                set_edge(&mut after, theirs, side, back);
                set_edge(
                    &mut shape,
                    count_u32(index),
                    edge,
                    Beyond::Link {
                        navmesh: winner.id.clone(),
                        triangle: theirs,
                    },
                );
                counts.links += 2;
                renumbered = true;
            }
        }
        if renumbered {
            changed.insert(shape.id.clone(), shape);
        }
    }

    // 7. Doors.
    let mut doors = Vec::new();
    for (triangle, door) in &loser.doors {
        if let Some(index) = by_origin.get(triangle).and_then(|indices| indices.first()) {
            doors.push((number_of(*index), *triangle, door.clone()));
        } else if let Some(theirs) = same.get(triangle)
            && lost_doors.contains(door)
            && !winner.doors.contains(&(*theirs, door.clone()))
            && after
                .edges
                .get(usize::try_from(*theirs).unwrap_or(usize::MAX))
                .is_some_and(|edges| edges.iter().any(|beyond| *beyond != Beyond::Nothing))
        {
            doors.push((*theirs, *triangle, door.clone()));
        }
    }
    for (at, _, door) in &doors {
        if !after.doors.contains(&(*at, door.clone())) {
            after.doors.push((*at, door.clone()));
        }
    }
    // Stable: the winner's own entries keep their order on each triangle.
    after.doors.sort_by_key(|(triangle, _)| *triangle);

    // 8. Pieces that meet the winner's paths, or each other, at a corner
    //    only are joined by a triangle where the floor between is free.
    let first_new = u32::try_from(winner.triangles.len()).unwrap_or(u32::MAX);
    let fresh: BTreeSet<u32> =
        (first_new..u32::try_from(after.triangles.len()).unwrap_or(first_new)).collect();
    let (block_here, block_own) = (
        crate::navmesh_repair::joints_blocked_by(&surfaces),
        crate::navmesh_repair::joints_blocked_by(&own_surfaces),
    );
    let corner_joints =
        crate::navmesh_repair::join_shape(&mut after, &BTreeSet::new(), Some(&fresh), &|corners| {
            block_here(corners) || block_own(corners)
        });

    let neighbours = changed
        .into_values()
        .map(|mut shape| {
            shape.used = true;
            shape
        })
        .collect();
    Ok(Graft {
        after,
        neighbours,
        cut,
        filled: filled_parts
            .iter()
            .map(|index| number_of(*index))
            .chain(corner_joints.triangles.iter().map(|(number, _, _)| *number))
            .collect(),
        joints: corner_joints.joints,
        grafted: parts
            .iter()
            .enumerate()
            .map(|(index, part)| (part.origin, number_of(index)))
            .collect(),
        doors,
        counts,
    })
}

/// A corner of a grafted triangle: one of the winner's, or one of the
/// loser's that is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Corner {
    Winner(u32),
    Loser(u32),
}

/// A triangle to add.
struct Part {
    /// The loser's triangle it comes from, by its number there; for a
    /// triangle filling a gap, the triangle beside it.
    origin: u32,
    /// Whether it fills a gap between the loser's paths and the winner's.
    fill: bool,
    /// Its corners.
    corners: [Corner; 3],
    /// What lay beyond each edge in the loser's version; a triangle of the
    /// same fan names its own origin.
    beyond: [Beyond; 3],
}

/// A corner of a mesh in game units.
fn loser_point(shape: &NavmeshShape, vertex: u32) -> Option<Point> {
    let [x, y, z] = *shape.vertices.get(usize::try_from(vertex).ok()?)?;
    Some([f64::from(x), f64::from(y), f64::from(z)])
}

/// Twice the area of a triangle seen from above, signed: positive
/// anticlockwise.
fn turn(corners: [Point; 3]) -> f64 {
    let [a, b, c] = corners;
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Whether the triangles of `own` with one of `moved` as a corner keep
/// their turn and some area with the corners of `snapped` on the winner's.
// Corners are named a to f, before and after.
#[allow(clippy::many_single_char_names)]
fn keeps_shape(
    winner: &NavmeshShape,
    loser: &NavmeshShape,
    own: &BTreeSet<u32>,
    snapped: &HashMap<u32, u32>,
    moved: &[u32],
) -> bool {
    own.iter().all(|number| {
        let Some(corners) = usize::try_from(*number)
            .ok()
            .and_then(|index| loser.triangles.get(index))
        else {
            return true;
        };
        if !corners.iter().any(|corner| moved.contains(corner)) {
            return true;
        }
        let at = |vertex: u32| match snapped.get(&vertex) {
            Some(theirs) => loser_point(winner, *theirs),
            None => loser_point(loser, vertex),
        };
        let before = corners.map(|vertex| loser_point(loser, vertex));
        let after = corners.map(at);
        match (before, after) {
            ([Some(a), Some(b), Some(c)], [Some(d), Some(e), Some(f)]) => {
                let (old, new) = (turn([a, b, c]), turn([d, e, f]));
                old * new > 0.0 && new.abs() >= MIN_TWICE_AREA
            }
            _ => false,
        }
    })
}

/// Whether the fan that splits triangle `number` along the winner's
/// border `chain` (its edge `edge` running from the chain's first corner to
/// its last) keeps the triangle's turn in every piece.
fn fan_keeps_turn(
    winner: &NavmeshShape,
    loser: &NavmeshShape,
    snapped: &HashMap<u32, u32>,
    number: u32,
    edge: usize,
    chain: &[u32],
) -> bool {
    let Some(corners) = usize::try_from(number)
        .ok()
        .and_then(|index| loser.triangles.get(index))
    else {
        return false;
    };
    let far_vertex = turned(corners, edge)[2];
    let far = match snapped.get(&far_vertex) {
        Some(theirs) => loser_point(winner, *theirs),
        None => loser_point(loser, far_vertex),
    };
    let original = corners.map(|vertex| loser_point(loser, vertex));
    let (Some(far), [Some(a), Some(b), Some(c)]) = (far, original) else {
        return false;
    };
    let sign = turn([a, b, c]);
    chain.windows(2).all(|pair| {
        let (Some(first), Some(second)) = (
            pair.first().and_then(|v| loser_point(winner, *v)),
            pair.get(1).and_then(|v| loser_point(winner, *v)),
        ) else {
            return false;
        };
        let piece = turn([first, second, far]);
        piece * sign > 0.0 && piece.abs() >= MIN_TWICE_AREA
    })
}

/// The open edges of the winner's paths, as a net over its corners.
struct Border {
    /// Each corner on an open edge, with the corners it is joined to by
    /// one.
    next: HashMap<u32, Vec<u32>>,
}

impl Border {
    fn new(winner: &NavmeshShape) -> Self {
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        for (index, corners) in winner.triangles.iter().enumerate() {
            for edge in 0..3 {
                if !open(winner, count_u32(index), edge) {
                    continue;
                }
                let [a, b, _] = turned(corners, edge);
                next.entry(a).or_default().push(b);
                next.entry(b).or_default().push(a);
            }
        }
        Self { next }
    }

    /// The corner on the border nearest to `point`, within [`SNAP`] seen
    /// from above and [`SNAP_HEIGHT`] in height.
    fn nearest(&self, winner: &NavmeshShape, point: Point) -> Option<u32> {
        self.nearest_within(winner, point, SNAP)
    }

    /// The corner on the border nearest to `point`, within `reach` seen
    /// from above and [`SNAP_HEIGHT`] in height.
    fn nearest_within(&self, winner: &NavmeshShape, point: Point, reach: f64) -> Option<u32> {
        self.next
            .keys()
            .filter_map(|vertex| {
                let at = loser_point(winner, *vertex)?;
                let flat = (at[0] - point[0]).hypot(at[1] - point[1]);
                (flat <= reach && (at[2] - point[2]).abs() <= SNAP_HEIGHT)
                    .then_some((flat, *vertex))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, vertex)| vertex)
    }

    /// The corners along the border from `from` to `to`, both included,
    /// keeping within [`SNAP`] of the edge from `start` to `end` that they
    /// stand in for; the fewest. `None` if they are one corner or no such
    /// way exists within [`MOST_ALONG`] corners.
    fn chain(
        &self,
        winner: &NavmeshShape,
        from: u32,
        to: u32,
        start: Point,
        end: Point,
    ) -> Option<Vec<u32>> {
        if from == to {
            return None;
        }
        let near = |vertex: u32| {
            loser_point(winner, vertex).is_some_and(|at| {
                let (flat, height) = segment_distance(start, end, at);
                flat <= SNAP && height <= SNAP_HEIGHT
            })
        };
        self.way(winner, from, to, &near, MOST_ALONG)
    }

    /// The fewest corners along the border from `from` to `to`, both
    /// included, each of them `near`; `None` if there is no such way within
    /// `most` corners.
    fn way(
        &self,
        _winner: &NavmeshShape,
        from: u32,
        to: u32,
        near: &dyn Fn(u32) -> bool,
        most: usize,
    ) -> Option<Vec<u32>> {
        let mut came: HashMap<u32, u32> = HashMap::new();
        let mut layer = vec![from];
        came.insert(from, from);
        for _ in 0..most {
            let mut next_layer = Vec::new();
            for vertex in layer {
                for other in self.next.get(&vertex).into_iter().flatten() {
                    if came.contains_key(other) || !near(*other) {
                        continue;
                    }
                    came.insert(*other, vertex);
                    if *other == to {
                        let mut chain = vec![to];
                        let mut at = to;
                        while at != from {
                            at = *came.get(&at)?;
                            chain.push(at);
                        }
                        chain.reverse();
                        return Some(chain);
                    }
                    next_layer.push(*other);
                }
            }
            if next_layer.is_empty() {
                return None;
            }
            layer = next_layer;
        }
        None
    }
}

/// An edge of the loser's own paths beyond which they went on where the
/// winner's paths are now, not joined to them by its corners.
#[derive(Debug, Clone, Copy)]
struct Seam {
    /// The loser's triangle, by its number.
    triangle: u32,
    /// What lay beyond it in the loser's version.
    across: u32,
    /// Its corners in the triangle's turn.
    from: u32,
    to: u32,
}

/// The seams joined end to end into lines, each at most [`MOST_IN_GAP`]
/// long, in their turn.
fn seam_lines(seams: &[Seam]) -> Vec<Vec<Seam>> {
    let mut starting: HashMap<u32, usize> = HashMap::new();
    let mut ending: BTreeSet<u32> = BTreeSet::new();
    for (index, seam) in seams.iter().enumerate() {
        starting.entry(seam.from).or_insert(index);
        ending.insert(seam.to);
    }
    let mut used = vec![false; seams.len()];
    let mut lines = Vec::new();
    // Lines with a free start first, then what is left (closed rings).
    let starts: Vec<usize> = (0..seams.len())
        .filter(|index| {
            seams
                .get(*index)
                .is_some_and(|seam| !ending.contains(&seam.from))
        })
        .chain(0..seams.len())
        .collect();
    for start in starts {
        if used.get(start).copied().unwrap_or(true) {
            continue;
        }
        let mut line = Vec::new();
        let mut at = Some(start);
        while let Some(index) = at {
            let (Some(seam), Some(flag)) = (seams.get(index), used.get_mut(index)) else {
                break;
            };
            if *flag || line.len() >= MOST_IN_GAP {
                break;
            }
            *flag = true;
            line.push(*seam);
            at = starting.get(&seam.to).copied();
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// How far in height a gap between the two borders may run from a seam.
struct Reach<'a> {
    /// The loser's triangles just beyond the seams: where its paths went
    /// on, and at what height and slope.
    beyond: &'a [[Point; 3]],
    /// The winner's triangles at each corner of its border, by
    /// [`spot`]: where its own ground slopes.
    ground: &'a HashMap<[i64; 3], Vec<[Point; 3]>>,
    /// Whether the gap may run up or down a slope: along the plane of the
    /// loser's triangles beyond the seams, carried on (its ramp or
    /// stairs), or no steeper than [`STEEPEST`] where the winner's own
    /// ground slopes on to the seam's height. Otherwise only within
    /// [`SNAP_HEIGHT`] of the seam's height.
    sloped: bool,
}

impl Reach<'_> {
    /// Whether the loser's paths could have gone on from `from`, on a
    /// seam, to the corner of the winner's at `at`. Not onto any floor of
    /// the loser's: one above or below, which it shares with the winner,
    /// is not where these paths went.
    fn reaches(&self, from: Point, at: Point) -> bool {
        let flat = (at[0] - from[0]).hypot(at[1] - from[1]);
        let height = (at[2] - from[2]).abs();
        height <= SNAP_HEIGHT
            || (self.sloped
                && (self.beyond.iter().any(|corners| {
                    plane_height(corners, [at[0], at[1]])
                        .is_some_and(|plane| (plane - at[2]).abs() <= SNAP_HEIGHT)
                }) || (height <= flat * STEEPEST && self.slopes_on(at, from))))
    }

    /// Whether the winner's own ground at its corner `at` slopes on to the
    /// seam's height at `from`: a triangle of its there, its plane carried
    /// on, comes within [`SNAP_HEIGHT`] of it. Ground that does is a slope
    /// the gap may follow; level ground at the foot of a drop, a retaining
    /// wall or a terrain step, is not, and a gap down to it would be a
    /// ramp off a ledge.
    fn slopes_on(&self, at: Point, from: Point) -> bool {
        self.ground.get(&spot(at)).is_some_and(|planes| {
            planes.iter().any(|corners| {
                plane_height(corners, [from[0], from[1]])
                    .is_some_and(|plane| (plane - from[2]).abs() <= SNAP_HEIGHT)
            })
        })
    }
}

/// A corner's place as a key: corners of the meshes lie on whole units.
#[allow(clippy::cast_possible_truncation)]
fn spot(at: Point) -> [i64; 3] {
    at.map(|value| value.round() as i64)
}

/// What filling a gap between the two borders looks at.
struct Gaps<'a> {
    winner: &'a NavmeshShape,
    loser: &'a NavmeshShape,
    border: &'a Border,
    /// The winner's paths and what it took out: no fill lies over them.
    occupied: &'a Buckets,
    /// The loser's paths: a fill lies only where they lay.
    loser_floor: &'a Buckets,
    /// Objects the loser's paths were not made with.
    surfaces: &'a [Surface],
    /// Objects they were made with: a fill is new ground and must not run
    /// through them either.
    own_surfaces: &'a [Surface],
    /// The winner's triangles at each corner of its border (see
    /// [`Reach::ground`]).
    ground: &'a HashMap<[i64; 3], Vec<[Point; 3]>>,
}

impl Gaps<'_> {
    /// The triangles that fill the gap between the seams of `line` and the
    /// border of the winner's paths across from them, or `None` where that
    /// border lies farther than [`GAP`], the gap does not hold together, or
    /// one of its triangles would lie where the loser had no paths, over
    /// the winner's, or on an object the loser's paths were not made with.
    /// Each end of the line runs to a corner of the border across from it
    /// (one nearer to it than to the line's other end) where there is one,
    /// so that both ends do not run to one corner and leave the rest of the
    /// gap open; else to the nearest. Corners across come first, those at
    /// the seam's height before those up or down a slope ([`Reach`]), then
    /// the nearest in the same order; for each pair of corners, the way
    /// along the border at the seam's height before one on the slope.
    fn fill(&self, line: &[Seam], corner: &dyn Fn(u32) -> Corner) -> Option<Vec<Part>> {
        let last = line.last()?;
        let mut ends: Vec<Corner> = line.iter().map(|seam| corner(seam.from)).collect();
        ends.push(corner(last.to));
        let points: Vec<Point> = ends
            .iter()
            .map(|at| self.position(*at))
            .collect::<Option<_>>()?;
        // The loser's triangles just beyond the seams: where its paths went
        // on, and at what height and slope.
        let beyond: Vec<[Point; 3]> = line
            .iter()
            .filter_map(|seam| corners_of(self.loser, usize::try_from(seam.across).ok()?))
            .collect();
        // The border at the seam's height, as it always was; up or down a
        // slope, after that.
        let slopes = [false, true].map(|sloped| Reach {
            beyond: &beyond,
            ground: self.ground,
            sloped,
        });
        // For each end: the corners across from it, at the seam's height
        // and then up or down a slope, before the nearest at either, so
        // that a seam is filled along its whole length rather than with one
        // triangle at the corner nearest to both ends; for each pair of
        // corners, the way along the border at the seam's height first.
        let (from, to) = (*points.first()?, *points.last()?);
        let (first, last) = (*ends.first()?, *ends.last()?);
        let choices: Vec<[[Option<u32>; 2]; 2]> = slopes
            .iter()
            .map(|slope| {
                [
                    self.ends_across(first, from, to, slope),
                    self.ends_across(last, to, from, slope),
                ]
            })
            .collect();
        let mut starts: Vec<u32> = Vec::new();
        let mut finishes: Vec<u32> = Vec::new();
        for kind in 0..2 {
            for [start, finish] in &choices {
                for (found, vertex) in [(&mut starts, start), (&mut finishes, finish)] {
                    if let Some(vertex) = vertex.get(kind).copied().flatten()
                        && !found.contains(&vertex)
                    {
                        found.push(vertex);
                    }
                }
            }
        }
        let mut tried: BTreeSet<(u32, u32, usize)> = BTreeSet::new();
        for start in &starts {
            for end in &finishes {
                for (index, slope) in slopes.iter().enumerate() {
                    if tried.insert((*start, *end, index))
                        && let Some(parts) =
                            self.fill_between(line, &ends, &points, slope, *start, *end)
                    {
                        return Some(parts);
                    }
                }
            }
        }
        None
    }

    /// Where a corner of a grafted triangle lies.
    fn position(&self, at: Corner) -> Option<Point> {
        match at {
            Corner::Winner(vertex) => loser_point(self.winner, vertex),
            Corner::Loser(vertex) => loser_point(self.loser, vertex),
        }
    }

    /// The corners of the winner's border the end at `point` of a line of
    /// seams may run to: `at` itself where it is one; else, within [`GAP`]
    /// seen from above and where the loser's paths reached
    /// ([`Self::reaches`]), the nearest that lies nearer to `point` than to
    /// the line's other end `other` (across from it), and the nearest.
    fn ends_across(
        &self,
        at: Corner,
        point: Point,
        other: Point,
        reach: &Reach<'_>,
    ) -> [Option<u32>; 2] {
        if let Corner::Winner(vertex) = at
            && self.border.next.contains_key(&vertex)
        {
            return [Some(vertex); 2];
        }
        let flat = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]);
        let mut near: Vec<(f64, f64, u32)> = self
            .border
            .next
            .keys()
            .filter_map(|vertex| {
                let there = loser_point(self.winner, *vertex)?;
                let distance = flat(there, point);
                (distance <= GAP && reach.reaches(point, there)).then_some((
                    distance,
                    flat(there, other),
                    *vertex,
                ))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let across = near
            .iter()
            .find(|(here, there, _)| here <= there)
            .map(|(_, _, vertex)| *vertex);
        [across, near.first().map(|(_, _, vertex)| *vertex)]
    }

    /// The triangles that fill the gap between the line of seams with
    /// corners `ends` at `points` and the winner's border from `end` back
    /// to `start`, or `None` as in [`Self::fill`].
    // One gap, from its outline to its triangles; a, b, c are corners.
    #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
    fn fill_between(
        &self,
        line: &[Seam],
        ends: &[Corner],
        points: &[Point],
        reach: &Reach<'_>,
        start: u32,
        end: u32,
    ) -> Option<Vec<Part>> {
        let first = line.first()?;
        let position = |at: Corner| self.position(at);
        // A corner of the border lies across from the line within GAP,
        // where the loser's paths beyond it reached.
        let near_line = |point: Point| {
            points
                .windows(2)
                .any(|pair| match (pair.first(), pair.get(1)) {
                    (Some(a), Some(b)) => {
                        let (flat, _) = segment_distance(*a, *b, point);
                        flat <= GAP && reach.reaches(closest(*a, *b, point), point)
                    }
                    _ => false,
                })
        };
        // The winner's border from across the line's end back to its start,
        // every corner of it, both ends too, where the gap may run.
        let near = |vertex: u32| loser_point(self.winner, vertex).is_some_and(near_line);
        if !near(start) || !near(end) {
            return None;
        }
        let back = if start == end {
            vec![end]
        } else {
            self.border
                .way(self.winner, end, start, &near, MOST_ALONG_GAP)?
        };
        let mut ring: Vec<Corner> = ends.to_vec();
        for vertex in &back {
            let at = Corner::Winner(*vertex);
            if ring.last() != Some(&at) && ring.first() != Some(&at) {
                ring.push(at);
            }
        }
        let distinct: BTreeSet<Corner> = ring.iter().copied().collect();
        if ring.len() < 3 || distinct.len() != ring.len() {
            return None;
        }
        let outline: Vec<Point> = ring.iter().map(|at| position(*at)).collect::<Option<_>>()?;
        if crosses_itself(&outline) || span(&outline) > 4.0 * GAP {
            return None;
        }
        let mut tin = Tin::new(outline.clone())?;
        for index in 0..outline.len() {
            if !tin.keep(index, (index + 1) % outline.len()) {
                return None;
            }
        }
        tin.even_out();
        // The seams of a line follow each other: each ends where the next
        // starts.
        let line_edges: Vec<(Corner, Corner, u32)> = ends
            .windows(2)
            .zip(line)
            .filter_map(|(pair, seam)| Some((*pair.first()?, *pair.get(1)?, seam.triangle)))
            .collect();
        let border_edges: BTreeSet<(u32, u32)> = back
            .windows(2)
            .filter_map(|pair| Some((*pair.first()?, *pair.get(1)?)))
            .flat_map(|(a, b)| [(a, b), (b, a)])
            .collect();
        let mut parts = Vec::new();
        for triangle in tin.triangles() {
            let corners = triangle.map(|index| outline.get(index).copied());
            let [Some(a), Some(b), Some(c)] = corners else {
                return None;
            };
            let middle = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            if !inside(&outline, middle) {
                continue;
            }
            let fits = turn([a, b, c]) >= MIN_TWICE_AREA
                && self.loser_floor.under(middle, SNAP_HEIGHT)
                && !self.occupied.overlaps(&[a, b, c])
                && !self
                    .surfaces
                    .iter()
                    .any(|surface| in_the_way(surface, [a, b, c]))
                && !self
                    .own_surfaces
                    .iter()
                    .any(|surface| surface.crosses([a, b, c]));
            if !fits {
                return None;
            }
            let at = triangle.map(|index| ring.get(index).copied());
            let [Some(u), Some(v), Some(w)] = at else {
                return None;
            };
            let corners = [u, v, w];
            let beyond = [0, 1, 2].map(|edge| {
                let [from, to, _] = turned(&corners, edge);
                if let Some((_, _, triangle)) = line_edges
                    .iter()
                    .find(|(x, y, _)| (*x == from && *y == to) || (*x == to && *y == from))
                {
                    Beyond::Triangle(*triangle)
                } else if let (Corner::Winner(x), Corner::Winner(y)) = (from, to)
                    && border_edges.contains(&(x, y))
                {
                    Beyond::Triangle(first.across)
                } else {
                    Beyond::Triangle(first.triangle)
                }
            });
            parts.push(Part {
                origin: first.triangle,
                fill: true,
                corners,
                beyond,
            });
        }
        (!parts.is_empty()).then_some(parts)
    }
}

/// Whether the object of `surface` stands on a triangle of the paths with
/// `corners` or runs through it at a character's height, as a wall does.
pub(crate) fn in_the_way(surface: &Surface, corners: [Point; 3]) -> bool {
    surface.blocks_any(corners) || surface.crosses(corners)
}

/// Whether a closed outline crosses itself, seen from above.
fn crosses_itself(outline: &[Point]) -> bool {
    let count = outline.len();
    let segment = |index: usize| -> Option<([f64; 2], [f64; 2])> {
        let (a, b) = (outline.get(index)?, outline.get((index + 1) % count)?);
        Some(([a[0], a[1]], [b[0], b[1]]))
    };
    for first in 0..count {
        for second in first + 1..count {
            // Neighbouring edges share a corner.
            if second == first + 1 || (first == 0 && second + 1 == count) {
                continue;
            }
            let (Some((a, b)), Some((c, d))) = (segment(first), segment(second)) else {
                continue;
            };
            let crosses =
                cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0;
            if crosses {
                return true;
            }
        }
    }
    false
}

/// The widest an outline is seen from above.
fn span(outline: &[Point]) -> f64 {
    let (mut west, mut south, mut east, mut north) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for [x, y, _] in outline {
        (west, east) = (west.min(*x), east.max(*x));
        (south, north) = (south.min(*y), north.max(*y));
    }
    (east - west).max(north - south)
}

/// Whether `point` lies inside a closed outline, seen from above.
fn inside(outline: &[Point], point: Point) -> bool {
    let mut within = false;
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < x {
                within = !within;
            }
        }
    }
    within
}

/// What a split gives: the corners the two ends now are, and each new piece
/// with the triangle it was cut from.
type Split = (u32, u32, Vec<(u32, u32)>);

/// Splits the open edge of `shape` that both `ends` lie along (within
/// [`ALONG`] seen from above and [`SNAP_HEIGHT`] in height, between its
/// corners), at the nearest points to them; an end already a corner of
/// `shape` (`known`) must be one of the edge's. The triangle keeps its
/// number and the slots of its corners; its new pieces are added after the
/// triangles of `shape`, and the triangle across its far edge leads onto
/// the last of them. Returns the corners the two ends now are, and each
/// new piece with the triangle it was cut from.
// One split, in the order it is made.
#[allow(clippy::too_many_lines)]
fn split_along(
    shape: &mut NavmeshShape,
    ends: [Point; 2],
    known: [Option<u32>; 2],
) -> Option<Split> {
    let found = (0..shape.triangles.len()).find_map(|index| {
        let number = count_u32(index);
        let corners = *shape.triangles.get(index)?;
        (0..3).find_map(|edge| {
            if !open(shape, number, edge) {
                return None;
            }
            let [p, q, _] = turned(&corners, edge);
            let (start, end) = (loser_point(shape, p)?, loser_point(shape, q)?);
            let length = (end[0] - start[0]).hypot(end[1] - start[1]);
            if length < 3.0 * MIN_PIECE {
                return None;
            }
            let margin = MIN_PIECE / length;
            let mut places = [0.0f64; 2];
            for ((slot, point), known) in places.iter_mut().zip(ends).zip(known) {
                *slot = match known {
                    Some(vertex) if vertex == p => 0.0,
                    Some(vertex) if vertex == q => 1.0,
                    Some(_) => return None,
                    None => {
                        let (flat, height) = segment_distance(start, end, point);
                        let along = ((point[0] - start[0]) * (end[0] - start[0])
                            + (point[1] - start[1]) * (end[1] - start[1]))
                            / (length * length);
                        if flat > ALONG
                            || height > SNAP_HEIGHT
                            || along < margin
                            || along > 1.0 - margin
                        {
                            return None;
                        }
                        along
                    }
                };
            }
            let new_points = known.iter().filter(|known| known.is_none()).count();
            if new_points == 0 || (places[0] - places[1]).abs() < margin {
                return None;
            }
            Some((number, edge, start, end, places))
        })
    })?;
    let (number, edge, start, end, places) = found;
    let index = usize::try_from(number).ok()?;
    let corners = *shape.triangles.get(index)?;
    let [p, q, r] = turned(&corners, edge);
    let old = shape.edges.get(index)?.clone();
    let far = old.get((edge + 1) % 3)?.clone();
    // The corners for the two ends, new ones on the edge.
    let mut at = [p, p];
    for ((slot, place), known) in at.iter_mut().zip(places).zip(known) {
        *slot = if let Some(vertex) = known {
            vertex
        } else {
            {
                let [sx, sy, sz] = start;
                let [ex, ey, ez] = end;
                let point = [
                    sx + place * (ex - sx),
                    sy + place * (ey - sy),
                    sz + place * (ez - sz),
                ];
                #[allow(clippy::cast_possible_truncation)]
                let whole = point.map(|value| value.round().clamp(-1e9, 1e9) as i32);
                shape.vertices.push(whole);
                count_u32(shape.vertices.len() - 1)
            }
        };
    }
    // Along the edge from p to q.
    let mut along: Vec<(f64, u32)> = vec![(0.0, p), (1.0, q)];
    for (place, vertex) in places.iter().zip(at) {
        if vertex != p && vertex != q {
            along.push((*place, vertex));
        }
    }
    along.sort_by(|a, b| a.0.total_cmp(&b.0));
    let stops: Vec<u32> = along.iter().map(|(_, vertex)| *vertex).collect();
    let first_new = shape.triangles.len();
    let pieces = stops.len().saturating_sub(1);
    let number_of = |piece: usize| {
        if piece == 0 {
            number
        } else {
            count_u32(first_new + piece - 1)
        }
    };
    let mut made = Vec::new();
    for piece in 0..pieces {
        let (from, to) = (*stops.get(piece)?, *stops.get(piece + 1)?);
        let toward_far = if piece + 1 == pieces {
            far.clone()
        } else {
            Beyond::Triangle(number_of(piece + 1))
        };
        let back = if piece == 0 {
            old.get((edge + 2) % 3)?.clone()
        } else {
            Beyond::Triangle(number_of(piece - 1))
        };
        if piece == 0 {
            *shape.triangles.get_mut(index)?.get_mut((edge + 1) % 3)? = to;
            let edges = shape.edges.get_mut(index)?;
            *edges.get_mut(edge % 3)? = Beyond::Nothing;
            *edges.get_mut((edge + 1) % 3)? = toward_far;
            *edges.get_mut((edge + 2) % 3)? = back;
        } else {
            shape.triangles.push([from, to, r]);
            shape.edges.push([Beyond::Nothing, toward_far, back]);
            made.push((number_of(piece), number));
        }
    }
    // The triangle across the far edge leads onto the last piece.
    if let Beyond::Triangle(across) = far
        && pieces > 1
    {
        let last = number_of(pieces - 1);
        let across_index = usize::try_from(across).ok()?;
        let across_corners = *shape.triangles.get(across_index)?;
        for side in 0..3 {
            let [first, second, _] = turned(&across_corners, side);
            let pair = [first, second];
            if (pair == [r, q] || pair == [q, r])
                && let Some(slot) = shape
                    .edges
                    .get_mut(across_index)
                    .and_then(|edges| edges.get_mut(side))
                && *slot == Beyond::Triangle(number)
            {
                *slot = Beyond::Triangle(last);
            }
        }
    }
    let [at_a, at_b] = at;
    Some((at_a, at_b, made))
}

/// How far `point` lies from the segment from `start` to `end`: seen from
/// above, and in height from the segment at the nearest place.
fn segment_distance(start: Point, end: Point, point: Point) -> (f64, f64) {
    let [x, y, z] = closest(start, end, point);
    ((point[0] - x).hypot(point[1] - y), (point[2] - z).abs())
}

/// The point of the segment from `start` to `end` nearest to `point` seen
/// from above, at the segment's height there.
fn closest(start: Point, end: Point, point: Point) -> Point {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx * dx + dy * dy;
    let along = if length < 1e-9 {
        0.0
    } else {
        (((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / length).clamp(0.0, 1.0)
    };
    [
        start[0] + along * dx,
        start[1] + along * dy,
        start[2] + along * (end[2] - start[2]),
    ]
}

/// The three entries of `array` from `edge` on: an edge's first and second
/// corner and the one across from it, or its edges in the same turn.
fn turned<T: Clone>(array: &[T; 3], edge: usize) -> [T; 3] {
    let [a, b, c] = array.clone();
    match edge % 3 {
        0 => [a, b, c],
        1 => [b, c, a],
        _ => [c, a, b],
    }
}

/// A number as the meshes store it; one too large for that is `u32::MAX`.
fn count_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The corners of triangle `index`, in game units.
pub(crate) fn corners_of(shape: &NavmeshShape, index: usize) -> Option<[Point; 3]> {
    mesh_corners(shape, *shape.triangles.get(index)?)
}

/// The corners of triangle `index` in a fixed order, as whole units.
fn key_of(shape: &NavmeshShape, index: usize) -> Option<Key> {
    let corners = shape.triangles.get(index)?;
    let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
    let mut key = [at(corners[0])?, at(corners[1])?, at(corners[2])?];
    key.sort_unstable();
    Some(key)
}

/// Each triangle by its corners, with its number.
fn keys(shape: &NavmeshShape) -> HashMap<Key, u32> {
    (0..shape.triangles.len())
        .filter_map(|index| Some((key_of(shape, index)?, u32::try_from(index).ok()?)))
        .collect()
}

/// What lies beyond each edge of triangle `number`, with the edge's two
/// ends in game units. Edges whose ends are not known are left out by
/// lying beyond nothing at no place.
fn sides(shape: &NavmeshShape, number: u32) -> [(Beyond, [Point; 2]); 3] {
    let index = usize::try_from(number).unwrap_or(usize::MAX);
    let corners = shape
        .triangles
        .get(index)
        .and_then(|triangle| mesh_corners(shape, *triangle));
    let beyond = shape.edges.get(index);
    let side = |edge: usize| {
        let ends = corners.map_or([[f64::NAN; 3]; 2], |corners| {
            let [from, to, _] = turned(&corners, edge);
            [from, to]
        });
        let what = beyond
            .and_then(|edges| edges.get(edge))
            .cloned()
            .unwrap_or(Beyond::Nothing);
        (what, ends)
    };
    [side(0), side(1), side(2)]
}

/// What lies beyond edge `edge` of triangle `number`.
fn edge_of(shape: &NavmeshShape, number: u32, edge: usize) -> Option<&Beyond> {
    shape
        .edges
        .get(usize::try_from(number).ok()?)
        .and_then(|edges| edges.get(edge))
}

/// Whether edge `edge` of triangle `number` leads nowhere.
fn open(shape: &NavmeshShape, number: u32, edge: usize) -> bool {
    edge_of(shape, number, edge) == Some(&Beyond::Nothing)
}

/// Makes edge `edge` of triangle `number` lead to `beyond`.
fn set_edge(shape: &mut NavmeshShape, number: u32, edge: usize, beyond: Beyond) {
    if let Some(slot) = usize::try_from(number)
        .ok()
        .and_then(|index| shape.edges.get_mut(index))
        .and_then(|edges| edges.get_mut(edge))
    {
        *slot = beyond;
    }
}

/// Whether two ends are the same edge, in either direction.
fn same_ends(first: [Point; 2], second: [Point; 2]) -> bool {
    (close(first[0], second[0]) && close(first[1], second[1]))
        || (close(first[0], second[1]) && close(first[1], second[0]))
}

/// Whether two points are one corner.
fn close(first: Point, second: Point) -> bool {
    let ([ax, ay, az], [bx, by, bz]) = (first, second);
    let [dx, dy, dz] = [ax - bx, ay - by, az - bz];
    (dx * dx + dy * dy + dz * dz).sqrt() <= WELD
}

/// Whether triangle `number` of `shape` has an edge with these ends.
fn has_edge(shape: &NavmeshShape, number: u32, ends: [Point; 2]) -> bool {
    sides(shape, number)
        .iter()
        .any(|(_, theirs)| same_ends(*theirs, ends))
}

/// The edge of the neighbour `neighbour` a grafted edge with `ends` can
/// link to: one of its triangles (`wanted` first) has an edge with the same
/// ends that leads nowhere, or names a triangle of `mesh` that does not
/// have that edge (a link made for another numbering of `mesh`).
fn linkable(
    neighbour: &NavmeshShape,
    wanted: u32,
    ends: [Point; 2],
    mesh: &NavmeshShape,
) -> Option<(u32, usize)> {
    let fits = |number: u32| -> Option<(u32, usize)> {
        sides(neighbour, number)
            .iter()
            .enumerate()
            .find(|(_, (beyond, theirs))| {
                same_ends(*theirs, ends)
                    && match beyond {
                        Beyond::Nothing => true,
                        Beyond::Link { navmesh, triangle } => {
                            *navmesh == mesh.id && !has_edge(mesh, *triangle, ends)
                        }
                        Beyond::Triangle(_) => false,
                    }
            })
            .map(|(edge, _)| (number, edge))
    };
    fits(wanted).or_else(|| (0..neighbour.triangles.len()).find_map(|index| fits(count_u32(index))))
}

/// The pieces of `own`: triangles joined by edges among themselves.
fn pieces(shape: &NavmeshShape, own: &BTreeSet<u32>) -> Vec<Vec<u32>> {
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut pieces = Vec::new();
    for start in own {
        if !seen.insert(*start) {
            continue;
        }
        let mut piece = vec![*start];
        let mut next = vec![*start];
        while let Some(number) = next.pop() {
            for (beyond, _) in sides(shape, number) {
                if let Beyond::Triangle(other) = beyond
                    && own.contains(&other)
                    && seen.insert(other)
                {
                    piece.push(other);
                    next.push(other);
                }
            }
        }
        piece.sort_unstable();
        pieces.push(piece);
    }
    pieces
}

/// Which corners of the loser's version are corners of the winner's.
struct Welding {
    /// The loser's corner and the winner's it is.
    to_winner: HashMap<u32, u32>,
}

impl Welding {
    fn new(winner: &NavmeshShape, loser: &NavmeshShape) -> Self {
        let points: Vec<Point> = winner.vertices.iter().map(|v| v.map(f64::from)).collect();
        let mut buckets: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for (index, point) in points.iter().enumerate() {
            buckets
                .entry(bucket(point[0], point[1]))
                .or_default()
                .push(count_u32(index));
        }
        let mut to_winner = HashMap::new();
        for (index, vertex) in loser.vertices.iter().enumerate() {
            let point = vertex.map(f64::from);
            let (bx, by) = bucket(point[0], point[1]);
            let mut best: Option<(f64, u32)> = None;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for theirs in buckets.get(&(bx + dx, by + dy)).into_iter().flatten() {
                        let Some(other) =
                            points.get(usize::try_from(*theirs).unwrap_or(usize::MAX))
                        else {
                            continue;
                        };
                        let ([px, py, pz], [ox, oy, oz]) = (point, *other);
                        let [ex, ey, ez] = [px - ox, py - oy, pz - oz];
                        let distance = (ex * ex + ey * ey + ez * ez).sqrt();
                        if distance <= WELD && best.is_none_or(|(known, _)| distance < known) {
                            best = Some((distance, *theirs));
                        }
                    }
                }
            }
            if let Some((_, theirs)) = best {
                to_winner.insert(count_u32(index), theirs);
            }
        }
        Self { to_winner }
    }
}

/// The edges of a mesh by where they lie, to find the one with given ends.
struct EdgeIndex {
    buckets: HashMap<(i64, i64), Vec<(u32, usize)>>,
}

impl EdgeIndex {
    fn new(shape: &NavmeshShape) -> Self {
        let mut buckets: HashMap<(i64, i64), Vec<(u32, usize)>> = HashMap::new();
        for index in 0..shape.triangles.len() {
            let number = count_u32(index);
            for (edge, (_, ends)) in sides(shape, number).iter().enumerate() {
                let middle = [
                    f64::midpoint(ends[0][0], ends[1][0]),
                    f64::midpoint(ends[0][1], ends[1][1]),
                ];
                if middle.iter().all(|value| value.is_finite()) {
                    buckets
                        .entry(bucket(middle[0], middle[1]))
                        .or_default()
                        .push((number, edge));
                }
            }
        }
        Self { buckets }
    }

    /// The edge of `shape` whose ends lie within [`WELD`] of `ends`.
    fn find(&self, shape: &NavmeshShape, ends: [Point; 2]) -> Option<(u32, usize)> {
        let middle = [
            f64::midpoint(ends[0][0], ends[1][0]),
            f64::midpoint(ends[0][1], ends[1][1]),
        ];
        if !middle.iter().all(|value| value.is_finite()) {
            return None;
        }
        let (bx, by) = bucket(middle[0], middle[1]);
        (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (bx + dx, by + dy)))
            .filter_map(|key| self.buckets.get(&key))
            .flatten()
            .find(|(number, edge)| {
                sides(shape, *number)
                    .get(*edge)
                    .is_some_and(|(_, theirs)| same_ends(*theirs, ends))
            })
            .copied()
    }
}

/// The square a point lies in.
#[allow(clippy::cast_possible_truncation)]
fn bucket(x: f64, y: f64) -> (i64, i64) {
    // Game coordinates are far below what an i64 holds.
    let clamp = |value: f64| (value / BUCKET).floor().clamp(-1e12, 1e12) as i64;
    (clamp(x), clamp(y))
}

/// Triangles sorted into squares by the box around them.
#[derive(Default)]
pub(crate) struct Buckets {
    triangles: Vec<[Point; 3]>,
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// Triangles too wide to sort into squares ([`MOST_SQUARES_WIDE`]).
    /// Every question looks at each of them, so none is ever left out.
    wide: Vec<usize>,
}

/// How many squares a triangle may span each way and still be sorted into
/// them. A wider one is kept in a list every question reads in full: it
/// costs time, never an answer.
const MOST_SQUARES_WIDE: i64 = 64;

impl Buckets {
    pub(crate) fn add(&mut self, corners: [Point; 3]) {
        if corners.iter().flatten().any(|value| !value.is_finite()) {
            return;
        }
        let index = self.triangles.len();
        let (low, high) = flat_box(&corners);
        let (from, to) = (bucket(low[0], low[1]), bucket(high[0], high[1]));
        self.triangles.push(corners);
        // A triangle wider than a few cells is damage more often than
        // paths, but it still lies where it lies: it is asked every time
        // and not sorted into thousands of squares.
        if to.0 - from.0 > MOST_SQUARES_WIDE || to.1 - from.1 > MOST_SQUARES_WIDE {
            self.wide.push(index);
            return;
        }
        for x in from.0..=to.0 {
            for y in from.1..=to.1 {
                self.squares.entry((x, y)).or_default().push(index);
            }
        }
    }

    /// How many triangles are too wide to be sorted into squares.
    #[cfg(test)]
    pub(crate) fn wide(&self) -> usize {
        self.wide.len()
    }

    /// Whether one of the triangles lies under or over `point`, seen from
    /// above, within `within` in height.
    fn under(&self, point: Point, within: f64) -> bool {
        if point.iter().any(|value| !value.is_finite()) {
            return false;
        }
        self.squares
            .get(&bucket(point[0], point[1]))
            .into_iter()
            .flatten()
            .chain(&self.wide)
            .filter_map(|index| self.triangles.get(*index))
            .any(|corners| {
                contains(corners, point[0], point[1])
                    && plane_height(corners, [point[0], point[1]])
                        .is_some_and(|height| (height - point[2]).abs() <= within)
            })
    }

    /// Whether `corners` lie over one of the triangles, less than
    /// [`CLEARANCE`] apart in height where they overlap.
    pub(crate) fn overlaps(&self, corners: &[Point; 3]) -> bool {
        if corners.iter().flatten().any(|value| !value.is_finite()) {
            return false;
        }
        let (low, high) = flat_box(corners);
        let (from, to) = (bucket(low[0], low[1]), bucket(high[0], high[1]));
        if self
            .wide
            .iter()
            .filter_map(|index| self.triangles.get(*index))
            .any(|other| overlap(corners, other))
        {
            return true;
        }
        if to.0 - from.0 > MOST_SQUARES_WIDE || to.1 - from.1 > MOST_SQUARES_WIDE {
            // Too wide to walk its squares: every triangle is asked.
            return self.triangles.iter().any(|other| overlap(corners, other));
        }
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        for x in from.0..=to.0 {
            for y in from.1..=to.1 {
                for index in self.squares.get(&(x, y)).into_iter().flatten() {
                    if !seen.insert(*index) {
                        continue;
                    }
                    if let Some(other) = self.triangles.get(*index)
                        && overlap(corners, other)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// The least and greatest corner of a triangle seen from above.
pub(crate) fn flat_box(corners: &[Point; 3]) -> ([f64; 2], [f64; 2]) {
    let (mut west, mut south, mut east, mut north) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for [x, y, _] in corners {
        (west, east) = (west.min(*x), east.max(*x));
        (south, north) = (south.min(*y), north.max(*y));
    }
    ([west, south], [east, north])
}

/// Whether two triangles overlap: seen from above they share more than
/// [`MIN_OVERLAP`], and where they do they lie less than [`CLEARANCE`]
/// apart in height.
fn overlap(first: &[Point; 3], second: &[Point; 3]) -> bool {
    let shared = clip(first, second);
    let Some((area, middle)) = area_and_middle(&shared) else {
        return false;
    };
    if area < MIN_OVERLAP {
        return false;
    }
    match (plane_height(first, middle), plane_height(second, middle)) {
        (Some(one), Some(other)) => (one - other).abs() < CLEARANCE,
        _ => false,
    }
}

/// The part of `subject` that lies inside `clip_by`, seen from above, as a
/// polygon (Sutherland and Hodgman).
pub(crate) fn clip(subject: &[Point; 3], clip_by: &[Point; 3]) -> Vec<[f64; 2]> {
    let mut polygon: Vec<[f64; 2]> = subject.iter().map(|p| [p[0], p[1]]).collect();
    let flat: [[f64; 2]; 3] = clip_by.map(|p| [p[0], p[1]]);
    // Anticlockwise or clockwise, inside is on the same side as the third
    // corner.
    let [first, second, third] = flat;
    let orientation = cross(first, second, third);
    if orientation.abs() < 1e-9 {
        return Vec::new();
    }
    for edge in 0..3 {
        let [a, b, _] = turned(&flat, edge);
        let inside = |p: [f64; 2]| cross(a, b, p) * orientation >= 0.0;
        let input = std::mem::take(&mut polygon);
        let Some(mut previous) = input.last().copied() else {
            return Vec::new();
        };
        for current in input {
            match (inside(current), inside(previous)) {
                (true, true) => polygon.push(current),
                (true, false) => {
                    polygon.extend(crossing(previous, current, a, b));
                    polygon.push(current);
                }
                (false, true) => polygon.extend(crossing(previous, current, a, b)),
                (false, false) => {}
            }
            previous = current;
        }
    }
    polygon
}

/// Twice the signed area of the triangle `a`, `b`, `p`.
fn cross(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// Where the segment from `p` to `q` crosses the line through `a` and `b`.
#[allow(clippy::many_single_char_names)]
fn crossing(p: [f64; 2], q: [f64; 2], a: [f64; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let (dp, dq) = (cross(a, b, p), cross(a, b, q));
    let denominator = dp - dq;
    if denominator.abs() < 1e-12 {
        return None;
    }
    let t = dp / denominator;
    Some([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t])
}

/// The area of a polygon and its middle (the mean of its corners).
pub(crate) fn area_and_middle(polygon: &[[f64; 2]]) -> Option<(f64, [f64; 2])> {
    if polygon.len() < 3 {
        return None;
    }
    let mut twice = 0.0;
    let mut middle = [0.0, 0.0];
    for (index, point) in polygon.iter().enumerate() {
        let next = polygon.get((index + 1) % polygon.len())?;
        twice += point[0] * next[1] - next[0] * point[1];
        middle[0] += point[0];
        middle[1] += point[1];
    }
    #[allow(clippy::cast_precision_loss)]
    let count = polygon.len() as f64;
    Some((twice.abs() / 2.0, [middle[0] / count, middle[1] / count]))
}

/// Whether `x`, `y` lies in a triangle seen from above, edges included.
#[allow(clippy::many_single_char_names)]
fn contains(corners: &[Point; 3], x: f64, y: f64) -> bool {
    let flat = corners.map(|corner| [corner[0], corner[1]]);
    let [a, b, c] = flat;
    let (first, second, third) = (
        cross(a, b, [x, y]),
        cross(b, c, [x, y]),
        cross(c, a, [x, y]),
    );
    let tolerance = 1e-6;
    (first >= -tolerance && second >= -tolerance && third >= -tolerance)
        || (first <= tolerance && second <= tolerance && third <= tolerance)
}

/// The height of the plane of a triangle above `x`, `y`; `None` for a
/// triangle standing on its edge.
pub(crate) fn plane_height(corners: &[Point; 3], [x, y]: [f64; 2]) -> Option<f64> {
    let [[ax, ay, az], [bx, by, bz], [cx, cy, cz]] = *corners;
    let det = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
    if det.abs() < 1e-9 {
        return None;
    }
    let first = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / det;
    let second = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / det;
    Some(first * az + second * bz + (1.0 - first - second) * cz)
}

#[cfg(test)]
#[path = "paths_graft_tests.rs"]
mod tests;
