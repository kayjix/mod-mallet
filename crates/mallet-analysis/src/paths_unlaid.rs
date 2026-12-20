//! Objects a mod placed where characters walk, without laying paths
//! (ADR 0118).
//!
//! Many mods place buildings, walls, rocks or platforms without changing
//! the navigation mesh there. The game's paths then run through their
//! walls, and characters walk into them; a deck or a floor they add has no
//! paths, and characters cannot get onto it. The scan looks at every place
//! where a mod placed objects large enough to be in the way and neither it
//! nor a plugin built on it changed or added a navigation mesh there. Of
//! its objects there, it counts the triangles of the paths the game uses
//! that they stand in or that a steep part of them runs through at a
//! character's height (the test a graft uses for walls), and the raised
//! ground on them that characters could get onto and no path covers.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::NavmeshShape;
use mallet_core::facts::objects::{BaseKind, BaseObject, Place, PlacedObject};
use mallet_core::grid::cell_of;
use mallet_core::path_build::UnlaidPaths;
use mallet_core::paths_between::PathLocation;
use mallet_core::{Facts, Finding, GamePath, ObjectRef, Subject, kinds};

use crate::contact::Point;
use crate::geometry::mesh_corners;
use crate::navmesh_repair::{stood_in, unpathed_ground};
use crate::walkways::{Ground, Hidden, Surface, solid_box};
use crate::{Analysis, Context, examples};

/// An object at least this high, in game units, can be in a character's
/// way: about a knee and a half.
pub const MIN_HEIGHT: f64 = 64.0;

/// An object whose longest side seen from above is at least this long, in
/// game units, can be in a character's way; a barrel, a chair or a basket
/// is not worth paths of their own.
pub const MIN_LENGTH: f64 = 96.0;

/// An object at least this high, in game units, and at least
/// [`MIN_PLATFORM`] wide both ways, can carry ground of its own: a stage, a
/// deck, a floor. A rug is lower.
pub const MIN_RAISED: f64 = 24.0;

/// See [`MIN_RAISED`].
pub const MIN_PLATFORM: f64 = 128.0;

/// An object whose box is longer or higher than this, in game units (four
/// cells), is not a shape at all: an effect or a light that gives the largest
/// box there is.
pub const MAX_SIDE: f64 = 16_384.0;

/// How much ground a place has to concern, in square game units, to be
/// told: about two square metres, a little more than a character stands
/// on.
pub const MIN_AREA: f64 = 10_000.0;

/// The most objects of one mod looked at in one place.
const MOST_OBJECTS: usize = 256;

/// The most places read in one scan; a mod that places objects in more
/// places is told by the first of them.
const MOST_PLACES: usize = 2_000;

/// How many triangles of a place are kept to draw.
const DRAWN: usize = 256;

/// How many places a finding names.
const EXAMPLE_LIMIT: usize = 5;

/// Game units per metre.
const UNITS_PER_METRE: f64 = 70.0;

/// Reports mods that placed objects on the paths without laying any.
pub struct ObjectsWithoutPaths;

impl Analysis for ObjectsWithoutPaths {
    fn id(&self) -> &'static str {
        "objects-without-paths"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        let unlaid = context.paths_unlaid();
        let mut by_plugin: BTreeMap<&str, (u32, u32, Vec<&str>, u32)> = BTreeMap::new();
        for place in &unlaid.places {
            let entry = by_plugin.entry(place.plugin.as_str()).or_default();
            // What could not be measured is told, not counted as none.
            entry.3 = entry.3.saturating_add(place.unmeasured);
            entry.0 = entry
                .0
                .saturating_add(u32::try_from(place.objects.len()).unwrap_or(u32::MAX));
            entry.1 = entry
                .1
                .saturating_add(place.blocked_square_metres)
                .saturating_add(place.ground_square_metres);
            entry.2.push(place.place.as_str());
        }
        by_plugin
            .into_iter()
            .map(|(plugin, (objects, metres, places, unmeasured))| {
                plugin_finding(context, plugin)
                    .with_arg("plugin", plugin)
                    .with_arg("count", i64::try_from(places.len()).unwrap_or(i64::MAX))
                    .with_arg("objects", i64::from(objects))
                    .with_arg("metres", i64::from(metres))
                    .with_arg("places", examples(places, EXAMPLE_LIMIT))
                    .with_arg("unmeasured", i64::from(unmeasured))
            })
            .collect()
    }
}

/// The places where mods placed objects without paths, made once per scan
/// and shared by the findings and the page of paths.
#[derive(Debug, Clone, Default)]
pub struct Unlaid {
    /// The places, by place, then mod; without their findings yet.
    places: Vec<UnlaidPaths>,
}

/// A mod's objects in one place, before its paths are read.
struct Candidates<'a> {
    location: PathLocation,
    plugin: &'a str,
    objects: Vec<(&'a PlacedObject, &'a BaseObject)>,
}

/// The objects a mod placed that may be in a character's way, by place and
/// mod, where neither the mod nor a plugin built on it changed or added a
/// navigation mesh.
fn candidates(facts: &Facts) -> Vec<Candidates<'_>> {
    let bases: HashMap<&RecordId, &BaseObject> = facts
        .objects
        .bases
        .iter()
        .map(|base| (&base.id, base))
        .collect();
    let names: HashMap<&RecordId, &str> = facts
        .objects
        .place_names
        .iter()
        .map(|place| (&place.id, place.editor_id.as_str()))
        .collect();
    let laid = places_with_paths(facts);
    let mut found: BTreeMap<(String, String), Candidates<'_>> = BTreeMap::new();
    for object in &facts.objects.placed {
        if mallet_core::patch::is_own_plugin(&object.plugin) {
            continue;
        }
        // A cell or worldspace the mod made itself holds its own paths or
        // none: nothing of another plugin to walk through, nothing to join.
        let made_there = match &object.place {
            Place::Interior { cell } => &cell.plugin,
            Place::Exterior { worldspace } => &worldspace.plugin,
        };
        if made_there.eq_ignore_ascii_case(&object.plugin) || *made_there == object.id.plugin {
            continue;
        }
        let Some(base) = bases.get(&object.base).copied() else {
            continue;
        };
        if !in_the_way(base, object.scale) {
            continue;
        }
        let Some(location) = location_of(object, &names) else {
            continue;
        };
        let key = (place_key(&location), object.plugin.to_lowercase());
        if laid.contains(&key) {
            continue;
        }
        let entry = found.entry(key).or_insert_with(|| Candidates {
            location,
            plugin: object.plugin.as_str(),
            objects: Vec::new(),
        });
        if entry.objects.len() < MOST_OBJECTS {
            entry.objects.push((object, base));
        }
    }
    let mut found: Vec<Candidates<'_>> = found.into_values().collect();
    found.truncate(MOST_PLACES);
    found
}

/// Whether an object of `base`, at `scale` thousandths, may be in a
/// character's way: a solid static, furniture, container or activator, or
/// a static collection, high and long enough to stand in the way, or a
/// platform wide enough to stand on. Doors are walked through;
/// trees, movable statics and markers are left to the game.
fn in_the_way(base: &BaseObject, scale: i32) -> bool {
    let kind = matches!(
        base.kind,
        BaseKind::Static
            | BaseKind::StaticCollection
            | BaseKind::Furniture
            | BaseKind::Container
            | BaseKind::Activator
    );
    if !kind || !base.solid {
        return false;
    }
    let factor = f64::from(scale.max(0)) / 1000.0;
    let side = |axis: usize| {
        let (min, max) = (
            base.bounds.min.get(axis).copied().unwrap_or_default(),
            base.bounds.max.get(axis).copied().unwrap_or_default(),
        );
        f64::from(max.saturating_sub(min)) * factor
    };
    let (high, long, wide) = (side(2), side(0).max(side(1)), side(0).min(side(1)));
    // A box larger than any building is no shape: an effect or a sound
    // that gives the largest box there is.
    if high.max(long) > MAX_SIDE {
        return false;
    }
    (high >= MIN_HEIGHT && long >= MIN_LENGTH) || (high >= MIN_RAISED && wide >= MIN_PLATFORM)
}

/// Where an object stands, as the paths name places.
fn location_of(object: &PlacedObject, names: &HashMap<&RecordId, &str>) -> Option<PathLocation> {
    match &object.place {
        Place::Interior { cell } => Some(PathLocation::Interior {
            cell: (*names.get(cell)?).to_owned(),
        }),
        Place::Exterior { worldspace } => Some(PathLocation::Exterior {
            world: (*names.get(worldspace)?).to_owned(),
            x: cell_of(object.position[0]),
            y: cell_of(object.position[1]),
        }),
    }
}

/// A place in lower case, to compare.
fn place_key(location: &PathLocation) -> String {
    match location {
        PathLocation::Exterior { world, x, y } => format!("{} {x},{y}", world.to_lowercase()),
        PathLocation::Interior { cell } => cell.to_lowercase(),
    }
}

/// Each place and plugin, in lower case, where the plugin or one built on
/// it changes or adds a navigation mesh.
fn places_with_paths(facts: &Facts) -> BTreeSet<(String, String)> {
    let mut built_on: HashMap<String, Vec<String>> = HashMap::new();
    for plugin in &facts.plugins {
        for master in &plugin.masters {
            built_on
                .entry(master.to_lowercase())
                .or_default()
                .push(plugin.name.to_lowercase());
        }
    }
    let mut meshes: HashMap<String, BTreeSet<String>> = HashMap::new();
    for changes in &facts.navmeshes.changes {
        let places = meshes.entry(changes.plugin.to_lowercase()).or_default();
        let named = changes
            .navmeshes
            .iter()
            .filter_map(|changed| changed.place.as_deref())
            .chain(
                changes
                    .added
                    .iter()
                    .filter_map(|added| added.place.as_deref()),
            );
        for place in named.filter_map(PathLocation::parse) {
            places.insert(place_key(&place));
        }
    }
    let mut found = BTreeSet::new();
    for plugin in &facts.plugins {
        let name = plugin.name.to_lowercase();
        let own = meshes.get(&name).into_iter().flatten();
        let others = built_on
            .get(&name)
            .into_iter()
            .flatten()
            .filter_map(|later| meshes.get(later))
            .flatten();
        for place in own.chain(others) {
            found.insert((place.clone(), name.clone()));
        }
    }
    found
}

/// The places to read for objects without paths: each cell where a mod
/// placed objects in the way without paths of its own.
pub fn places_to_read(facts: &Facts) -> Vec<PathLocation> {
    let mut places: Vec<PathLocation> = candidates(facts)
        .into_iter()
        .map(|candidates| candidates.location)
        .collect();
    places.sort_by_key(place_key);
    places.dedup_by(|a, b| place_key(a) == place_key(b));
    places
}

/// The models of the objects that may be in the way, to be read with the
/// other models of the scan.
pub fn models_to_read(facts: &Facts) -> BTreeSet<String> {
    candidates(facts)
        .iter()
        .flat_map(|candidates| &candidates.objects)
        .filter_map(|(_, base)| base.model.clone())
        .collect()
}

/// Looks at the places read for objects without paths.
pub(crate) fn compute(context: &Context<'_>) -> Unlaid {
    let facts = context.facts;
    let Some(read) = facts.navmeshes.between.as_ref() else {
        return Unlaid::default();
    };
    let ground = Ground::new(&read.near);
    let mut used_at: HashMap<String, Vec<&NavmeshShape>> = HashMap::new();
    for shape in read.near.navmeshes.iter().filter(|shape| shape.used) {
        if let Some(place) = shape.place_name.as_deref().and_then(PathLocation::parse) {
            used_at.entry(place_key(&place)).or_default().push(shape);
        }
    }
    let mut places = Vec::new();
    for candidates in candidates(facts) {
        let shapes = used_at
            .get(&place_key(&candidates.location))
            .map_or(&[][..], Vec::as_slice);
        if let Some(place) = look_at(facts, &ground, &candidates, shapes) {
            places.push(place);
        }
    }
    Unlaid { places }
}

/// What a mod's objects in one place do to the paths the game uses there,
/// `shapes`; `None` where they concern less than [`MIN_AREA`] and every one
/// of them could be measured.
fn look_at(
    facts: &Facts,
    ground: &Ground<'_>,
    candidates: &Candidates<'_>,
    shapes: &[&NavmeshShape],
) -> Option<UnlaidPaths> {
    let paths: Vec<[Point; 3]> = shapes
        .iter()
        .flat_map(|shape| {
            shape
                .triangles
                .iter()
                .filter_map(|triangle| mesh_corners(shape, *triangle))
        })
        .collect();
    if paths.is_empty() {
        // No paths there at all: a place the game leaves without, or a
        // cell without a mesh; nothing to join new paths to.
        return None;
    }
    let mut objects: Vec<ObjectRef> = Vec::new();
    let mut blocked: BTreeSet<(usize, u32)> = BTreeSet::new();
    let mut raised = 0.0;
    let mut unmeasured = 0u32;
    for (object, base) in &candidates.objects {
        let hidden = Hidden {
            object,
            mesh: base
                .model
                .as_ref()
                .and_then(|model| facts.models.meshes.get(model)),
            bounds: solid_box(Some(base)),
            kind: None,
        };
        let Some(surface) = Surface::of(&hidden) else {
            continue;
        };
        let world = match &object.place {
            Place::Exterior { worldspace } => Some(worldspace),
            Place::Interior { .. } => None,
        };
        let land = |x: f64, y: f64| world.and_then(|world| ground.height(world, x, y));
        let mut counts = false;
        for (index, shape) in shapes.iter().enumerate() {
            let found = stood_in(shape, std::slice::from_ref(&surface));
            counts |= !found.is_empty();
            blocked.extend(found.into_iter().map(|number| (index, number)));
        }
        match unpathed_ground(&surface, &paths, &land) {
            Some(area) if area > 0.0 => {
                raised += area;
                counts = true;
            }
            Some(_) => {}
            // Too large to look at: what ground it carries is not known.
            // It is told as not measured, not taken for carrying none.
            None => {
                unmeasured = unmeasured.saturating_add(1);
                counts = true;
            }
        }
        if counts {
            objects.push(ObjectRef {
                plugin: object.id.plugin.clone(),
                local_id: object.id.local_id,
            });
        }
    }
    let blocked_triangles: Vec<[Point; 3]> = blocked
        .iter()
        .filter_map(|(index, number)| {
            let shape = shapes.get(*index)?;
            mesh_corners(shape, *shape.triangles.get(usize::try_from(*number).ok()?)?)
        })
        .collect();
    let blocked_area: f64 = blocked_triangles.iter().map(flat_area).sum();
    // What was not measured cannot be said to be too little to tell.
    if blocked_area + raised < MIN_AREA && unmeasured == 0 {
        return None;
    }
    objects.sort();
    objects.dedup();
    Some(UnlaidPaths {
        place: shapes
            .first()
            .and_then(|shape| shape.place_name.clone())
            .unwrap_or_else(|| place_key(&candidates.location)),
        location: candidates.location.clone(),
        plugin: candidates.plugin.to_owned(),
        objects,
        blocked: u32::try_from(blocked.len()).unwrap_or(u32::MAX),
        blocked_square_metres: square_metres(blocked_area),
        ground_square_metres: square_metres(raised),
        unmeasured,
        triangles: blocked_triangles
            .iter()
            .take(DRAWN)
            .map(|corners| corners.map(|corner| corner.map(whole)))
            .collect(),
        finding: String::new(),
    })
}

/// The places where mods placed objects without paths, for the page of
/// paths, each with the finding about its mod.
pub fn unlaid(context: &Context<'_>) -> Vec<UnlaidPaths> {
    context
        .paths_unlaid()
        .places
        .iter()
        .map(|place| UnlaidPaths {
            finding: plugin_finding(context, &place.plugin).id.to_string(),
            ..place.clone()
        })
        .collect()
}

/// The area of a triangle seen from above, in square game units.
fn flat_area([a, b, c]: &[Point; 3]) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
}

/// Square game units in whole square metres, rounded up.
fn square_metres(area: f64) -> u32 {
    let metres = (area / (UNITS_PER_METRE * UNITS_PER_METRE)).ceil();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = metres.clamp(0.0, f64::from(u32::MAX)) as u32;
    whole
}

/// A coordinate in whole game units.
fn whole(value: f64) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let whole = value.round().clamp(-1.0e9, 1.0e9) as i32;
    whole
}

/// The finding about `plugin`, without its arguments. Its identity names
/// the plugin's file.
fn plugin_finding(context: &Context<'_>, plugin: &str) -> Finding {
    let path = context
        .facts
        .plugins
        .iter()
        .find(|known| known.name.eq_ignore_ascii_case(plugin))
        .map_or_else(
            || GamePath::new("data").join(plugin),
            |known| known.path.clone(),
        );
    Finding::new(
        &kinds::NAVMESHES_OBJECTS_WITHOUT_PATHS,
        Subject::File { path: path.clone() },
    )
    .with_provider(context.mods.provider_of(&path))
}

#[cfg(test)]
#[path = "paths_unlaid_tests.rs"]
mod tests;
