//! Setting a group of objects that stands inside another down elsewhere
//! (map collisions, a third way beside hiding and keeping).
//!
//! The two sides of a collision are each grown into a group: the parts of
//! the collision and what the same mod holds up only by them ([`group`]).
//! The side that is smaller and less tied into its surroundings is the one
//! to move. Free places are sampled in rings around the original one, with
//! a few turns about the upright axis; each is weighed by
//!
//! * whether it overlaps anything solid: boxes first, then the surfaces of
//!   the models, the Havok collision where both have one (ADR 0119);
//! * the ground: a floating group needs water of the same height and deep
//!   enough there, a group on land the land, followed up and down the
//!   slope ([`ground`]);
//! * the distance, the turn, a border of a cell crossed, and ways kept
//!   free: nothing may stand in front of a door or over a pier or a road.
//!
//! The best few that differ from each other become variants. Nothing is
//! read or written here: the engine hands the scene over, and takes the
//! moves back.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::ObjectRef;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::objects::BaseKind;
use mallet_core::separation::{
    GroundKind, NoProposal, PlacesTried, ProposedMove, SeparatedGroup, SeparationProposals,
    SeparationVariant, VariantKind, VariantNote,
};

use crate::contact::{self, Placed};

mod carried;
mod ground;
mod group;
mod shapes;

pub use carried::Carryable;
pub use ground::{Ground, LandCell};

use group::{Index, grow, is_ground};
use shapes::{Mat3, Obb, Vec3, apply, minus, plus, scaled, times, turned};

/// Objects whose longest side is shorter than this (about 85 cm) are no
/// obstacle.
const MIN_OBSTACLE: f64 = 60.0;

/// Boxes that stand this deep in each other collide, where the shapes of
/// the models are not known (about 17 cm).
const BOX_TOLERANCE: f64 = 12.0;

/// Where the models of both are known, boxes this deep in each other may
/// still stand on or against each other (about 57 cm): deeper ones are
/// tested on the surfaces of the models.
const MODEL_DEPTH: f64 = 40.0;

/// Surfaces that cross over more than this collide (about 17 cm).
const CROSSING_TOLERANCE: f64 = 12.0;

/// The ring distances, as shares of the group's extent.
const RINGS: [f64; 10] = [0.0, 0.2, 0.35, 0.5, 0.7, 0.9, 1.2, 1.6, 2.1, 2.8];

/// The nearest ring is at least this far from the original place, in
/// game units, and no ring is farther than [`MAX_DISTANCE`].
const MIN_RING: f64 = 96.0;

/// The farthest a group goes, in game units (about 57 m).
const MAX_DISTANCE: f64 = 4000.0;

/// The turns tried, in degrees clockwise.
const TURNS: [i32; 8] = [0, 15, -15, 45, -45, 90, -90, 180];

/// Candidates around the circle of a ring.
const DIRECTIONS: u32 = 16;

/// A group floating on water needs the land this far below the surface
/// (about 20 cm) and below its lowest point.
const DRAFT: f64 = 15.0;

/// An object whose lowest point is this close above the land stands on it
/// and does not float, in game units (about 1.4 m).
const STANDS_ON: f64 = 96.0;

/// A group on land may stand in water about as much as it did: the share of
/// its footprint under water may change by this much.
const WET_CHANGE: f64 = 0.25;

/// Water heights within this distance count as the same surface.
const SAME_WATER: f64 = 8.0;

/// A group on land may stand at most this far off the plane the slope
/// would give it, in game units (about 2 m) ...
const MAX_DEVIATION: f64 = 150.0;

/// ... and is marked uneven from this on.
const UNEVEN: f64 = 40.0;

/// Side of a cell, in game units.
const CELL: f64 = 4096.0;

/// Doors keep this much free around them, in game units (about 1.7 m).
const DOOR_CLEARANCE: f64 = 120.0;

/// What counts as a way: a thin, flat part between these lengths, such as
/// a pier, a boardwalk or a road. A huge slab is the ground of a place,
/// not a way across it. As a way must also be ground (at least 490 wide),
/// the lower limit never bites on its own.
const WALK_LEAST: f64 = 200.0;
const WALK_MOST: f64 = 1500.0;
const WALK_THIN: f64 = 60.0;

/// A pier, a road or a floor keeps this much free beside it ...
const WALK_CLEARANCE: f64 = 40.0;

/// ... and above it.
const WALK_HEADROOM: f64 = 200.0;

/// How many candidates are checked on the surfaces of the models, at most.
const MESH_CHECKS: usize = 600;

/// How many of them may pass before the search stops.
const MESH_PASSED: usize = 40;

/// How many variants are given, at most.
const MOST_VARIANTS: usize = 4;

/// One object of the scene: where it stands and what shape it has.
#[derive(Debug, Clone)]
pub struct SceneObject<'a> {
    /// The reference.
    pub id: ObjectRef,
    /// The plugin the object counts as, in lower case.
    pub owner: String,
    /// Where it stands, in game units.
    pub position: [f64; 3],
    /// Turned about the x, y and z axes, in radians.
    pub rotation: [f64; 3],
    /// The size relative to its model.
    pub scale: f64,
    /// The corners of the box around its model, in the model's own space.
    pub min: [f64; 3],
    /// The opposite corner.
    pub max: [f64; 3],
    /// The model's surfaces, where they could be read.
    pub mesh: Option<&'a ModelMesh>,
    /// What kind of base object it is.
    pub kind: Option<BaseKind>,
    /// Whether it is a piece of landscape.
    pub natural: bool,
    /// Whether the game relies on it being there.
    pub anchored: bool,
}

/// Everything around the collision: the objects and the ground.
#[derive(Debug, Clone)]
pub struct Scene<'a> {
    /// The worldspace.
    pub place: String,
    /// The objects.
    pub objects: Vec<SceneObject<'a>>,
    /// The land and the water.
    pub ground: Ground,
    /// Furniture, markers and characters, which go with what they stand on.
    pub carryables: Vec<Carryable>,
}

/// An object as the search sees it.
#[derive(Debug, Clone)]
struct Body {
    obb: Obb,
    low: Vec3,
    high: Vec3,
    /// The longer side seen from above.
    length: f64,
    position: Vec3,
    rotation: Mat3,
    scale: f64,
}

impl Scene<'_> {
    /// The objects as boxes in the world.
    fn bodies(&self) -> Vec<Body> {
        self.objects.iter().map(body_of).collect()
    }
}

fn body_of(object: &SceneObject<'_>) -> Body {
    let [rx, ry, rz] = object.rotation;
    let rotation = shapes::placed(rx, ry, rz);
    let obb = Obb::of(
        object.position,
        &rotation,
        object.scale,
        object.min,
        object.max,
    );
    let (low, high) = obb.bounds();
    let [width, depth, _] = minus(high, low);
    Body {
        obb,
        low,
        high,
        length: width.max(depth),
        position: object.position,
        rotation,
        scale: object.scale,
    }
}

fn key_of(object: &ObjectRef) -> (String, u32) {
    (object.plugin.to_lowercase(), object.local_id)
}

/// A side's group with what the search needs to know of it.
struct Side {
    /// The parts of the collision first, then what goes along.
    members: Vec<usize>,
    owner: String,
    ground: GroundKind,
    touching: u32,
    anchored: u32,
    extent: f64,
}

/// What the two sides stand in, shared by the search.
struct Surroundings<'s, 'a> {
    scene: &'s Scene<'a>,
    bodies: &'s [Body],
    index: &'s Index,
}

/// What stands on the group `members` of the scene and would go along if it
/// were moved: the carryables the rule of [`crate::carry`] says stand on
/// it. For probing a setup; a proposal carries them by itself.
#[must_use]
pub fn carried_along(scene: &Scene<'_>, members: &[ObjectRef]) -> Vec<ObjectRef> {
    let bodies = scene.bodies();
    let wanted: BTreeSet<(String, u32)> = members.iter().map(key_of).collect();
    let at: Vec<usize> = scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| wanted.contains(&key_of(&object.id)))
        .map(|(at, _)| at)
        .collect();
    carried::carried_by(scene, &bodies, &at)
        .into_iter()
        .filter_map(|thing| scene.carryables.get(thing).map(|thing| thing.id.clone()))
        .collect()
}

/// The moves of what stands on the objects `moves` moves and has no move of
/// its own: furniture, markers and characters, by the rule of
/// [`crate::carry`], asked where everything stands before the moves. Each
/// goes as the object it stands on goes: by the same turn about that
/// object's origin and the same shift, so a chair keeps its place on the
/// deck. A move records what stood on it when it was made; this finds what
/// was left behind (a move made before the rule existed, or while a model
/// was not read yet), for the patch and the views alike. Moves of objects
/// the scene does not hold carry nothing.
#[must_use]
pub fn carried_moves(
    scene: &Scene<'_>,
    moves: &[mallet_core::moves::ObjectMove],
) -> Vec<mallet_core::moves::ObjectMove> {
    let bodies = scene.bodies();
    let by_object: BTreeMap<(String, u32), &mallet_core::moves::ObjectMove> = moves
        .iter()
        .filter(|each| each.offset != [0, 0, 0] || each.turn % 360 != 0)
        .map(|each| (key_of(&each.object), each))
        .collect();
    let members: Vec<usize> = scene
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| by_object.contains_key(&key_of(&object.id)))
        .map(|(at, _)| at)
        .collect();
    if members.is_empty() {
        return Vec::new();
    }
    // What stands on the by_object objects together, then, for each thing,
    // the one it stands on: alone, the others count as staying, so the
    // crate on the deck carries what stands on the crate.
    let carried: Vec<usize> = carried::carried_by(scene, &bodies, &members)
        .into_iter()
        .filter(|&thing| {
            scene
                .carryables
                .get(thing)
                .is_some_and(|thing| !by_object.contains_key(&key_of(&thing.id)))
        })
        .collect();
    if carried.is_empty() {
        return Vec::new();
    }
    let alone: Vec<(usize, Vec<usize>)> = members
        .iter()
        .map(|&member| (member, carried::carried_by(scene, &bodies, &[member])))
        .collect();
    let mut out = Vec::new();
    for thing_at in carried {
        let Some(thing) = scene.carryables.get(thing_at) else {
            continue;
        };
        let nearest = || {
            members.iter().copied().min_by(|a, b| {
                let away = |at: &usize| {
                    bodies.get(*at).map_or(f64::MAX, |body| {
                        (body.position[0] - thing.position[0])
                            .hypot(body.position[1] - thing.position[1])
                    })
                };
                away(a).total_cmp(&away(b))
            })
        };
        let Some(under) = alone
            .iter()
            .find(|(_, things)| things.contains(&thing_at))
            .map(|(member, _)| *member)
            .or_else(nearest)
        else {
            continue;
        };
        let (Some(body), Some(by)) = (
            bodies.get(under),
            scene
                .objects
                .get(under)
                .and_then(|object| by_object.get(&key_of(&object.id))),
        ) else {
            continue;
        };
        let turn = turned(f64::from(by.turn));
        let now = plus(
            plus(
                body.position,
                apply(&turn, minus(thing.position, body.position)),
            ),
            by.offset.map(f64::from),
        );
        let offset = minus(now, thing.position);
        out.push(mallet_core::moves::ObjectMove {
            object: thing.id.clone(),
            cell: by.cell.clone(),
            from: [
                whole_i32(thing.position[0]),
                whole_i32(thing.position[1]),
                whole_i32(thing.position[2]),
            ],
            offset: [
                whole_i32(offset[0]),
                whole_i32(offset[1]),
                whole_i32(offset[2]),
            ],
            turn: by.turn,
            teleport: None,
            restore: None,
        });
    }
    out
}

/// The variants that set one of the two groups down elsewhere. `sides` name
/// the parts of the collision on each side.
#[must_use]
pub fn propose(scene: &Scene<'_>, sides: [&[ObjectRef]; 2]) -> SeparationProposals {
    let bodies = scene.bodies();
    let index = Index::new(&bodies);
    let around = Surroundings {
        scene,
        bodies: &bodies,
        index: &index,
    };
    let wanted: BTreeMap<(String, u32), usize> = scene
        .objects
        .iter()
        .enumerate()
        .map(|(at, object)| (key_of(&object.id), at))
        .collect();
    let groups: Vec<Option<Side>> = sides
        .iter()
        .map(|parts| side_of(&around, &wanted, parts))
        .collect();
    let summaries: Vec<SeparatedGroup> = groups
        .iter()
        .zip(sides)
        .map(|(group, parts)| summary_of(scene, group.as_ref(), parts))
        .collect();
    let mut found = SeparationProposals {
        place: scene.place.clone(),
        groups: summaries,
        moving: None,
        none: None,
        variants: Vec::new(),
        tried: PlacesTried::default(),
    };
    if groups.iter().all(Option::is_none) {
        found.none = Some(NoProposal::NothingFound);
        return found;
    }
    // The side to move: not one the game relies on, then the smaller and
    // the less tied into what is around it.
    let weight = |at: usize| {
        groups
            .get(at)
            .and_then(Option::as_ref)
            .map_or((u32::MAX, u32::MAX), |side| {
                (
                    side.touching * 2 + u32::try_from(side.members.len()).unwrap_or(u32::MAX),
                    whole_units(side.extent),
                )
            })
    };
    let mut order: Vec<usize> = (0..groups.len())
        .filter(|&at| {
            groups
                .get(at)
                .and_then(Option::as_ref)
                .is_some_and(|side| side.anchored == 0)
        })
        .collect();
    order.sort_by_key(|&at| weight(at));
    if order.is_empty() {
        found.none = Some(NoProposal::Anchored);
        return found;
    }
    for at in order {
        let (Some(side), Some(other)) = (
            groups.get(at).and_then(Option::as_ref),
            groups.get(1 - at).and_then(Option::as_ref),
        ) else {
            continue;
        };
        let (variants, tried) = search(&around, side, other);
        found.tried = tried;
        if !variants.is_empty() {
            found.moving = u32::try_from(at).ok();
            found.variants = variants;
            return found;
        }
    }
    found.none = Some(NoProposal::NoFreePlace);
    found
}

fn side_of(
    around: &Surroundings<'_, '_>,
    wanted: &BTreeMap<(String, u32), usize>,
    parts: &[ObjectRef],
) -> Option<Side> {
    let Surroundings {
        scene,
        bodies,
        index,
    } = *around;
    let first = parts
        .iter()
        .find_map(|part| wanted.get(&key_of(part)).copied())
        .and_then(|at| scene.objects.get(at))?;
    let owner = first.owner.clone();
    // A side is one mod's: the parts of another are not taken along.
    let seeds: BTreeSet<usize> = parts
        .iter()
        .filter_map(|part| wanted.get(&key_of(part)).copied())
        .filter(|&at| scene.objects.get(at).is_some_and(|o| o.owner == owner))
        .collect();
    let grown = grow(scene, bodies, index, &seeds, &owner);
    let mut members: Vec<usize> = seeds.iter().copied().collect();
    members.extend(grown.iter().copied().filter(|at| !seeds.contains(at)));
    let anchored = u32::try_from(
        members
            .iter()
            .filter_map(|&at| scene.objects.get(at))
            .filter(|object| object.anchored)
            .count(),
    )
    .unwrap_or(u32::MAX);
    let (low, high) = bounds_of(bodies, &members);
    let extent = (high[0] - low[0]).max(high[1] - low[1]);
    let ground = classify(scene, bodies, &members);
    let touching = touching(around, &members);
    Some(Side {
        members,
        owner,
        ground,
        touching,
        anchored,
        extent,
    })
}

fn summary_of(scene: &Scene<'_>, side: Option<&Side>, parts: &[ObjectRef]) -> SeparatedGroup {
    let Some(side) = side else {
        return SeparatedGroup {
            plugin: parts
                .first()
                .map_or_else(String::new, |part| part.plugin.to_lowercase()),
            objects: Vec::new(),
            ground: GroundKind::Unknown,
            touching: 0,
            anchored: 0,
            extent: 0,
        };
    };
    SeparatedGroup {
        plugin: side.owner.clone(),
        objects: side
            .members
            .iter()
            .filter_map(|&at| scene.objects.get(at))
            .map(|object| object.id.clone())
            .collect(),
        ground: side.ground,
        touching: side.touching,
        anchored: side.anchored,
        extent: whole_units(side.extent),
    }
}

/// The box around some bodies.
fn bounds_of(bodies: &[Body], members: &[usize]) -> (Vec3, Vec3) {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for body in members.iter().filter_map(|&at| bodies.get(at)) {
        low = shapes::lower(low, body.low);
        high = shapes::upper(high, body.high);
    }
    (low, high)
}

/// How many objects of others touch the group: what ties it into its
/// surroundings.
fn touching(around: &Surroundings<'_, '_>, members: &[usize]) -> u32 {
    let mut found: BTreeSet<usize> = BTreeSet::new();
    for &member in members {
        let Some(body) = around.bodies.get(member) else {
            continue;
        };
        for other in around.index.near(body.low, body.high, 8.0) {
            let Some(object) = around.scene.objects.get(other) else {
                continue;
            };
            if members.contains(&other) || object.natural {
                continue;
            }
            if around
                .bodies
                .get(other)
                .is_some_and(|candidate| candidate.obb.grown(8.0, 0.0).depth(&body.obb) > 0.0)
            {
                found.insert(other);
            }
        }
    }
    u32::try_from(found.len()).unwrap_or(u32::MAX)
}

/// What a group stands on: water where the land under every part lies
/// below the surface and the group's lowest point is near it.
fn classify(scene: &Scene<'_>, bodies: &[Body], members: &[usize]) -> GroundKind {
    let samples: Vec<Vec3> = members
        .iter()
        .filter_map(|&at| bodies.get(at))
        .flat_map(|body| body.obb.footprint())
        .collect();
    if samples.is_empty() || scene.ground.is_empty() {
        return GroundKind::Unknown;
    }
    let (low, _) = bounds_of(bodies, members);
    let mut afloat = true;
    for [x, y, _] in samples {
        let Some(land) = scene.ground.height(x, y) else {
            return GroundKind::Unknown;
        };
        let floats = scene.ground.water(x, y).is_some_and(|water| {
            land < water - DRAFT && low[2] >= water - 250.0 && low[2] <= water + 300.0
        });
        afloat &= floats;
    }
    // What stands on the land under the water (a pier on its piles) does
    // not float: it follows the land.
    let standing = members.iter().filter_map(|&at| bodies.get(at)).any(|body| {
        body.obb.footprint().iter().any(|&[x, y, _]| {
            scene
                .ground
                .height(x, y)
                .is_some_and(|land| body.low[2] <= land + STANDS_ON)
        })
    });
    if afloat && !standing {
        GroundKind::Water
    } else {
        GroundKind::Land
    }
}

/// The share of the footprint of some bodies that is under water.
fn wet_share(scene: &Scene<'_>, bodies: &[Body], members: &[usize]) -> f64 {
    let samples: Vec<Vec3> = members
        .iter()
        .filter_map(|&at| bodies.get(at))
        .flat_map(|body| body.obb.footprint())
        .collect();
    let wet = samples
        .iter()
        .filter(|[x, y, _]| {
            scene
                .ground
                .height(*x, *y)
                .zip(scene.ground.water(*x, *y))
                .is_some_and(|(land, water)| land < water - 10.0)
        })
        .count();
    #[allow(clippy::cast_precision_loss)]
    {
        wet as f64 / samples.len().max(1) as f64
    }
}

/// A place to try: shifted and turned.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    shift: [f64; 2],
    degrees: i32,
}

/// A candidate that passed the box checks, with how it fared.
struct Fit {
    candidate: Candidate,
    height: f64,
    score: f64,
    deviation: f64,
    crosses_cell: bool,
    unknown_ground: bool,
    /// Pairs of a member and an obstacle whose models must be tested.
    maybe: Vec<(usize, usize)>,
}

/// What stays the same while the places around a group are tried.
struct Trial<'s> {
    /// The group's middle seen from above.
    pivot: Vec3,
    /// The group's lowest point.
    floor: f64,
    members: BTreeSet<usize>,
    zones: Vec<Zone>,
    /// The zones the group already stands in.
    already: BTreeSet<usize>,
    /// The land under the group's footprint now.
    old_land: Vec<Option<f64>>,
    /// The height of the water under the group's middle.
    water_level: Option<f64>,
    /// The share of the group's footprint now under water.
    old_wet: f64,
    /// The cell each member stands in.
    cells: Vec<(i64, i64)>,
    side: &'s Side,
    /// The carryables that stand on the group (indices into the scene's).
    carried: Vec<usize>,
}

/// The variants for moving `side`, the other side `other` staying.
fn search(
    around: &Surroundings<'_, '_>,
    side: &Side,
    other: &Side,
) -> (Vec<SeparationVariant>, PlacesTried) {
    let Surroundings { scene, bodies, .. } = *around;
    let (low, high) = bounds_of(bodies, &side.members);
    let pivot = [
        f64::midpoint(low[0], high[0]),
        f64::midpoint(low[1], high[1]),
        0.0,
    ];
    let members: BTreeSet<usize> = side.members.iter().copied().collect();
    let zones = zones_of(scene, bodies, &members);
    let already: BTreeSet<usize> = side
        .members
        .iter()
        .filter_map(|&at| bodies.get(at))
        .flat_map(|body| {
            zones
                .iter()
                .enumerate()
                .filter(|(_, zone)| zone.obb.depth(&body.obb) > 8.0)
                .map(|(at, _)| at)
                .collect::<Vec<_>>()
        })
        .collect();
    let trial = Trial {
        pivot,
        floor: low[2],
        old_land: side
            .members
            .iter()
            .filter_map(|&at| bodies.get(at))
            .flat_map(|body| body.obb.footprint())
            .map(|[x, y, _]| scene.ground.height(x, y))
            .collect(),
        water_level: scene.ground.water(pivot[0], pivot[1]),
        old_wet: wet_share(scene, bodies, &side.members),
        cells: side
            .members
            .iter()
            .filter_map(|&at| bodies.get(at))
            .map(|body| cell_of(body.obb.centre))
            .collect(),
        carried: carried::carried_by(scene, bodies, &side.members),
        members,
        zones,
        already,
        side,
    };
    let extent = side.extent.max(MIN_RING);

    let mut tried = PlacesTried::default();
    let mut fits: Vec<Fit> = Vec::new();
    for candidate in candidates(extent) {
        tried.total += 1;
        match try_place(around, &trial, candidate) {
            Ok(fit) => fits.push(fit),
            Err(Blocked::Ground) => tried.ground += 1,
            Err(Blocked::Objects) => tried.objects += 1,
            Err(Blocked::Ways) => tried.ways += 1,
        }
    }
    fits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.candidate.degrees.abs().cmp(&b.candidate.degrees.abs()))
    });

    // The models decide where the boxes only might meet.
    let mut verifier = Verifier::default();
    let mut passed: Vec<Fit> = Vec::new();
    for (checked, fit) in fits.into_iter().enumerate() {
        if checked >= MESH_CHECKS || passed.len() >= MESH_PASSED {
            break;
        }
        if verifier.clear(around, &trial, &fit) {
            passed.push(fit);
        } else {
            tried.objects += 1;
        }
    }
    let (other_low, other_high) = bounds_of(bodies, &other.members);
    let away = [
        pivot[0] - f64::midpoint(other_low[0], other_high[0]),
        pivot[1] - f64::midpoint(other_low[1], other_high[1]),
    ];
    let norm = away[0].hypot(away[1]);
    let axis = if norm < 1.0 {
        [0.0, 1.0]
    } else {
        [away[0] / norm, away[1] / norm]
    };
    (pick(around, &trial, axis, &passed), tried)
}

/// What stops a group from standing at a place.
enum Blocked {
    Ground,
    Objects,
    Ways,
}

/// Weighs one candidate place; what stops the group where it cannot stand there.
fn try_place(
    around: &Surroundings<'_, '_>,
    trial: &Trial<'_>,
    candidate: Candidate,
) -> Result<Fit, Blocked> {
    let Surroundings {
        scene,
        bodies,
        index,
    } = *around;
    let turn = turned(f64::from(candidate.degrees));
    let flat = [candidate.shift[0], candidate.shift[1], 0.0];
    // Where each member would stand, before the height is set.
    let moved: Vec<(usize, Obb)> = trial
        .side
        .members
        .iter()
        .filter_map(|&at| Some((at, bodies.get(at)?.obb.moved(&turn, trial.pivot, flat))))
        .collect();
    let crosses_cell = moved
        .iter()
        .zip(&trial.cells)
        .any(|((_, obb), cell)| cell_of(obb.centre) != *cell);
    let ground = check_ground(scene, trial, &moved).ok_or(Blocked::Ground)?;
    let mut maybe: Vec<(usize, usize)> = Vec::new();
    for (member, obb) in &moved {
        let obb = Obb {
            centre: plus(obb.centre, [0.0, 0.0, ground.height]),
            ..*obb
        };
        let (member_low, member_high) = obb.bounds();
        for obstacle in index.near(member_low, member_high, 0.0) {
            if trial.members.contains(&obstacle) {
                continue;
            }
            let Some(body) = bodies.get(obstacle) else {
                continue;
            };
            if body.length < MIN_OBSTACLE && body.high[2] - body.low[2] < MIN_OBSTACLE {
                continue;
            }
            let depth = obb.depth(&body.obb);
            if depth <= BOX_TOLERANCE {
                continue;
            }
            let models = scene
                .objects
                .get(*member)
                .zip(scene.objects.get(obstacle))
                .is_some_and(|(a, b)| a.mesh.is_some() && b.mesh.is_some());
            if !models {
                return Err(Blocked::Objects);
            }
            // Where models are known, a box that is only a little way in
            // is something standing on or against another: a rack on its
            // floor sinks its feet in. Only a deeper box is tested.
            if depth > MODEL_DEPTH {
                maybe.push((*member, obstacle));
            }
        }
        if trial
            .zones
            .iter()
            .enumerate()
            .any(|(at, zone)| !trial.already.contains(&at) && zone.obb.depth(&obb) > 8.0)
        {
            return Err(Blocked::Ways);
        }
    }
    let distance = candidate.shift[0].hypot(candidate.shift[1]);
    let score = 100.0
        - 35.0 * (distance / (MAX_DISTANCE * 0.6)).min(1.0)
        - f64::from(candidate.degrees.abs()) / 180.0 * 10.0
        - (ground.deviation / MAX_DEVIATION).min(1.0) * 25.0
        - if crosses_cell { 30.0 } else { 0.0 }
        - if ground.known { 0.0 } else { 5.0 };
    Ok(Fit {
        candidate,
        height: ground.height,
        score,
        deviation: ground.deviation,
        crosses_cell,
        unknown_ground: !ground.known,
        maybe,
    })
}

fn cell_of(point: Vec3) -> (i64, i64) {
    let cell = |value: f64| whole_cell((value / CELL).floor());
    (cell(point[0]), cell(point[1]))
}

#[allow(clippy::cast_possible_truncation)]
fn whole_cell(value: f64) -> i64 {
    // Bounded by the size of the world, far inside i64.
    value.clamp(-1.0e9, 1.0e9) as i64
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_units(length: f64) -> u32 {
    // Bounded before converting.
    length.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

#[allow(clippy::cast_possible_truncation)]
fn whole_i32(value: f64) -> i32 {
    // Bounded before converting.
    value.round().clamp(-2.0e9, 2.0e9) as i32
}

/// The places to try: the original place turned in place, then rings
/// around it. A small or a very large group has several rings at one
/// distance once they are held to [`MIN_RING`] and [`MAX_DISTANCE`]; such
/// a ring is tried once, so that no place is counted or checked twice.
fn candidates(extent: f64) -> Vec<Candidate> {
    let mut found = Vec::new();
    let mut rings: Vec<f64> = Vec::new();
    for share in RINGS {
        let distance = if share == 0.0 {
            0.0
        } else {
            (extent * share).clamp(MIN_RING, MAX_DISTANCE)
        };
        if rings.iter().any(|ring| (ring - distance).abs() < 1.0) {
            continue;
        }
        rings.push(distance);
        let directions = if distance == 0.0 { 1 } else { DIRECTIONS };
        for step in 0..directions {
            let angle = f64::from(step) / f64::from(directions) * std::f64::consts::TAU;
            let shift = [distance * angle.cos(), distance * angle.sin()];
            for degrees in TURNS {
                if distance == 0.0 && degrees == 0 {
                    continue;
                }
                found.push(Candidate { shift, degrees });
            }
        }
    }
    found
}

/// What the ground says about a candidate place.
#[derive(Debug, Default)]
struct GroundFit {
    /// How far up or down the group goes.
    height: f64,
    /// How far the land departs from the plane the group is set on.
    deviation: f64,
    /// Whether the land there is known.
    known: bool,
}

/// Whether the group may stand at `moved`, and at what height.
fn check_ground(scene: &Scene<'_>, trial: &Trial<'_>, moved: &[(usize, Obb)]) -> Option<GroundFit> {
    if trial.side.ground == GroundKind::Unknown {
        return Some(GroundFit::default());
    }
    let samples: Vec<Vec3> = moved.iter().flat_map(|(_, obb)| obb.footprint()).collect();
    let mut new_land: Vec<f64> = Vec::with_capacity(samples.len());
    for [x, y, _] in &samples {
        // Where the land ends there is nothing to stand on.
        new_land.push(scene.ground.height(*x, *y)?);
    }
    let known = GroundFit {
        known: true,
        ..GroundFit::default()
    };
    match trial.side.ground {
        GroundKind::Water => {
            let level = trial.water_level?;
            let fits = samples.iter().zip(&new_land).all(|([x, y, _], land)| {
                scene
                    .ground
                    .water(*x, *y)
                    .is_some_and(|water| (water - level).abs() <= SAME_WATER)
                    && *land < level - DRAFT
                    && *land < trial.floor - 5.0
            });
            fits.then_some(known)
        }
        GroundKind::Land => {
            // It stands in water about as much as before: a house on dry
            // land stays on dry land, a pier on its piles stays at the shore.
            let wet = samples
                .iter()
                .zip(&new_land)
                .filter(|([x, y, _], land)| {
                    scene
                        .ground
                        .water(*x, *y)
                        .is_some_and(|water| **land < water - 10.0)
                })
                .count();
            #[allow(clippy::cast_precision_loss)]
            let wet = wet as f64 / samples.len().max(1) as f64;
            if (wet - trial.old_wet).abs() > WET_CHANGE {
                return None;
            }
            let changes: Vec<f64> = new_land
                .iter()
                .zip(&trial.old_land)
                .filter_map(|(new, old)| old.map(|old| new - old))
                .collect();
            if changes.is_empty() {
                return Some(known);
            }
            #[allow(clippy::cast_precision_loss)]
            let mean = changes.iter().sum::<f64>() / changes.len() as f64;
            let deviation = changes
                .iter()
                .map(|change| (change - mean).abs())
                .fold(0.0, f64::max);
            (deviation <= MAX_DEVIATION).then_some(GroundFit {
                height: mean,
                deviation,
                known: true,
            })
        }
        GroundKind::Unknown => Some(GroundFit::default()),
    }
}

/// A part of the surroundings that is kept free: the space in front of a
/// door, beside and over a pier or a road.
struct Zone {
    obb: Obb,
}

fn zones_of(scene: &Scene<'_>, bodies: &[Body], moving: &BTreeSet<usize>) -> Vec<Zone> {
    let mut zones = Vec::new();
    for (at, (object, body)) in scene.objects.iter().zip(bodies).enumerate() {
        if moving.contains(&at) || object.natural {
            continue;
        }
        if object.kind == Some(BaseKind::Door) {
            zones.push(Zone {
                obb: body.obb.grown(DOOR_CLEARANCE, 0.0),
            });
        } else if is_ground(body)
            && (WALK_LEAST..=WALK_MOST).contains(&body.length)
            && body.high[2] - body.low[2] <= WALK_THIN
        {
            zones.push(Zone {
                obb: body.obb.grown(WALK_CLEARANCE, WALK_HEADROOM),
            });
        }
    }
    zones
}

/// Tests the models of members against the models around them.
#[derive(Default)]
struct Verifier<'a> {
    /// The obstacles as placed in the world, by obstacle and by whether the
    /// collision is used: made once, whatever place is tried.
    fixed: HashMap<(usize, bool), Placed<'a>>,
}

impl<'a> Verifier<'a> {
    /// Whether none of the surfaces of the moved group cross another's.
    fn clear(&mut self, around: &Surroundings<'_, 'a>, trial: &Trial<'_>, fit: &Fit) -> bool {
        let Surroundings { scene, bodies, .. } = *around;
        let turn = turned(f64::from(fit.candidate.degrees));
        let shift = [fit.candidate.shift[0], fit.candidate.shift[1], fit.height];
        // The members as they would stand here, made once for all they meet.
        let mut moved: HashMap<(usize, bool), Placed<'a>> = HashMap::new();
        for &(member, obstacle) in &fit.maybe {
            let (Some(a), Some(b), Some(body), Some(fixed_body)) = (
                scene.objects.get(member),
                scene.objects.get(obstacle),
                bodies.get(member),
                bodies.get(obstacle),
            ) else {
                continue;
            };
            let (Some(first), Some(second)) = (a.mesh, b.mesh) else {
                continue;
            };
            let by_collision = (first.collision.is_some() && second.collision.is_some())
                || !first.is_drawn()
                || !second.is_drawn();
            let placed = moved.entry((member, by_collision)).or_insert_with(|| {
                let (points, triangles) = surface(first, by_collision);
                let rotation = times(&turn, &body.rotation);
                let position = plus(
                    plus(trial.pivot, apply(&turn, minus(body.position, trial.pivot))),
                    shift,
                );
                Placed {
                    points: points
                        .iter()
                        .map(|&point| {
                            plus(
                                position,
                                apply(&rotation, scaled(to_f64(point), body.scale)),
                            )
                        })
                        .collect(),
                    triangles,
                }
            });
            let fixed = self
                .fixed
                .entry((obstacle, by_collision))
                .or_insert_with(|| {
                    let (points, triangles) = surface(second, by_collision);
                    Placed {
                        points: points
                            .iter()
                            .map(|&point| {
                                plus(
                                    fixed_body.position,
                                    apply(
                                        &fixed_body.rotation,
                                        scaled(to_f64(point), fixed_body.scale),
                                    ),
                                )
                            })
                            .collect(),
                        triangles,
                    }
                });
            // Where the models are too detailed to tell, the boxes said
            // they meet: that counts.
            if contact::crossing(placed, fixed).is_none_or(|stretch| stretch > CROSSING_TOLERANCE) {
                return false;
            }
        }
        true
    }
}

fn to_f64(point: [i32; 3]) -> Vec3 {
    let [x, y, z] = point;
    [f64::from(x), f64::from(y), f64::from(z)]
}

fn surface(mesh: &ModelMesh, by_collision: bool) -> (&[[i32; 3]], &[[u32; 3]]) {
    if by_collision {
        let (points, triangles, _) = mesh.solid();
        (points, triangles)
    } else {
        (&mesh.points, &mesh.triangles)
    }
}

/// Whether a place suits a variant, by how far to the left of the way from
/// the other group it is (-1 to 1) and how far it turns.
type Wanted = fn(f64, i32) -> bool;

/// The best few of the places that passed, as variants that differ.
fn pick(
    around: &Surroundings<'_, '_>,
    trial: &Trial<'_>,
    axis: [f64; 2],
    passed: &[Fit],
) -> Vec<SeparationVariant> {
    let mut chosen: Vec<(VariantKind, &Fit)> = Vec::new();
    let differs = |chosen: &[(VariantKind, &Fit)], fit: &Fit| {
        chosen.iter().all(|(_, other)| {
            let apart = (fit.candidate.shift[0] - other.candidate.shift[0])
                .hypot(fit.candidate.shift[1] - other.candidate.shift[1]);
            apart >= 192.0 || (fit.candidate.degrees - other.candidate.degrees).abs() >= 45
        })
    };
    // Positive to the left of the way from the other group.
    let lateral = |fit: &Fit| {
        let [dx, dy] = fit.candidate.shift;
        let distance = dx.hypot(dy);
        if distance < 1.0 {
            0.0
        } else {
            (axis[1] * dx - axis[0] * dy) / distance
        }
    };
    if let Some(best) = passed.first() {
        chosen.push((VariantKind::Nearest, best));
    }
    let wants: [(VariantKind, Wanted); 3] = [
        (VariantKind::Left, |side, _| side > 0.35),
        (VariantKind::Right, |side, _| side < -0.35),
        (VariantKind::Turned, |_, degrees| degrees.abs() >= 45),
    ];
    for (kind, wanted) in wants {
        if chosen.len() >= MOST_VARIANTS {
            break;
        }
        if let Some(fit) = passed
            .iter()
            .find(|fit| wanted(lateral(fit), fit.candidate.degrees) && differs(&chosen, fit))
        {
            chosen.push((kind, fit));
        }
    }
    chosen
        .into_iter()
        .map(|(kind, fit)| variant_of(around, trial, kind, fit))
        .collect()
}

fn variant_of(
    around: &Surroundings<'_, '_>,
    trial: &Trial<'_>,
    kind: VariantKind,
    fit: &Fit,
) -> SeparationVariant {
    let Surroundings { scene, bodies, .. } = *around;
    let turn = turned(f64::from(fit.candidate.degrees));
    let shift = [fit.candidate.shift[0], fit.candidate.shift[1], fit.height];
    let mut moves = Vec::with_capacity(trial.side.members.len());
    for &at in &trial.side.members {
        let (Some(object), Some(body)) = (scene.objects.get(at), bodies.get(at)) else {
            continue;
        };
        let now = plus(
            plus(trial.pivot, apply(&turn, minus(body.position, trial.pivot))),
            shift,
        );
        let offset = minus(now, body.position);
        let from = whole_i32(object.rotation[2].to_degrees()).rem_euclid(360);
        moves.push(ProposedMove {
            object: object.id.clone(),
            from: [
                whole_i32(body.position[0]),
                whole_i32(body.position[1]),
                whole_i32(body.position[2]),
            ],
            offset: [
                whole_i32(offset[0]),
                whole_i32(offset[1]),
                whole_i32(offset[2]),
            ],
            turn: fit.candidate.degrees,
            heading_from: from,
            heading_to: (from + fit.candidate.degrees).rem_euclid(360),
        });
    }
    // What stands on the group goes with it, by the same turn and shift.
    for thing in trial
        .carried
        .iter()
        .filter_map(|&at| scene.carryables.get(at))
    {
        let now = plus(
            plus(
                trial.pivot,
                apply(&turn, minus(thing.position, trial.pivot)),
            ),
            shift,
        );
        let offset = minus(now, thing.position);
        let from = whole_i32(thing.heading.to_degrees()).rem_euclid(360);
        moves.push(ProposedMove {
            object: thing.id.clone(),
            from: [
                whole_i32(thing.position[0]),
                whole_i32(thing.position[1]),
                whole_i32(thing.position[2]),
            ],
            offset: [
                whole_i32(offset[0]),
                whole_i32(offset[1]),
                whole_i32(offset[2]),
            ],
            turn: fit.candidate.degrees,
            heading_from: from,
            heading_to: (from + fit.candidate.degrees).rem_euclid(360),
        });
    }
    let mut notes = Vec::new();
    if fit.crosses_cell {
        notes.push(VariantNote::CrossesCell);
    }
    if fit.unknown_ground {
        notes.push(VariantNote::GroundNotKnown);
    } else if fit.deviation > UNEVEN {
        notes.push(VariantNote::UnevenGround);
    }
    if near_way(bodies, trial, &turn, shift) {
        notes.push(VariantNote::NearWay);
    }
    SeparationVariant {
        kind,
        score: whole_units(fit.score.clamp(1.0, 100.0)),
        distance: whole_units(fit.candidate.shift[0].hypot(fit.candidate.shift[1])),
        turn: fit.candidate.degrees,
        notes,
        moves,
        paths: None,
    }
}

/// Whether the moved group comes within a few metres of a door or a way it
/// did not stand near before.
fn near_way(bodies: &[Body], trial: &Trial<'_>, turn: &Mat3, shift: Vec3) -> bool {
    let near = |obb: &Obb| {
        trial
            .zones
            .iter()
            .enumerate()
            .filter(|(_, zone)| zone.obb.grown(250.0, 0.0).depth(obb) > 0.0)
            .map(|(at, _)| at)
            .collect::<BTreeSet<usize>>()
    };
    let before: BTreeSet<usize> = trial
        .side
        .members
        .iter()
        .filter_map(|&at| bodies.get(at))
        .flat_map(|body| near(&body.obb))
        .collect();
    trial
        .side
        .members
        .iter()
        .filter_map(|&at| bodies.get(at))
        .flat_map(|body| near(&body.obb.moved(turn, trial.pivot, shift)))
        .any(|zone| !before.contains(&zone))
}

#[cfg(test)]
mod tests;
