//! Proposals for setting groups of objects that stand inside each other
//! apart. Reads the objects, their models and the land around the
//! collision (the same reads as the views and the paths of moved objects),
//! lets `mallet-analysis` search, and asks the paths of the best variants.
//! Only reads; accepting a variant is the window's ordinary move.

use std::collections::BTreeMap;

use mallet_analysis::reachability;
use mallet_analysis::separation::{self, Carryable, Ground, LandCell, Scene, SceneObject};
use mallet_core::ObjectRef;
use mallet_core::action_places::{SpotAsked, SpotReach, SpotState, SpotsReach};
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::NavmeshShape;
use mallet_core::moves::ObjectMove;
use mallet_core::path_build::PathBuild;
use mallet_core::separation::{
    NoProposal, PlacesTried, SeparationProposals, SeparationVariant, VariantNote,
};

use crate::ScanOptions;
use crate::area::{library, reader};
use crate::walkways::{ObjectShape, meshes_of_models, models_of};

/// How far around the collision objects are read, in game units: far
/// enough for the group to move several lengths and for what stands
/// around it to be known.
const RADIUS: f32 = 3072.0;

/// A part of the models' paths that is no solid object.
fn is_solid_model(model: &str) -> bool {
    let model = model.to_ascii_lowercase().replace('/', "\\");
    let file = model.rsplit('\\').next().unwrap_or_default();
    !(model.is_empty()
        || model.starts_with("meshes\\markers\\")
        || model.contains("effects\\")
        || model.contains("plants\\")
        || model.contains("water\\")
        || file.contains("marker"))
}

/// What setting one of the two sides of a collision down elsewhere would
/// look like: `sides` are the parts of the collision on each side (the
/// parts of a spot, or of a passage, with what the magic wand takes), in
/// the worldspace `place` near `centre`. `with_paths` also asks, for each
/// variant, what the move does to the paths characters walk on
/// (ADR 0096). `None` if the setup cannot be read.
pub fn separation_proposals(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    sides: &[Vec<ObjectRef>],
    with_paths: bool,
) -> Option<SeparationProposals> {
    let started = std::time::Instant::now();
    let empty = || SeparationProposals {
        place: place.to_owned(),
        groups: Vec::new(),
        moving: None,
        none: None,
        variants: Vec::new(),
        tried: PlacesTried::default(),
    };
    let Some(centre) = centre else {
        return Some(SeparationProposals {
            none: Some(NoProposal::Interior),
            ..empty()
        });
    };
    let (Some(first), Some(second)) = (sides.first(), sides.get(1)) else {
        return Some(SeparationProposals {
            none: Some(NoProposal::NothingFound),
            ..empty()
        });
    };
    let mut found = read_scene(options, place, centre, |scene, _| {
        separation::propose(scene, [first.as_slice(), second.as_slice()])
    })?;
    tracing::info!(
        place,
        variants = found.variants.len(),
        moving = ?found.moving,
        elapsed_ms = started.elapsed().as_millis(),
        "looked for a place to set a group apart"
    );
    if with_paths {
        for variant in &mut found.variants {
            ask_paths(options, place, centre, variant);
        }
        found
            .variants
            .sort_by_key(|variant| std::cmp::Reverse(variant.score));
    }
    Some(found)
}

/// One placed object as the search sees it; `None` where nothing is known
/// of its shape.
fn scene_object<'a>(
    object: &mallet_game_bethesda::area::AreaObject,
    shape: &ObjectShape,
    kind: Option<mallet_core::facts::objects::BaseKind>,
    mesh: Option<&'a ModelMesh>,
) -> Option<SceneObject<'a>> {
    let model = shape.model.as_deref().unwrap_or_default();
    if !is_solid_model(model) {
        return None;
    }
    let (min, max) = mesh.and_then(boxes).or_else(|| {
        shape
            .bounds
            .map(|bounds| (bounds.min.map(f64::from), bounds.max.map(f64::from)))
    })?;
    let owner = if object.game.is_some() {
        object.plugin.to_lowercase()
    } else {
        object.id.plugin.to_lowercase()
    };
    Some(SceneObject {
        id: ObjectRef {
            plugin: object.id.plugin.clone(),
            local_id: object.id.local_id,
        },
        owner,
        position: object.position.map(f64::from),
        rotation: object.rotation.map(f64::from),
        scale: f64::from(object.scale),
        min,
        max,
        mesh,
        kind,
        natural: mallet_game_bethesda::objects::model_is_natural(model),
        anchored: object.anchored,
    })
}

/// The box around a model's points, drawn and collision together.
fn boxes(mesh: &ModelMesh) -> Option<([f64; 3], [f64; 3])> {
    let points = mesh.points.iter().chain(
        mesh.collision
            .iter()
            .flat_map(|collision| &collision.points),
    );
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    let mut any = false;
    for point in points {
        any = true;
        for ((point, low), high) in point.iter().zip(&mut low).zip(&mut high) {
            *low = low.min(f64::from(*point));
            *high = high.max(f64::from(*point));
        }
    }
    any.then_some((low, high))
}

/// Adds what the variant's move does to the paths, and a note and a lower
/// score where it cuts them.
fn ask_paths(
    options: &ScanOptions,
    place: &str,
    centre: [f32; 2],
    variant: &mut SeparationVariant,
) {
    let moves: Vec<ObjectMove> = variant
        .moves
        .iter()
        .map(|moved| ObjectMove {
            object: moved.object.clone(),
            cell: None,
            from: moved.from,
            offset: moved.offset,
            turn: moved.turn,
            teleport: None,
            restore: None,
        })
        .collect();
    let paths = crate::carry::moved_walkways(options, place, Some(centre), &moves, &[]);
    if let Some(paths) = &paths
        && (!paths.lost_doors.is_empty() || paths.open > 0)
    {
        variant.notes.push(VariantNote::PathsCut);
        variant.score = variant.score.saturating_sub(15).max(1);
    }
    variant.paths = paths;
}

/// A placed thing that goes with what it stands on, as the search sees it.
fn carryable(
    id: &mallet_core::facts::RecordId,
    position: [f32; 3],
    rotation: [f32; 3],
    links: &[mallet_core::facts::RecordId],
) -> Carryable {
    Carryable {
        id: ObjectRef {
            plugin: id.plugin.clone(),
            local_id: id.local_id,
        },
        position: position.map(f64::from),
        heading: f64::from(rotation[2]),
        links: links
            .iter()
            .map(|link| ObjectRef {
                plugin: link.plugin.clone(),
                local_id: link.local_id,
            })
            .collect(),
    }
}

/// The moves found last for what stands on moved objects, newest last, by
/// setup, place and moves.
static KEPT_CARRIED: std::sync::Mutex<Vec<(String, std::sync::Arc<Vec<ObjectMove>>)>> =
    std::sync::Mutex::new(Vec::new());

/// How many answers of [`carried_moves`] are kept.
const KEPT: usize = 8;

/// How far from the first move of a group another may lie and be asked
/// in the same scene, in game units: what is read around it reaches a cell
/// farther.
const TOGETHER: f64 = 1536.0;

/// Forgets the moves found for what stands on moved objects.
pub(crate) fn forget() {
    if let Ok(mut kept) = KEPT_CARRIED.lock() {
        kept.clear();
    }
}

/// The moves of what stands on the objects `moves` moves in the worldspace
/// `place` and has no move of its own: furniture, markers and characters
/// that a move left behind (it was made before the rule existed, or while
/// a model was not read yet). Each goes as what it stands on goes
/// ([`separation::carried_moves`]). The patch writes them with its moves
/// and the views draw them, so that a place to sit moves with its boat
/// whenever the boat does. Moves in interiors (with a cell) and moves of
/// objects not found there carry nothing. Only reads; empty if the setup
/// cannot be read.
#[must_use]
pub fn carried_moves(options: &ScanOptions, place: &str, moves: &[ObjectMove]) -> Vec<ObjectMove> {
    let mut outside: Vec<&ObjectMove> = moves
        .iter()
        .filter(|each| each.cell.is_none())
        .filter(|each| each.offset != [0, 0, 0] || each.turn % 360 != 0)
        .collect();
    if outside.is_empty() {
        return Vec::new();
    }
    outside.sort_by(|a, b| {
        (a.object.plugin.to_lowercase(), a.object.local_id)
            .cmp(&(b.object.plugin.to_lowercase(), b.object.local_id))
    });
    let key = crate::area::setup_key(options).map(|setup| {
        format!(
            "{setup}|{}|{:?}",
            place.to_lowercase(),
            outside
                .iter()
                .map(|each| (
                    each.object.plugin.to_lowercase(),
                    each.object.local_id,
                    each.from,
                    each.offset,
                    each.turn
                ))
                .collect::<Vec<_>>()
        )
    });
    if let (Some(key), Ok(kept)) = (&key, KEPT_CARRIED.lock())
        && let Some((_, found)) = kept.iter().find(|(known, _)| known == key)
    {
        return found.as_ref().clone();
    }
    let started = std::time::Instant::now();
    let given: Vec<ObjectMove> = outside.iter().map(|each| (*each).clone()).collect();
    let mut found: Vec<ObjectMove> = Vec::new();
    let mut left: Vec<&ObjectMove> = outside;
    let mut scenes = 0usize;
    let mut unread = 0usize;
    while let Some(first) = left.first().copied() {
        let near = |each: &ObjectMove| {
            f64::from(each.from[0] - first.from[0]).hypot(f64::from(each.from[1] - first.from[1]))
                <= TOGETHER
        };
        left.retain(|each| !near(each));
        #[allow(clippy::cast_precision_loss)]
        let centre = [first.from[0] as f32, first.from[1] as f32];
        scenes += 1;
        // Every move is given: a thing with a move of its own stays as it
        // is, wherever that move was made.
        let Some(carried) = read_scene(options, place, centre, |scene, _| {
            separation::carried_moves(scene, &given)
        }) else {
            unread += 1;
            tracing::warn!(
                place,
                "a scene could not be read: what stands on its moved objects is not found"
            );
            continue;
        };
        for each in carried {
            if !found.iter().any(|known| known.object == each.object) {
                found.push(each);
            }
        }
    }
    tracing::info!(
        place,
        moves = given.len(),
        scenes,
        carried = found.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "found what stands on moved objects and has no move of its own"
    );
    // A partial answer is not kept under the key of the whole one: asked
    // again, the scenes are read again.
    keep_if_whole(key, unread, &found);
    found
}

/// Keeps `found` under `key` for the next ask, only if every scene was
/// read: a partial answer is not kept in place of the whole one.
fn keep_if_whole(key: Option<String>, unread: usize, found: &[ObjectMove]) {
    if unread == 0
        && let (Some(key), Ok(mut kept)) = (key, KEPT_CARRIED.lock())
    {
        kept.retain(|(known, _)| *known != key);
        kept.push((key, std::sync::Arc::new(found.to_vec())));
        if kept.len() > KEPT {
            kept.remove(0);
        }
    }
}

/// What `read_scene` hands over besides the scene: each placed object's id
/// and model, and what each of its carryables is.
pub(crate) struct SceneNotes {
    /// Every placed object read, with its model where it has one.
    pub models: Vec<(ObjectRef, Option<String>)>,
    /// The ids of the carryables that are furniture or idle markers.
    pub places: Vec<ObjectRef>,
    /// The ids of the carryables that are placed characters.
    pub characters: Vec<ObjectRef>,
}

/// Reads what stands around `centre` in the worldspace `place` as the
/// search sees it and hands it to `then`. `None` if the setup cannot be
/// read.
fn read_scene<R>(
    options: &ScanOptions,
    place: &str,
    centre: [f32; 2],
    then: impl FnOnce(&Scene<'_>, &SceneNotes) -> R,
) -> Option<R> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let library = library(options)?;
    let placed = reader.objects(place, centre, RADIUS);
    let shapes: Vec<ObjectShape> = models_of(&mut reader, &library, &placed).0;
    let meshes: BTreeMap<String, ModelMesh> = meshes_of_models(&library, &shapes);
    let kinds: Vec<Option<mallet_core::facts::objects::BaseKind>> = placed
        .iter()
        .map(|object| reader.base(&object.base).and_then(|base| base.kind))
        .collect();
    let mut things: Vec<Carryable> = Vec::new();
    let mut spots: Vec<ObjectRef> = Vec::new();
    for object in &placed {
        let is_place = reader.action_base(&object.base).is_some();
        if is_place || reader.is_marker(&object.base) {
            let thing = carryable(&object.id, object.position, object.rotation, &object.links);
            if is_place {
                spots.push(thing.id.clone());
            }
            things.push(thing);
        }
    }
    let mut characters: Vec<ObjectRef> = Vec::new();
    for character in reader.characters(place, centre, RADIUS) {
        let object = character.object;
        let thing = carryable(&object.id, object.position, object.rotation, &object.links);
        characters.push(thing.id.clone());
        things.push(thing);
    }
    let land: Vec<LandCell> = reader
        .land(place, centre, RADIUS)
        .into_iter()
        .map(|cell| LandCell {
            x: cell.x,
            y: cell.y,
            heights: cell.heights,
            water: cell.water,
        })
        .collect();
    let notes = SceneNotes {
        models: placed
            .iter()
            .zip(&shapes)
            .map(|(object, shape)| {
                (
                    ObjectRef {
                        plugin: object.id.plugin.clone(),
                        local_id: object.id.local_id,
                    },
                    shape.model.clone(),
                )
            })
            .collect(),
        places: spots,
        characters,
    };
    let objects: Vec<SceneObject<'_>> = placed
        .iter()
        .zip(&shapes)
        .zip(&kinds)
        .filter_map(|((object, shape), kind)| {
            scene_object(
                object,
                shape,
                *kind,
                shape.model.as_ref().and_then(|m| meshes.get(m)),
            )
        })
        .collect();
    let scene = Scene {
        place: place.to_owned(),
        objects,
        ground: Ground::new(land),
        carryables: things,
    };
    Some(then(&scene, &notes))
}

/// The paths of `made` as the patch would leave them: the meshes the
/// game uses, those the build changes replaced by their new version, and
/// the meshes it makes new.
pub(crate) fn shapes_after(made: &crate::path_build::Made) -> Vec<NavmeshShape> {
    let mut changed: BTreeMap<usize, &NavmeshShape> = made
        .built
        .repair
        .navmeshes
        .iter()
        .map(|mesh| (mesh.navmesh, &mesh.after))
        .collect();
    let mut after: Vec<NavmeshShape> = made
        .near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, shape)| changed.remove(&index).unwrap_or(shape).clone())
        .collect();
    after.extend(made.built.created.iter().map(|mesh| mesh.shape.clone()));
    after
}

/// Whether characters reach `spots`, places where they do something that
/// went along with a moved group, on the paths the region of `build` lays
/// anew (a build with a relay, as the window asks for it after a move)
/// and not on the paths the game has: the answer of
/// [`crate::spots_reach`] over the paths the build makes. `place` names
/// the worldspace in the answer. `None` if the build has no relay or the
/// setup cannot be read. Nothing is written.
#[must_use]
pub fn spots_reach_relaid(
    options: &ScanOptions,
    place: &str,
    build: &PathBuild,
    spots: &[SpotAsked],
) -> Option<SpotsReach> {
    let relay = build.relay.as_ref()?;
    // The check of the same build just before has laid it already.
    let made = match crate::path_build::last_relay(options, build) {
        Some(made) => made,
        None => std::sync::Arc::new(
            crate::path_relay::made(options, build, &relay.hidden, &relay.moves).ok()?,
        ),
    };
    let after = shapes_after(&made);
    let points: Vec<[f64; 3]> = spots.iter().map(|spot| spot.at.map(f64::from)).collect();
    let known = !after.is_empty();
    let found = reachability::reach_spots(&after, &made.destinations, &points);
    let spots = spots
        .iter()
        .zip(found)
        .map(|(spot, found)| SpotReach {
            object: spot.object.clone(),
            at: spot.at,
            state: if known {
                match found.state {
                    reachability::SpotState::Reached => SpotState::Reached,
                    reachability::SpotState::CutOff => SpotState::CutOff,
                    reachability::SpotState::OffPaths => SpotState::OffPaths,
                }
            } else {
                SpotState::Unknown
            },
            metres_off: found.off.map(crate::reach::metres),
            ground: found
                .ground
                .map(|point| point.map(mallet_core::grid::whole)),
        })
        .collect();
    Some(SpotsReach {
        place: place.to_owned(),
        spots,
        builds_failed: 0,
    })
}

/// Whether a model is a ship or a boat, by its name.
fn is_ship_model(model: &str) -> bool {
    let lower = model.to_ascii_lowercase();
    ["ship", "boat", "galleon", "vessel"]
        .iter()
        .any(|word| lower.contains(word))
}

/// The parts of the ships and boats around `centre` in the worldspace
/// `place` with where each stands: the group a probe of the harbour moves
/// (`tests/relay_probe.rs`). `None` if the setup cannot be read.
#[must_use]
pub fn ship_parts(
    options: &ScanOptions,
    place: &str,
    centre: [f32; 2],
) -> Option<Vec<(ObjectRef, [i32; 3])>> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let library = library(options)?;
    let placed = reader.objects(place, centre, RADIUS);
    let shapes: Vec<ObjectShape> = models_of(&mut reader, &library, &placed).0;
    Some(
        placed
            .iter()
            .zip(&shapes)
            .filter(|(_, shape)| shape.model.as_deref().is_some_and(is_ship_model))
            .map(|(object, _)| {
                (
                    ObjectRef {
                        plugin: object.id.plugin.clone(),
                        local_id: object.id.local_id,
                    },
                    object.position.map(|value| {
                        #[allow(clippy::cast_possible_truncation)]
                        let whole = value.round() as i32;
                        whole
                    }),
                )
            })
            .collect(),
    )
}

/// What the harbour rule would carry along with each model of the ships
/// and boats around `centre`: one line per model, read-only, for the
/// reference places (`cargo xtask reference-places`). Every ship counts as
/// a group of its own. The first line counts what could be carried at all.
#[must_use]
pub fn carried_by_boats(
    options: &ScanOptions,
    place: &str,
    centre: [f32; 2],
) -> Option<Vec<String>> {
    read_scene(options, place, centre, |scene, notes| {
        let model_of: std::collections::HashMap<(String, u32), &str> = notes
            .models
            .iter()
            .filter_map(|(id, model)| {
                Some(((id.plugin.to_lowercase(), id.local_id), model.as_deref()?))
            })
            .collect();
        let key = |id: &ObjectRef| (id.plugin.to_lowercase(), id.local_id);
        let is_place: std::collections::HashSet<(String, u32)> =
            notes.places.iter().map(key).collect();
        let is_character: std::collections::HashSet<(String, u32)> =
            notes.characters.iter().map(key).collect();
        let mut lines = vec![format!(
            "things that can go along: {} ({} places for characters, {} characters, {} markers)",
            scene.carryables.len(),
            notes.places.len(),
            notes.characters.len(),
            scene.carryables.len() - notes.places.len() - notes.characters.len(),
        )];
        // model -> (ships, places, characters, markers, ships that carry nothing)
        let mut by_model: BTreeMap<String, [usize; 5]> = BTreeMap::new();
        for object in &scene.objects {
            let Some(model) = model_of.get(&key(&object.id)) else {
                continue;
            };
            if !is_ship_model(model) {
                continue;
            }
            let carried = separation::carried_along(scene, std::slice::from_ref(&object.id));
            let row = by_model.entry((*model).to_owned()).or_default();
            row[0] += 1;
            for each in &carried {
                if is_place.contains(&key(each)) {
                    row[1] += 1;
                } else if is_character.contains(&key(each)) {
                    row[2] += 1;
                } else {
                    row[3] += 1;
                }
            }
            if carried.is_empty() {
                row[4] += 1;
            }
        }
        // All of them as one group: a boat is many parts.
        let together: Vec<ObjectRef> = scene
            .objects
            .iter()
            .filter(|object| {
                model_of
                    .get(&key(&object.id))
                    .is_some_and(|model| is_ship_model(model))
            })
            .map(|object| object.id.clone())
            .collect();
        let carried = separation::carried_along(scene, &together);
        let count = |wanted: &std::collections::HashSet<(String, u32)>| {
            carried
                .iter()
                .filter(|each| wanted.contains(&key(each)))
                .count()
        };
        lines.insert(
            1,
            format!(
                "all {} ship parts as one group: {} places, {} characters, {} markers",
                together.len(),
                count(&is_place),
                count(&is_character),
                carried.len() - count(&is_place) - count(&is_character),
            ),
        );
        for (model, [ships, spots, people, markers, bare]) in by_model {
            lines.push(format!(
                "{model}: {ships} placed, carrying {spots} places, {people} characters, {markers} markers ({bare} carry nothing)"
            ));
        }
        lines
    })
}

#[cfg(test)]
mod keep_tests {
    use super::*;

    fn kept_under(key: &str) -> Option<Vec<ObjectMove>> {
        let kept = KEPT_CARRIED.lock().ok()?;
        kept.iter()
            .find(|(known, _)| known == key)
            .map(|(_, found)| found.as_ref().clone())
    }

    fn moved(local_id: u32) -> ObjectMove {
        ObjectMove {
            object: ObjectRef {
                plugin: "synthetic.esp".to_owned(),
                local_id,
            },
            cell: None,
            from: [0, 0, 0],
            offset: [10, 0, 0],
            turn: 0,
            teleport: None,
            restore: None,
        }
    }

    #[test]
    fn a_partial_answer_is_not_kept_but_a_whole_one_is() {
        let found = [moved(1), moved(2)];
        keep_if_whole(Some("test-partial".to_owned()), 1, &found);
        assert_eq!(kept_under("test-partial"), None);
        keep_if_whole(Some("test-whole".to_owned()), 0, &found);
        assert_eq!(kept_under("test-whole"), Some(found.to_vec()));
        // A whole answer replaces an older one under the same key.
        keep_if_whole(Some("test-whole".to_owned()), 0, &found[..1]);
        assert_eq!(kept_under("test-whole"), Some(found[..1].to_vec()));
        // No key, nothing kept.
        keep_if_whole(None, 0, &found);
    }
}
