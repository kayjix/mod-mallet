//! Paths two plugins lay over each other in one place.
//!
//! A mod that builds somewhere lays paths for its building. Where it lays
//! them as a navigation mesh of its own instead of changing the mesh that
//! is already there, both may cover the same floor: two nets of triangles,
//! one over the other, with no link between them. The game then takes one
//! of them at each spot, and characters walk oddly, stop at an invisible
//! edge or take a detour. This is a different trouble from a mesh that a
//! later mod replaces ([`crate::navmeshes`]): here both meshes are used.
//!
//! Who laid a triangle is told by [`crate::paths_origin`]: the version of
//! its mesh from which on every version has it. Two triangles count when
//! they belong to different meshes, were laid by different plugins, at
//! least one of them a mod, lie over each other seen from above, less than
//! [`SAME_FLOOR`] apart in height, and neither links to the other. A mesh
//! that only touches another along an edge covers nothing twice; a mod's
//! own building on empty ground has nothing under it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{BetweenMods, Beyond, NavmeshShape};
use mallet_core::paths_between::{PathLocation, PathStack};
use mallet_core::walkway_repair::is_paths_plugin;
use mallet_core::{Facts, Finding, GamePath, Party, Subject, kinds};

use crate::contact::Point;
use crate::geometry::mesh_corners;
use crate::paths_graft::{area_and_middle, clip, flat_box, plane_height};
use crate::paths_origin::origins;
use crate::{Analysis, Context, examples};

/// Two triangles less than this apart in height, in game units, lie on the
/// same floor: half a character's height. A deck or a bridge over the
/// ground lies higher.
pub const SAME_FLOOR: f64 = 64.0;

/// How much two triangles have to cover twice, seen from above, in square
/// game units, to count: triangles that only share an edge, or cross by a
/// rounding, do not.
const MIN_OVERLAP: f64 = 64.0;

/// How much ground two plugins have to cover twice in one place to be
/// told, in square game units: about two square metres, a little more
/// than a character stands on. Less is a seam drawn a little wide.
pub const MIN_AREA: f64 = 10_000.0;

/// Game units per metre.
const UNITS_PER_METRE: f64 = 70.0;

/// The side of the squares triangles are sorted into, in game units.
const SQUARE: f64 = 256.0;

/// How many triangles of each side a place keeps to draw.
const DRAWN: usize = 256;

/// How many places a finding names.
const EXAMPLE_LIMIT: usize = 5;

/// Reports pairs of plugins that laid paths over each other.
pub struct StackedPaths;

impl Analysis for StackedPaths {
    fn id(&self) -> &'static str {
        "paths-stacked"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        let stacked = context.paths_stacked();
        let mut pairs: BTreeMap<(&str, &str), (bool, Vec<&str>)> = BTreeMap::new();
        for stack in &stacked.stacks {
            let entry = pairs
                .entry((stack.first.as_str(), stack.second.as_str()))
                .or_insert((stack.game, Vec::new()));
            entry.1.push(stack.place.as_str());
        }
        pairs
            .into_iter()
            .map(|((first, second), (game, places))| {
                pair_finding(context, first, second)
                    .with_arg("first", first)
                    .with_arg("second", second)
                    .with_arg("game", if game { "yes" } else { "no" })
                    .with_arg("count", i64::try_from(places.len()).unwrap_or(i64::MAX))
                    .with_arg("places", examples(places, EXAMPLE_LIMIT))
            })
            .collect()
    }
}

/// The places where plugins laid paths over each other, made once per scan
/// and shared by the findings and the page of paths.
#[derive(Debug, Clone, Default)]
pub struct Stacked {
    /// The places, by place, then pair; without their findings yet.
    stacks: Vec<PathStack>,
}

/// Looks for paths laid over each other in the places read for it.
pub(crate) fn compute(context: &Context<'_>) -> Stacked {
    let facts = context.facts;
    let Some(read) = facts.navmeshes.between.as_ref() else {
        return Stacked::default();
    };
    let mut stacks = Vec::new();
    for location in places_to_read(facts) {
        stacks.extend(stacks_at(read, &location));
    }
    Stacked { stacks }
}

/// The places where plugins laid paths over each other, for the page of
/// paths, each with the finding about its pair.
pub fn stacks(context: &Context<'_>) -> Vec<PathStack> {
    context
        .paths_stacked()
        .stacks
        .iter()
        .map(|stack| PathStack {
            finding: pair_finding(context, &stack.first, &stack.second)
                .id
                .to_string(),
            ..stack.clone()
        })
        .collect()
}

/// The places where a mod adds a navigation mesh of its own and another
/// plugin's paths may lie: a cell of another plugin, or one where another
/// mod adds or changes a mesh too. Read with the paths around the meshes
/// mods replace for each other.
pub fn places_to_read(facts: &Facts) -> Vec<PathLocation> {
    #[derive(Default)]
    struct Place<'a> {
        added: bool,
        cell_of_other: bool,
        plugins: BTreeSet<String>,
        meshes: BTreeSet<&'a RecordId>,
    }
    let mut places: BTreeMap<String, Place<'_>> = BTreeMap::new();
    for changes in &facts.navmeshes.changes {
        if is_paths_plugin(&changes.plugin) {
            continue;
        }
        let plugin = changes.plugin.to_lowercase();
        for added in &changes.added {
            let Some(name) = &added.place else { continue };
            let place = places.entry(name.to_lowercase()).or_default();
            place.added = true;
            place.cell_of_other |= added.cell_of_other;
            place.plugins.insert(plugin.clone());
            place.meshes.insert(&added.id);
        }
        for changed in &changes.navmeshes {
            let Some(name) = &changed.place else { continue };
            let place = places.entry(name.to_lowercase()).or_default();
            place.plugins.insert(plugin.clone());
            place.meshes.insert(&changed.id);
        }
    }
    // The spelling of the first plugin that names the place.
    let spelled: HashMap<String, &str> = facts
        .navmeshes
        .changes
        .iter()
        .flat_map(|changes| {
            changes
                .added
                .iter()
                .filter_map(|added| added.place.as_deref())
                .chain(
                    changes
                        .navmeshes
                        .iter()
                        .filter_map(|changed| changed.place.as_deref()),
                )
        })
        .rev()
        .map(|place| (place.to_lowercase(), place))
        .collect();
    places
        .into_iter()
        .filter(|(_, place)| {
            place.added
                && (place.cell_of_other || (place.plugins.len() > 1 && place.meshes.len() > 1))
        })
        .filter_map(|(key, _)| PathLocation::parse(spelled.get(&key)?))
        .collect()
}

/// One mesh in a place, as the game uses it, with who laid each triangle.
struct Laid<'a> {
    /// The version the game uses.
    shape: &'a NavmeshShape,
    /// Each triangle's corners; `None` where a corner is missing.
    corners: Vec<Option<[Point; 3]>>,
    /// Each triangle's maker, by plugin.
    makers: Vec<&'a str>,
}

/// Where two makers cover ground twice in one place, while it is found.
#[derive(Default)]
struct Pair<'a> {
    area: f64,
    navmeshes: BTreeSet<String>,
    first: BTreeSet<(usize, u32)>,
    second: BTreeSet<(usize, u32)>,
    /// The two plugins' names, to tell which side is which.
    names: Option<(&'a str, &'a str)>,
}

/// The places at `location` where two plugins laid paths over each other,
/// from the paths `read`: one per pair of plugins, with more than
/// [`MIN_AREA`] covered twice.
pub fn stacks_at(read: &BetweenMods, location: &PathLocation) -> Vec<PathStack> {
    let official = |plugin: &str| {
        read.official
            .iter()
            .any(|known| known.eq_ignore_ascii_case(plugin))
    };
    let laid = laid_at(read, location);
    let mut pairs: BTreeMap<(String, String), Pair<'_>> = BTreeMap::new();
    for (index, upper) in laid.iter().enumerate() {
        for (other, lower) in laid.iter().enumerate().skip(index + 1) {
            let squares = sorted(lower);
            for (triangle, corners) in upper.corners.iter().enumerate() {
                let Some(corners) = corners else { continue };
                let Some(maker) = upper.makers.get(triangle).copied() else {
                    continue;
                };
                let number = u32::try_from(triangle).unwrap_or(u32::MAX);
                for found in near(&squares, corners) {
                    let (Some(Some(below)), Some(below_maker)) =
                        (lower.corners.get(found), lower.makers.get(found).copied())
                    else {
                        continue;
                    };
                    if maker.eq_ignore_ascii_case(below_maker)
                        || (official(maker) && official(below_maker))
                    {
                        continue;
                    }
                    let found_number = u32::try_from(found).unwrap_or(u32::MAX);
                    if linked(upper.shape, number, lower.shape, found_number)
                        || linked(lower.shape, found_number, upper.shape, number)
                    {
                        continue;
                    }
                    let Some(area) = covered_twice(corners, below) else {
                        continue;
                    };
                    // The mod first; of two mods, the first by name.
                    let swap = official(maker)
                        || (!official(below_maker)
                            && below_maker.to_lowercase() < maker.to_lowercase());
                    let (first, second, first_at, second_at) = if swap {
                        (below_maker, maker, (other, found_number), (index, number))
                    } else {
                        (maker, below_maker, (index, number), (other, found_number))
                    };
                    let pair = pairs
                        .entry((first.to_lowercase(), second.to_lowercase()))
                        .or_default();
                    pair.area += area;
                    pair.navmeshes.insert(upper.shape.id.to_string());
                    pair.navmeshes.insert(lower.shape.id.to_string());
                    pair.first.insert(first_at);
                    pair.second.insert(second_at);
                    pair.names.get_or_insert((first, second));
                }
            }
        }
    }
    let place = laid
        .first()
        .and_then(|laid| laid.shape.place_name.clone())
        .unwrap_or_default();
    let triangles = |at: &BTreeSet<(usize, u32)>| -> Vec<[[i32; 3]; 3]> {
        at.iter()
            .filter_map(|(mesh, triangle)| {
                let shape = laid.get(*mesh)?.shape;
                let corners = shape.triangles.get(usize::try_from(*triangle).ok()?)?;
                let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
                Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
            })
            .take(DRAWN)
            .collect()
    };
    pairs
        .into_values()
        .filter(|pair| pair.area > MIN_AREA)
        .filter_map(|pair| {
            let (first, second) = pair.names?;
            Some(PathStack {
                place: place.clone(),
                location: location.clone(),
                first: first.to_owned(),
                second: second.to_owned(),
                game: official(second),
                navmeshes: pair.navmeshes.iter().cloned().collect(),
                square_metres: square_metres(pair.area),
                first_triangles: triangles(&pair.first),
                second_triangles: triangles(&pair.second),
                finding: String::new(),
            })
        })
        .collect()
}

/// The meshes the game uses at `location`, each with who laid its
/// triangles; Mod Mallet's own plugins of paths were not read.
fn laid_at<'a>(read: &'a BetweenMods, location: &PathLocation) -> Vec<Laid<'a>> {
    let mut versions: BTreeMap<&RecordId, Vec<&NavmeshShape>> = BTreeMap::new();
    for shape in &read.near.navmeshes {
        let here = shape
            .place_name
            .as_deref()
            .and_then(PathLocation::parse)
            .is_some_and(|place| same_place(&place, location));
        if here {
            versions.entry(&shape.id).or_default().push(shape);
        }
    }
    versions
        .into_values()
        .filter_map(|versions| {
            let shape = *versions.last()?;
            if !shape.used {
                return None;
            }
            let made_by = origins(&versions, None).made_by;
            let makers = made_by
                .iter()
                .map(|maker| {
                    versions
                        .get(*maker)
                        .map_or("", |version| version.plugin.as_str())
                })
                .collect();
            let corners = shape
                .triangles
                .iter()
                .map(|triangle| mesh_corners(shape, *triangle))
                .collect();
            Some(Laid {
                shape,
                corners,
                makers,
            })
        })
        .collect()
}

/// Whether two places are the same, the case of names aside.
fn same_place(one: &PathLocation, other: &PathLocation) -> bool {
    match (one, other) {
        (
            PathLocation::Exterior { world, x, y },
            PathLocation::Exterior {
                world: other_world,
                x: other_x,
                y: other_y,
            },
        ) => world.eq_ignore_ascii_case(other_world) && x == other_x && y == other_y,
        (PathLocation::Interior { cell }, PathLocation::Interior { cell: other }) => {
            cell.eq_ignore_ascii_case(other)
        }
        _ => false,
    }
}

/// The square a point lies in.
fn square(x: f64, y: f64) -> (i64, i64) {
    #[allow(clippy::cast_possible_truncation)]
    let at = |value: f64| (value / SQUARE).floor().clamp(-1e9, 1e9) as i64;
    (at(x), at(y))
}

/// How many squares a triangle may span each way and still be sorted into
/// them; a wider one is compared with every triangle instead, so that no
/// triangle is ever left out of the search.
const MOST_SQUARES_WIDE: i64 = 64;

/// The triangles of a mesh, to find those near another triangle.
#[derive(Default)]
struct Sorted {
    /// The triangles by the squares their boxes touch.
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// The triangles too wide for squares: near everything.
    wide: Vec<usize>,
    /// How many triangles the mesh has.
    count: usize,
}

/// The triangles of a mesh by the squares their boxes touch.
fn sorted(laid: &Laid<'_>) -> Sorted {
    let mut sorted = Sorted {
        count: laid.corners.len(),
        ..Sorted::default()
    };
    for (index, corners) in laid.corners.iter().enumerate() {
        let Some(corners) = corners else { continue };
        match squares_of(corners) {
            Squares::Some(squares) => {
                for at in squares {
                    sorted.squares.entry(at).or_default().push(index);
                }
            }
            Squares::Wide => sorted.wide.push(index),
            Squares::None => {}
        }
    }
    sorted
}

/// The squares the box of a triangle touches seen from above.
enum Squares {
    /// A triangle with a corner that is no number: it lies nowhere.
    None,
    /// The squares.
    Some(Vec<(i64, i64)>),
    /// More than [`MOST_SQUARES_WIDE`] each way: too many to list.
    Wide,
}

/// The squares the box of a triangle touches seen from above.
fn squares_of(corners: &[Point; 3]) -> Squares {
    if corners.iter().flatten().any(|value| !value.is_finite()) {
        return Squares::None;
    }
    let (low, high) = flat_box(corners);
    let (from, to) = (square(low[0], low[1]), square(high[0], high[1]));
    if to.0 - from.0 > MOST_SQUARES_WIDE || to.1 - from.1 > MOST_SQUARES_WIDE {
        return Squares::Wide;
    }
    Squares::Some(
        (from.0..=to.0)
            .flat_map(|x| (from.1..=to.1).map(move |y| (x, y)))
            .collect(),
    )
}

/// The triangles of `sorted` whose boxes share a square with `corners`,
/// each once: the wide ones always, and all of them for a wide triangle.
fn near(sorted: &Sorted, corners: &[Point; 3]) -> BTreeSet<usize> {
    match squares_of(corners) {
        Squares::None => BTreeSet::new(),
        Squares::Wide => (0..sorted.count).collect(),
        Squares::Some(squares) => squares
            .into_iter()
            .filter_map(|at| sorted.squares.get(&at))
            .flatten()
            .chain(&sorted.wide)
            .copied()
            .collect(),
    }
}

/// Whether the triangle `triangle` of `shape` links to the triangle
/// `other_triangle` of `other`.
fn linked(shape: &NavmeshShape, triangle: u32, other: &NavmeshShape, other_triangle: u32) -> bool {
    usize::try_from(triangle)
        .ok()
        .and_then(|index| shape.edges.get(index))
        .is_some_and(|edges| {
            edges.iter().any(|beyond| match beyond {
                Beyond::Link { navmesh, triangle } => {
                    *navmesh == other.id && *triangle == other_triangle
                }
                _ => false,
            })
        })
}

/// How much two triangles cover twice seen from above, in square game
/// units, where they lie on the same floor; `None` where they do not, or
/// cover less than [`MIN_OVERLAP`].
fn covered_twice(first: &[Point; 3], second: &[Point; 3]) -> Option<f64> {
    let (area, middle) = area_and_middle(&clip(first, second))?;
    if area < MIN_OVERLAP {
        return None;
    }
    let (one, other) = (plane_height(first, middle)?, plane_height(second, middle)?);
    ((one - other).abs() < SAME_FLOOR).then_some(area)
}

/// Square game units in whole square metres, rounded up.
fn square_metres(area: f64) -> u32 {
    let metres = (area / (UNITS_PER_METRE * UNITS_PER_METRE)).ceil();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = metres.clamp(0.0, f64::from(u32::MAX)) as u32;
    whole
}

/// The finding about `first` and `second`, without its arguments. Its
/// identity names the two plugins' files in a fixed order, so it does not
/// depend on the load order.
fn pair_finding(context: &Context<'_>, first: &str, second: &str) -> Finding {
    let path_of = |name: &str| {
        context
            .facts
            .plugins
            .iter()
            .find(|plugin| plugin.name.eq_ignore_ascii_case(name))
            .map_or_else(
                || GamePath::new("data").join(name),
                |plugin| plugin.path.clone(),
            )
    };
    let (one, other) = (path_of(first), path_of(second));
    let (low, high) = if one <= other {
        (one.clone(), other)
    } else {
        (other, one.clone())
    };
    Finding::new(
        &kinds::NAVMESHES_PATHS_STACKED,
        Subject::Pair {
            first: Party::File { path: low },
            second: Party::File { path: high },
        },
    )
    .with_provider(context.mods.provider_of(&one))
}

#[cfg(test)]
#[path = "paths_stacked_tests.rs"]
mod tests;
