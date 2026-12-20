//! Paths that two mods break for each other, checked and repaired one
//! navigation mesh at a time (ADR 0093): taken back, grafted, or a door
//! re-attached. Only reads; the plugin of paths is written by
//! [`crate::paths`].

use std::collections::{BTreeMap, BTreeSet};

use mallet_analysis::paths_between::{self, Checks, Fix, Plan, Plugins};
use mallet_analysis::paths_graft::Graft;
use mallet_analysis::paths_lost::{self, Proof};
use mallet_analysis::paths_provenance::{self, Violation};
use mallet_analysis::reachability;
use mallet_analysis::walkways::Hidden;
use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{BetweenMods, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::PlacedObject;
use mallet_core::paths_between::{
    DoorAfter, PATHFIX_PREFIX, PathConflict, PathFix, PathFixCheck, PathFixChoice, PathFixRefusal,
    PathLocation, PathRepairDecision, PathRepairKind, PathRepairOffer, PathRepairPlace,
    PathRepairSafety, PathState, SafePathRepairs,
};
use mallet_core::reach::ReachChange;
use mallet_game_bethesda::navmesh_records::{AddedDoor, KeptFlags, NavmeshRecord, Repaired};
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;
use crate::swim_reach;
use crate::walkways::{ObjectShape, placed_object};

/// How far around the grafted triangles objects are read as what they
/// must not lie on or run into, in game units.
const OBJECTS_AROUND: f32 = 512.0;

/// The most objects read for a graft: their models are read. With more
/// around it the graft is refused: what a part of them says is a guess.
const MOST_OBJECTS: usize = 600;

/// The widest circle of an exterior read for a graft, in game units (two
/// cells). A graft that needs more is refused and not checked against the
/// objects of a part of it.
const WIDEST_READ: f32 = 8192.0;

/// The radius to read objects in around the box `low` to `high` of what a
/// graft lays; `None` where it is wider than [`WIDEST_READ`].
fn read_radius(low: [f32; 2], high: [f32; 2]) -> Option<f32> {
    if !low.iter().chain(&high).all(|value| value.is_finite()) {
        return None;
    }
    let radius = (high[0] - low[0]).max(high[1] - low[1]) / 2.0 + OBJECTS_AROUND;
    (radius <= WIDEST_READ).then_some(radius)
}

/// What the paths around the meshes mods replace for each other, or lay
/// beside others', need read (ADR 0097), made by [`plan_between`].
pub(crate) struct BetweenPlan {
    /// The cells to read.
    around: Around,
    /// How many contested meshes, stacked places and places of objects
    /// without paths there are, for the log.
    counts: (usize, usize, usize),
}

/// What the paths around the meshes Mod Mallet repairs need read, made by
/// [`plan_repaired`].
pub(crate) struct RepairedPlan {
    /// The cells to read.
    around: Around,
    /// How many meshes there are, for the log.
    meshes: usize,
}

/// The cells around every mesh that a later plugin replaces without an
/// earlier mod's version, to be read once during the scan so that the
/// analyses can tell where characters lose something (ADR 0097), and around
/// the places where a mod lays a mesh of its own beside another plugin's,
/// to tell where they lie over each other. `None` where the game's
/// navigation meshes are not read, or there is no such place. The cells are
/// read with [`mallet_game_bethesda::walkways::read_each_with_destinations`]
/// without Mod Mallet's plugins of paths, and made into the answer by
/// [`between_read`].
pub(crate) fn plan_between(
    game: mallet_game_bethesda::Game,
    facts: &mallet_core::Facts,
) -> Option<BetweenPlan> {
    // Only where the geometry of meshes is read are the doors known.
    let geometry = facts
        .navmeshes
        .changes
        .iter()
        .flat_map(|changes| &changes.navmeshes)
        .any(|navmesh| navmesh.doors.is_some());
    // The contested meshes with the cells around them, the paths of the
    // ways out; the places where mods lay meshes of their own beside
    // others' on their own.
    let contested = if geometry {
        mallet_analysis::navmeshes::places_to_read(facts)
    } else {
        Vec::new()
    };
    let stacked = if game.reads_walkways() {
        mallet_analysis::paths_stacked::places_to_read(facts)
    } else {
        Vec::new()
    };
    // The places where mods placed objects without paths (ADR 0118).
    let unlaid = if game.reads_walkways() {
        mallet_analysis::paths_unlaid::places_to_read(facts)
    } else {
        Vec::new()
    };
    if contested.is_empty() && stacked.is_empty() && unlaid.is_empty() {
        return None;
    }
    let around = cells_around(
        facts,
        contested
            .iter()
            .map(|place| (place, 1))
            .chain(stacked.iter().map(|place| (place, 0)))
            .chain(unlaid.iter().map(|place| (place, 0))),
    );
    Some(BetweenPlan {
        around,
        counts: (contested.len(), stacked.len(), unlaid.len()),
    })
}

impl BetweenPlan {
    /// The cells to read.
    pub(crate) fn around(&self) -> &Around {
        &self.around
    }
}

/// What was read for [`plan_between`]: the paths around the meshes.
pub(crate) fn between_read(
    game: mallet_game_bethesda::Game,
    plan: &BetweenPlan,
    read: (NearHidden, Vec<PlacedDestination>),
    elapsed: std::time::Duration,
) -> BetweenMods {
    let (near, destinations) = read;
    let official = official_plugins(game, &near);
    tracing::info!(
        meshes = plan.counts.0,
        stacked = plan.counts.1,
        unlaid = plan.counts.2,
        navmeshes = near.navmeshes.len(),
        destinations = destinations.len(),
        elapsed_ms = elapsed.as_millis(),
        "read the paths around the meshes mods replace for each other or lay beside others"
    );
    BetweenMods {
        near,
        destinations,
        official,
    }
}

/// The cells around every mesh between mods whose version the game uses
/// is one of Mod Mallet's plugins of paths, to be read with every plugin,
/// those included: to diagnose each repair as any winner is diagnosed (the
/// losers' versions against the plugin's). `None` where there is no such
/// mesh or the game's meshes are not read. Made into the answer by
/// [`repaired_read`].
pub(crate) fn plan_repaired(
    game: mallet_game_bethesda::Game,
    facts: &mallet_core::Facts,
) -> Option<RepairedPlan> {
    if !game.reads_walkways() {
        return None;
    }
    let places = mallet_analysis::navmeshes::repaired_places_to_read(facts);
    if places.is_empty() {
        return None;
    }
    let around = cells_around(facts, places.iter().map(|place| (place, 1)));
    Some(RepairedPlan {
        around,
        meshes: places.len(),
    })
}

impl RepairedPlan {
    /// The cells to read.
    pub(crate) fn around(&self) -> &Around {
        &self.around
    }
}

/// What was read for [`plan_repaired`]: the paths around the meshes Mod
/// Mallet repairs.
pub(crate) fn repaired_read(
    game: mallet_game_bethesda::Game,
    plan: &RepairedPlan,
    read: (NearHidden, Vec<PlacedDestination>),
    elapsed: std::time::Duration,
) -> BetweenMods {
    let (near, destinations) = read;
    let official = official_plugins(game, &near);
    tracing::info!(
        meshes = plan.meshes,
        navmeshes = near.navmeshes.len(),
        elapsed_ms = elapsed.as_millis(),
        "read the paths around the meshes Mod Mallet repairs"
    );
    BetweenMods {
        near,
        destinations,
        official,
    }
}

/// The official plugins that have a mesh in `near`, sorted.
fn official_plugins(game: mallet_game_bethesda::Game, near: &NearHidden) -> Vec<String> {
    let mut official: Vec<String> = near
        .navmeshes
        .iter()
        .filter(|shape| game.is_official(&shape.plugin))
        .map(|shape| shape.plugin.clone())
        .collect();
    official.sort_unstable();
    official.dedup();
    official
}

/// The cells of `places` and, outside, those within each place's reach in
/// cells around it.
fn cells_around<'a>(
    facts: &mallet_core::Facts,
    places: impl Iterator<Item = (&'a PathLocation, i32)>,
) -> Around {
    let cells: BTreeMap<String, &RecordId> = facts
        .objects
        .place_names
        .iter()
        .map(|place| (place.editor_id.to_lowercase(), &place.id))
        .collect();
    let mut around = Around::default();
    for (place, reach) in places {
        match place {
            PathLocation::Exterior { world, x, y } => {
                let read = around.worlds.entry(world.clone()).or_default();
                for dx in -reach..=reach {
                    for dy in -reach..=reach {
                        read.insert((x.saturating_add(dx), y.saturating_add(dy)));
                    }
                }
            }
            PathLocation::Interior { cell } => {
                if let Some(id) = cells.get(&cell.to_lowercase()) {
                    around.interiors.insert((*id).clone());
                }
            }
        }
    }
    around
}

/// One mesh between mods, read and checked.
pub(crate) struct Checked {
    /// The meshes of its cell and those around, every version but Mod
    /// Mallet's own copies.
    near: NearHidden,
    /// By mesh of `near`, the triangles the plugins flag as water.
    swimming: Vec<BTreeSet<u32>>,
    /// The places characters walk to there.
    destinations: Vec<PlacedDestination>,
    /// The cells read.
    around: Around,
    /// The places of the mesh's versions among `near.navmeshes`, in load
    /// order.
    versions: Vec<usize>,
    /// The check.
    plan: Plan,
    /// For a graft, what it brings back and what it would cost.
    proof: Option<Proof>,
    /// The worldspace or interior cell, for people.
    place: String,
    /// Whether it lies inside.
    inside: bool,
}

impl Checked {
    /// The version at `index` among the mesh's versions.
    fn version(&self, index: usize) -> Option<&NavmeshShape> {
        self.near.navmeshes.get(*self.versions.get(index)?)
    }

    /// The versions the game uses of the meshes read.
    fn used(&self) -> Vec<NavmeshShape> {
        self.near
            .navmeshes
            .iter()
            .filter(|shape| shape.used)
            .cloned()
            .collect()
    }

    /// The versions the game uses of the meshes read, with the mesh and its
    /// neighbours as the repair leaves them, if there is a repair.
    fn used_after(&self) -> Vec<NavmeshShape> {
        match &self.plan.after {
            Some(after) => {
                paths_lost::with_changed(&self.used(), after, &self.plan.neighbours_after)
            }
            None => self.used(),
        }
    }
}

/// Reads and checks the mesh `navmesh` (as `plugin:NUMBER`, hexadecimal)
/// at `location`. A graft is checked against the objects placed around it
/// and proved on the paths around: refused where it brings nothing lost
/// back or costs characters a place, and then the other repairs are
/// checked. `None` if the setup or the mesh's cell cannot be read.
/// With `strict` (the repairs of "Mallet your world"), the triangles a graft
/// restores are looked at once more against the objects and holes the
/// winner respected ([`paths_provenance::obstacle_violations`]): a triangle
/// of the loser's that runs through one is left out, and a triangle laid in a
/// gap between the two borders that does fails the graft.
#[allow(clippy::too_many_lines)]
pub(crate) fn check_with(
    options: &ScanOptions,
    navmesh: &str,
    location: &PathLocation,
    strict: bool,
) -> Option<Checked> {
    let id = navmesh_id(navmesh)?;
    let game = options.game().ok()?;
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut around = Around::default();
    let (place, inside) = match location {
        PathLocation::Exterior { world, x, y } => {
            let cells = around.worlds.entry(world.clone()).or_default();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                }
            }
            (world.clone(), false)
        }
        PathLocation::Interior { cell } => {
            around.interiors.insert(reader.interior_cell(cell)?);
            (cell.clone(), true)
        }
    };
    let (near, destinations, swimming) = reader.navmeshes_to_repair_swimming(&around);
    let ancestry = reader.ancestry().clone();
    drop(reader);

    let versions: Vec<usize> = near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.id == id)
        .map(|(index, _)| index)
        .collect();
    let shapes: Vec<&NavmeshShape> = versions
        .iter()
        .filter_map(|index| near.navmeshes.get(*index))
        .collect();
    let neighbours: Vec<&NavmeshShape> = near
        .navmeshes
        .iter()
        .filter(|shape| shape.used && shape.id != id)
        .collect();
    let connected = |door: &RecordId| {
        neighbours
            .iter()
            .any(|shape| shape.doors.iter().any(|(_, known)| known == door))
    };
    let builds_on = |plugin: &str, master: &str| ancestry.builds_on(plugin, master);
    let official = |plugin: &str| game.is_official(plugin);
    let plugins = Plugins {
        builds_on: &builds_on,
        official: &official,
    };
    let mut plan = paths_between::plan(&shapes, &neighbours, &connected, &plugins);
    let mut proof = None;
    if let Fix::Graft { graft, .. } = &plan.fix {
        // Again with the objects around what would be grafted.
        let numbers: Vec<u32> = graft.grafted.iter().map(|(_, at)| *at).collect();
        let around_objects = graft_objects(options, location, &place, &plan, &numbers);
        if let Some((placed, meshes)) = around_objects.as_ref() {
            let obstacles: Vec<(Hidden<'_>, &str)> = placed
                .iter()
                .map(|(object, shape)| (shape.hidden(object, meshes), object.plugin.as_str()))
                .collect();
            plan = paths_between::plan_with(
                &shapes,
                &neighbours,
                &connected,
                &plugins,
                Checks {
                    graft: true,
                    objects: &obstacles,
                    exclude: &[],
                },
            );
            if strict {
                plan = tighten(plan, &shapes, &neighbours, &connected, &plugins, &obstacles);
            }
        } else {
            // What stands around is not known in full: a graft checked
            // against a part of it, or against nothing, is a guess.
            tracing::info!(
                navmesh,
                "the objects around a graft could not be read in full: no graft"
            );
            plan = without_graft(
                paths_between::plan_with(
                    &shapes,
                    &neighbours,
                    &connected,
                    &plugins,
                    Checks {
                        graft: false,
                        objects: &[],
                        exclude: &[],
                    },
                ),
                PathFixRefusal::ObjectsNotRead,
            );
        }
        // Proved on the paths around: something lost is reached again and
        // nothing reached today is lost.
        if let (Fix::Graft { loser, .. }, Some(after)) = (&plan.fix, &plan.after)
            && let Some(loser) = shapes.get(*loser)
        {
            let game_now: Vec<NavmeshShape> = near
                .navmeshes
                .iter()
                .filter(|shape| shape.used)
                .cloned()
                .collect();
            let repaired = paths_lost::with_changed(&game_now, after, &plan.neighbours_after);
            let found = paths_lost::prove(
                loser,
                &neighbours,
                &game_now,
                &repaired,
                &destinations,
                &plan.lost_doors,
                location,
                &plugins,
            );
            let refusal = if !found.newly_lost.is_empty() {
                Some(PathFixRefusal::WouldLose {
                    count: u32::try_from(found.newly_lost.len()).unwrap_or(u32::MAX),
                })
            } else if found.restored.is_empty() {
                Some(PathFixRefusal::RestoresNothing)
            } else {
                None
            };
            match refusal {
                None => proof = Some(found),
                Some(reason) => {
                    plan = without_graft(
                        paths_between::plan_with(
                            &shapes,
                            &neighbours,
                            &connected,
                            &plugins,
                            Checks {
                                graft: false,
                                objects: &[],
                                exclude: &[],
                            },
                        ),
                        reason,
                    );
                }
            }
        }
    }
    // Doors count only where characters walk through them, and a version
    // taken back is proved too: it may not cost a place reached today.
    let game_now: Vec<NavmeshShape> = near
        .navmeshes
        .iter()
        .filter(|shape| shape.used)
        .cloned()
        .collect();
    match &plan.fix {
        Fix::Doors { .. } => {
            let (doors, found) = paths_lost::prove_doors(
                plan,
                &shapes,
                &neighbours,
                &game_now,
                &destinations,
                location,
                &plugins,
            );
            plan = doors;
            proof = found;
        }
        Fix::TakeBack { loser, .. } => {
            if let (Some(loser), Some(after)) = (shapes.get(*loser), &plan.after) {
                let repaired = paths_lost::with_changed(&game_now, after, &plan.neighbours_after);
                let found = paths_lost::prove(
                    loser,
                    &neighbours,
                    &game_now,
                    &repaired,
                    &destinations,
                    &plan.lost_doors,
                    location,
                    &plugins,
                );
                if found.newly_lost.is_empty() {
                    proof = Some(found);
                } else {
                    let count = u32::try_from(found.newly_lost.len()).unwrap_or(u32::MAX);
                    plan = Plan::refused(
                        plan.winner,
                        PathFixRefusal::WouldLose { count },
                        plan.lost_doors,
                    );
                }
            }
        }
        Fix::Graft { .. } | Fix::Refused(_) => {}
    }
    drop(shapes);
    drop(neighbours);
    Some(Checked {
        near,
        swimming,
        destinations,
        around,
        versions,
        plan,
        proof,
        place,
        inside,
    })
}

/// How many times a graft is made again without the triangles that run
/// through something.
const TIGHTEN_ROUNDS: usize = 4;

/// The graft of `plan` looked at once more against `obstacles`, the objects
/// around with the plugin whose version the game uses of each, and the holes
/// the winner made (what the versions it was made with had and it took out):
/// the triangles of the loser's that run through one are left out and the
/// graft is made again, until none does. A triangle laid in a gap between
/// the two borders that does, or a graft that is still not clean after it
/// was made again [`TIGHTEN_ROUNDS`] times, fails: the plan is refused as
/// blocked.
fn tighten(
    plan: Plan,
    shapes: &[&NavmeshShape],
    neighbours: &[&NavmeshShape],
    connected: &dyn Fn(&RecordId) -> bool,
    plugins: &Plugins<'_>,
    obstacles: &[(Hidden<'_>, &str)],
) -> Plan {
    let Some((winner, earlier)) = shapes.split_last() else {
        return plan;
    };
    let known: Vec<&NavmeshShape> = earlier
        .iter()
        .copied()
        .filter(|version| {
            (plugins.official)(&version.plugin)
                || (plugins.builds_on)(&winner.plugin, &version.plugin)
        })
        .collect();
    let holes = paths_provenance::holes_of(winner, &known);
    let violations = |loser: usize, graft: &Graft| {
        let loser_shape = shapes.get(loser)?;
        let made_with = |plugin: &str| {
            plugin.eq_ignore_ascii_case(&loser_shape.plugin)
                || (plugins.builds_on)(&loser_shape.plugin, plugin)
        };
        let (mut own, mut others): (Vec<Hidden<'_>>, Vec<Hidden<'_>>) = (Vec::new(), Vec::new());
        for (object, plugin) in obstacles {
            let copy = Hidden {
                object: object.object,
                mesh: object.mesh,
                bounds: object.bounds,
                kind: None,
            };
            if made_with(plugin) {
                own.push(copy);
            } else {
                others.push(copy);
            }
        }
        Some(paths_provenance::obstacle_violations(
            graft,
            winner.triangles.len(),
            &others,
            &own,
            &holes,
        ))
    };
    let again = |exclude: &[u32]| {
        paths_between::plan_with(
            shapes,
            neighbours,
            connected,
            plugins,
            Checks {
                graft: true,
                objects: obstacles,
                exclude,
            },
        )
    };
    tighten_rounds(plan, &violations, &again)
}

/// The rounds of [`tighten`]: while the graft of `plan` has `violations`
/// (`None` where they cannot be told: the plan stands as it is), the
/// loser's triangles they name are added to those left out and the plan is
/// made `again` without them, at most [`TIGHTEN_ROUNDS`] times. The plan
/// made last is looked at too, so that a graft clean after the last round
/// stands.
fn tighten_rounds(
    mut plan: Plan,
    violations: &dyn Fn(usize, &Graft) -> Option<Vec<Violation>>,
    again: &dyn Fn(&[u32]) -> Plan,
) -> Plan {
    let mut exclude: Vec<u32> = Vec::new();
    for round in 0..=TIGHTEN_ROUNDS {
        let Fix::Graft { loser, graft } = &plan.fix else {
            return plan;
        };
        let Some(found) = violations(*loser, graft) else {
            return plan;
        };
        if found.is_empty() {
            return plan;
        }
        // A triangle laid in the gap is no loser's: there is nothing to
        // leave out for it.
        if round == TIGHTEN_ROUNDS || found.iter().any(|each| each.from_loser.is_none()) {
            break;
        }
        exclude.extend(found.iter().filter_map(|each| each.from_loser));
        exclude.sort_unstable();
        exclude.dedup();
        plan = again(&exclude);
    }
    Plan::refused(plan.winner, PathFixRefusal::Blocked, plan.lost_doors)
}

/// The plan made `without` a graft, after the graft was refused for
/// `reason`: that reason is the one to give where nothing else is left, and
/// it is kept beside the doors where they are.
fn without_graft(without: Plan, reason: PathFixRefusal) -> Plan {
    match without.fix {
        Fix::Refused(_) => Plan {
            fix: Fix::Refused(reason),
            after: None,
            neighbours_after: Vec::new(),
            ..without
        },
        // Doors are what is left: if they fail too, the graft's reason is
        // the one to give.
        _ => Plan {
            refused_before: Some(reason),
            ..without
        },
    }
}

/// Objects with their shapes, and the models read.
type Shaped = (
    Vec<(PlacedObject, ObjectShape)>,
    BTreeMap<String, ModelMesh>,
);

/// The objects placed around the triangles `numbers` of the planned
/// mesh, each with its shape, and their models: what grafted paths must not
/// lie on or run into. `None` if they cannot be read in full: the setup
/// cannot be read, the stretch is wider than [`WIDEST_READ`] reaches, or
/// more than [`MOST_OBJECTS`] stand there. A part of them is never given.
fn graft_objects(
    options: &ScanOptions,
    location: &PathLocation,
    place: &str,
    plan: &Plan,
    numbers: &[u32],
) -> Option<Shaped> {
    let after = plan.after.as_ref()?;
    let (mut west, mut south, mut east, mut north) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for number in numbers {
        let Some(corners) = after.triangles.get(usize::try_from(*number).ok()?) else {
            continue;
        };
        for corner in corners {
            let Some(vertex) = after.vertices.get(usize::try_from(*corner).ok()?) else {
                continue;
            };
            // Game coordinates are far below 2^24.
            #[allow(clippy::cast_precision_loss)]
            let [x, y] = [vertex[0] as f32, vertex[1] as f32];
            (west, east) = (west.min(x), east.max(x));
            (south, north) = (south.min(y), north.max(y));
        }
    }
    let (low, high) = ([west, south], [east, north]);
    if low[0] > high[0] {
        // Nothing of the loser's is laid: nothing can stand in its way.
        return Some((Vec::new(), BTreeMap::new()));
    }
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let (objects, cell) = match location {
        PathLocation::Interior { cell } => (reader.interior(cell), reader.interior_cell(cell)),
        PathLocation::Exterior { .. } => {
            let centre = [
                f32::midpoint(low[0], high[0]),
                f32::midpoint(low[1], high[1]),
            ];
            let radius = read_radius(low, high)?;
            (reader.objects(place, centre, radius), None)
        }
    };
    let near = |position: [f32; 3]| {
        position[0] >= low[0] - OBJECTS_AROUND
            && position[0] <= high[0] + OBJECTS_AROUND
            && position[1] >= low[1] - OBJECTS_AROUND
            && position[1] <= high[1] + OBJECTS_AROUND
    };
    let mut placed = Vec::new();
    for object in objects.iter().filter(|object| near(object.position)) {
        let shape = ObjectShape::of(&mut reader, object);
        if shape.model.is_none() && shape.bounds.is_none() {
            continue;
        }
        if let Some(object) = placed_object(object, cell.as_ref()) {
            if placed.len() >= MOST_OBJECTS {
                return None;
            }
            placed.push((object, shape));
        }
    }
    drop(reader);
    let meshes = crate::reach::meshes_of(options, &placed)?;
    Some((placed, meshes))
}

/// What repairing the mesh `navmesh` at `location`, a mesh between mods
/// (ADR 0093), would do, or why it is not repaired, with the doors the
/// losers connected, the places whose way changes, what it restores and
/// which meshes it writes. `None` if the setup cannot be read.
pub fn path_fix(
    options: &ScanOptions,
    navmesh: &str,
    location: &PathLocation,
) -> Option<PathFixCheck> {
    path_fix_with(options, navmesh, location, false)
}

/// As [`path_fix`]; with `strict`, a graft is checked once more against the
/// objects and holes the winner respected ([`check_with`]).
#[allow(clippy::too_many_lines)]
pub(crate) fn path_fix_with(
    options: &ScanOptions,
    navmesh: &str,
    location: &PathLocation,
    strict: bool,
) -> Option<PathFixCheck> {
    let started = std::time::Instant::now();
    let writes = options
        .game()
        .is_ok_and(|game| mallet_game_bethesda::moves::plugin_format(game).is_some());
    let checked = check_with(options, navmesh, location, strict)?;
    let winner = checked.plan.winner.and_then(|index| checked.version(index));
    let name_of = |index: usize| {
        checked
            .version(index)
            .map_or_default(|shape| shape.plugin.clone())
    };
    let count = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    let fix = match (&checked.plan.fix, writes) {
        (Fix::Refused(reason), _) => PathFix::Refused {
            reason: reason.clone(),
        },
        (_, false) => PathFix::Refused {
            reason: PathFixRefusal::UnsupportedGame,
        },
        (
            Fix::TakeBack {
                loser, doors_out, ..
            },
            true,
        ) => PathFix::TakeBack {
            loser: name_of(*loser),
            doors_kept_out: doors_out.iter().map(|(_, door)| object(door)).collect(),
        },
        (Fix::Graft { loser, graft }, true) => {
            let counts = &graft.counts;
            PathFix::Graft {
                loser: name_of(*loser),
                triangles: count(graft.grafted.len()),
                doors: graft
                    .doors
                    .iter()
                    .map(|(_, _, door)| object(door))
                    .collect(),
                neighbours: count(graft.neighbours.len()),
                left_out: count(counts.overlapping + counts.blocked + counts.cut_off),
                restored: count(
                    checked
                        .proof
                        .as_ref()
                        .map_or(0, |proof| proof.restored.len()),
                ),
            }
        }
        (Fix::Doors { loser, doors }, true) => {
            let mut objects: Vec<ObjectRef> = Vec::new();
            for attach in doors {
                let door = object(&attach.door);
                if !objects.contains(&door) {
                    objects.push(door);
                }
            }
            PathFix::Doors {
                loser: name_of(*loser),
                doors: objects,
                moved: count(doors.iter().filter(|attach| !attach.same).count()),
            }
        }
    };
    // A repair is offered only where its records can be copied, as writing
    // the plugin of paths will copy them.
    let fix = match &fix {
        PathFix::TakeBack { loser, .. }
        | PathFix::Doors { loser, .. }
        | PathFix::Graft { loser, .. }
            if !copies(options, navmesh, location, loser) =>
        {
            PathFix::Refused {
                reason: PathFixRefusal::NotCopied,
            }
        }
        _ => fix,
    };
    let repaired = !matches!(fix, PathFix::Refused { .. });
    let (removed, added) = match (winner, &checked.plan.after, &checked.plan.fix) {
        (Some(_), Some(after), Fix::Doors { doors, .. }) => {
            let mut added = Vec::new();
            for attach in doors {
                let shape = match &attach.mesh {
                    None => Some(after),
                    Some(mesh) => checked
                        .plan
                        .neighbours_after
                        .iter()
                        .find(|shape| shape.id == *mesh),
                };
                if let Some(shape) = shape {
                    added.extend(paths_between::triangles_of(shape, &[attach.at]));
                }
            }
            (Vec::new(), added)
        }
        (Some(winner), Some(after), _) => (
            paths_between::triangles_not_in(winner, after),
            paths_between::triangles_not_in(after, winner),
        ),
        _ => (Vec::new(), Vec::new()),
    };

    let (doors, reach) = consequences(&checked, repaired);
    let (restores, still_lost) = match (&checked.proof, repaired) {
        (Some(proof), true) => (proof.restored.clone(), proof.still_lost.clone()),
        _ => (Vec::new(), Vec::new()),
    };
    let written = if repaired {
        written_meshes(navmesh, &checked.plan)
    } else {
        Vec::new()
    };
    tracing::info!(
        navmesh,
        fix = ?fix,
        removed = removed.len(),
        added = added.len(),
        restores = restores.len(),
        still_lost = still_lost.len(),
        counts = ?match &checked.plan.fix {
            Fix::Graft { graft, .. } => Some(&graft.counts),
            _ => None,
        },
        elapsed_ms = started.elapsed().as_millis(),
        "checked a mesh between mods"
    );
    Some(PathFixCheck {
        navmesh: navmesh.to_owned(),
        winner: winner.map_or_default(|shape| shape.plugin.clone()),
        fix,
        removed,
        added,
        doors,
        reach,
        restores,
        still_lost,
        writes: written,
    })
}

/// **Repair all safe**: checks every broken place among `conflicts` in full,
/// as the page of paths checks one place ([`path_fix`]: the objects around
/// read, the repair proved on the paths around), and lists the repairs that
/// can be made safely, ready to tick and keep as patch choices.
///
/// This is the one function behind the page's *Repair all safe* and the
/// automatic mode of Step by step. Each offer names its kind, the places it
/// is for, its safety, what it restores and what stays lost, the meshes it
/// writes and the patch choice that keeps it (`pathfix:<navmesh>`). Offers
/// come in the order the plugin of paths takes their meshes (by mesh); one
/// that writes a mesh an earlier safe offer writes too is marked
/// [`PathRepairSafety::SharesMesh`], so that ticking every safe offer never
/// asks the plugin for one mesh twice. An offer that restores nothing the
/// proof could name is [`PathRepairSafety::LookFirst`]. Places that are not
/// broken, and places the check refuses, get a check but no offer.
///
/// Only reads. On the reference setup it takes about 25 seconds for 40
/// places, once the models are read.
pub fn safe_path_repairs(options: &ScanOptions, conflicts: &[PathConflict]) -> SafePathRepairs {
    let started = std::time::Instant::now();
    let mut found = SafePathRepairs::default();
    let mut broken: Vec<&PathConflict> = conflicts
        .iter()
        .filter(|conflict| matches!(conflict.state, PathState::Broken { .. }))
        .collect();
    broken.sort_by_key(|conflict| conflict.navmesh.to_lowercase());
    broken.dedup_by_key(|conflict| conflict.navmesh.to_lowercase());
    // Each mesh written by a safe offer, with the mesh that offer is named
    // after.
    let mut claimed: BTreeMap<String, String> = BTreeMap::new();
    for conflict in broken {
        let Some(check) = path_fix(options, &conflict.navmesh, &conflict.location) else {
            continue;
        };
        let (kind, loser) = match &check.fix {
            PathFix::TakeBack { loser, .. } => (PathRepairKind::TakeBack, loser),
            PathFix::Graft { loser, .. } => (PathRepairKind::Graft, loser),
            PathFix::Doors { loser, .. } => (PathRepairKind::Doors, loser),
            PathFix::Refused { .. } => {
                found.checks.push(check);
                continue;
            }
        };
        let choice = PathFixChoice {
            navmesh: conflict.navmesh.clone(),
            location: conflict.location.clone(),
            loser: loser.clone(),
        };
        let Ok(value) = serde_json::to_string(&choice) else {
            found.checks.push(check);
            continue;
        };
        let shared = check
            .writes
            .iter()
            .find_map(|mesh| claimed.get(&mesh.to_lowercase()));
        let safety = match shared {
            Some(with) => PathRepairSafety::SharesMesh { with: with.clone() },
            None if check.restores.is_empty() => PathRepairSafety::LookFirst,
            None => PathRepairSafety::Safe,
        };
        if safety == PathRepairSafety::Safe {
            for mesh in &check.writes {
                claimed.insert(mesh.to_lowercase(), conflict.navmesh.clone());
            }
        }
        found.offers.push(PathRepairOffer {
            kind,
            places: vec![PathRepairPlace {
                navmesh: conflict.navmesh.clone(),
                place: conflict.place.clone(),
                location: conflict.location.clone(),
            }],
            safety,
            restores: check.restores.clone(),
            still_lost: check.still_lost.clone(),
            writes: check.writes.clone(),
            decision: PathRepairDecision {
                key: format!("{PATHFIX_PREFIX}{}", conflict.navmesh.to_lowercase()),
                value,
            },
        });
        found.checks.push(check);
    }
    tracing::info!(
        checked = found.checks.len(),
        offered = found.offers.len(),
        safe = found
            .offers
            .iter()
            .filter(|offer| offer.safety == PathRepairSafety::Safe)
            .count(),
        elapsed_ms = started.elapsed().as_millis(),
        "checked every broken place between mods"
    );
    found
}

/// The meshes a planned repair of `navmesh` writes: the mesh, unless it
/// only attaches doors to neighbouring meshes, then the neighbouring meshes
/// it changes.
fn written_meshes(navmesh: &str, plan: &Plan) -> Vec<String> {
    let itself = match &plan.fix {
        Fix::Doors { doors, .. } => doors.iter().any(|attach| attach.mesh.is_none()),
        Fix::Refused(_) => false,
        Fix::TakeBack { .. } | Fix::Graft { .. } => true,
    };
    itself
        .then(|| navmesh.to_owned())
        .into_iter()
        .chain(
            plan.neighbours_after
                .iter()
                .map(|shape| shape.id.to_string()),
        )
        .collect()
}

/// Where characters get to with the repair, or as the game has it where
/// there is none: the doors the losers connected, and the places whose
/// way the repair changes.
fn consequences(checked: &Checked, repaired: bool) -> (Vec<DoorAfter>, Vec<ReachChange>) {
    let before = checked.used();
    let after = if repaired {
        checked.used_after()
    } else {
        before.clone()
    };
    let swum = swim_reach::swimming_corners(&checked.near, &checked.swimming);
    // The paths without their swimming triangles, once for every door.
    let dried = if swum.is_empty() {
        None
    } else {
        Some(swim_reach::dry(&after, &swum))
    };
    let doors = checked
        .plan
        .lost_doors
        .iter()
        .map(|door| {
            let check = reachability::door_check(&after, &checked.destinations, door);
            let through = check.reached && check.through;
            DoorAfter {
                door: object(door),
                name: checked
                    .destinations
                    .iter()
                    .find(|destination| destination.id == *door)
                    .and_then(|destination| destination.name.clone()),
                through,
                swimming: through
                    && dried.as_ref().is_some_and(|dried| {
                        swim_reach::only_by_swimming(
                            &after,
                            dried,
                            &before,
                            &checked.destinations,
                            door,
                        )
                    }),
            }
        })
        .collect();
    let reach = if repaired {
        let found = reachability::reachability(&before, &after, &checked.destinations);
        let place = checked.place.clone();
        let inside = checked.inside;
        let cell = |at: &PlacedDestination| crate::reach::cell_name(&place, inside, at);
        swim_reach::marked_changes(&before, &after, &swum, &checked.destinations, &found, cell)
    } else {
        Vec::new()
    };
    (doors, reach)
}

/// The records that carry the repair `choice` into the plugin of paths,
/// the mesh first (unless only neighbouring meshes get doors) and the
/// neighbouring meshes after it, checked again on the setup as it is now,
/// each with the mesh as planned, to compare with what is written; or why
/// it is not written.
pub(crate) fn record_for(
    options: &ScanOptions,
    choice: &PathFixChoice,
) -> Result<Vec<(NavmeshRecord, NavmeshShape)>, PathFixRefusal> {
    record_for_with(options, choice, false)
}

/// As [`record_for`]; with `strict`, a graft is made as [`check_with`] plans
/// it with `strict`.
#[allow(clippy::too_many_lines)]
pub(crate) fn record_for_with(
    options: &ScanOptions,
    choice: &PathFixChoice,
    strict: bool,
) -> Result<Vec<(NavmeshRecord, NavmeshShape)>, PathFixRefusal> {
    let checked = check_with(options, &choice.navmesh, &choice.location, strict)
        .ok_or(PathFixRefusal::NotRead)?;
    // The repairs of "Mallet your world" are grafts, never another repair
    // taking its place.
    if strict && !matches!(checked.plan.fix, Fix::Graft { .. } | Fix::Refused(_)) {
        return Err(PathFixRefusal::NothingLost);
    }
    let reader = reader(options).ok_or(PathFixRefusal::NotRead)?;
    let reader = reader.lock().map_err(|_| PathFixRefusal::NotRead)?;
    let copy_water = |before: &NavmeshShape,
                      after: &NavmeshShape,
                      water: &BTreeSet<u32>|
     -> Option<NavmeshRecord> {
        let empty = BTreeSet::new();
        reader
            .navmesh_records(
                &checked.around,
                &[Repaired {
                    before,
                    after,
                    removed: &empty,
                    water,
                }],
            )
            .into_iter()
            .next()
    };
    let copy = |before: &NavmeshShape, after: &NavmeshShape| -> Option<NavmeshRecord> {
        let empty = BTreeSet::new();
        reader
            .navmesh_records(
                &checked.around,
                &[Repaired {
                    before,
                    after,
                    removed: &empty,
                    water: &empty,
                }],
            )
            .into_iter()
            .next()
    };
    let loser_of = |loser: usize| -> Result<&NavmeshShape, PathFixRefusal> {
        let shape = checked.version(loser).ok_or(PathFixRefusal::NotRead)?;
        if shape.plugin.eq_ignore_ascii_case(&choice.loser) {
            Ok(shape)
        } else {
            // Chosen for another mod's version than the one found now.
            Err(PathFixRefusal::SetupChanged)
        }
    };
    let winner = || {
        checked
            .plan
            .winner
            .and_then(|index| checked.version(index))
            .ok_or(PathFixRefusal::NotRead)
    };
    let after = || checked.plan.after.as_ref().ok_or(PathFixRefusal::NotRead);
    // The version the game uses of a neighbouring mesh the repair changes.
    let used = |id: &RecordId| {
        checked
            .near
            .navmeshes
            .iter()
            .find(|shape| shape.used && shape.id == *id)
            .ok_or(PathFixRefusal::NotRead)
    };
    match &checked.plan.fix {
        Fix::Refused(reason) => Err(reason.clone()),
        Fix::TakeBack {
            loser,
            doors_out,
            doors_in,
        } => {
            let shape = loser_of(*loser)?;
            // The loser's version with its links to the meshes around made
            // again (`after` differs from it by links and doors only).
            let mut record = copy(shape, after()?).ok_or(PathFixRefusal::NotCopied)?;
            // A door on a triangle the plugin cannot number refuses the
            // repair: it is never written without one of its doors.
            record.doors_out = doors_out
                .iter()
                .map(|(triangle, door)| {
                    u16::try_from(*triangle)
                        .map(|triangle| (triangle, door.clone()))
                        .map_err(|_| PathFixRefusal::NotCopied)
                })
                .collect::<Result<_, _>>()?;
            // The doors the winner added, with the numbers its own entries
            // carry.
            if !doors_in.is_empty() {
                let winner = winner()?;
                let entries = copy(winner, winner)
                    .ok_or(PathFixRefusal::NotCopied)?
                    .door_entries();
                record.doors_in = added_doors(&entries, doors_in)?;
            }
            let mut records = vec![(record, after()?.clone())];
            // The meshes around whose links onto it are numbered anew.
            for changed in &checked.plan.neighbours_after {
                let before = used(&changed.id)?;
                records.push((
                    copy(before, changed).ok_or(PathFixRefusal::NotCopied)?,
                    changed.clone(),
                ));
            }
            Ok(records)
        }
        Fix::Doors { loser, doors } => {
            loser_of(*loser)?;
            // The door entries of each loser whose doors come back.
            let mut entries: BTreeMap<usize, Vec<(u16, u32, RecordId)>> = BTreeMap::new();
            for attach in doors {
                if let std::collections::btree_map::Entry::Vacant(slot) =
                    entries.entry(attach.loser)
                {
                    let shape = checked
                        .version(attach.loser)
                        .ok_or(PathFixRefusal::NotRead)?;
                    slot.insert(
                        copy(shape, shape)
                            .ok_or(PathFixRefusal::NotCopied)?
                            .door_entries(),
                    );
                }
            }
            let added = |mesh: Option<&RecordId>| -> Result<Vec<AddedDoor>, PathFixRefusal> {
                let mut out = Vec::new();
                for attach in doors.iter().filter(|attach| attach.mesh.as_ref() == mesh) {
                    let known = entries.get(&attach.loser).map_or(&[][..], Vec::as_slice);
                    out.extend(added_doors(
                        known,
                        &[(attach.at, attach.from, attach.door.clone())],
                    )?);
                }
                Ok(out)
            };
            let mut records = Vec::new();
            if doors.iter().any(|attach| attach.mesh.is_none()) {
                let winner = winner()?;
                let mut record = copy(winner, winner).ok_or(PathFixRefusal::NotCopied)?;
                record.doors_in = added(None)?;
                records.push((record, after()?.clone()));
            }
            for changed in &checked.plan.neighbours_after {
                let before = used(&changed.id)?;
                let mut record = copy(before, before).ok_or(PathFixRefusal::NotCopied)?;
                record.doors_in = added(Some(&changed.id))?;
                records.push((record, changed.clone()));
            }
            Ok(records)
        }
        Fix::Graft { loser, graft } => {
            let loser_shape = loser_of(*loser)?;
            let loser_record = copy(loser_shape, loser_shape).ok_or(PathFixRefusal::NotCopied)?;
            let winner = winner()?;
            let winner_record = copy(winner, winner).ok_or(PathFixRefusal::NotCopied)?;
            let after = after()?;
            let water = filled_water(
                winner,
                &winner_record.triangle_flags(),
                loser_shape,
                &loser_record.triangle_flags(),
                after,
                graft,
            );
            let mut record = copy_water(winner, after, &water).ok_or(PathFixRefusal::NotCopied)?;
            record.doors_in = added_doors(&loser_record.door_entries(), &graft.doors)?;
            // Grafted triangles keep the loser's flags, pieces of a split
            // triangle the winner's.
            let (loser_flags, winner_flags) = (
                loser_record.triangle_flags(),
                winner_record.triangle_flags(),
            );
            let flags_of = |flags: &[u16], number: u32| {
                usize::try_from(number)
                    .ok()
                    .and_then(|index| flags.get(index))
                    .copied()
            };
            // A triangle the plugin cannot number would lose its flags:
            // the repair is refused and not written without them.
            let numbered = |at: u32| u16::try_from(at).map_err(|_| PathFixRefusal::NotCopied);
            for (from, at) in &graft.grafted {
                let triangle = numbered(*at)?;
                if let Some(flags) = flags_of(&loser_flags, *from) {
                    // A triangle laid over swimming ground is water, whatever the
                    // triangle it was laid beside is.
                    let flags = if water.contains(at) {
                        flags | WATER_FLAG
                    } else {
                        flags
                    };
                    record.kept_flags.push(KeptFlags { triangle, flags });
                }
            }
            for (at, from) in &graft.cut {
                let triangle = numbered(*at)?;
                if let Some(flags) = flags_of(&winner_flags, *from) {
                    record.kept_flags.push(KeptFlags { triangle, flags });
                }
            }
            let mut records = vec![(record, after.clone())];
            for changed in &checked.plan.neighbours_after {
                let before = used(&changed.id)?;
                records.push((
                    copy(before, changed).ok_or(PathFixRefusal::NotCopied)?,
                    changed.clone(),
                ));
            }
            Ok(records)
        }
    }
}

/// The flag the plugins give a triangle characters swim in.
const WATER_FLAG: u16 = 0x0200;

/// The triangles a graft lays in the gaps between the two borders (`filled`,
/// not grafted from the loser nor pieces cut from the winner's triangles) that
/// lie over a swimming triangle of either version: they are water, so that
/// paths between the two do not run through a swimming stretch as if it were
/// dry ground. Grafted triangles keep the flags of the loser, pieces those
/// of the winner; the game's own flags decide, never a guess.
fn filled_water(
    winner: &NavmeshShape,
    winner_flags: &[u16],
    loser: &NavmeshShape,
    loser_flags: &[u16],
    after: &NavmeshShape,
    graft: &mallet_analysis::paths_graft::Graft,
) -> BTreeSet<u32> {
    let swimming_of = |shape: &NavmeshShape, flags: &[u16]| -> Vec<[[f64; 3]; 3]> {
        flags
            .iter()
            .enumerate()
            .filter(|(_, flag)| **flag & WATER_FLAG != 0)
            .filter_map(|(number, _)| {
                let corners = mallet_analysis::navmesh_repair::triangle_corners(
                    shape,
                    u32::try_from(number).ok()?,
                )?;
                Some(corners)
            })
            .collect()
    };
    let mut swum = swimming_of(winner, winner_flags);
    swum.extend(swimming_of(loser, loser_flags));
    if swum.is_empty() {
        return BTreeSet::new();
    }
    graft
        .filled
        .iter()
        .copied()
        .filter(|number| {
            mallet_analysis::navmesh_repair::triangle_corners(after, *number).is_some_and(
                |corners| {
                    let total = corners.iter().fold([0.0; 3], |sum, corner| {
                        [sum[0] + corner[0], sum[1] + corner[1], sum[2] + corner[2]]
                    });
                    let at = total.map(|value| value / 3.0);
                    mallet_analysis::navmesh_repair::over_swimming(&swum, at)
                },
            )
        })
        .collect()
}

/// The door entries to add for `doors` (triangle in the copy, triangle in
/// the loser's version, door), with the number the loser's `entries` write
/// before each.
fn added_doors(
    entries: &[(u16, u32, RecordId)],
    doors: &[(u32, u32, RecordId)],
) -> Result<Vec<AddedDoor>, PathFixRefusal> {
    doors
        .iter()
        .map(|(at, from, door)| {
            let kind = entries
                .iter()
                .find(|(triangle, _, known)| u32::from(*triangle) == *from && known == door)
                .map(|(_, kind, _)| *kind)
                .ok_or(PathFixRefusal::NotCopied)?;
            Ok(AddedDoor {
                triangle: u16::try_from(*at).map_err(|_| PathFixRefusal::NotCopied)?,
                kind,
                door: door.clone(),
            })
        })
        .collect()
}

/// Whether the repair of `navmesh` from `loser` goes into a plugin of paths:
/// its records and the copies of their cells and worldspace can be
/// written.
fn copies(options: &ScanOptions, navmesh: &str, location: &PathLocation, loser: &str) -> bool {
    let repairs = mallet_core::walkway_repair::PathRepairs {
        between: vec![PathFixChoice {
            navmesh: navmesh.to_owned(),
            location: location.clone(),
            loser: loser.to_owned(),
        }],
        ..mallet_core::walkway_repair::PathRepairs::default()
    };
    crate::paths::paths_plugin(options, &repairs, "Mod Mallet - Check.esp", &[])
        .is_ok_and(|built| built.refused.is_empty() && built.plugin.bytes.is_some())
}

/// A mesh named as `plugin:NUMBER`, the number hexadecimal.
pub(crate) fn navmesh_id(navmesh: &str) -> Option<RecordId> {
    let (plugin, number) = navmesh.rsplit_once(':')?;
    Some(RecordId::new(plugin, u32::from_str_radix(number, 16).ok()?))
}

/// A record as the window names objects.
fn object(id: &RecordId) -> ObjectRef {
    ObjectRef {
        plugin: id.plugin.clone(),
        local_id: id.local_id,
    }
}

/// What the keep of [`safe_path_repairs_kept`] is stored under.
const KEPT_CHECKS: &str = "path-checks-2";

/// [`safe_path_repairs`], with the answer kept in the cache at
/// `cache_path` for as long as the setup looks as it did: the full check
/// of every broken place takes about a minute, and a restart of the app or
/// a scan that found the same places need not do it again (ADR 0120).
pub fn safe_path_repairs_kept(
    options: &ScanOptions,
    cache_path: Option<&std::path::Path>,
    conflicts: &[PathConflict],
) -> SafePathRepairs {
    let broken: Vec<&PathConflict> = conflicts
        .iter()
        .filter(|conflict| matches!(conflict.state, PathState::Broken { .. }))
        .collect();
    let key = serde_json::to_string(&broken)
        .map(|text| {
            format!(
                "{}|{:016x}",
                options.game_id(),
                crate::recheck::digest(&text)
            )
        })
        .ok();
    let fingerprint = crate::recheck::paths_fingerprint(options);
    if let Some(key) = &key
        && let Some(kept) = crate::thumbnail::with_cache(cache_path, |store| {
            store
                .cached_text(KEPT_CHECKS, key, &fingerprint)
                .ok()
                .flatten()
        })
        .flatten()
        .and_then(|text| serde_json::from_str::<SafePathRepairs>(&text).ok())
    {
        tracing::info!(
            places = kept.checks.len(),
            "the checks of the places between mods are kept"
        );
        return kept;
    }
    let found = safe_path_repairs(options, conflicts);
    if let (Some(key), Ok(text)) = (&key, serde_json::to_string(&found)) {
        crate::thumbnail::with_cache(cache_path, |store| {
            if let Err(error) = store.cache_text(KEPT_CHECKS, key, &fingerprint, &text) {
                tracing::warn!(%error, "the checks of the places could not be kept");
            }
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_are_named_by_plugin_and_number() {
        assert_eq!(
            navmesh_id("Skyrim.esm:0F33C4"),
            Some(RecordId::new("skyrim.esm", 0x0F_33C4))
        );
        assert_eq!(navmesh_id("skyrim.esm"), None);
        assert_eq!(navmesh_id("skyrim.esm:xyz"), None);
    }

    #[test]
    fn a_stretch_wider_than_is_read_has_no_radius() {
        // 1,000 units across: half of it and the margin around.
        assert_eq!(read_radius([0.0, 0.0], [1000.0, 400.0]), Some(1012.0));
        // Just inside, and just beyond what one read covers: never held
        // to the widest circle with the rest left unread.
        let widest = (WIDEST_READ - OBJECTS_AROUND) * 2.0;
        assert_eq!(read_radius([0.0, 0.0], [widest, 10.0]), Some(WIDEST_READ));
        assert_eq!(read_radius([0.0, 0.0], [10.0, widest + 2.0]), None);
        assert_eq!(read_radius([0.0, 0.0], [f32::INFINITY, 10.0]), None);
        assert_eq!(read_radius([f32::NAN, 0.0], [10.0, 10.0]), None);
    }

    #[test]
    fn a_graft_not_checked_against_what_stands_around_is_refused_for_that() {
        // Nothing else to do: the reason of the graft is the one given.
        let nothing = Plan::refused(Some(1), PathFixRefusal::NothingLost, Vec::new());
        let plan = without_graft(nothing, PathFixRefusal::ObjectsNotRead);
        assert!(matches!(
            plan.fix,
            Fix::Refused(PathFixRefusal::ObjectsNotRead)
        ));
        assert!(plan.after.is_none());
        assert!(plan.refused_before.is_none());
        // Doors are left: they are planned, and the reason is kept beside.
        let doors = Plan {
            fix: Fix::Doors {
                loser: 0,
                doors: Vec::new(),
            },
            after: Some(square(1, 0, 0)),
            ..Plan::refused(Some(1), PathFixRefusal::NothingLost, Vec::new())
        };
        let plan = without_graft(doors, PathFixRefusal::ObjectsNotRead);
        assert!(matches!(plan.fix, Fix::Doors { .. }));
        assert!(plan.after.is_some());
        assert_eq!(plan.refused_before, Some(PathFixRefusal::ObjectsNotRead));
    }

    /// A plan that grafts the loser at 0 into the winner at 1, its graft
    /// told apart by `blocked`.
    fn graft_plan(blocked: usize) -> Plan {
        let graft = Graft {
            after: square(0x100, 0, 0),
            neighbours: Vec::new(),
            grafted: Vec::new(),
            cut: Vec::new(),
            filled: Vec::new(),
            doors: Vec::new(),
            counts: mallet_analysis::paths_graft::GraftCounts {
                blocked,
                ..mallet_analysis::paths_graft::GraftCounts::default()
            },
            joints: mallet_analysis::navmesh_repair::Joints::default(),
        };
        Plan {
            fix: Fix::Graft {
                loser: 0,
                graft: Box::new(graft),
            },
            after: Some(square(0x100, 0, 0)),
            ..Plan::refused(Some(1), PathFixRefusal::NothingLost, Vec::new())
        }
    }

    /// The `blocked` count of the graft `plan` makes, `None` if it makes
    /// none.
    fn graft_of(plan: &Plan) -> Option<usize> {
        match &plan.fix {
            Fix::Graft { graft, .. } => Some(graft.counts.blocked),
            _ => None,
        }
    }

    fn violation(number: u32, from_loser: Option<u32>) -> Violation {
        Violation {
            number,
            from_loser,
            obstacle: paths_provenance::Obstacle::Object,
        }
    }

    #[test]
    fn a_clean_graft_stands_as_it_is() {
        let made_again = std::cell::Cell::new(0);
        let plan = tighten_rounds(graft_plan(0), &|_, _| Some(Vec::new()), &|_| {
            made_again.set(made_again.get() + 1);
            graft_plan(9)
        });
        assert_eq!(graft_of(&plan), Some(0));
        assert_eq!(made_again.get(), 0);
        // Where what runs through what cannot be told, the plan stands too.
        let plan = tighten_rounds(graft_plan(0), &|_, _| None, &|_| graft_plan(9));
        assert_eq!(graft_of(&plan), Some(0));
    }

    #[test]
    fn a_graft_is_made_again_without_the_loser_s_triangles_that_run_through_something() {
        let asked = std::cell::RefCell::new(Vec::new());
        // The first graft has the loser's triangle 7 run through a wall;
        // the one made without it is clean.
        let plan = tighten_rounds(
            graft_plan(0),
            &|loser, graft| {
                assert_eq!(loser, 0);
                Some(if graft.counts.blocked == 0 {
                    vec![violation(3, Some(7)), violation(4, Some(7))]
                } else {
                    Vec::new()
                })
            },
            &|exclude| {
                asked.borrow_mut().push(exclude.to_vec());
                graft_plan(1)
            },
        );
        assert_eq!(graft_of(&plan), Some(1));
        assert_eq!(*asked.borrow(), vec![vec![7]]);
        // Made again into no graft at all: that plan is the answer.
        let plan = tighten_rounds(
            graft_plan(0),
            &|_, _| Some(vec![violation(3, Some(7))]),
            &|_| Plan::refused(Some(1), PathFixRefusal::NotCopied, Vec::new()),
        );
        assert!(matches!(plan.fix, Fix::Refused(PathFixRefusal::NotCopied)));
    }

    #[test]
    fn a_triangle_laid_in_the_gap_that_runs_through_something_blocks_the_graft() {
        let made_again = std::cell::Cell::new(0);
        let plan = tighten_rounds(
            graft_plan(0),
            &|_, _| Some(vec![violation(3, Some(7)), violation(9, None)]),
            &|_| {
                made_again.set(made_again.get() + 1);
                graft_plan(1)
            },
        );
        assert!(matches!(plan.fix, Fix::Refused(PathFixRefusal::Blocked)));
        assert_eq!(plan.winner, Some(1));
        assert!(plan.after.is_none());
        assert_eq!(made_again.get(), 0);
    }

    #[test]
    fn a_graft_never_clean_is_blocked_after_the_last_round_and_one_clean_then_stands() {
        // Each graft has one more of the loser's triangles in the way; what
        // was left out stays left out.
        let asked = std::cell::RefCell::new(Vec::new());
        let never = |_: usize, graft: &Graft| {
            Some(vec![violation(
                0,
                Some(u32::try_from(graft.counts.blocked).unwrap()),
            )])
        };
        let plan = tighten_rounds(graft_plan(0), &never, &|exclude| {
            asked.borrow_mut().push(exclude.to_vec());
            graft_plan(exclude.len())
        });
        assert!(matches!(plan.fix, Fix::Refused(PathFixRefusal::Blocked)));
        let asked = asked.into_inner();
        assert_eq!(asked.len(), TIGHTEN_ROUNDS);
        let last: Vec<u32> = (0..u32::try_from(TIGHTEN_ROUNDS).unwrap()).collect();
        assert_eq!(asked.last(), Some(&last));
        // Clean only once made again the last time: it stands.
        let plan = tighten_rounds(
            graft_plan(0),
            &|_, graft| {
                Some(if graft.counts.blocked < TIGHTEN_ROUNDS {
                    vec![violation(
                        0,
                        Some(u32::try_from(graft.counts.blocked).unwrap()),
                    )]
                } else {
                    Vec::new()
                })
            },
            &|exclude| graft_plan(exclude.len()),
        );
        assert_eq!(graft_of(&plan), Some(TIGHTEN_ROUNDS));
    }

    /// A square of two triangles from 0,0 to 100,100 at `z`, a mesh of its
    /// own.
    fn square(local_id: u32, x: i32, z: i32) -> NavmeshShape {
        use mallet_core::facts::navmeshes::Beyond;
        NavmeshShape {
            id: RecordId::new("skyrim.esm", local_id),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: mallet_core::facts::objects::Place::Exterior {
                worldspace: RecordId::new("skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices: vec![[x, 0, z], [x + 100, 0, z], [x + 100, 100, z], [x, 100, z]],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            edges: vec![[const { Beyond::Nothing }; 3]; 2],
            doors: Vec::new(),
        }
    }

    /// Triangles laid in the gap between a graft and the winner's paths are
    /// water where a swimming triangle of either version lies under them,
    /// and only those; the grafted ones keep the loser's flags.
    #[test]
    fn what_a_graft_lays_over_a_swimming_stretch_is_water() {
        let winner = square(0x100, 0, 0);
        let loser = square(0x100, 0, 10);
        // `after`: the winner's two triangles, a grafted one (4), a piece
        // cut (5) and two laid in the gap (2, 3), a third far away (6).
        let mut after = winner.clone();
        after
            .vertices
            .extend([[1000, 0, 0], [1100, 0, 0], [1100, 100, 0]]);
        after
            .triangles
            .extend([[0, 1, 2], [0, 2, 3], [4, 5, 6], [0, 2, 3], [4, 5, 6]]);
        after.edges = vec![[const { mallet_core::facts::navmeshes::Beyond::Nothing }; 3]; 7];
        let graft = mallet_analysis::paths_graft::Graft {
            after: after.clone(),
            neighbours: Vec::new(),
            grafted: vec![(0, 4)],
            cut: vec![(5, 0)],
            filled: vec![2, 3, 6],
            doors: Vec::new(),
            counts: mallet_analysis::paths_graft::GraftCounts::default(),
            joints: mallet_analysis::navmesh_repair::Joints::default(),
        };
        // The loser's square swims; the winner's does not.
        let wet = filled_water(
            &winner,
            &[0, 0],
            &loser,
            &[WATER_FLAG, WATER_FLAG],
            &after,
            &graft,
        );
        assert_eq!(
            wet,
            BTreeSet::from([2, 3]),
            "over the loser's water, not far away"
        );
        let dry = filled_water(&winner, &[0, 0], &loser, &[0, 0], &after, &graft);
        assert!(dry.is_empty());
        // The winner's own flags count as well.
        let wet_winner = filled_water(&winner, &[WATER_FLAG, 0], &loser, &[0, 0], &after, &graft);
        assert!(wet_winner.is_subset(&BTreeSet::from([2, 3])));
        assert!(!wet_winner.is_empty());
    }
}
