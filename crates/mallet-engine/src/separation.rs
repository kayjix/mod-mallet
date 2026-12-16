//! Proposals for setting groups of objects that stand inside each other
//! apart. Reads the objects, their models and the land around the
//! collision (the same reads as the views and the paths of moved objects),
//! lets `mallet-analysis` search, and asks the paths of the best variants.
//! Only reads; accepting a variant is the window's ordinary move.

use std::collections::BTreeMap;

use mallet_analysis::separation::{self, Ground, LandCell, Scene, SceneObject};
use mallet_core::ObjectRef;
use mallet_core::facts::models::ModelMesh;
use mallet_core::moves::ObjectMove;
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
    let mut found = {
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
        };
        separation::propose(&scene, [first.as_slice(), second.as_slice()])
    };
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
