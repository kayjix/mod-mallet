//! Paths characters walk on that run over objects Mod Mallet's patch hides
//! (ADR 0051).
//!
//! Base Object Swapper hides an object by showing an invisible marker in
//! its place: what is drawn and what stops characters are gone, but the
//! navigation meshes the game's characters find their way on stay as they
//! were made. Where such a mesh runs over a hidden deck, pier, bridge or
//! rock, characters walk on air or get stuck at its edge.
//!
//! A triangle of a navigation mesh runs over a hidden object when the
//! object's surface lies just under its middle: the game lays its meshes a
//! little above what characters stand on. Outside, a surface that is
//! hardly above the ground carries nobody the ground would not carry as
//! well, so it does not count; nor does an object as flat as a rug, which
//! lies on something that carries as well. The surface is that of the
//! object's model where it was read, else that of its box.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape, NearHidden};
use mallet_core::facts::objects::{BaseKind, BaseObject, Bounds, Place, PlacedObject};
use mallet_core::grid::{CELL_SIDE, cell_of};
use mallet_core::{Facts, Finding, GamePath, Party, Subject, kinds};

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::objects::placed_points;
use crate::spatial::Grid;
use crate::{Analysis, Context, examples, reachability};

/// The file Base Object Swapper reads Mod Mallet's patch from (ADR 0025).
const PATCH_FILE: &str = "data/ModMallet_SWAP.ini";

/// How far above the surface that carries it a navigation mesh may lie,
/// in game units.
const ABOVE: f64 = 48.0;

/// How far below the surface it may lie.
const BELOW: f64 = 16.0;

/// How far above the ground a surface must be to carry anybody the ground
/// would not carry anyway: about a step. An object less high than this
/// lies on something that carries as well, as a rug lies on a floor.
pub(crate) const RAISED: f64 = 32.0;

/// How high above the paths an object must keep clear for characters to
/// walk under it, in game units: a little more than a person is tall.
pub(crate) const HEADROOM: f64 = 128.0;

/// How far around a point of the paths an object's surface is looked at
/// to tell whether it stands there, in game units: the walls of a column
/// lie around its middle.
const NEAR_POINT: f64 = 64.0;

/// How far apart the points are at which a triangle of the paths is tried
/// for an object standing on it, in game units.
const SAMPLE: f64 = 32.0;

/// The heights above a triangle of the paths, in game units, at which a
/// wall or a fence that runs through it is looked for: about a knee and a
/// chest. Lower than a knee a character steps over it or onto it.
const CROSSING_HEIGHTS: [f64; 2] = [48.0, 96.0];

/// The least steepness of a part of a model that stands in the way, as the
/// share of its facing that is level: steeper than 60 degrees. Ground,
/// roads and ramps lie flatter.
const STEEP: f64 = 0.5;

/// Whether a triangle of a model stands steeper than [`STEEP`].
fn steep([a, b, c]: &[Point; 3]) -> bool {
    let (one, other) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let normal = [
        one[1] * other[2] - one[2] * other[1],
        one[2] * other[0] - one[0] * other[2],
        one[0] * other[1] - one[1] * other[0],
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    length > EPSILON && normal[2].abs() / length < STEEP
}

/// The triangles given by point numbers, by their corners; those with a
/// point that does not exist are left out.
fn triangles_over(points: &[Point], triangles: &[[u32; 3]]) -> Vec<[Point; 3]> {
    let point = |index: u32| points.get(usize::try_from(index).ok()?).copied();
    triangles
        .iter()
        .filter_map(|triangle| {
            Some([
                point(triangle[0])?,
                point(triangle[1])?,
                point(triangle[2])?,
            ])
        })
        .collect()
}

/// Whether two triangles meet: a side of one passes through the other.
/// Triangles that lie in one plane do not.
fn triangles_meet(first: &[Point; 3], second: &[Point; 3]) -> bool {
    let sides = |corners: &[Point; 3]| {
        let [a, b, c] = *corners;
        [(a, b), (b, c), (c, a)]
    };
    sides(first)
        .iter()
        .any(|(from, to)| segment_meets(*from, *to, second))
        || sides(second)
            .iter()
            .any(|(from, to)| segment_meets(*from, *to, first))
}

/// Whether the segment from `from` to `to` passes through a triangle
/// (Möller and Trumbore).
// a, b, c are the corners; u, v and t the measures of the method.
#[allow(clippy::many_single_char_names)]
fn segment_meets(from: Point, to: Point, corners: &[Point; 3]) -> bool {
    let sub = |a: Point, b: Point| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: Point, b: Point| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [a, b, c] = *corners;
    let direction = sub(to, from);
    let (edge1, edge2) = (sub(b, a), sub(c, a));
    let normal = cross(direction, edge2);
    let det = dot(edge1, normal);
    if det.abs() < EPSILON {
        return false;
    }
    let offset = sub(from, a);
    let u = dot(offset, normal) / det;
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let turned = cross(offset, edge1);
    let v = dot(direction, turned) / det;
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = dot(edge2, turned) / det;
    (0.0..=1.0).contains(&t)
}

/// The most steps along a side a triangle of the paths is tried at.
const MOST_SAMPLES: u32 = 64;

/// How many steps of [`SAMPLE`] a side needs, at least one.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_steps(value: f64) -> u32 {
    // Clamped before converting.
    value.ceil().clamp(1.0, f64::from(MOST_SAMPLES)) as u32
}

/// The side of the squares the surface's triangles are sorted into.
const SQUARE: f64 = 64.0;

/// Most squares along a side; a larger object gets larger squares.
const MAX_SQUARES: f64 = 512.0;

/// Game units between the land heights of an outside cell.
const GROUND_STEP: f64 = 128.0;
const GROUND_POINTS: usize = 33;

/// How many names and places a finding gives.
const EXAMPLE_LIMIT: usize = 5;

/// Below this, numbers count as zero.
const EPSILON: f64 = 1e-9;

/// An object to be hidden, with what is known of its shape.
pub struct Hidden<'a> {
    /// The object as it is placed.
    pub object: &'a PlacedObject,
    /// Its model's surface, if it was read.
    pub mesh: Option<&'a ModelMesh>,
    /// The box around its model, if known: the surface where the model
    /// was not read.
    pub bounds: Option<&'a Bounds>,
    /// What kind of object its base is, where known: a closed door inside is
    /// an opening for the paths made new, not a wall ([`Self::is_opening`]).
    pub kind: Option<BaseKind>,
}

impl Hidden<'_> {
    /// Whether the object is a door inside a building: characters open it,
    /// so paths made new run through it and it is left out of what stops
    /// them. Outside, a door stands in the wall of a house, which stays a
    /// wall.
    pub fn is_opening(&self) -> bool {
        self.kind == Some(BaseKind::Door) && matches!(self.object.place, Place::Interior { .. })
    }
}

/// A version of a navigation mesh that runs over a hidden object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    /// The object, by its place in the list of hidden objects.
    pub hidden: usize,
    /// The navigation mesh, by its place in [`NearHidden::navmeshes`].
    pub navmesh: usize,
    /// The triangles that lie on the object, by their numbers.
    pub triangles: Vec<u32>,
}

/// Every version of a navigation mesh in `near` that runs over one of the
/// `hidden` objects, with the triangles that do. Versions the game
/// does not use are included; [`NavmeshShape::used`] tells them apart.
pub fn carried(hidden: &[Hidden<'_>], near: &NearHidden) -> Vec<Carried> {
    let ground = Ground::new(near);
    let mut found = Vec::new();
    for (index, object) in hidden.iter().enumerate() {
        let Some(surface) = Surface::of(object) else {
            continue;
        };
        // Flat as a rug: what it lies on carries everyone as well.
        if surface.max[2] - surface.min[2] < RAISED {
            continue;
        }
        let world = match &object.object.place {
            Place::Exterior { worldspace } => Some(worldspace),
            Place::Interior { .. } => None,
        };
        for (navmesh, shape) in near.navmeshes.iter().enumerate() {
            if shape.place != object.object.place {
                continue;
            }
            let triangles = surface.carried(shape, |x, y| {
                world.and_then(|world| ground.height(world, x, y))
            });
            if !triangles.is_empty() {
                found.push(Carried {
                    hidden: index,
                    navmesh,
                    triangles,
                });
            }
        }
    }
    found
}

/// The box of `base` where it stands for the shape of a model that cannot
/// be read ([`mallet_core::facts::objects::BaseKind::box_is_solid`]): the
/// one rule the scan's check and every repair of paths over hidden objects
/// follow.
pub fn solid_box(base: Option<&BaseObject>) -> Option<&Bounds> {
    base.filter(|base| base.kind.box_is_solid())
        .map(|base| &base.bounds)
}

/// What the engine must read for [`HiddenWalkways`]: the models of the
/// hidden objects, and the cells they reach into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HiddenNeeds {
    /// The models, by their path as the base objects name them.
    pub models: BTreeSet<String>,
    /// Outside: by worldspace, the cells as column and row.
    pub worlds: BTreeMap<RecordId, BTreeSet<(i32, i32)>>,
    /// Inside: the cells.
    pub interiors: BTreeSet<RecordId>,
    /// The objects outside that reach further than the cells read for
    /// them ([`CellsReached::cut`]): the paths over the rest of each are
    /// not looked at.
    pub cut_short: Vec<RecordId>,
}

/// The models and cells of the objects Mod Mallet's patch hides.
pub fn hidden_needs(facts: &Facts) -> HiddenNeeds {
    let mut needs = HiddenNeeds::default();
    for (object, base) in hidden_objects(facts) {
        if let Some(model) = base.and_then(|base| base.model.as_ref()) {
            needs.models.insert(model.clone());
        }
        match &object.place {
            Place::Interior { cell } => {
                needs.interiors.insert(cell.clone());
            }
            Place::Exterior { worldspace } => {
                // The models are not read yet: their boxes tell the cells.
                let cells = needs.worlds.entry(worldspace.clone()).or_default();
                let reached = cells_reached(&Hidden {
                    object,
                    mesh: None,
                    bounds: solid_box(base),
                    kind: base.map(|base| base.kind),
                });
                cells.extend(reached.cells);
                if reached.cut {
                    needs.cut_short.push(object.id.clone());
                }
            }
        }
    }
    needs
}

/// Reports where Mod Mallet's patch hides objects that characters walk
/// on.
pub struct HiddenWalkways;

impl Analysis for HiddenWalkways {
    fn id(&self) -> &'static str {
        "hidden-walkways"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        let facts = context.facts;
        let objects = hidden_objects(facts);
        let hidden: Vec<Hidden<'_>> = objects
            .iter()
            .map(|(object, base)| Hidden {
                object,
                mesh: base
                    .and_then(|base| base.model.as_ref())
                    .and_then(|model| facts.models.meshes.get(model)),
                bounds: solid_box(*base),
                kind: base.map(|base| base.kind),
            })
            .collect();
        let near = &facts.navmeshes.near_hidden;

        // By the plugin whose objects are hidden.
        let mut by_plugin: BTreeMap<&str, Walked<'_>> = BTreeMap::new();
        for carried in carried(&hidden, near) {
            let (Some((object, base)), Some(shape)) = (
                objects.get(carried.hidden),
                near.navmeshes.get(carried.navmesh),
            ) else {
                continue;
            };
            if !shape.used {
                continue;
            }
            let walked = by_plugin.entry(object.id.plugin.as_str()).or_default();
            walked.objects.insert(&object.id);
            walked
                .names
                .extend(base.and_then(|base| base.editor_id.as_deref().or(base.name.as_deref())));
            walked.places.extend(shape.place_name.as_deref());
            walked.navmesh_plugins.insert(shape.plugin.as_str());
            walked.triangles += carried.triangles.len();
            walked.carried.push(carried);
        }
        // Where characters could no longer go if those paths were cut out
        // (ADR 0059): only over the hidden objects do they reach it now.
        for walked in by_plugin.values_mut() {
            walked.reach = Some(unreachable(facts, &walked.carried));
        }
        by_plugin
            .into_iter()
            .map(|(plugin, walked)| finding(context, plugin, &walked))
            .collect()
    }
}

/// What the patch hides of one plugin that characters walk on.
#[derive(Default)]
struct Walked<'a> {
    objects: BTreeSet<&'a RecordId>,
    names: BTreeSet<&'a str>,
    places: BTreeSet<&'a str>,
    navmesh_plugins: BTreeSet<&'a str>,
    triangles: usize,
    carried: Vec<Carried>,
    reach: Option<Unreachable>,
}

/// The destinations characters reach only over hidden objects.
#[derive(Default)]
struct Unreachable {
    /// How many can be reached no longer, or lose what they stood on.
    count: usize,
    /// Their names, where known.
    names: BTreeSet<String>,
    /// How many are reached only by a much longer way.
    longer: usize,
}

/// What cutting the triangles `carried` out of the paths the game uses
/// would cut off.
fn unreachable(facts: &Facts, carried: &[Carried]) -> Unreachable {
    let near = &facts.navmeshes.near_hidden;
    let destinations = &facts.navmeshes.destinations;
    let after = reachability::cut(&near.navmeshes, carried);
    let found = reachability::reachability(&near.navmeshes, &after, destinations);
    let markers: HashMap<&RecordId, &str> = facts
        .markers
        .markers
        .iter()
        .filter_map(|marker| Some((&marker.id, marker.last.name.as_deref()?)))
        .collect();
    let mut unreachable = Unreachable::default();
    // Two mods may place the same thing at the same spot: counted once.
    let mut counted = BTreeSet::new();
    for reach in &found.reaches {
        let Some(destination) = destinations.get(reach.destination) else {
            continue;
        };
        if !counted.insert((destination.kind, &destination.name, destination.position)) {
            continue;
        }
        if matches!(reach.outcome, reachability::Outcome::Longer { .. }) {
            unreachable.longer += 1;
            continue;
        }
        unreachable.count += 1;
        let name = markers
            .get(&destination.id)
            .copied()
            .or(destination.name.as_deref());
        unreachable.names.extend(name.map(str::to_owned));
    }
    unreachable
}

fn finding(context: &Context<'_>, plugin: &str, walked: &Walked<'_>) -> Finding {
    // The plugin as the load order spells it.
    let plugin = context
        .facts
        .plugins
        .iter()
        .find(|known| known.name.eq_ignore_ascii_case(plugin))
        .map_or(plugin, |known| known.name.as_str());
    let patch = GamePath::new(PATCH_FILE);
    let count = |value: usize| i64::try_from(value).unwrap_or(i64::MAX);
    Finding::new(
        &kinds::PATCH_HIDES_WALKWAY,
        Subject::Override {
            winner: Party::File {
                path: patch.clone(),
            },
            loser: Party::File {
                path: GamePath::new("data").join(plugin),
            },
        },
    )
    .with_arg("plugin", plugin)
    .with_arg("count", count(walked.objects.len()))
    .with_arg(
        "objects",
        examples(walked.names.iter().copied(), EXAMPLE_LIMIT),
    )
    .with_arg(
        "places",
        examples(walked.places.iter().copied(), EXAMPLE_LIMIT),
    )
    .with_arg("placeCount", count(walked.places.len()))
    .with_arg("triangles", count(walked.triangles))
    .with_arg(
        "navmeshes",
        examples(walked.navmesh_plugins.iter().copied(), EXAMPLE_LIMIT),
    )
    .with_arg(
        "unreachable",
        count(walked.reach.as_ref().map_or(0, |reach| reach.count)),
    )
    .with_arg(
        "unreachableNames",
        examples(
            walked
                .reach
                .iter()
                .flat_map(|reach| reach.names.iter().map(String::as_str)),
            EXAMPLE_LIMIT,
        ),
    )
    .with_arg(
        "longer",
        count(walked.reach.as_ref().map_or(0, |reach| reach.longer)),
    )
    .with_provider(context.mods.provider_of(&patch))
}

/// The hidden objects that mods placed or moved, with their base objects.
fn hidden_objects(facts: &Facts) -> Vec<(&PlacedObject, Option<&BaseObject>)> {
    if facts.hidden_objects.is_empty() {
        return Vec::new();
    }
    let hidden: BTreeSet<&RecordId> = facts.hidden_objects.iter().collect();
    let bases: HashMap<&RecordId, &BaseObject> = facts
        .objects
        .bases
        .iter()
        .map(|base| (&base.id, base))
        .collect();
    facts
        .objects
        .placed
        .iter()
        .filter(|object| hidden.contains(&object.id))
        .map(|object| (object, bases.get(&object.base).copied()))
        .collect()
}

/// How many cells away from its own a hidden object's cells are followed,
/// each way. The largest things the games place, such as a mountainside,
/// span a few cells; beyond this the box or model is taken for wrong data
/// and not followed, which [`CellsReached::cut`] says.
pub const MOST_CELLS_AWAY: i32 = 8;

/// The outside cells a hidden object reaches into ([`cells_reached`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CellsReached {
    /// The cells, as column and row.
    pub cells: Vec<(i32, i32)>,
    /// Whether the object reaches further than [`MOST_CELLS_AWAY`] cells
    /// from its own, so that `cells` are not all of them: the paths over
    /// the rest of it are not looked at.
    pub cut: bool,
}

/// The outside cells the model or else the box of `hidden` reaches into;
/// its own cell if neither is known. Where it lies outside, these are the
/// cells whose navigation meshes may run over it.
pub fn cells_reached(hidden: &Hidden<'_>) -> CellsReached {
    let position = hidden.object.position.map(f64::from);
    let (mut west, mut south, mut east, mut north) =
        (position[0], position[1], position[0], position[1]);
    if let Some(surface) = Surface::of(hidden) {
        west = west.min(surface.min[0]);
        south = south.min(surface.min[1]);
        east = east.max(surface.max[0]);
        north = north.max(surface.max[1]);
    }
    let own = (cell_of(position[0]), cell_of(position[1]));
    let (west, east, cut_x) = within_reach(cell_of(west), cell_of(east), own.0);
    let (south, north, cut_y) = within_reach(cell_of(south), cell_of(north), own.1);
    CellsReached {
        cells: (west..=east)
            .flat_map(|x| (south..=north).map(move |y| (x, y)))
            .collect(),
        cut: cut_x || cut_y,
    }
}

/// The cells from `low` to `high` along one axis that lie within
/// [`MOST_CELLS_AWAY`] of the cell `own`, and whether some do not.
fn within_reach(low: i32, high: i32, own: i32) -> (i32, i32, bool) {
    let least = own.saturating_sub(MOST_CELLS_AWAY);
    let most = own.saturating_add(MOST_CELLS_AWAY);
    (low.max(least), high.min(most), low < least || high > most)
}

/// The surface of a placed object, its triangles sorted into squares.
pub(crate) struct Surface {
    triangles: Vec<[Point; 3]>,
    min: Point,
    max: Point,
    square: f64,
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// Whether the triangles are what a model was read as. The box that
    /// stands in for a model that was not read is not: its arches, halls
    /// and overhangs are unknown, so it closes nothing ([`Self::encloses`]).
    read: bool,
}

impl Surface {
    /// The surface of the model's collision, else of its visible model,
    /// else the box, of `hidden` (ADR 0119).
    pub(crate) fn of(hidden: &Hidden<'_>) -> Option<Self> {
        let read = hidden.mesh.is_some();
        let (points, triangles): (Vec<Point>, Vec<[u32; 3]>) = match (hidden.mesh, hidden.bounds) {
            (Some(mesh), _) => {
                let (points, triangles, _) = mesh.solid();
                (placed_points(hidden.object, points)?, triangles.to_vec())
            }
            (None, Some(bounds)) => (
                placed_points(hidden.object, &box_points(bounds.min, bounds.max))?,
                BOX_TRIANGLES.to_vec(),
            ),
            (None, None) => return None,
        };
        let corners = |triangle: &[u32; 3]| -> Option<[Point; 3]> {
            let point = |index: u32| points.get(usize::try_from(index).ok()?).copied();
            Some([
                point(triangle[0])?,
                point(triangle[1])?,
                point(triangle[2])?,
            ])
        };
        let mut surface = Self::new(triangles.iter().filter_map(corners).collect())?;
        surface.read = read;
        Some(surface)
    }

    /// The surface of what stops characters, as the game does it: the
    /// collision of the model where it was read (a model without one
    /// stops nobody, whatever is drawn), else the box of `hidden`. `None`
    /// where nothing does.
    pub(crate) fn of_collision(hidden: &Hidden<'_>) -> Option<Self> {
        match (hidden.mesh, hidden.bounds) {
            (Some(mesh), _) => {
                let collision = mesh.collision.as_ref()?;
                let points = placed_points(hidden.object, &collision.points)?;
                Self::new(triangles_over(&points, &collision.triangles))
            }
            _ => Self::of(hidden),
        }
    }

    /// The same surface carried to where `carry` puts each of its points,
    /// as when its object is moved (ADR 0096).
    pub(crate) fn moved(&self, carry: impl Fn(Point) -> Point) -> Option<Self> {
        let mut surface = Self::new(
            self.triangles
                .iter()
                .map(|triangle| triangle.map(&carry))
                .collect(),
        )?;
        surface.read = self.read;
        Some(surface)
    }

    /// A surface of `triangles`, in the coordinates of the worldspace or
    /// the cell. `None` without any.
    fn new(triangles: Vec<[Point; 3]>) -> Option<Self> {
        let first = triangles.first()?.first().copied()?;
        let (min, max) = triangles
            .iter()
            .flatten()
            .fold((first, first), |(min, max), point| {
                (
                    [
                        min[0].min(point[0]),
                        min[1].min(point[1]),
                        min[2].min(point[2]),
                    ],
                    [
                        max[0].max(point[0]),
                        max[1].max(point[1]),
                        max[2].max(point[2]),
                    ],
                )
            });
        let side = (max[0] - min[0]).max(max[1] - min[1]);
        let square = SQUARE.max(side / MAX_SQUARES);
        let mut surface = Self {
            triangles,
            min,
            max,
            square,
            squares: HashMap::new(),
            read: true,
        };
        for (index, triangle) in surface.triangles.iter().enumerate() {
            let low = surface.square_of(
                triangle.iter().map(|p| p[0]).fold(f64::MAX, f64::min),
                triangle.iter().map(|p| p[1]).fold(f64::MAX, f64::min),
            );
            let high = surface.square_of(
                triangle.iter().map(|p| p[0]).fold(f64::MIN, f64::max),
                triangle.iter().map(|p| p[1]).fold(f64::MIN, f64::max),
            );
            for x in low.0..=high.0 {
                for y in low.1..=high.1 {
                    surface.squares.entry((x, y)).or_default().push(index);
                }
            }
        }
        Some(surface)
    }

    #[allow(clippy::cast_possible_truncation)]
    fn square_of(&self, x: f64, y: f64) -> (i64, i64) {
        // Bounded: the surface spans at most MAX_SQUARES squares a side.
        let index = |value: f64, origin: f64| {
            ((value - origin) / self.square)
                .floor()
                .clamp(-1.0, MAX_SQUARES + 1.0) as i64
        };
        (index(x, self.min[0]), index(y, self.min[1]))
    }

    /// The triangles of `shape` that lie on this surface, by their
    /// numbers. `ground` gives the height of the land at a point outside,
    /// if known.
    fn carried(&self, shape: &NavmeshShape, ground: impl Fn(f64, f64) -> Option<f64>) -> Vec<u32> {
        (0u32..)
            .zip(&shape.triangles)
            .filter_map(|(number, triangle)| {
                let middle = triangle_middle(&mesh_corners(shape, *triangle)?);
                self.carries(middle, &ground).then_some(number)
            })
            .collect()
    }

    /// Whether this surface carries a point of a navigation mesh, wherever
    /// the land lies: paths laid on the object itself (ADR 0118).
    pub(crate) fn carries_anywhere(&self, point: Point) -> bool {
        self.carries(point, &|_, _| None)
    }

    /// Whether this surface carries a point of a navigation mesh.
    fn carries(&self, [x, y, z]: Point, ground: &impl Fn(f64, f64) -> Option<f64>) -> bool {
        if x < self.min[0] || x > self.max[0] || y < self.min[1] || y > self.max[1] {
            return false;
        }
        if z < self.min[2] - BELOW || z > self.max[2] + ABOVE {
            return false;
        }
        let Some(members) = self.squares.get(&self.square_of(x, y)) else {
            return false;
        };
        let Some(surface) = members
            .iter()
            .filter_map(|&index| height_in(self.triangles.get(index)?, x, y))
            .filter(|height| *height >= z - ABOVE && *height <= z + BELOW)
            .reduce(f64::max)
        else {
            return false;
        };
        ground(x, y).is_none_or(|ground| surface - ground >= RAISED)
    }

    /// Whether the object of this surface stands in the way of a
    /// character on the paths at `x`, `y`, `z` (ADR 0096): seen from
    /// above, the surface lies over the point, and near it the object
    /// reaches down to less than a character's height above the point and
    /// up to more than a step above it. An arch over a path, a deck high
    /// over the ground or a rug on it does not; a column, a wall or the
    /// foot of a ramp does.
    pub(crate) fn blocks(&self, [x, y, z]: Point) -> bool {
        if !self.covers(x, y, 0.0) {
            return false;
        }
        let (low, high) = self.span_near(x, y, NEAR_POINT);
        low <= z + HEADROOM && high >= z + RAISED
    }

    /// Whether a steep part of this surface, such as a wall, a fence or a
    /// rock face, runs through a triangle of the paths with `corners` at a
    /// character's height: it meets the triangle raised by
    /// [`CROSSING_HEIGHTS`], drawn a tenth towards its middle so that a wall
    /// along an edge does not. A thin wall that the points of
    /// [`Self::blocks_any`] fall beside, or one whose model has no top, is
    /// found this way; ground, a road or a ramp the paths lie on is not
    /// steep and is not.
    pub(crate) fn crosses(&self, corners: [Point; 3]) -> bool {
        let low = corners.iter().map(|c| c[2]).fold(f64::MAX, f64::min);
        let high = corners.iter().map(|c| c[2]).fold(f64::MIN, f64::max);
        let (lowest, highest) = CROSSING_HEIGHTS
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
        let west = corners.iter().map(|c| c[0]).fold(f64::MAX, f64::min);
        let east = corners.iter().map(|c| c[0]).fold(f64::MIN, f64::max);
        let south = corners.iter().map(|c| c[1]).fold(f64::MAX, f64::min);
        let north = corners.iter().map(|c| c[1]).fold(f64::MIN, f64::max);
        if east < self.min[0]
            || west > self.max[0]
            || north < self.min[1]
            || south > self.max[1]
            || self.max[2] < low + lowest
            || self.min[2] > high + highest
        {
            return false;
        }
        let middle = triangle_middle(&corners);
        let drawn = corners.map(|corner| {
            [0, 1, 2].map(|axis| {
                let (on, centre) = (
                    corner.get(axis).copied().unwrap_or_default(),
                    middle.get(axis).copied().unwrap_or_default(),
                );
                centre + (on - centre) * 0.9
            })
        });
        let raised: Vec<[Point; 3]> = CROSSING_HEIGHTS
            .iter()
            .map(|height| drawn.map(|[x, y, z]| [x, y, z + height]))
            .collect();
        let (first, last) = (self.square_of(west, south), self.square_of(east, north));
        let mut seen: HashSet<usize> = HashSet::new();
        for column in first.0..=last.0 {
            for row in first.1..=last.1 {
                for &index in self.squares.get(&(column, row)).into_iter().flatten() {
                    if !seen.insert(index) {
                        continue;
                    }
                    let Some(part) = self.triangles.get(index) else {
                        continue;
                    };
                    if steep(part) && raised.iter().any(|path| triangles_meet(part, path)) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// The same surface without its steep parts that come within `margin`
    /// units, seen from above, of any of `places` (triangles of paths):
    /// where paths run through a model, its parts there are not what
    /// stops a character (an opening, a plant, an overhang), while the rest
    /// of it still is. `None` where nothing is left.
    pub(crate) fn without_steep_near(&self, places: &[[Point; 3]], margin: f64) -> Option<Self> {
        let boxes: Vec<[f64; 4]> = places
            .iter()
            .map(|corners| {
                let (mut west, mut south, mut east, mut north) =
                    (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for [x, y, _] in corners {
                    (west, east) = (west.min(*x), east.max(*x));
                    (south, north) = (south.min(*y), north.max(*y));
                }
                [west - margin, south - margin, east + margin, north + margin]
            })
            .collect();
        let near = |part: &[Point; 3]| {
            let west = part.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
            let east = part.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
            let south = part.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
            let north = part.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
            boxes
                .iter()
                .any(|[w, s, e, n]| east >= *w && west <= *e && north >= *s && south <= *n)
        };
        Self::new(
            self.triangles
                .iter()
                .filter(|part| !(steep(part) && near(part)))
                .copied()
                .collect(),
        )
    }

    /// Whether the object of this surface stands in the way anywhere on a
    /// triangle of the paths with `corners` (see [`Self::blocks`]), tried
    /// at its middle and at points every [`SAMPLE`] units across it.
    pub(crate) fn blocks_any(&self, corners: [Point; 3]) -> bool {
        let low = corners.iter().map(|c| c[2]).fold(f64::MAX, f64::min);
        let high = corners.iter().map(|c| c[2]).fold(f64::MIN, f64::max);
        let outside = |axis: usize| {
            let (min, max) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(min, max), corner| {
                    let value = corner.get(axis).copied().unwrap_or_default();
                    (min.min(value), max.max(value))
                });
            let (own_min, own_max) = (
                self.min.get(axis).copied().unwrap_or_default(),
                self.max.get(axis).copied().unwrap_or_default(),
            );
            max < own_min || min > own_max
        };
        if outside(0) || outside(1) || self.min[2] > high + HEADROOM || self.max[2] < low + RAISED {
            return false;
        }
        let [first, second, third] = corners;
        let longest = [(first, second), (second, third), (third, first)]
            .iter()
            .map(|(from, to)| (to[0] - from[0]).hypot(to[1] - from[1]))
            .fold(0.0, f64::max);
        let middle = [0, 1, 2].map(|axis| {
            corners
                .iter()
                .map(|corner| corner.get(axis).copied().unwrap_or_default())
                .sum::<f64>()
                / 3.0
        });
        let steps = whole_steps(longest / SAMPLE);
        let step = 1.0 / f64::from(steps);
        for along in 0..=steps {
            for across in 0..=(steps - along) {
                let shares = [
                    f64::from(along) * step,
                    f64::from(across) * step,
                    1.0 - f64::from(along + across) * step,
                ];
                // Drawn a tenth towards the middle: an object that only
                // touches an edge does not stand on the triangle.
                let point = [0, 1, 2].map(|axis| {
                    let on = shares
                        .iter()
                        .zip(&corners)
                        .map(|(share, corner)| {
                            share * corner.get(axis).copied().unwrap_or_default()
                        })
                        .sum::<f64>();
                    let centre = middle.get(axis).copied().unwrap_or_default();
                    centre + (on - centre) * 0.9
                });
                if self.blocks(point) {
                    return true;
                }
            }
        }
        self.blocks(middle)
    }

    /// The lowest and highest corner of the triangles of this surface
    /// within `margin` of `x`, `y` seen from above; infinite and negative
    /// infinite without any.
    fn span_near(&self, x: f64, y: f64, margin: f64) -> (f64, f64) {
        let (low, high) = (
            self.square_of(x - margin, y - margin),
            self.square_of(x + margin, y + margin),
        );
        let mut seen: HashSet<usize> = HashSet::new();
        let mut span = (f64::INFINITY, f64::NEG_INFINITY);
        for column in low.0..=high.0 {
            for row in low.1..=high.1 {
                let Some(members) = self.squares.get(&(column, row)) else {
                    continue;
                };
                for &index in members {
                    let Some(triangle) = self.triangles.get(index) else {
                        continue;
                    };
                    if !seen.insert(index) || flat_distance(triangle, x, y) > margin {
                        continue;
                    }
                    for corner in triangle {
                        span = (span.0.min(corner[2]), span.1.max(corner[2]));
                    }
                }
            }
        }
        span
    }

    /// Whether `point` lies inside the solid this surface closes: an odd
    /// number of its faces lie over the point and an odd number under it, in
    /// the column of the point. A path laid in the foundation of a tower is
    /// inside it; one on its top, under a bridge or in a hollow room is not
    /// (faces within a step of the point count as the floor it stands on).
    /// A surface that is only the box of an object whose model was not read
    /// encloses nothing: whether an arch, a hall or an overhang lies under it
    /// is not known, and a path must not be cut for a guess.
    pub(crate) fn encloses(&self, [x, y, z]: Point) -> bool {
        if !self.read {
            return false;
        }
        // A hair off the point, so that a shared edge is not counted twice.
        let (x, y) = (x + 0.0137, y + 0.0071);
        if x < self.min[0]
            || x > self.max[0]
            || y < self.min[1]
            || y > self.max[1]
            || z > self.max[2] - RAISED
            || z < self.min[2]
        {
            return false;
        }
        let Some(members) = self.squares.get(&self.square_of(x, y)) else {
            return false;
        };
        let (mut over, mut under) = (0u32, 0u32);
        for &index in members {
            let Some(height) = self
                .triangles
                .get(index)
                .and_then(|triangle| height_in(triangle, x, y))
            else {
                continue;
            };
            if height > z + RAISED {
                over += 1;
            } else if height < z - RAISED {
                under += 1;
            } else {
                // The floor the point stands on, or a face through it.
                return false;
            }
        }
        over % 2 == 1 && under % 2 == 1
    }

    /// Whether the triangle of paths with `corners` lies inside the solid
    /// this surface closes: at least two of its middle and its three corners
    /// (drawn a tenth towards the middle) do ([`Self::encloses`]).
    pub(crate) fn encloses_triangle(&self, corners: [Point; 3]) -> bool {
        self.enclosed_points(corners) >= 2
    }

    /// How many of the middle of the triangle of paths with `corners` and the
    /// three points near its corners lie inside the solid this surface
    /// closes ([`Self::encloses`]): 0 to 4.
    pub(crate) fn enclosed_points(&self, corners: [Point; 3]) -> usize {
        let middle = [0, 1, 2].map(|axis| {
            corners
                .iter()
                .map(|corner| corner.get(axis).copied().unwrap_or_default())
                .sum::<f64>()
                / 3.0
        });
        let mut inside = usize::from(self.encloses(middle));
        for corner in corners {
            let point = [0, 1, 2].map(|axis| {
                let at = corner.get(axis).copied().unwrap_or_default();
                let centre = middle.get(axis).copied().unwrap_or_default();
                centre + (at - centre) * 0.9
            });
            inside += usize::from(self.encloses(point));
        }
        inside
    }

    /// Every triangle of the surface, by its corners.
    pub(crate) fn triangles(&self) -> &[[Point; 3]] {
        &self.triangles
    }

    /// The least and greatest corners of the box around the surface.
    pub(crate) fn bounds(&self) -> (Point, Point) {
        (self.min, self.max)
    }

    /// The parts of this surface that lie over or under `x`, `y` seen from
    /// above, or within `margin` of it, by their corners: what building
    /// paths looks at for ground and walls (ADR 0118).
    pub(crate) fn parts_near(&self, x: f64, y: f64, margin: f64) -> Vec<[Point; 3]> {
        if x < self.min[0] - margin
            || x > self.max[0] + margin
            || y < self.min[1] - margin
            || y > self.max[1] + margin
        {
            return Vec::new();
        }
        let (low, high) = (
            self.square_of(x - margin, y - margin),
            self.square_of(x + margin, y + margin),
        );
        let mut seen: HashSet<usize> = HashSet::new();
        let mut found = Vec::new();
        for column in low.0..=high.0 {
            for row in low.1..=high.1 {
                for &index in self.squares.get(&(column, row)).into_iter().flatten() {
                    if !seen.insert(index) {
                        continue;
                    }
                    if let Some(part) = self.triangles.get(index)
                        && flat_distance(part, x, y) <= margin
                    {
                        found.push(*part);
                    }
                }
            }
        }
        found
    }

    /// Whether the surface lies over or under `x`, `y`, seen from above,
    /// or within `margin` of it (ADR 0058).
    pub(crate) fn covers(&self, x: f64, y: f64, margin: f64) -> bool {
        if x < self.min[0] - margin
            || x > self.max[0] + margin
            || y < self.min[1] - margin
            || y > self.max[1] + margin
        {
            return false;
        }
        let (low, high) = (
            self.square_of(x - margin, y - margin),
            self.square_of(x + margin, y + margin),
        );
        (low.0..=high.0).any(|column| {
            (low.1..=high.1).any(|row| {
                self.squares.get(&(column, row)).is_some_and(|members| {
                    members.iter().any(|&index| {
                        self.triangles
                            .get(index)
                            .is_some_and(|triangle| flat_distance(triangle, x, y) <= margin)
                    })
                })
            })
        })
    }
}

/// How far `x`, `y` lies from a triangle, seen from above: 0 inside.
#[allow(clippy::many_single_char_names)]
fn flat_distance(corners: &[Point; 3], x: f64, y: f64) -> f64 {
    if height_in(corners, x, y).is_some() {
        return 0.0;
    }
    let [a, b, c] = *corners;
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(from, to)| {
            let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
            let length = dx * dx + dy * dy;
            let along = if length < EPSILON {
                0.0
            } else {
                (((x - from[0]) * dx + (y - from[1]) * dy) / length).clamp(0.0, 1.0)
            };
            (x - from[0] - along * dx).hypot(y - from[1] - along * dy)
        })
        .fold(f64::MAX, f64::min)
}

/// The height of a triangle at `x`, `y`, if the point lies in it seen from
/// above.
fn height_in(corners: &[Point; 3], x: f64, y: f64) -> Option<f64> {
    let [[ax, ay, az], [bx, by, bz], [cx, cy, cz]] = *corners;
    let det = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
    if det.abs() < EPSILON {
        // Standing on its edge: nobody stands on it.
        return None;
    }
    let first = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / det;
    let second = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / det;
    let third = 1.0 - first - second;
    let inside = [first, second, third]
        .iter()
        .all(|share| *share >= -EPSILON);
    inside.then_some(first * az + second * bz + third * cz)
}

/// The heights of the land by worldspace and cell.
pub(crate) struct Ground<'a> {
    cells: HashMap<(&'a RecordId, i32, i32), &'a [i32]>,
    water: HashMap<(&'a RecordId, i32, i32), i32>,
}

impl<'a> Ground<'a> {
    pub(crate) fn new(near: &'a NearHidden) -> Self {
        Self::of_cells(&near.ground)
    }

    /// The heights of the land of `ground`: what the audit of a cell reads
    /// them from.
    pub(crate) fn of_cells(ground: &'a [GroundCell]) -> Self {
        Self {
            cells: ground
                .iter()
                .filter(|cell| cell.heights.len() == GROUND_POINTS * GROUND_POINTS)
                .map(|cell| ((&cell.worldspace, cell.x, cell.y), cell.heights.as_slice()))
                .collect(),
            water: ground
                .iter()
                .filter_map(|cell| Some(((&cell.worldspace, cell.x, cell.y), cell.water?)))
                .collect(),
        }
    }

    /// The height of the water's surface at `x`, `y` in `world`, if the
    /// cell there has water.
    pub(crate) fn water(&self, world: &RecordId, x: f64, y: f64) -> Option<f64> {
        self.water
            .get(&(world, cell_of(x), cell_of(y)))
            .map(|height| f64::from(*height))
    }

    /// The height of the land at `x`, `y` in `world`, between its four
    /// nearest points.
    pub(crate) fn height(&self, world: &RecordId, x: f64, y: f64) -> Option<f64> {
        self.height_and_relief(world, x, y)
            .map(|(height, _)| height)
    }

    /// The height of the land at `x`, `y` in `world` as [`Self::height`],
    /// and the relief of the square of four points it lies in: the least
    /// difference between its highest and lowest point, in game units. The
    /// game draws the land in triangles, not as this blend of four points;
    /// on steep ground the two differ by up to half the relief.
    pub(crate) fn height_and_relief(&self, world: &RecordId, x: f64, y: f64) -> Option<(f64, f64)> {
        let (column, row) = (cell_of(x), cell_of(y));
        let heights = self.cells.get(&(world, column, row))?;
        let local = |value: f64, cell: i32| {
            ((value - f64::from(cell) * f64::from(CELL_SIDE)) / GROUND_STEP).clamp(0.0, 32.0)
        };
        let (east, north) = (local(x, column), local(y, row));
        // The point south-west of it, and how far it lies from there.
        let (point, line) = (whole_index(east).min(31), whole_index(north).min(31));
        let (along, across) = (east - index_value(point), north - index_value(line));
        let at = |point: usize, line: usize| {
            heights
                .get(line * GROUND_POINTS + point)
                .map(|height| f64::from(*height))
        };
        let (south_west, south_east) = (at(point, line)?, at(point + 1, line)?);
        let (north_west, north_east) = (at(point, line + 1)?, at(point + 1, line + 1)?);
        let southern = south_west * (1.0 - along) + south_east * along;
        let northern = north_west * (1.0 - along) + north_east * along;
        let (low, high) = [south_west, south_east, north_west, north_east]
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), corner| {
                (low.min(*corner), high.max(*corner))
            });
        Some((southern * (1.0 - across) + northern * across, high - low))
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_index(value: f64) -> usize {
    // Clamped to 0..=32 here.
    value.floor().clamp(0.0, 32.0) as usize
}

#[allow(clippy::cast_precision_loss)]
fn index_value(index: usize) -> f64 {
    // At most 32.
    index as f64
}

/// The solid parts of some placed objects, as the paths of a place are
/// checked against them: what the relay cuts paths inside of. Objects whose
/// model was not read are not part of it ([`Surface::encloses`]).
///
/// The surfaces are sorted into a grid over the plane, so a question looks
/// at the few solids near the spot and its cost does not grow with the
/// number of objects of a tile.
#[derive(Default)]
pub struct Solids {
    surfaces: Vec<Surface>,
    grid: Grid,
}

impl Solids {
    /// The solids of `objects`, by the collision of their models.
    #[must_use]
    pub fn of(objects: &[Hidden<'_>]) -> Self {
        let surfaces: Vec<Surface> = objects.iter().filter_map(Surface::of_collision).collect();
        let grid = Grid::new(surfaces.iter().map(|surface| {
            let (min, max) = surface.bounds();
            ([min[0], min[1]], [max[0], max[1]])
        }));
        Self { surfaces, grid }
    }

    /// Whether the triangle with `corners` lies inside any of them.
    #[must_use]
    pub fn hold_triangle(&self, corners: [[f64; 3]; 3]) -> bool {
        let fold = |axis: usize, pick: fn(f64, f64) -> f64, start: f64| {
            corners
                .iter()
                .map(|corner| corner.get(axis).copied().unwrap_or_default())
                .fold(start, pick)
        };
        // `encloses` looks a hair beside its points.
        let low = [fold(0, f64::min, f64::MAX), fold(1, f64::min, f64::MAX)];
        let high = [fold(0, f64::max, f64::MIN), fold(1, f64::max, f64::MIN)];
        self.grid
            .near(low, high, 1.0)
            .into_iter()
            .filter_map(|number| self.surfaces.get(number))
            .any(|surface| surface.encloses_triangle(corners))
    }

    /// Whether the point lies inside any of them.
    #[must_use]
    pub fn holds_point(&self, point: [f64; 3]) -> bool {
        // `encloses` looks a hair beside the point.
        let spot = [point[0], point[1]];
        self.grid
            .near(spot, spot, 1.0)
            .into_iter()
            .filter_map(|number| self.surfaces.get(number))
            .any(|surface| surface.encloses(point))
    }

    /// The least and greatest corner of the box around all of them, if any.
    #[must_use]
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        self.surfaces
            .iter()
            .map(Surface::bounds)
            .reduce(|(low, high), (l, h)| {
                (
                    [low[0].min(l[0]), low[1].min(l[1]), low[2].min(l[2])],
                    [high[0].max(h[0]), high[1].max(h[1]), high[2].max(h[2])],
                )
            })
    }

    /// The same question as [`Self::hold_triangle`], asked of every solid
    /// in turn: what the test did before it had a grid, kept for the
    /// measurements and the test that the grid changes no answer.
    #[doc(hidden)]
    #[must_use]
    pub fn hold_triangle_unindexed(&self, corners: [[f64; 3]; 3]) -> bool {
        self.surfaces
            .iter()
            .any(|surface| surface.encloses_triangle(corners))
    }
}

/// The corners of a box: bit 1 of the number picks the larger x, bit 2
/// the larger y, bit 4 the larger z.
fn box_points(min: [i32; 3], max: [i32; 3]) -> Vec<[i32; 3]> {
    (0..8)
        .map(|corner: u8| {
            let pick = |bit: u8, axis: usize| {
                if corner & bit == 0 {
                    min.get(axis).copied().unwrap_or_default()
                } else {
                    max.get(axis).copied().unwrap_or_default()
                }
            };
            [pick(1, 0), pick(2, 1), pick(4, 2)]
        })
        .collect()
}

/// The faces of a box of [`box_points`], two triangles each.
const BOX_TRIANGLES: [[u32; 3]; 12] = [
    [0, 1, 3],
    [0, 3, 2],
    [4, 5, 7],
    [4, 7, 6],
    [0, 1, 5],
    [0, 5, 4],
    [2, 3, 7],
    [2, 7, 6],
    [0, 2, 6],
    [0, 6, 4],
    [1, 3, 7],
    [1, 7, 5],
];

#[cfg(test)]
mod tests {
    use mallet_core::facts::PluginFacts;
    use mallet_core::facts::navmeshes::{Beyond, GroundCell};
    use mallet_core::facts::objects::{BaseKind, ObjectFacts};
    use mallet_core::{ArgValue, NoModSource, Severity};

    use mallet_core::facts::models::CollisionMesh;

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId {
            plugin: plugin.to_lowercase(),
            local_id,
        }
    }

    fn world() -> RecordId {
        id("Skyrim.esm", 0x3C)
    }

    /// A pier of `Docks.esp`: a box 400 units long, 200 wide, its deck
    /// 100 units above where it stands.
    fn pier(local_id: u32, position: [i32; 3]) -> (PlacedObject, BaseObject) {
        let base = BaseObject {
            id: id("Docks.esp", 0x800),
            editor_id: Some("DockPier01".to_owned()),
            name: None,
            model: Some("meshes/docks/pier01.nif".to_owned()),
            kind: BaseKind::Static,
            solid: true,
            natural: false,
            bounds: Bounds {
                min: [-200, -100, 0],
                max: [200, 100, 100],
            },
        };
        let object = PlacedObject {
            id: id("Docks.esp", local_id),
            plugin: "Docks.esp".to_owned(),
            base: base.id.clone(),
            place: Place::Exterior {
                worldspace: world(),
            },
            position,
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        (object, base)
    }

    /// A navigation mesh of two triangles, a square of 100 units around
    /// `centre` at height `z`.
    fn square(plugin: &str, used: bool, centre: [i32; 2], z: i32) -> NavmeshShape {
        let [x, y] = centre;
        NavmeshShape {
            id: id("Skyrim.esm", 0x5000),
            plugin: plugin.to_owned(),
            used,
            place: Place::Exterior {
                worldspace: world(),
            },
            place_name: Some("Tamriel 0,0".to_owned()),
            vertices: vec![
                [x - 50, y - 50, z],
                [x + 50, y - 50, z],
                [x + 50, y + 50, z],
                [x - 50, y + 50, z],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            edges: vec![
                [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(1)],
                [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
            ],
            doors: Vec::new(),
        }
    }

    fn flat_ground(height: i32) -> GroundCell {
        GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![height; GROUND_POINTS * GROUND_POINTS],
            water: None,
        }
    }

    fn count(object: &PlacedObject, bounds: &Bounds, near: &NearHidden) -> Vec<(usize, usize)> {
        let hidden = [Hidden {
            object,
            mesh: None,
            bounds: Some(bounds),
            kind: None,
        }];
        carried(&hidden, near)
            .iter()
            .map(|carried| (carried.navmesh, carried.triangles.len()))
            .collect()
    }

    #[test]
    fn a_path_over_a_raised_deck_runs_over_it() {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        let near = NearHidden {
            navmeshes: vec![
                // On the deck, a little above it.
                square("Docks.esp", true, [1000, 1000], 110),
                // Beside the pier, on the ground.
                square("Skyrim.esm", true, [1500, 1000], 0),
                // Under the pier, far below its deck.
                square("Other.esp", true, [1000, 1000], -300),
            ],
            ground: vec![flat_ground(-200)],
        };
        assert_eq!(count(&object, &base.bounds, &near), vec![(0, 2)]);
    }

    #[test]
    fn only_a_solid_kind_s_box_stands_for_a_model_not_read() {
        // The rule the engine's repair follows too: a static's box, not a
        // tree's or a static collection's.
        let (_, mut base) = pier(0x900, [1000, 1000, 0]);
        assert_eq!(solid_box(Some(&base)), Some(&base.bounds));
        for kind in [
            BaseKind::Tree,
            BaseKind::StaticCollection,
            BaseKind::MovableStatic,
        ] {
            base.kind = kind;
            assert_eq!(solid_box(Some(&base)), None, "{kind:?}");
        }
        assert_eq!(solid_box(None), None);
    }

    #[test]
    fn a_surface_hardly_above_the_ground_carries_nobody() {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        let mut near = NearHidden {
            navmeshes: vec![square("Docks.esp", true, [1000, 1000], 105)],
            ground: vec![flat_ground(90)],
        };
        assert_eq!(count(&object, &base.bounds, &near), vec![]);
        // Without known ground, as inside, the surface counts.
        near.ground.clear();
        assert_eq!(count(&object, &base.bounds, &near), vec![(0, 2)]);
    }

    #[test]
    fn a_flat_object_lies_on_what_carries_it() {
        // A rug, 4 units high: the floor under it carries the path.
        let (object, _) = pier(0x900, [1000, 1000, 0]);
        let rug = Bounds {
            min: [-200, -100, 0],
            max: [200, 100, 4],
        };
        let near = NearHidden {
            navmeshes: vec![square("Docks.esp", true, [1000, 1000], 10)],
            ground: Vec::new(),
        };
        assert_eq!(count(&object, &rug, &near), vec![]);
    }

    #[test]
    fn a_turned_model_carries_where_it_lies() {
        // Turned a quarter, the pier lies 400 units long in y and 200 wide
        // in x, so a path 150 units east of its middle misses it.
        let (mut object, base) = pier(0x900, [1000, 1000, 0]);
        object.rotation = [0, 0, 1571];
        let near = NearHidden {
            navmeshes: vec![
                square("Docks.esp", true, [1000, 1150], 110),
                square("Docks.esp", true, [1150, 1000], 110),
            ],
            ground: Vec::new(),
        };
        assert_eq!(count(&object, &base.bounds, &near), vec![(0, 2)]);
    }

    #[test]
    fn a_model_s_triangles_decide_over_its_box() {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        // Only a ramp from the west end, at height 0, to the east end at
        // height 100.
        let ramp = ModelMesh {
            points: vec![
                [-200, -100, 0],
                [200, -100, 100],
                [200, 100, 100],
                [-200, 100, 0],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            collision: None,
        };
        let near = NearHidden {
            navmeshes: vec![
                square("Docks.esp", true, [1150, 1000], 90),
                square("Docks.esp", true, [850, 1000], 90),
            ],
            ground: Vec::new(),
        };
        let hidden = [Hidden {
            object: &object,
            mesh: Some(&ramp),
            bounds: Some(&base.bounds),
            kind: None,
        }];
        let found: Vec<usize> = carried(&hidden, &near)
            .iter()
            .map(|carried| carried.navmesh)
            .collect();
        assert_eq!(found, vec![0]);
    }

    #[test]
    fn a_model_s_collision_decides_over_what_it_draws() {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        // Drawn as a ramp, but the game stops characters at a flat deck
        // of height 100 along the whole length (ADR 0119).
        let near = || NearHidden {
            navmeshes: vec![
                square("Docks.esp", true, [1150, 1000], 90),
                square("Docks.esp", true, [850, 1000], 90),
            ],
            ground: Vec::new(),
        };
        let mut model = ModelMesh {
            points: vec![
                [-200, -100, 0],
                [200, -100, 100],
                [200, 100, 100],
                [-200, 100, 0],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            collision: None,
        };
        let found = |model: &ModelMesh| -> Vec<usize> {
            let hidden = [Hidden {
                object: &object,
                mesh: Some(model),
                bounds: Some(&base.bounds),
                kind: None,
            }];
            carried(&hidden, &near())
                .iter()
                .map(|carried| carried.navmesh)
                .collect()
        };
        assert_eq!(found(&model), vec![0]);
        model.collision = Some(CollisionMesh {
            points: box_points([-200, -100, 60], [200, 100, 100]),
            triangles: BOX_TRIANGLES.to_vec(),
        });
        assert_eq!(found(&model), vec![0, 1]);
    }

    #[test]
    fn the_ground_of_a_cell_lies_between_its_points() {
        let mut cell = flat_ground(0);
        // The second point of the southern row is 128 units high.
        cell.heights[1] = 128;
        let near = NearHidden {
            navmeshes: Vec::new(),
            ground: vec![cell],
        };
        let ground = Ground::new(&near);
        let height = ground.height(&world(), 64.0, 0.0).unwrap();
        assert!((height - 64.0).abs() < 1e-6);
        assert_eq!(ground.height(&world(), 5000.0, 0.0), None);
    }

    fn facts(hidden: bool) -> Facts {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        Facts {
            plugins: vec![PluginFacts {
                name: "Docks.esp".to_owned(),
                path: GamePath::new("data/Docks.esp"),
                masters: vec!["Skyrim.esm".to_owned()],
                npcs: Vec::new(),
            }],
            objects: ObjectFacts {
                unresolved_game_objects: 0,
                removed_game_objects: Vec::new(),
                placed: vec![object.clone()],
                bases: vec![base],
                place_names: Vec::new(),
            },
            hidden_objects: if hidden { vec![object.id] } else { Vec::new() },
            navmeshes: mallet_core::facts::NavmeshFacts {
                changes: Vec::new(),
                near_hidden: NearHidden {
                    navmeshes: vec![
                        square("Skyrim.esm", false, [1000, 1000], 110),
                        square("Docks.esp", true, [1000, 1000], 110),
                    ],
                    ground: vec![flat_ground(-200)],
                },
                destinations: Vec::new(),
                between: None,
                repaired: None,
            },
            ..Facts::default()
        }
    }

    #[test]
    fn hiding_a_pier_with_a_path_on_it_is_reported() {
        let facts = facts(true);
        let findings = HiddenWalkways.run(&Context::new(&facts, &NoModSource));

        assert_eq!(findings.len(), 1);
        let finding = &findings[0];
        assert_eq!(finding.kind, "patch.hides-walkway");
        assert_eq!(finding.severity, Severity::Warning);
        assert_eq!(finding.args["plugin"], ArgValue::from("Docks.esp"));
        assert_eq!(finding.args["count"], ArgValue::Number(1));
        assert_eq!(finding.args["objects"], ArgValue::from("DockPier01"));
        assert_eq!(finding.args["places"], ArgValue::from("Tamriel 0,0"));
        // Only the version the game uses counts.
        assert_eq!(finding.args["triangles"], ArgValue::Number(2));
        assert_eq!(finding.args["navmeshes"], ArgValue::from("Docks.esp"));
        assert_eq!(
            finding.id.as_str(),
            "patch.hides-walkway:override:file:data/modmallet_swap.ini>file:data/docks.esp"
        );
    }

    #[test]
    fn what_characters_reach_only_over_the_hidden_pier_is_named() {
        let mut facts = facts(true);
        assert_eq!(
            HiddenWalkways.run(&Context::new(&facts, &NoModSource))[0].args["unreachable"],
            ArgValue::Number(0)
        );
        // The path on the pier leads on to the shore, and a bed stands on
        // the pier.
        if let Some(edges) = facts.navmeshes.near_hidden.navmeshes[1].edges.get_mut(0) {
            edges[1] = Beyond::Link {
                navmesh: id("Skyrim.esm", 0x6000),
                triangle: 0,
            };
        }
        facts.navmeshes.destinations = vec![mallet_core::facts::navmeshes::PlacedDestination {
            id: id("Docks.esp", 0x901),
            plugin: "Docks.esp".to_owned(),
            kind: mallet_core::reach::DestinationKind::Furniture,
            name: Some("Bed".to_owned()),
            spoken: false,
            place: Place::Exterior {
                worldspace: world(),
            },
            position: [1000, 1000, 110],
            leads_to: None,
        }];
        let findings = HiddenWalkways.run(&Context::new(&facts, &NoModSource));
        let finding = &findings[0];
        assert_eq!(finding.args["unreachable"], ArgValue::Number(1));
        assert_eq!(finding.args["unreachableNames"], ArgValue::from("Bed"));
        assert_eq!(finding.args["longer"], ArgValue::Number(0));
    }

    #[test]
    fn without_a_patch_nothing_is_reported_or_read() {
        let facts = facts(false);
        assert_eq!(
            HiddenWalkways.run(&Context::new(&facts, &NoModSource)),
            Vec::<Finding>::new()
        );
        assert_eq!(hidden_needs(&facts), HiddenNeeds::default());
    }

    #[test]
    fn the_needs_are_the_model_and_the_cells_the_box_reaches() {
        let mut facts = facts(true);
        // Across the border of cells 0 and 1 in x.
        facts.objects.placed[0].position = [4096, 1000, 0];
        let needs = hidden_needs(&facts);
        assert_eq!(
            needs.models,
            BTreeSet::from(["meshes/docks/pier01.nif".to_owned()])
        );
        assert_eq!(
            needs.worlds,
            BTreeMap::from([(world(), BTreeSet::from([(0, 0), (1, 0)]))])
        );
        assert_eq!(needs.interiors, BTreeSet::new());
        assert_eq!(needs.cut_short, Vec::new());
    }

    #[test]
    fn a_long_object_s_cells_are_all_reached_and_a_boundless_one_is_cut() {
        // Six cells long, standing in the middle of cell 0,0.
        let (object, _) = pier(0x801, [2048, 2048, 0]);
        let long = Bounds {
            min: [-3 * 4096, -100, 0],
            max: [3 * 4096, 100, 100],
        };
        let reached = cells_reached(&Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&long),
            kind: Some(BaseKind::Static),
        });
        assert!(!reached.cut);
        assert_eq!(reached.cells, (-3..=3).map(|x| (x, 0)).collect::<Vec<_>>());
        // A box no object has: followed so far each way, and said to be cut.
        let endless = Bounds {
            min: [-30_000, -100, 0],
            max: [30_000, 100, 100],
        };
        let mut far = object.clone();
        far.scale = 4000;
        let reached = cells_reached(&Hidden {
            object: &far,
            mesh: None,
            bounds: Some(&endless),
            kind: Some(BaseKind::Static),
        });
        assert!(reached.cut);
        assert_eq!(
            reached.cells,
            (-MOST_CELLS_AWAY..=MOST_CELLS_AWAY)
                .map(|x| (x, 0))
                .collect::<Vec<_>>()
        );
        let mut facts = facts(true);
        facts.objects.bases[0].bounds = endless;
        facts.objects.placed[0].scale = 4000;
        let needs = hidden_needs(&facts);
        assert_eq!(needs.cut_short, vec![facts.objects.placed[0].id.clone()]);
    }

    /// A hall: a solid block 400 wide with a cavity 300 wide inside, its walls
    /// and floor and ceiling 50 thick, as the faces of two boxes.
    fn hall() -> ModelMesh {
        let mut points = box_points([-200, -200, 0], [200, 200, 200]);
        points.extend(box_points([-150, -150, 50], [150, 150, 150]));
        let triangles = BOX_TRIANGLES
            .iter()
            .copied()
            .chain(BOX_TRIANGLES.iter().map(|t| t.map(|i| i + 8)))
            .collect();
        ModelMesh {
            points: Vec::new(),
            triangles: Vec::new(),
            collision: Some(CollisionMesh { points, triangles }),
        }
    }

    #[test]
    fn a_hollow_hall_that_was_read_is_closed_in_its_walls_only() {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        let model = hall();
        let hidden = Hidden {
            object: &object,
            mesh: Some(&model),
            bounds: Some(&base.bounds),
            kind: None,
        };
        let surface = Surface::of_collision(&hidden).unwrap();
        assert!(!surface.encloses([1000.0, 1000.0, 100.0]), "in the hall");
        assert!(surface.encloses([1000.0, 1180.0, 100.0]), "in the wall");
        assert!(!surface.encloses([1000.0, 1500.0, 100.0]), "beside it");
    }

    #[test]
    fn the_box_of_a_model_that_was_not_read_closes_nothing() {
        let (object, base) = pier(0x900, [1000, 1000, 0]);
        let hidden = Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&base.bounds),
            kind: None,
        };
        let surface = Surface::of_collision(&hidden).unwrap();
        // Under an arch, a bridge or an overhang the box says solid; it is
        // not known to be.
        assert!(!surface.encloses([1000.0, 1000.0, 50.0]));
        let moved = surface.moved(|[x, y, z]| [x + 10.0, y, z]).unwrap();
        assert!(!moved.encloses([1010.0, 1000.0, 50.0]));
    }
}
