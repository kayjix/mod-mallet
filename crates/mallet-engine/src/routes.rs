//! The ways characters walk between the places that matter around a
//! point, for the paths mode of the 3D views (ADR 0106). Only reads.
//!
//! The navigation meshes come from the reads the paths mode keeps (ADR
//! 0071). The places of an area and the chains of linked markers are kept
//! too, by set of cells, and the ways found by the choices they were found
//! for, so that a camera that comes back, or a choice taken back, costs
//! nothing.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use mallet_analysis::reachability;
use mallet_analysis::routes::{self, Change, Join, Line, Role, Stop, Way};
use mallet_analysis::walkways::{self, Hidden};
use mallet_core::ObjectRef;
use mallet_core::action_places::ActionKind;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden};
use mallet_core::facts::objects::Place;
use mallet_core::grid::whole;
use mallet_core::moves::ObjectMove;
use mallet_core::path_build::PathBuild;
use mallet_core::reach::DestinationKind;
use mallet_core::routes::{AreaRoute, AreaRoutes, RouteKind, RouteState, RouteStop, StopKind};
use mallet_game_bethesda::area::{AreaObject, AreaReader};

use crate::ScanOptions;
use crate::area::{reader, setup_key};
use crate::area_paths::{AreaCells, AreaRead, HiddenFound, hidden_among, read_area};

/// The most places joined; past it, those farthest from the point are
/// left out.
const MOST_STOPS: usize = 400;

/// How many sets of places, and how many sets of ways, are kept.
const KEPT: usize = 8;

/// Game units per metre, about.
const UNITS_PER_METRE: f64 = 70.0;

/// The places of an area, kept by set of cells.
struct AreaStops {
    /// Every object around, to find the hidden ones among.
    objects: Vec<AreaObject>,
    /// The places, for the window.
    shown: Vec<RouteStop>,
    /// The same places, for the analysis.
    stops: Vec<Stop>,
    /// Pairs of places linked one after the other.
    chains: Vec<(usize, usize)>,
    /// How many places were left out.
    left_out: u32,
}

/// The places of the areas read last, newest last.
static KEPT_STOPS: Mutex<Vec<(String, Arc<AreaStops>)>> = Mutex::new(Vec::new());

/// The ways found last, newest last, by area and choices.
static KEPT_ROUTES: Mutex<Vec<(String, Arc<AreaRoutes>)>> = Mutex::new(Vec::new());

/// Forgets the places and ways found.
pub(crate) fn forget() {
    if let Ok(mut kept) = KEPT_STOPS.lock() {
        kept.clear();
    }
    if let Ok(mut kept) = KEPT_ROUTES.lock() {
        kept.clear();
    }
}

/// The ways between the places that matter in the worldspace `place`
/// within `radius` game units of `centre` (at most two and a half cells),
/// or, without a centre, in the interior cell `place` (by its editor ID):
/// between doors, from doors to beds, seats and work, and along chains of
/// linked markers. With `hidden`, the objects the choices hide, each way
/// is found again with the paths over them cut out, or repaired where
/// `repaired` names the mesh (`plugin:number`, ADR 0058). With `moves`,
/// the objects the choices move, the places stand where their move puts
/// them, those that stand on a moved object and have no move of their own
/// included ([`crate::carried_moves`]), and each way is found again to
/// where they stand, over the paths the patch leaves there: carried along
/// with the moves (ADR 0096) or, where one of `builds` lays the region
/// anew, laid anew. `None` if the setup cannot be read.
#[allow(clippy::too_many_lines)]
pub fn area_routes(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    radius: f32,
    (hidden, repaired): (&[ObjectRef], &[String]),
    (moves, builds): (&[ObjectMove], &[PathBuild]),
) -> Option<AreaRoutes> {
    let started = std::time::Instant::now();
    let setup = setup_key(options)?;
    // What stands on a moved object goes with it, before the reader is
    // locked: finding it takes the same lock.
    let moves = with_carried(options, place, centre.is_some(), moves);
    let moves = moves.as_slice();
    let reader_kept = reader(options)?;
    let mut reader = reader_kept.lock().ok()?;
    let AreaCells {
        read,
        interior,
        cells,
        radius,
    } = read_area(options, &mut reader, place, centre, radius)?;

    let area_key = format!(
        "{setup}|{}|{cells:?}|{interior:?}|{centre:?}|{radius}",
        place.to_lowercase()
    );
    let mut hidden_keys: Vec<String> = hidden
        .iter()
        .map(|object| format!("{}:{}", object.plugin.to_lowercase(), object.local_id))
        .collect();
    hidden_keys.sort();
    let mut repaired_keys: Vec<String> = repaired.iter().map(|id| id.to_lowercase()).collect();
    repaired_keys.sort();
    let moved_keys: Vec<String> = {
        let mut keys: Vec<String> = moves
            .iter()
            .map(|each| {
                format!(
                    "{}:{}:{:?}:{}",
                    each.object.plugin.to_lowercase(),
                    each.object.local_id,
                    each.offset,
                    each.turn
                )
            })
            .chain(builds.iter().map(|build| {
                format!(
                    "{}:{:?}",
                    build.key(),
                    build.relay.as_ref().and_then(|relay| relay.within)
                )
            }))
            .collect();
        keys.sort();
        keys
    };
    let key = format!("{area_key}|{hidden_keys:?}|{repaired_keys:?}|{moved_keys:?}");
    if let Some(found) = kept(&KEPT_ROUTES, &key) {
        tracing::info!(
            place,
            routes = found.routes.len(),
            elapsed_ms = started.elapsed().as_millis(),
            "found the ways between places again"
        );
        return Some((*found).clone());
    }

    let area = if let Some(area) = kept(&KEPT_STOPS, &area_key) {
        area
    } else {
        let objects = match centre {
            Some(centre) => reader.objects(place, centre, radius),
            None => reader.interior(place),
        };
        let area = Arc::new(stops_of(
            options,
            &mut reader,
            &read,
            objects,
            (centre, radius),
            interior.as_ref(),
        ));
        keep(&KEPT_STOPS, area_key, &area);
        area
    };
    let read_at = started.elapsed().as_millis();

    let after = if hidden.is_empty() {
        None
    } else {
        let found = hidden_among(
            options,
            &mut reader,
            &area.objects,
            interior.as_ref(),
            hidden,
        );
        after_choices(&read.near, &found, &repaired_keys)
    };
    drop(reader);

    // Where the choices move places: the stops where they then stand, and
    // the paths the patch leaves around them.
    let offsets: HashMap<(String, u32), [i32; 3]> = moves
        .iter()
        .map(|each| {
            (
                (each.object.plugin.to_lowercase(), each.object.local_id),
                each.offset,
            )
        })
        .collect();
    let offset_of = |object: &ObjectRef| {
        offsets
            .get(&(object.plugin.to_lowercase(), object.local_id))
            .copied()
    };
    let mut shown = area.shown.clone();
    let mut now = area.stops.clone();
    let mut any_moved = false;
    for (stop, at) in shown.iter_mut().zip(now.iter_mut()) {
        if let Some(offset) = offset_of(&stop.object) {
            any_moved = true;
            for axis in 0..3 {
                if let (Some(place), Some(shown), Some(by)) = (
                    at.at.get_mut(axis),
                    stop.position.get_mut(axis),
                    offset.get(axis),
                ) {
                    *place += f64::from(*by);
                    *shown = shown.saturating_add(*by);
                }
            }
        }
    }
    let (after, builds_failed) = if moves.is_empty() {
        (after, 0)
    } else {
        after_moves(
            options,
            (place, centre),
            &read.near,
            after,
            hidden,
            (moves, builds),
        )
    };
    let found = routes::ways_moved(
        &read.near.navmeshes,
        after.as_deref(),
        &read.destinations,
        (&area.stops, any_moved.then_some(now.as_slice())),
        &area.chains,
    );
    let routes: Vec<AreaRoute> = found.iter().filter_map(route_of).collect();
    let answer = AreaRoutes {
        place: place.to_owned(),
        stops: shown,
        routes,
        left_out: area.left_out,
        changed: after.is_some() || any_moved,
        builds_failed: u32::try_from(builds_failed).unwrap_or(u32::MAX),
    };
    let count = |state: RouteState| {
        answer
            .routes
            .iter()
            .filter(|route| route.state == state)
            .count()
    };
    tracing::info!(
        place,
        cells = cells.len(),
        stops = answer.stops.len(),
        chains = area.chains.len(),
        routes = answer.routes.len(),
        longer = count(RouteState::Longer),
        broken = count(RouteState::Broken),
        new = count(RouteState::New),
        read_ms = read_at,
        elapsed_ms = started.elapsed().as_millis(),
        "found the ways between places"
    );
    keep(&KEPT_ROUTES, key, &Arc::new(answer.clone()));
    Some(answer)
}

/// The moves with those of what stands on the moved objects outside and has
/// no move of its own.
pub(crate) fn with_carried(
    options: &ScanOptions,
    place: &str,
    outside: bool,
    moves: &[ObjectMove],
) -> Vec<ObjectMove> {
    let mut all = moves.to_vec();
    if outside && !moves.is_empty() {
        all.extend(crate::separation::carried_moves(options, place, moves));
    }
    all
}

/// The paths as the patch leaves them around `moves`: `after` (what hiding
/// does) or else the versions the game uses, with the meshes the moves
/// change as carried along (ADR 0096) and, on top, the meshes each region
/// of `builds` lays anew in the place. `after` again where the moves change
/// no mesh.
pub(crate) fn after_moves(
    options: &ScanOptions,
    (place, centre): (&str, Option<[f32; 2]>),
    near: &NearHidden,
    after: Option<Vec<NavmeshShape>>,
    hidden: &[ObjectRef],
    (moves, builds): (&[ObjectMove], &[PathBuild]),
) -> (Option<Vec<NavmeshShape>>, usize) {
    let mut changed: Vec<NavmeshShape> =
        crate::carry::shapes_after_moves(options, place, centre, moves, hidden).unwrap_or_default();
    let mut new: Vec<NavmeshShape> = Vec::new();
    let mut failed = 0;
    for build in builds.iter().filter(|build| build.relay.is_some()) {
        let here = match &build.location {
            mallet_core::paths_between::PathLocation::Exterior { world, .. } => {
                centre.is_some() && world.eq_ignore_ascii_case(place)
            }
            mallet_core::paths_between::PathLocation::Interior { cell } => {
                centre.is_none() && cell.eq_ignore_ascii_case(place)
            }
        };
        if !here {
            continue;
        }
        let made = match crate::path_relay::made(options, build, hidden, moves) {
            Ok(made) => made,
            Err(reason) => {
                tracing::warn!(
                    location = ?build.location,
                    ?reason,
                    "a region of paths to build could not be worked out: left out of the ways"
                );
                failed += 1;
                continue;
            }
        };
        for mesh in &made.built.repair.navmeshes {
            changed.retain(|shape| shape.id != mesh.after.id);
            changed.push(mesh.after.clone());
        }
        new.extend(made.built.created.iter().map(|mesh| mesh.shape.clone()));
    }
    if changed.is_empty() && new.is_empty() {
        return (after, failed);
    }
    let mut out: Vec<NavmeshShape> = after.unwrap_or_else(|| {
        near.navmeshes
            .iter()
            .filter(|shape| shape.used)
            .cloned()
            .collect()
    });
    for shape in &mut out {
        if let Some(found) = changed.iter().find(|found| found.id == shape.id) {
            shape.clone_from(found);
            shape.used = true;
        }
    }
    out.extend(new.into_iter().map(|mut shape| {
        shape.used = true;
        shape
    }));
    (Some(out), failed)
}

/// A way as the window draws it.
fn route_of(way: &Way) -> Option<AreaRoute> {
    let line_of = |line: &Line| -> Vec<Vec<[i32; 3]>> {
        line.pieces
            .iter()
            .map(|piece| piece.iter().map(|point| point.map(whole)).collect())
            .collect()
    };
    let main = way.before.as_ref().or(way.after.as_ref())?;
    Some(AreaRoute {
        kind: match way.join {
            Join::Between => RouteKind::Between,
            Join::ToPlace => RouteKind::ToPlace,
            Join::Chain => RouteKind::Patrol,
        },
        from: u32::try_from(way.from).ok()?,
        to: u32::try_from(way.to).ok()?,
        state: match way.change {
            Change::Same => RouteState::Same,
            Change::Longer => RouteState::Longer,
            Change::Broken => RouteState::Broken,
            Change::New => RouteState::New,
        },
        metres: metres(main.drawn_length()),
        after_metres: way
            .after
            .as_ref()
            .filter(|_| way.before.is_some())
            .map(|line| metres(line.drawn_length())),
        lines: way.before.as_ref().map_or_else(Vec::new, line_of),
        after: way.after.as_ref().map(line_of),
    })
}

/// The places among the destinations of `read` and `objects` in view, and
/// the chains of linked markers between them.
fn stops_of(
    options: &ScanOptions,
    reader: &mut AreaReader,
    read: &AreaRead,
    objects: Vec<AreaObject>,
    (centre, radius): (Option<[f32; 2]>, f32),
    interior: Option<&RecordId>,
) -> AreaStops {
    let in_view = |position: [f32; 3]| {
        centre.is_none_or(|[x, y]| {
            (position[0] - x).abs() <= radius && (position[1] - y).abs() <= radius
        })
    };
    let by_id: HashMap<&RecordId, &AreaObject> =
        objects.iter().map(|object| (&object.id, object)).collect();

    // The places characters walk to, the nearest to the point first.
    let mut found: Vec<(f32, RouteStop, Stop)> = Vec::new();
    let mut told: HashSet<(StopKind, [i32; 3])> = HashSet::new();
    for destination in &read.destinations {
        #[allow(clippy::cast_precision_loss)]
        let at = destination.position.map(|value| value as f32);
        if !in_view(at) {
            continue;
        }
        let kind = match destination.kind {
            // A door that leads nowhere else, such as a gate in a fence, is
            // walked through on the way, not to.
            DestinationKind::Door if destination.leads_to.is_none() => continue,
            DestinationKind::Door => StopKind::Door,
            DestinationKind::MapMarker => StopKind::MapMarker,
            DestinationKind::Furniture | DestinationKind::IdleMarker => by_id
                .get(&destination.id)
                .and_then(|object| reader.action_base(&object.base))
                .map_or(StopKind::Other, |base| stop_kind(base.kind)),
            DestinationKind::Used => continue,
        };
        // Places to stand and the like are many and say little; they
        // count only where a chain leads through them.
        if kind == StopKind::Other {
            continue;
        }
        // Two mods may place the same thing at the same spot.
        if !told.insert((kind, destination.position)) {
            continue;
        }
        let role = match kind {
            StopKind::Door | StopKind::MapMarker => Role::Hub,
            _ => Role::Place,
        };
        found.push((
            away(centre, at),
            RouteStop {
                object: ObjectRef {
                    plugin: destination.id.plugin.clone(),
                    local_id: destination.id.local_id,
                },
                kind,
                name: destination.name.clone(),
                position: destination.position,
            },
            Stop {
                place: destination.place.clone(),
                at: destination.position.map(f64::from),
                role,
            },
        ));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let left_out = u32::try_from(found.len().saturating_sub(MOST_STOPS)).unwrap_or(u32::MAX);
    found.truncate(MOST_STOPS);
    let (mut shown, mut stops): (Vec<RouteStop>, Vec<Stop>) = found
        .into_iter()
        .map(|(_, shown, stop)| (shown, stop))
        .unzip();
    let seen: Vec<&AreaObject> = objects
        .iter()
        .filter(|object| in_view(object.position))
        .collect();
    let chains = chains_of(options, reader, &seen, interior, (&mut shown, &mut stops));
    AreaStops {
        objects,
        shown,
        stops,
        chains,
        left_out,
    }
}

/// The chains among the objects `in_view`: places and markers that name
/// another one as where to go next. Markers not among `stops` yet are
/// added to them.
fn chains_of(
    options: &ScanOptions,
    reader: &mut AreaReader,
    in_view: &[&AreaObject],
    interior: Option<&RecordId>,
    (shown, stops): (&mut Vec<RouteStop>, &mut Vec<Stop>),
) -> Vec<(usize, usize)> {
    let mut index_of: HashMap<RecordId, usize> = shown
        .iter()
        .enumerate()
        .map(|(index, stop)| {
            (
                RecordId::new(&stop.object.plugin, stop.object.local_id),
                index,
            )
        })
        .collect();
    let walkable: Vec<&AreaObject> = in_view
        .iter()
        .copied()
        .filter(|object| index_of.contains_key(&lower(&object.id)) || is_marker(reader, object))
        .collect();
    let ids: Vec<RecordId> = walkable.iter().map(|object| lower(&object.id)).collect();
    let linked = crate::anchors::reader(options)
        .and_then(|anchors| anchors.lock().ok().map(|mut anchors| anchors.linked(&ids)))
        .unwrap_or_default();
    let walkable_by_id: HashMap<RecordId, &AreaObject> = walkable
        .iter()
        .map(|object| (lower(&object.id), *object))
        .collect();
    let mut chains: Vec<(usize, usize)> = Vec::new();
    let mut paired: BTreeSet<(usize, usize)> = BTreeSet::new();
    let place_of = |object: &AreaObject| -> Option<Place> {
        match (&object.world, interior) {
            (Some(world), _) => Some(Place::Exterior {
                worldspace: world.clone(),
            }),
            (None, Some(cell)) => Some(Place::Interior { cell: cell.clone() }),
            (None, None) => None,
        }
    };
    for (id, targets) in ids.iter().zip(&linked) {
        for target in targets {
            if chains.len() >= routes::MOST_CHAINS {
                break;
            }
            let Some(other) = walkable_by_id.get(target) else {
                continue;
            };
            let mut index = |id: &RecordId, object: &AreaObject| -> Option<usize> {
                if let Some(known) = index_of.get(id) {
                    return Some(*known);
                }
                let place = place_of(object)?;
                let name = reader.base(&object.base).and_then(|base| base.name.clone());
                shown.push(RouteStop {
                    object: ObjectRef {
                        plugin: object.id.plugin.clone(),
                        local_id: object.id.local_id,
                    },
                    kind: StopKind::Marker,
                    name,
                    position: object.position.map(whole),
                });
                stops.push(Stop {
                    place,
                    at: object.position.map(f64::from),
                    role: Role::Marker,
                });
                let index = shown.len() - 1;
                index_of.insert(id.clone(), index);
                Some(index)
            };
            let Some(this) = walkable_by_id.get(id) else {
                continue;
            };
            let (Some(from), Some(to)) = (index(id, this), index(target, other)) else {
                continue;
            };
            if from != to && paired.insert((from.min(to), from.max(to))) {
                chains.push((from, to));
            }
        }
    }
    chains
}

/// An identity with its plugin in lower case, as the anchors spell it.
fn lower(id: &RecordId) -> RecordId {
    RecordId::new(&id.plugin, id.local_id)
}

/// Whether an object is a marker characters may be sent to: one whose
/// model is a marker's, which the game does not draw.
fn is_marker(reader: &mut AreaReader, object: &AreaObject) -> bool {
    reader.base(&object.base).is_some_and(|base| {
        let model = base.model.to_lowercase();
        model.contains("marker") && !model.contains("door")
    })
}

/// What a place where characters do something is to the ways.
fn stop_kind(kind: ActionKind) -> StopKind {
    match kind {
        ActionKind::Sleep => StopKind::Sleep,
        ActionKind::Sit | ActionKind::Lean => StopKind::Sit,
        ActionKind::ChopWood
        | ActionKind::Mine
        | ActionKind::Smith
        | ActionKind::Craft
        | ActionKind::Cook
        | ActionKind::Work => StopKind::Work,
        ActionKind::Pray | ActionKind::Stand | ActionKind::Other => StopKind::Other,
    }
}

/// The paths as the choices leave them: the versions the game uses of the
/// meshes in `near`, with the triangles over `hidden` cut out, or repaired
/// in the meshes `repaired` names; `None` if nothing changes.
fn after_choices(
    near: &NearHidden,
    (placed, meshes): &HiddenFound,
    repaired: &[String],
) -> Option<Vec<NavmeshShape>> {
    let hidden: Vec<Hidden<'_>> = placed
        .iter()
        .map(|(object, shape)| shape.hidden(object, meshes))
        .collect();
    let hidden = hidden.as_slice();
    let carried = walkways::carried(hidden, near);
    let is_repaired = |navmesh: usize| {
        near.navmeshes.get(navmesh).is_some_and(|shape| {
            let id = shape.id.to_string().to_lowercase();
            repaired.contains(&id)
        })
    };
    let (repair, cut): (Vec<_>, Vec<_>) = carried
        .into_iter()
        .filter(|carried| {
            near.navmeshes
                .get(carried.navmesh)
                .is_some_and(|shape| shape.used)
        })
        .partition(|carried| is_repaired(carried.navmesh));
    if repair.is_empty() && cut.is_empty() {
        return None;
    }
    let mut after = reachability::cut(&near.navmeshes, &cut);
    if !repair.is_empty() {
        let repaired_shapes = crate::walkways::repaired_shapes(near, hidden, &repair);
        let ids: HashSet<&RecordId> = repair
            .iter()
            .filter_map(|carried| near.navmeshes.get(carried.navmesh))
            .map(|shape| &shape.id)
            .collect();
        for shape in &mut after {
            if ids.contains(&shape.id)
                && let Some(new) = repaired_shapes.iter().find(|new| new.id == shape.id)
            {
                shape.clone_from(new);
            }
        }
    }
    Some(after)
}

/// How far a point lies from `centre`, seen from above; nothing inside.
fn away(centre: Option<[f32; 2]>, at: [f32; 3]) -> f32 {
    centre.map_or(0.0, |[x, y]| (at[0] - x).hypot(at[1] - y))
}

/// A length in game units, in whole metres.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn metres(length: f64) -> u32 {
    // Clamped before converting.
    (length / UNITS_PER_METRE)
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32
}

/// What `kept` holds under `key`, if anything.
fn kept<T>(kept: &Mutex<Vec<(String, Arc<T>)>>, key: &str) -> Option<Arc<T>> {
    kept.lock().ok().and_then(|kept| {
        kept.iter()
            .find(|(known, _)| known == key)
            .map(|(_, value)| Arc::clone(value))
    })
}

/// Keeps `value` under `key` in `kept`, the oldest going past [`KEPT`].
fn keep<T>(kept: &Mutex<Vec<(String, Arc<T>)>>, key: String, value: &Arc<T>) {
    if let Ok(mut kept) = kept.lock() {
        kept.retain(|(known, _)| *known != key);
        kept.push((key, Arc::clone(value)));
        let over = kept.len().saturating_sub(KEPT);
        kept.drain(..over);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_sorted_into_what_characters_do() {
        assert_eq!(stop_kind(ActionKind::Lean), StopKind::Sit);
        assert_eq!(stop_kind(ActionKind::ChopWood), StopKind::Work);
        assert_eq!(stop_kind(ActionKind::Sleep), StopKind::Sleep);
        assert_eq!(stop_kind(ActionKind::Stand), StopKind::Other);
    }

    #[test]
    fn lengths_are_given_in_metres() {
        assert_eq!(metres(700.0), 10);
        assert_eq!(metres(-5.0), 0);
    }

    #[test]
    fn the_oldest_kept_go_first() {
        let store: Mutex<Vec<(String, Arc<u32>)>> = Mutex::new(Vec::new());
        for number in 0..10u32 {
            keep(&store, number.to_string(), &Arc::new(number));
        }
        assert!(kept(&store, "0").is_none());
        assert_eq!(kept(&store, "9").as_deref(), Some(&9));
        assert_eq!(store.lock().unwrap().len(), KEPT);
    }
}

#[cfg(test)]
mod build_tests {
    use mallet_core::paths_between::PathLocation;

    use super::*;

    fn build(cell: &str, relay: bool) -> PathBuild {
        PathBuild {
            location: PathLocation::Interior {
                cell: cell.to_owned(),
            },
            plugin: String::new(),
            objects: Vec::new(),
            relay: relay.then(mallet_core::path_build::PathRelay::default),
        }
    }

    fn failed(place: &str, centre: Option<[f32; 2]>, builds: &[PathBuild]) -> usize {
        // A setup that is not known: no region can be worked out.
        let options = ScanOptions {
            game: Some("no-such-game".to_owned()),
            ..ScanOptions::default()
        };
        let (after, failed) = after_moves(
            &options,
            (place, centre),
            &NearHidden::default(),
            None,
            &[],
            (&[], builds),
        );
        assert!(after.is_none(), "nothing was made, so nothing is changed");
        failed
    }

    #[test]
    fn a_region_that_cannot_be_worked_out_is_counted() {
        let builds = [build("SyntheticCell", true), build("syntheticcell", true)];
        assert_eq!(failed("SyntheticCell", None, &builds), 2);
    }

    #[test]
    fn builds_elsewhere_or_without_a_relay_are_not_counted() {
        let builds = [build("OtherCell", true), build("SyntheticCell", false)];
        assert_eq!(failed("SyntheticCell", None, &builds), 0);
        // An outside place does not take an interior's build.
        assert_eq!(
            failed(
                "SyntheticCell",
                Some([0.0, 0.0]),
                &[build("SyntheticCell", true)]
            ),
            0
        );
    }
}
