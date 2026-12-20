//! Repairs the paths characters walk on where Mod Mallet's patch hides the
//! objects they ran over (ADR 0058).
//!
//! A navigation mesh that runs over a deck, a pier or a floor piece leaves
//! characters walking on air once the object is hidden (ADR 0051). The
//! repair does three things, in the versions of the meshes the game uses:
//!
//! 1. **It takes out the triangles on the hidden objects.** Nothing leads
//!    onto them or away from them any more, within their mesh or from a
//!    neighbouring one, and a door on them loses its way through. They
//!    keep their numbers, so that links of meshes the repair does not
//!    touch, door triangles and the search grid stay valid (ADR 0052);
//!    the writer also takes them out of the search grid.
//! 2. **It lays new paths on what lies below.** Where an object stood,
//!    the paths on the ground run around it. Once it is hidden there is
//!    ground there: outside the land, inside the floor the object stood
//!    on. The open edges of the paths around the object, at that height,
//!    are joined by new triangles laid over the object's place, through
//!    points on the land every 128 units outside. The new triangles join
//!    those edges, with links where an edge belongs to another mesh; under
//!    water they are marked as water, as the game's own are.
//! 3. **Where nothing walkable lies below, the paths go around.** No
//!    triangle is laid where paths already run, too steep for characters,
//!    away from the hidden object, or where it would join no path at all;
//!    what led onto the cut triangles ends there, and characters find their
//!    way around.
//!
//! The result keeps the triangle representation of the analyses
//! ([`NavmeshShape`]), so that whether everything is still reachable can be
//! checked on it; new triangles are numbered after the old ones.

use std::collections::{BTreeMap, BTreeSet};

use crate::stable::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};
use mallet_core::facts::objects::Place;
use mallet_core::grid::cell_of;

use crate::contact::Point;
use crate::geometry::mesh_vertex as vertex;
use crate::tin::{Tin, orient};
use crate::walkways::{Carried, Ground, Hidden, RAISED, Surface};

mod build;
mod carry;
mod ease;
mod generate;
mod give_back;
mod joints;
mod measure;
mod overlap;
mod pockets;
mod relay;
mod slits;
mod step_across;
mod torn;
mod trim;

pub use crate::navmesh_gen::Timings;
pub use build::Built;
pub(crate) use build::{stood_in, unpathed_ground};
pub use carry::{SLIDE, TOUCH};
pub use generate::triangle_of as triangle_corners;
pub use generate::{
    CreatedMesh, GeneratedQuality, Generation, cells_of_box, cells_with_meshes, generate, join,
    join_swimming,
};
pub use joints::{Joints, count_joints};
pub(crate) use joints::{blocked_by as joints_blocked_by, join_shape};
pub use measure::{Hole, Measured, MeasuredTriangle, land_height, measure, solid_triangles};
pub use overlap::{Overlap, new_over_kept, overlaps_left, without_given_back};
pub use relay::over_swimming;
pub use relay::{
    Knew, REGION_MARGIN, Region, relay, relay_given_back, relay_swimming, relay_thorough,
};
pub use slits::{
    Context as SlitContext, Found as SlitsFound, Left as SlitsLeft, MOST_WIDTH as SLIT_MOST_WIDTH,
    NEAR_ANCHOR as SLIT_NEAR_ANCHOR, Roads, Slit, Survey as SlitSurvey,
    candidates as slit_candidates, decide as decide_slits, lay as lay_slits,
    survey as survey_slits,
};

/// How far from a hidden object, seen from above, new paths are laid and
/// the paths around it are joined, in game units. The Creation Kit keeps
/// its paths some distance from what stands in the way; at Falskaar's
/// harbour up to about 300 units around a ship's hull.
pub const MARGIN: f64 = 320.0;

/// How far above or below the land (outside) or the foot of the hidden
/// object (inside) an edge of the paths around it may lie to be joined.
pub const AT_THE_BASE: f64 = 64.0;

/// How far apart the points on the land are, outside: the land's own
/// spacing.
const LAND_STEP: f64 = 128.0;

/// How far from a hidden object, seen from above, points on the land are
/// laid: new paths reach a little beyond where it stood, and further only
/// to join the paths around.
const LAND_MARGIN: f64 = 64.0;

/// How far apart the points are where the paths are laid anew around a
/// moved object that now stands on them: finer than the land's, so that
/// the paths reach close to it.
const CARVE_STEP: f64 = 64.0;

/// How close to a corner of the paths around a point on the land may lie.
const MIN_SPACING: f64 = 48.0;

/// How far above or below a path that is already there a new triangle
/// would lie on it.
const ON_A_PATH: f64 = 96.0;

/// The least share of a new triangle's slope that points up: about 60
/// degrees of slope, steeper than characters walk.
const MIN_UPWARD: f64 = 0.5;

/// New triangles smaller than this, in square game units, are left out.
const MIN_AREA: f64 = 1.0;

/// Below this, numbers count as zero.
const EPSILON: f64 = 1e-6;

/// What the repair makes of the navigation meshes around hidden objects.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathsRepair {
    /// Every mesh that changes, in the order of [`NearHidden::navmeshes`].
    pub navmeshes: Vec<RepairedNavmesh>,
    /// The areas laid with new triangles, each joined to the paths
    /// around.
    pub laid: Vec<Laid>,
    /// How many hidden objects whose paths were taken out got none laid
    /// below them: characters go around.
    pub bare: usize,
    /// The doors whose triangles are taken out: characters can no longer
    /// step through them.
    pub lost_doors: Vec<RecordId>,
    /// What each moved object carries along, in the order of the moves
    /// given; those that carry nothing are left out (ADR 0096).
    pub carried: Vec<CarriedAlong>,
    /// The door entries that followed a moved door to the triangle in
    /// front of where it now stands.
    pub doors_followed: Vec<DoorFollowed>,
    /// Moved doors whose entries stay where they were: no triangle lies in
    /// front of where the door now stands.
    pub doors_left: Vec<RecordId>,
    /// The doors whose entries were taken out with their triangles and got
    /// a new triangle beside them, where paths were laid anew (package 2C).
    pub doors_reattached: Vec<RecordId>,
    /// How many edges the nets of new triangles could not be made to have:
    /// open edges of the paths around, where the new triangles then do not
    /// join them, and edges of the outline of new ground, where they then
    /// do not follow it. Not a count of faults: floors over each other
    /// cross seen from above. A sign of where to look when new paths do
    /// not join.
    pub unkept: usize,
}

/// An object moved through the plugin of moves (ADR 0060), whose paths
/// are carried along (ADR 0096).
pub struct Moved<'a> {
    /// The object as it stood before the move, with its shape.
    pub object: Hidden<'a>,
    /// How far it goes east, north and up, in game units.
    pub offset: [f64; 3],
    /// How far it turns about the upright axis through its origin, in
    /// degrees, clockwise seen from above as the game counts.
    pub turn: f64,
}

impl Moved<'_> {
    /// Where a point that stood with the object stands after the move.
    pub fn carry(&self, point: Point) -> Point {
        let origin = self.object.object.position.map(f64::from);
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let (x, y) = (point[0] - origin[0], point[1] - origin[1]);
        [
            origin[0] + cos * x + sin * y + self.offset[0],
            origin[1] - sin * x + cos * y + self.offset[1],
            point[2] + self.offset[2],
        ]
    }
}

/// The paths one moved object carries along.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CarriedAlong {
    /// The object, by its place in the moves given.
    pub moved: usize,
    /// How many triangles lie on it and go along.
    pub triangles: usize,
    /// How many edges of those triangles met the paths around before.
    pub seams: usize,
    /// Of those, how many still meet them: the move is too small to open
    /// a gap.
    pub kept: usize,
    /// How many meet the paths around again where they now stand: an edge
    /// they now touch, or new triangles laid between.
    pub rejoined: usize,
    /// How many lead nowhere any more.
    pub open: usize,
}

/// A door entry moved to follow its door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoorFollowed {
    /// The door.
    pub door: RecordId,
    /// The triangle it was on, by its mesh's place in
    /// [`NearHidden::navmeshes`] and its number.
    pub from: (usize, u32),
    /// The triangle it is on now, likewise.
    pub to: (usize, u32),
}

impl PathsRepair {
    /// How many triangles are taken out, in every mesh.
    pub fn removed(&self) -> usize {
        self.navmeshes.iter().map(|mesh| mesh.removed.len()).sum()
    }

    /// How many new triangles are laid, in every mesh.
    pub fn added(&self) -> usize {
        self.navmeshes.iter().map(|mesh| mesh.added.len()).sum()
    }
}

/// One navigation mesh after the repair.
#[derive(Debug, Clone, PartialEq)]
pub struct RepairedNavmesh {
    /// The version the game uses, by its place in [`NearHidden::navmeshes`].
    pub navmesh: usize,
    /// The mesh after the repair. Triangles in [`Self::removed`] keep
    /// their numbers but nothing leads onto them or away from them: they
    /// are no part of the paths. New triangles follow the old ones.
    pub after: NavmeshShape,
    /// The triangles taken out, by number.
    pub removed: BTreeSet<u32>,
    /// The new triangles, by number in [`Self::after`].
    pub added: Vec<u32>,
    /// Of the new triangles, those under water.
    pub water: BTreeSet<u32>,
    /// The triangles carried along with a moved object, by number: they
    /// keep their numbers and stand where the object now stands.
    pub moved: BTreeSet<u32>,
    /// Of the triangles taken out, those a moved object now stands on.
    pub blocked: BTreeSet<u32>,
}

/// An area of new triangles, joined to the paths around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// Where it lies: the worldspace or the cell.
    pub place: Place,
    /// Its middle, in the coordinates of the worldspace or the cell.
    pub centre: Point,
    /// How many new triangles it has.
    pub triangles: usize,
    /// How many edges of the paths around it joins.
    pub joined: usize,
}

/// Repairs the paths over the `hidden` objects: `carried` tells which
/// triangles of which meshes in `near` lie on them (see
/// [`crate::walkways::carried`]). Versions of meshes the game does not use
/// are left alone.
pub fn repair(near: &NearHidden, hidden: &[Hidden<'_>], carried: &[Carried]) -> PathsRepair {
    repair_with_moves(near, hidden, carried, &[], &[], &[])
}

/// What laying new paths needs to know of the moves in one place.
struct Freed<'a> {
    carry: &'a carry::Carry,
    /// The moved objects' surfaces where they stood.
    stood: Vec<&'a Surface>,
    /// Of those, the ones that stood on the ground: where the paths ran
    /// around them, the ground is free now.
    stood_on_ground: Vec<&'a Surface>,
    /// Their surfaces where they stand now.
    stands: Vec<&'a Surface>,
    /// The surfaces of the objects around that stay where they are.
    standing: Vec<&'a Surface>,
}

impl Freed<'_> {
    /// Whether a moved object where it now stands, or an object that
    /// stays, stands in the way at `point`.
    fn blocks(&self, point: Point) -> bool {
        self.stands
            .iter()
            .chain(&self.standing)
            .any(|surface| surface.blocks(point))
    }

    /// Whether a new triangle whose middle is `middle` may be laid in
    /// `place`: near the hidden objects of `under`, where a moved object
    /// stood or in a gap its move opened, and where nothing stands.
    fn allows(&self, under: &[&Surface], place: &Place, middle: Point) -> bool {
        let near = under
            .iter()
            .any(|surface| surface.covers(middle[0], middle[1], MARGIN))
            || carry::freed(self.carry, &self.stood, place, middle);
        near && !self.blocks(middle)
    }

    /// Whether an open edge (mesh, triangle, edge) whose middle is `middle`
    /// may be joined by new triangles: one the move opened, one near the
    /// hidden objects of `under`, or one of the paths around where a moved
    /// object stood. The other open edges of carried triangles are their
    /// sides, which lead nowhere as before.
    fn joins(&self, under: &[&Surface], key: (usize, u32, usize), middle: Point) -> bool {
        self.carry.opened_edges.contains(&key)
            || under
                .iter()
                .any(|surface| surface.covers(middle[0], middle[1], MARGIN))
            || (self.carry.mover((key.0, key.1)).is_none()
                && self
                    .stood
                    .iter()
                    .any(|surface| surface.covers(middle[0], middle[1], carry::FREED)))
    }
}

/// Whether the object of `surface` stood on the ground of `place`: outside
/// on the land under it, inside on the floor at its foot.
fn stood_on_ground(surface: &Surface, place: &Place, ground: &Ground<'_>) -> bool {
    match place {
        Place::Exterior { worldspace } => {
            let land = |x: f64, y: f64| ground.height(worldspace, x, y);
            land_points(&[surface], &land)
                .into_iter()
                .any(|point| surface.covers(point[0], point[1], 0.0) && surface.blocks(point))
        }
        Place::Interior { .. } => {
            let (min, max) = surface.bounds();
            let middle = [
                f64::midpoint(min[0], max[0]),
                f64::midpoint(min[1], max[1]),
                min[2],
            ];
            surface.blocks(middle)
        }
    }
}

/// Repairs the paths over the `hidden` objects as [`repair`] does, and
/// carries the paths on the `moved` objects along with them (ADR 0096):
/// `carried_moved` tells which triangles lie on them where they stood,
/// as [`crate::walkways::carried`] finds them for the moved objects.
///
/// - The triangles on a moved object go with it: their corners are moved
///   and turned as the object is, they keep their numbers, and they lead
///   onto each other as before. Where they met the paths around, they
///   still do if the move shifts that edge by no more than [`TOUCH`];
///   else that edge leads nowhere, on both sides, until step 4 joins it.
/// - The triangles of the paths around that a moved object now stands on
///   (see `Surface::blocks`) are taken out, as for a hidden object.
/// - A moved door's entries follow it to the triangle in front of where
///   it now stands.
/// - New paths are laid on the ground where the moved objects stood and
///   between the edges at the height of the ground that the move opened,
///   as under hidden objects; edges the carried triangles now touch are
///   joined.
///
/// A triangle on a hidden object is taken out even if a moved one carries
/// it as well.
pub fn repair_with_moves(
    near: &NearHidden,
    hidden: &[Hidden<'_>],
    carried: &[Carried],
    moved: &[Moved<'_>],
    carried_moved: &[Carried],
    standing: &[Hidden<'_>],
) -> PathsRepair {
    let mut work = Work::new(near);
    let mut stripped: BTreeSet<usize> = BTreeSet::new();
    for carried in carried {
        if near
            .navmeshes
            .get(carried.navmesh)
            .is_some_and(|shape| shape.used)
            && !carried.triangles.is_empty()
        {
            stripped.insert(carried.hidden);
            work.removed
                .entry(carried.navmesh)
                .or_default()
                .extend(carried.triangles.iter().copied());
        }
    }
    let ground = Ground::new(near);
    let stood: Vec<Option<Surface>> = moved.iter().map(|each| Surface::of(&each.object)).collect();
    let stands: Vec<Option<Surface>> = moved
        .iter()
        .zip(&stood)
        .map(|(each, surface)| surface.as_ref()?.moved(|point| each.carry(point)))
        .collect();
    let mut carry = carry::Carry::new(&work, moved, carried_moved);
    work.block(&mut carry, moved, &stands);
    work.cut();
    work.carry(&mut carry, moved);

    // New paths are laid only where paths were taken out: under the
    // objects that carried them. A hidden rock nobody walked over needs
    // no path where it stood. Where a moved object stood, the ground is
    // free; where it stands now, nothing is laid.
    let surfaces: Vec<(usize, &Place, Surface)> = hidden
        .iter()
        .enumerate()
        .filter(|(index, _)| stripped.contains(index))
        .filter_map(|(index, object)| Some((index, &object.object.place, Surface::of(object)?)))
        .collect();
    let mut places: BTreeSet<&Place> = surfaces.iter().map(|(_, place, _)| *place).collect();
    places.extend(
        moved
            .iter()
            .zip(&stood)
            .filter(|(_, surface)| surface.is_some())
            .map(|(each, _)| &each.object.object.place),
    );
    let staying: Vec<(&Place, Surface)> = standing
        .iter()
        .filter_map(|object| Some((&object.object.place, Surface::of(object)?)))
        .collect();
    let mut laid = Vec::new();
    for place in places {
        let under: Vec<&Surface> = surfaces
            .iter()
            .filter(|(_, at, _)| *at == place)
            .map(|(_, _, surface)| surface)
            .collect();
        let mut freed = Freed {
            carry: &carry,
            stood: Vec::new(),
            stood_on_ground: Vec::new(),
            stands: Vec::new(),
            standing: staying
                .iter()
                .filter(|(at, _)| *at == place)
                .map(|(_, surface)| surface)
                .collect(),
        };
        for ((each, before), after) in moved.iter().zip(&stood).zip(&stands) {
            if &each.object.object.place != place {
                continue;
            }
            if let Some(before) = before {
                freed.stood.push(before);
                if stood_on_ground(before, place, &ground) {
                    freed.stood_on_ground.push(before);
                }
            }
            freed.stands.extend(after);
        }
        let with_moves = (!freed.stood.is_empty()).then_some(&freed);
        laid.extend(work.lay_place(place, &under, with_moves, &ground));
    }
    // The objects stripped of paths that got none laid below them.
    let bare = surfaces
        .iter()
        .filter(|(index, place, surface)| {
            stripped.contains(index) && !work.laid_under(place, surface)
        })
        .count()
        + stripped
            .iter()
            .filter(|index| !surfaces.iter().any(|(known, _, _)| known == *index))
            .count();
    let carried = work.carried_along(&carry);
    work.finish(laid, bare, carried, carry)
}

/// As [`repair`], knowing which triangles of each mesh of `near` the plugins
/// flag as water (`swimming`, by the number of the mesh): the new triangles
/// laid where a swimming triangle was taken out are water too.
pub fn repair_swimming(
    near: &NearHidden,
    hidden: &[Hidden<'_>],
    carried: &[Carried],
    swimming: &[BTreeSet<u32>],
) -> PathsRepair {
    let mut repair = repair(near, hidden, carried);
    let swum = relay::swimming_taken_out(near, &repair, swimming);
    relay::mark_swimming_repair(&mut repair, &swum);
    repair
}

/// As [`repair_with_moves`], knowing which triangles of each mesh of `near`
/// the plugins flag as water (`swimming`, by the number of the mesh):
/// characters swim there, and the new triangles laid where a swimming
/// triangle was taken out are water too (a carried triangle keeps its flag,
/// as it keeps its number).
pub fn repair_with_moves_swimming(
    near: &NearHidden,
    hidden: &[Hidden<'_>],
    carried: &[Carried],
    moved: &[Moved<'_>],
    carried_moved: &[Carried],
    standing: &[Hidden<'_>],
    swimming: &[BTreeSet<u32>],
) -> PathsRepair {
    let mut repair = repair_with_moves(near, hidden, carried, moved, carried_moved, standing);
    let mut swum = relay::swimming_taken_out(near, &repair, swimming);
    swum.extend(carry::swimming_moved(near, carried_moved, swimming));
    relay::mark_swimming_repair(&mut repair, &swum);
    repair
}

/// The meshes being repaired: copies of those that change.
struct Work<'a> {
    near: &'a NearHidden,
    /// The versions the game uses, by mesh.
    used: HashMap<&'a RecordId, usize>,
    /// Copies of the meshes that change, by their place in `near`.
    changed: BTreeMap<usize, NavmeshShape>,
    removed: BTreeMap<usize, BTreeSet<u32>>,
    added: BTreeMap<usize, Vec<u32>>,
    water: BTreeMap<usize, BTreeSet<u32>>,
    lost_doors: BTreeSet<RecordId>,
    /// Of the triangles taken out, those a moved object now stands on.
    blocked: BTreeMap<usize, BTreeSet<u32>>,
    /// How many open edges the nets of new triangles could not be made to
    /// have ([`PathsRepair::unkept`]).
    unkept: usize,
}

impl<'a> Work<'a> {
    fn new(near: &'a NearHidden) -> Self {
        Self {
            near,
            used: near
                .navmeshes
                .iter()
                .enumerate()
                .filter(|(_, shape)| shape.used)
                .map(|(index, shape)| (&shape.id, index))
                .collect(),
            changed: BTreeMap::new(),
            removed: BTreeMap::new(),
            added: BTreeMap::new(),
            water: BTreeMap::new(),
            lost_doors: BTreeSet::new(),
            blocked: BTreeMap::new(),
            unkept: 0,
        }
    }

    /// The mesh as it is now.
    fn shape(&self, index: usize) -> Option<&NavmeshShape> {
        self.changed
            .get(&index)
            .or_else(|| self.near.navmeshes.get(index))
    }

    /// The mesh, to be changed.
    fn edit(&mut self, index: usize) -> Option<&mut NavmeshShape> {
        if !self.changed.contains_key(&index) {
            let shape = self.near.navmeshes.get(index)?.clone();
            self.changed.insert(index, shape);
        }
        self.changed.get_mut(&index)
    }

    fn is_removed(&self, index: usize, triangle: u32) -> bool {
        self.removed
            .get(&index)
            .is_some_and(|removed| removed.contains(&triangle))
    }

    /// The meshes the game uses in `place`, in the order of `near`.
    fn used_in(&self, place: &Place) -> Vec<usize> {
        let mut meshes: Vec<usize> = self
            .used
            .values()
            .copied()
            .filter(|index| {
                self.near
                    .navmeshes
                    .get(*index)
                    .is_some_and(|shape| &shape.place == place)
            })
            .collect();
        meshes.sort_unstable();
        meshes
    }

    /// Takes the triangles in `removed` out of the paths.
    fn cut(&mut self) {
        let cut_ids: HashMap<RecordId, BTreeSet<u32>> = self
            .removed
            .iter()
            .filter_map(|(index, triangles)| {
                Some((
                    self.near.navmeshes.get(*index)?.id.clone(),
                    triangles.clone(),
                ))
            })
            .collect();
        let mut used: Vec<usize> = self.used.values().copied().collect();
        used.sort_unstable();
        for index in used {
            let own = self.removed.get(&index).cloned().unwrap_or_default();
            let Some(shape) = self.shape(index) else {
                continue;
            };
            let leads_onto_cut = |beyond: &Beyond| match beyond {
                Beyond::Nothing => false,
                Beyond::Triangle(other) => own.contains(other),
                Beyond::Link { navmesh, triangle } => cut_ids
                    .get(navmesh)
                    .is_some_and(|cut| cut.contains(triangle)),
            };
            let touched = !own.is_empty() || shape.edges.iter().flatten().any(leads_onto_cut);
            if !touched {
                continue;
            }
            let Some(shape) = self.edit(index) else {
                continue;
            };
            for (number, edges) in (0u32..).zip(shape.edges.iter_mut()) {
                for edge in edges.iter_mut() {
                    if own.contains(&number) || leads_onto_cut(edge) {
                        *edge = Beyond::Nothing;
                    }
                }
            }
            let mut lost = Vec::new();
            shape.doors.retain(|(triangle, door)| {
                let keep = !own.contains(triangle);
                if !keep {
                    lost.push(door.clone());
                }
                keep
            });
            self.lost_doors.extend(lost);
        }
    }

    /// Lays new paths under the hidden objects in `place`, whose surfaces
    /// are `under`, joined to the paths around them; and, with `moves`,
    /// where moved objects stood and between the edges their move opened
    /// (ADR 0096), but nowhere a moved object now stands or another
    /// object stays.
    fn lay_place(
        &mut self,
        place: &Place,
        under: &[&Surface],
        moves: Option<&Freed<'_>>,
        ground: &Ground<'_>,
    ) -> Vec<Laid> {
        let world = match place {
            Place::Exterior { worldspace } => Some(worldspace),
            Place::Interior { .. } => None,
        };
        let land = |x: f64, y: f64| world.and_then(|world| ground.height(world, x, y));
        let mut footprints: Vec<&Surface> = under.to_vec();
        let mut land_under: Vec<&Surface> = under.to_vec();
        if let Some(moves) = moves {
            footprints.extend(moves.stood.iter().copied());
            footprints.extend(moves.stands.iter().copied());
            land_under.extend(moves.stood_on_ground.iter().copied());
        }
        let footprints = footprints.as_slice();
        let allowed = |middle: Point| moves.is_none_or(|moves| moves.allows(under, place, middle));
        let joins = |key: (usize, u32, usize), middle: Point| {
            moves.is_none_or(|moves| moves.joins(under, key, middle))
        };
        let opened = |key: (usize, u32, usize)| {
            moves.is_some_and(|moves| moves.carry.opened_edges.contains(&key))
        };
        let carved =
            |point: Point| moves.is_some_and(|moves| carry::in_carved(moves.carry, place, point));
        let edges = self.open_edges(place, footprints, &land, &joins, &opened);
        let paths = self.paths_near(place, footprints);

        // The corners of the open edges, once each, and the points on the
        // land between them.
        let mut points: Vec<Point> = Vec::new();
        let mut known: HashMap<[i32; 3], usize> = HashMap::default();
        let mut ends = Vec::with_capacity(edges.len());
        for edge in &edges {
            let mut index_of = |point: Point| {
                *known.entry(whole_point(point)).or_insert_with(|| {
                    points.push(point);
                    points.len() - 1
                })
            };
            ends.push((index_of(edge.from), index_of(edge.to)));
        }
        for point in inner_points(place, world.is_some(), &land_under, &land, moves) {
            let crowded = points
                .iter()
                .any(|other| (other[0] - point[0]).hypot(other[1] - point[1]) < MIN_SPACING);
            let blocked = moves.is_some_and(|moves| moves.blocks(point));
            if !crowded && !blocked && !on_a_path(&paths, point) {
                points.push(point);
            }
        }
        let Some(mut tin) = Tin::new(points) else {
            return Vec::new();
        };
        // An open edge the net cannot have (it crosses one kept before)
        // gets no new triangle beside it: counted, so that it is known.
        // One whose ends are the same point is no edge to have.
        for (from, to) in &ends {
            if from != to && !tin.keep(*from, *to) {
                self.unkept += 1;
            }
        }
        tin.even_out();

        // The sides of the paths around, by the directed edge a new
        // triangle beyond them has.
        let sides: HashMap<(usize, usize), &OpenEdge> = ends
            .iter()
            .zip(&edges)
            .map(|(&(from, to), edge)| ((from, to), edge))
            .collect();
        let kept: Vec<[usize; 3]> = tin
            .triangles()
            .into_iter()
            .filter(|triangle| {
                worth_laying(&tin.points, triangle, footprints, &sides, &paths, &carved)
                    && corners_of(&tin.points, triangle)
                        .is_some_and(|corners| allowed(centroid(&corners)))
            })
            .collect();
        // Only areas that join the paths around: others nobody reaches.
        let groups = joined_groups(&kept, &sides);
        let mut areas = Vec::new();
        for group in groups {
            let triangles: Vec<[usize; 3]> = group
                .iter()
                .filter_map(|index| kept.get(*index).copied())
                .collect();
            let joined = triangles
                .iter()
                .flat_map(directed_edges)
                .filter(|edge| sides.contains_key(edge))
                .count();
            let middles: Vec<Point> = triangles
                .iter()
                .filter_map(|triangle| Some(centroid(&corners_of(&tin.points, triangle)?)))
                .collect();
            self.lay(
                place,
                &tin.points,
                &triangles,
                &sides,
                world.map(|world| (world, ground)),
            );
            areas.push(Laid {
                place: place.clone(),
                centre: centroid(&middles),
                triangles: triangles.len(),
                joined,
            });
        }
        areas
    }

    /// The open edges of the paths in `place` near the hidden objects, at
    /// the height of what they stood on, each turned so that the open side
    /// lies on its left.
    fn open_edges(
        &self,
        place: &Place,
        footprints: &[&Surface],
        land: &dyn Fn(f64, f64) -> Option<f64>,
        joins: &dyn Fn((usize, u32, usize), Point) -> bool,
        opened: &dyn Fn((usize, u32, usize)) -> bool,
    ) -> Vec<OpenEdge> {
        let at_the_base = |[x, y, z]: Point| match land(x, y) {
            Some(ground) => (z - ground).abs() <= AT_THE_BASE,
            None => footprints.iter().any(|surface| {
                let (min, max) = surface.bounds();
                x >= min[0] - MARGIN
                    && x <= max[0] + MARGIN
                    && y >= min[1] - MARGIN
                    && y <= max[1] + MARGIN
                    && z >= min[2] - AT_THE_BASE
                    && z <= min[2] + AT_THE_BASE + RAISED
            }),
        };
        let mut found = Vec::new();
        for index in self.used_in(place) {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            for (number, (corners, edges)) in (0u32..).zip(shape.triangles.iter().zip(&shape.edges))
            {
                if self.is_removed(index, number) {
                    continue;
                }
                for (edge, beyond) in edges.iter().enumerate() {
                    if *beyond != Beyond::Nothing {
                        continue;
                    }
                    let (Some(&start), Some(&end)) =
                        (corners.get(edge), corners.get((edge + 1) % 3))
                    else {
                        continue;
                    };
                    let (Some(from), Some(to)) = (vertex(shape, start), vertex(shape, end)) else {
                        continue;
                    };
                    let middle = midpoint(from, to);
                    let near_hidden = footprints
                        .iter()
                        .any(|surface| surface.covers(middle[0], middle[1], MARGIN))
                        || opened((index, number, edge));
                    if !near_hidden
                        || !at_the_base(from)
                        || !at_the_base(to)
                        || !joins((index, number, edge), middle)
                    {
                        continue;
                    }
                    // The triangle lies left of its edge; the open side right.
                    found.push(OpenEdge {
                        navmesh: index,
                        triangle: number,
                        edge,
                        from: to,
                        to: from,
                        from_vertex: end,
                        to_vertex: start,
                    });
                }
            }
        }
        found
    }

    /// The triangles of the paths in `place` that stay, near the hidden
    /// objects.
    fn paths_near(&self, place: &Place, footprints: &[&Surface]) -> Vec<[Point; 3]> {
        let reach = 2.0 * MARGIN;
        let near = |point: Point| {
            footprints.iter().any(|surface| {
                let (min, max) = surface.bounds();
                point[0] >= min[0] - reach
                    && point[0] <= max[0] + reach
                    && point[1] >= min[1] - reach
                    && point[1] <= max[1] + reach
            })
        };
        let mut found = Vec::new();
        for index in self.used_in(place) {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            for (number, corners) in (0u32..).zip(&shape.triangles) {
                if self.is_removed(index, number) {
                    continue;
                }
                let (Some(a), Some(b), Some(c)) = (
                    vertex(shape, corners[0]),
                    vertex(shape, corners[1]),
                    vertex(shape, corners[2]),
                ) else {
                    continue;
                };
                if near(a) || near(b) || near(c) {
                    found.push([a, b, c]);
                }
            }
        }
        found
    }

    /// Writes the new triangles into the meshes, joined to the `sides` of
    /// the paths around and to each other.
    fn lay(
        &mut self,
        place: &Place,
        points: &[Point],
        triangles: &[[usize; 3]],
        sides: &HashMap<(usize, usize), &OpenEdge>,
        water: Option<(&RecordId, &Ground<'_>)>,
    ) {
        let owners = self.owners(place, points, triangles, sides);
        // Numbers of the new triangles.
        let mut numbers = Vec::with_capacity(triangles.len());
        let mut next: BTreeMap<usize, u32> = BTreeMap::new();
        for owner in &owners {
            let number = match next.get(owner) {
                Some(number) => *number,
                None => self
                    .shape(*owner)
                    .and_then(|shape| u32::try_from(shape.triangles.len()).ok())
                    .unwrap_or(u32::MAX),
            };
            numbers.push(number);
            next.insert(*owner, number.saturating_add(1));
        }
        // The vertices the meshes already have at the corners.
        let mut vertices: HashMap<(usize, usize), u32> = HashMap::default();
        let mut ordered: Vec<(&(usize, usize), &&OpenEdge)> = sides.iter().collect();
        ordered.sort_by_key(|(ends, _)| **ends);
        for (&(from, to), side) in ordered {
            vertices.insert((side.navmesh, from), side.from_vertex);
            vertices.insert((side.navmesh, to), side.to_vertex);
        }
        // Which new triangle lies beyond each directed edge.
        let mut beyond_edge: HashMap<(usize, usize), usize> = HashMap::default();
        for (index, triangle) in triangles.iter().enumerate() {
            for edge in directed_edges(triangle) {
                beyond_edge.insert(edge, index);
            }
        }
        let ids: BTreeMap<usize, RecordId> = owners
            .iter()
            .chain(sides.values().map(|side| &side.navmesh))
            .filter_map(|index| Some((*index, self.shape(*index)?.id.clone())))
            .collect();
        let beyond = |from: usize, to: usize, triangle: u32| -> Option<Beyond> {
            if from == to {
                Some(Beyond::Triangle(triangle))
            } else {
                Some(Beyond::Link {
                    navmesh: ids.get(&to)?.clone(),
                    triangle,
                })
            }
        };

        for ((triangle, owner), number) in triangles.iter().zip(&owners).zip(&numbers) {
            let mut corners = [0u32; 3];
            for (slot, point) in corners.iter_mut().zip(triangle) {
                if let Some(vertex) = vertices.get(&(*owner, *point)) {
                    *slot = *vertex;
                    continue;
                }
                let at = points.get(*point).copied().unwrap_or_default();
                let Some(shape) = self.edit(*owner) else {
                    continue;
                };
                let vertex = u32::try_from(shape.vertices.len()).unwrap_or(u32::MAX);
                shape.vertices.push(whole_point(at));
                vertices.insert((*owner, *point), vertex);
                *slot = vertex;
            }
            let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
            for (slot, (a, b)) in edges.iter_mut().zip(directed_edges(triangle)) {
                if let Some(other) = beyond_edge.get(&(b, a)) {
                    if let (Some(other_owner), Some(other_number)) =
                        (owners.get(*other), numbers.get(*other))
                        && let Some(link) = beyond(*owner, *other_owner, *other_number)
                    {
                        *slot = link;
                    }
                } else if let Some(side) = sides.get(&(a, b)) {
                    if let Some(link) = beyond(*owner, side.navmesh, side.triangle) {
                        *slot = link;
                    }
                    if let Some(back) = beyond(side.navmesh, *owner, *number)
                        && let Some(shape) = self.edit(side.navmesh)
                        && let Some(old) = usize::try_from(side.triangle)
                            .ok()
                            .and_then(|index| shape.edges.get_mut(index))
                            .and_then(|edges| edges.get_mut(side.edge))
                    {
                        *old = back;
                    }
                }
            }
            let in_water = water.is_some_and(|(world, ground)| {
                corners_of(points, triangle).is_some_and(|corners| {
                    let [x, y, z] = centroid(&corners);
                    ground.water(world, x, y).is_some_and(|surface| z < surface)
                })
            });
            let Some(shape) = self.edit(*owner) else {
                continue;
            };
            shape.triangles.push(corners);
            shape.edges.push(edges);
            self.added.entry(*owner).or_default().push(*number);
            if in_water {
                self.water.entry(*owner).or_default().insert(*number);
            }
        }
    }

    /// Which mesh each new triangle goes into. Outside, a mesh of the
    /// cell its middle lies in, the one that has the most edges it joins;
    /// inside, and where the cell has none, the mesh with the most such
    /// edges.
    fn owners(
        &self,
        place: &Place,
        points: &[Point],
        triangles: &[[usize; 3]],
        sides: &HashMap<(usize, usize), &OpenEdge>,
    ) -> Vec<usize> {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for side in sides.values() {
            *counts.entry(side.navmesh).or_default() += 1;
        }
        let most = counts
            .iter()
            .max_by_key(|(index, count)| (**count, std::cmp::Reverse(**index)))
            .map_or(0, |(index, _)| *index);
        let outside = matches!(place, Place::Exterior { .. });
        // The meshes of each outside cell, by the cell of their middle.
        let mut by_cell: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        if outside {
            for index in self.used_in(place) {
                if let Some(cell) = self.shape(index).and_then(cell_of_mesh) {
                    by_cell.entry(cell).or_default().push(index);
                }
            }
        }
        triangles
            .iter()
            .map(|triangle| {
                let Some(corners) = corners_of(points, triangle) else {
                    return most;
                };
                let [x, y, _] = centroid(&corners);
                let Some(meshes) = by_cell.get(&(cell_of(x), cell_of(y))) else {
                    return most;
                };
                meshes
                    .iter()
                    .max_by_key(|index| {
                        (
                            counts.get(*index).copied().unwrap_or_default(),
                            self.shape(**index).map_or(0, |shape| shape.triangles.len()),
                        )
                    })
                    .copied()
                    .unwrap_or(most)
            })
            .collect()
    }

    /// Whether new triangles were laid under `surface` in `place`.
    fn laid_under(&self, place: &Place, surface: &Surface) -> bool {
        self.added.iter().any(|(index, numbers)| {
            let Some(shape) = self.shape(*index) else {
                return false;
            };
            &shape.place == place
                && numbers.iter().any(|number| {
                    let Some(corners) = usize::try_from(*number)
                        .ok()
                        .and_then(|number| shape.triangles.get(number))
                    else {
                        return false;
                    };
                    let points: Vec<Point> = corners
                        .iter()
                        .filter_map(|corner| vertex(shape, *corner))
                        .collect();
                    let [x, y, _] = centroid(&points);
                    surface.covers(x, y, 0.0)
                })
        })
    }

    fn finish(
        self,
        laid: Vec<Laid>,
        bare: usize,
        carried: Vec<CarriedAlong>,
        carry: carry::Carry,
    ) -> PathsRepair {
        let Self {
            changed,
            mut removed,
            mut added,
            mut water,
            lost_doors,
            mut blocked,
            unkept,
            ..
        } = self;
        let carry::Carry {
            mut on,
            doors_followed,
            doors_left,
            ..
        } = carry;
        PathsRepair {
            navmeshes: changed
                .into_iter()
                .map(|(navmesh, after)| RepairedNavmesh {
                    navmesh,
                    after,
                    removed: removed.remove(&navmesh).unwrap_or_default(),
                    added: added.remove(&navmesh).unwrap_or_default(),
                    water: water.remove(&navmesh).unwrap_or_default(),
                    moved: on
                        .remove(&navmesh)
                        .map_or_else(BTreeSet::new, |on| on.into_keys().collect()),
                    blocked: blocked.remove(&navmesh).unwrap_or_default(),
                })
                .collect(),
            laid,
            bare,
            lost_doors: lost_doors.into_iter().collect(),
            carried,
            doors_followed,
            doors_left,
            doors_reattached: Vec::new(),
            unkept,
        }
    }
}

/// An open edge of the paths, turned so that its open side lies on its
/// left.
#[derive(Debug, Clone)]
struct OpenEdge {
    navmesh: usize,
    triangle: u32,
    /// Which edge of the triangle it is.
    edge: usize,
    from: Point,
    to: Point,
    /// The vertices of `from` and `to` in the mesh.
    from_vertex: u32,
    to_vertex: u32,
}

/// Whether a new triangle through `points` is worth laying: large enough,
/// not too steep, near the hidden objects with all its corners and its
/// edges but those of the paths around (so no long slivers out to far
/// corners), and not on a path that is there already.
fn worth_laying(
    points: &[Point],
    triangle: &[usize; 3],
    footprints: &[&Surface],
    sides: &HashMap<(usize, usize), &OpenEdge>,
    paths: &[[Point; 3]],
    also_near: &dyn Fn(Point) -> bool,
) -> bool {
    let Some(corners) = corners_of(points, triangle) else {
        return false;
    };
    let [a, b, c] = corners;
    let middle = centroid(&corners);
    let near_hidden = |point: Point| {
        footprints
            .iter()
            .any(|surface| surface.covers(point[0], point[1], MARGIN))
            || also_near(point)
    };
    let edges_near = directed_edges(triangle).iter().all(|&(u, v)| {
        sides.contains_key(&(u, v))
            || points
                .get(u)
                .zip(points.get(v))
                .is_some_and(|(pu, pv)| near_hidden(midpoint(*pu, *pv)))
    });
    orient(a, b, c) / 2.0 >= MIN_AREA
        && upward(corners) >= MIN_UPWARD
        && corners.iter().all(|corner| near_hidden(*corner))
        && near_hidden(middle)
        && edges_near
        && !on_a_path(paths, middle)
        && ![(a, b), (b, c), (c, a)]
            .iter()
            .any(|(u, v)| on_a_path(paths, midpoint(*u, *v)))
}

/// The points between the open edges where new paths are laid in `place`:
/// outside on the land under `land_under`, and where a moved object now
/// stands on the paths, on the plane of what was taken out (ADR 0096), so
/// that they are laid anew around it.
fn inner_points(
    place: &Place,
    outside: bool,
    land_under: &[&Surface],
    land: &dyn Fn(f64, f64) -> Option<f64>,
    moves: Option<&Freed<'_>>,
) -> Vec<Point> {
    let mut inner = if outside {
        land_points(land_under, land)
    } else {
        Vec::new()
    };
    if let Some(moves) = moves {
        inner.extend(carry::carved_points(moves.carry, place, CARVE_STEP));
    }
    inner
}

/// Points on the land every [`LAND_STEP`] units under the `footprints`,
/// outside.
fn land_points(footprints: &[&Surface], land: &dyn Fn(f64, f64) -> Option<f64>) -> Vec<Point> {
    let mut seen: HashSet<(i64, i64)> = HashSet::default();
    let mut found = Vec::new();
    for surface in footprints {
        let (min, max) = surface.bounds();
        let first = |value: f64| (value / LAND_STEP).floor();
        let (west, south) = (first(min[0] - MARGIN), first(min[1] - MARGIN));
        let (east, north) = (first(max[0] + MARGIN) + 1.0, first(max[1] + MARGIN) + 1.0);
        let mut column = west;
        while column <= east {
            let mut row = south;
            while row <= north {
                let (x, y) = (column * LAND_STEP, row * LAND_STEP);
                if seen.insert((whole(column), whole(row)))
                    && surface.covers(x, y, LAND_MARGIN)
                    && let Some(height) = land(x, y)
                {
                    found.push([x, y, height]);
                }
                row += 1.0;
            }
            column += 1.0;
        }
    }
    found
}

/// Whether `point` lies on one of `paths`, seen from above and within a
/// step in height.
fn on_a_path(paths: &[[Point; 3]], point: Point) -> bool {
    paths.iter().any(|[a, b, c]| {
        let inside = orient(*a, *b, point) > EPSILON
            && orient(*b, *c, point) > EPSILON
            && orient(*c, *a, point) > EPSILON;
        inside
            && height_in(*a, *b, *c, point)
                .is_some_and(|height| (height - point[2]).abs() < ON_A_PATH)
    })
}

/// The height of the plane through a triangle at a point, seen from
/// above.
fn height_in(a: Point, b: Point, c: Point, point: Point) -> Option<f64> {
    let total = orient(a, b, c);
    if total.abs() < EPSILON {
        return None;
    }
    let first = orient(b, c, point) / total;
    let second = orient(c, a, point) / total;
    let third = 1.0 - first - second;
    Some(first * a[2] + second * b[2] + third * c[2])
}

/// The groups of `triangles` that hang together, as lists of their places
/// in `triangles`, each in rising order.
fn groups_of(triangles: &[[usize; 3]]) -> Vec<Vec<usize>> {
    let mut beyond_edge: HashMap<(usize, usize), usize> = HashMap::default();
    for (index, triangle) in triangles.iter().enumerate() {
        for edge in directed_edges(triangle) {
            beyond_edge.insert(edge, index);
        }
    }
    let mut group_of = vec![usize::MAX; triangles.len()];
    let mut groups = Vec::new();
    for start in 0..triangles.len() {
        if group_of.get(start).copied() != Some(usize::MAX) {
            continue;
        }
        let number = groups.len();
        let mut members = Vec::new();
        let mut stack = vec![start];
        while let Some(index) = stack.pop() {
            match group_of.get_mut(index) {
                Some(slot) if *slot == usize::MAX => *slot = number,
                _ => continue,
            }
            members.push(index);
            let Some(triangle) = triangles.get(index) else {
                continue;
            };
            for (a, b) in directed_edges(triangle) {
                if let Some(other) = beyond_edge.get(&(b, a)) {
                    stack.push(*other);
                }
            }
        }
        members.sort_unstable();
        groups.push(members);
    }
    groups
}

/// Whether one of the triangles of `members` (places in `triangles`) lies
/// beside one of the `sides`.
fn joins_a_side(
    triangles: &[[usize; 3]],
    members: &[usize],
    sides: &HashMap<(usize, usize), &OpenEdge>,
) -> bool {
    members.iter().any(|index| {
        triangles.get(*index).is_some_and(|triangle| {
            directed_edges(triangle)
                .iter()
                .any(|edge| sides.contains_key(edge))
        })
    })
}

/// The groups of `triangles` that hang together and join at least one of
/// the `sides`, as lists of their places in `triangles`.
fn joined_groups(
    triangles: &[[usize; 3]],
    sides: &HashMap<(usize, usize), &OpenEdge>,
) -> Vec<Vec<usize>> {
    groups_of(triangles)
        .into_iter()
        .filter(|members| joins_a_side(triangles, members, sides))
        .collect()
}

/// The three edges of a triangle, each from a corner to the next.
fn directed_edges(triangle: &[usize; 3]) -> [(usize, usize); 3] {
    let [a, b, c] = *triangle;
    [(a, b), (b, c), (c, a)]
}

fn corners_of(points: &[Point], triangle: &[usize; 3]) -> Option<[Point; 3]> {
    Some([
        points.get(triangle[0]).copied()?,
        points.get(triangle[1]).copied()?,
        points.get(triangle[2]).copied()?,
    ])
}

/// How much of a triangle's upward direction points up: 1 for flat.
fn upward([a, b, c]: [Point; 3]) -> f64 {
    let (along, across) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let normal = [
        along[1] * across[2] - along[2] * across[1],
        along[2] * across[0] - along[0] * across[2],
        along[0] * across[1] - along[1] * across[0],
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if length < EPSILON {
        0.0
    } else {
        normal[2] / length
    }
}

fn centroid(points: &[Point]) -> Point {
    #[allow(clippy::cast_precision_loss)]
    let count = points.len().max(1) as f64;
    let sum = points.iter().fold([0.0; 3], |sum, point| {
        [sum[0] + point[0], sum[1] + point[1], sum[2] + point[2]]
    });
    sum.map(|value| value / count)
}

fn midpoint(a: Point, b: Point) -> Point {
    [
        f64::midpoint(a[0], b[0]),
        f64::midpoint(a[1], b[1]),
        f64::midpoint(a[2], b[2]),
    ]
}

/// The outside cell a mesh lies in: that of the middle of the box around
/// its vertices.
fn cell_of_mesh(shape: &NavmeshShape) -> Option<(i32, i32)> {
    let first = shape.vertices.first()?;
    let start = [f64::from(first[0]), f64::from(first[1])];
    let (min, max) = shape
        .vertices
        .iter()
        .fold((start, start), |(min, max), vertex| {
            let (x, y) = (f64::from(vertex[0]), f64::from(vertex[1]));
            (
                [min[0].min(x), min[1].min(y)],
                [max[0].max(x), max[1].max(y)],
            )
        });
    Some((
        cell_of(f64::midpoint(min[0], max[0])),
        cell_of(f64::midpoint(min[1], max[1])),
    ))
}

/// A point in whole game units.
fn whole_point(point: Point) -> [i32; 3] {
    point.map(|value| i32::try_from(whole(value)).unwrap_or_default())
}

/// A number rounded to a whole one.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i64 {
    // Bounded before converting; coordinates of the games are far inside.
    value.round().clamp(-1.0e9, 1.0e9) as i64
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::navmeshes::GroundCell;
    use mallet_core::facts::objects::{Bounds, PlacedObject};
    use proptest::prelude::*;

    use super::*;
    use crate::walkways::carried;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId {
            plugin: plugin.to_lowercase(),
            local_id,
        }
    }

    fn world() -> RecordId {
        id("Skyrim.esm", 0x3C)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: world(),
        }
    }

    /// A mesh with the given vertices and triangles; the edges are found
    /// where two triangles share one.
    fn mesh(local_id: u32, vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
        let mut edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        for (index, triangle) in triangles.iter().enumerate() {
            for edge in 0..3 {
                let (a, b) = (triangle[edge], triangle[(edge + 1) % 3]);
                if let Some(other) = triangles
                    .iter()
                    .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
                {
                    edges[index][edge] = Beyond::Triangle(u32::try_from(other).unwrap());
                }
            }
        }
        NavmeshShape {
            id: id("Skyrim.esm", local_id),
            plugin: "Docks.esp".to_owned(),
            used: true,
            place: outside(),
            place_name: Some("Tamriel 0,0".to_owned()),
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    /// Ground around a square hole from 400 to 600, and a deck at 200 over
    /// it that leads nowhere: triangles 8 and 9, with a door on 9.
    fn ring_and_deck() -> NavmeshShape {
        let vertices = vec![
            [0, 0, 0],
            [1000, 0, 0],
            [1000, 1000, 0],
            [0, 1000, 0],
            [400, 400, 0],
            [600, 400, 0],
            [600, 600, 0],
            [400, 600, 0],
            [420, 420, 200],
            [580, 420, 200],
            [580, 580, 200],
            [420, 580, 200],
        ];
        let triangles = vec![
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
            [8, 9, 10],
            [8, 10, 11],
        ];
        let mut shape = mesh(0x100, vertices, triangles);
        shape.doors = vec![(9, id("Docks.esp", 0x900))];
        shape
    }

    /// A box 180 units wide whose top is 190 units above the ground, in
    /// the middle of the hole.
    fn hull() -> (PlacedObject, Bounds) {
        let object = PlacedObject {
            id: id("Docks.esp", 0x800),
            plugin: "Docks.esp".to_owned(),
            base: id("Docks.esp", 0x801),
            place: outside(),
            position: [500, 500, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        let bounds = Bounds {
            min: [-90, -90, 0],
            max: [90, 90, 190],
        };
        (object, bounds)
    }

    fn run(near: &NearHidden) -> PathsRepair {
        let (object, bounds) = hull();
        let hidden = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let carried = carried(&hidden, near);
        repair(near, &hidden, &carried)
    }

    /// The meshes on flat land at height 0, with water at `water`.
    fn near(navmeshes: Vec<NavmeshShape>, water: Option<i32>) -> NearHidden {
        NearHidden {
            navmeshes,
            ground: vec![GroundCell {
                worldspace: world(),
                x: 0,
                y: 0,
                heights: vec![0; 33 * 33],
                water,
            }],
        }
    }

    #[test]
    fn only_swimming_triangles_of_the_carried_ones_are_listed_as_moved() {
        let near = near(vec![ring_and_deck()], None);
        let carried = vec![Carried {
            hidden: 0,
            navmesh: 0,
            triangles: vec![8, 9],
        }];
        let water = vec![BTreeSet::from([9, 3])];
        assert_eq!(carry::swimming_moved(&near, &carried, &water).len(), 1);
        let none = carry::swimming_moved(&near, &carried, &[BTreeSet::new()]).len();
        let missing = carry::swimming_moved(&near, &carried, &[]).len();
        assert_eq!((none, missing), (0, 0));
    }

    #[test]
    fn the_deck_is_taken_out_and_the_hole_below_is_laid() {
        let near = near(vec![ring_and_deck()], None);
        let repair = run(&near);
        assert_eq!(repair.navmeshes.len(), 1);
        let mesh = &repair.navmeshes[0];
        assert_eq!(mesh.removed, BTreeSet::from([8, 9]));
        // The hole and the point on the land in its middle: four triangles.
        assert_eq!(mesh.added, vec![10, 11, 12, 13]);
        assert!(mesh.water.is_empty());
        assert_eq!(repair.laid.len(), 1);
        assert_eq!(repair.laid[0].joined, 4);
        assert_eq!(repair.bare, 0);
        assert_eq!(repair.lost_doors, vec![id("Docks.esp", 0x900)]);

        let after = &mesh.after;
        // The deck keeps its place but leads nowhere, and its door is gone.
        assert_eq!(after.triangles.len(), 14);
        assert_eq!(
            after.edges[8],
            [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]
        );
        assert_eq!(after.doors, Vec::new());
        // The ground's inner edges lead onto the new triangles, and back.
        for ground in [1usize, 3, 5, 7] {
            let Beyond::Triangle(new) = after.edges[ground][1] else {
                panic!("triangle {ground} leads nowhere");
            };
            assert!(new >= 10);
            let back = Beyond::Triangle(u32::try_from(ground).unwrap());
            assert!(after.edges[new as usize].contains(&back));
        }
        // New triangles lie on the land, anticlockwise.
        for number in &mesh.added {
            let corners = after.triangles[*number as usize].map(|v| after.vertices[v as usize]);
            assert!(corners.iter().all(|corner| corner[2] == 0));
            let [a, b, c] = corners.map(|v| [f64::from(v[0]), f64::from(v[1]), 0.0]);
            assert!(orient(a, b, c) > 0.0);
        }
        // One new vertex: the point on the land in the middle.
        assert_eq!(after.vertices.len(), 13);
        assert_eq!(after.vertices[12], [512, 512, 0]);
    }

    /// A carried-away stretch of swimming paths gives water to what is laid
    /// in its place (a pier's bottom, a harbour): the deck here lies 60
    /// units over the land, within the 96 a new triangle may lie under it.
    #[test]
    fn what_is_laid_where_swimming_paths_were_taken_out_is_water() {
        let mut deck = ring_and_deck();
        for corner in &mut deck.vertices[8..12] {
            corner[2] = 60;
        }
        let near = near(vec![deck], None);
        let (object, mut bounds) = hull();
        bounds.max[2] = 60;
        let hidden = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let carried = carried(&hidden, &near);
        let dry = repair_with_moves(&near, &hidden, &carried, &[], &[], &[]);
        assert!(dry.navmeshes[0].water.is_empty());
        assert_ne!(dry.navmeshes[0].added, Vec::<u32>::new());
        let swimming = [BTreeSet::from([8, 9])];
        let wet = repair_with_moves_swimming(&near, &hidden, &carried, &[], &[], &[], &swimming);
        let mesh = &wet.navmeshes[0];
        assert_eq!(mesh.removed, BTreeSet::from([8, 9]));
        assert_eq!(
            mesh.water,
            mesh.added.iter().copied().collect::<BTreeSet<u32>>(),
            "everything laid over the swimming deck is water"
        );
        // What was not swimming stays dry.
        let other =
            repair_with_moves_swimming(&near, &hidden, &carried, &[], &[], &[], &[BTreeSet::new()]);
        assert!(other.navmeshes[0].water.is_empty());
    }

    /// The repair over a hidden object (no moves) gives water the same way.
    #[test]
    fn the_repair_over_hidden_objects_lays_water_where_swimming_paths_were() {
        let mut deck = ring_and_deck();
        for corner in &mut deck.vertices[8..12] {
            corner[2] = 60;
        }
        let near = near(vec![deck], None);
        let (object, mut bounds) = hull();
        bounds.max[2] = 60;
        let hidden = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let carried = carried(&hidden, &near);
        let dry = repair(&near, &hidden, &carried);
        assert!(dry.navmeshes[0].water.is_empty());
        let wet = repair_swimming(&near, &hidden, &carried, &[BTreeSet::from([8, 9])]);
        let mesh = &wet.navmeshes[0];
        assert_ne!(mesh.added, Vec::<u32>::new());
        assert_eq!(
            mesh.water,
            mesh.added.iter().copied().collect::<BTreeSet<u32>>()
        );
    }

    #[test]
    fn under_water_the_new_triangles_are_water() {
        let repair = run(&near(vec![ring_and_deck()], Some(50)));
        let mesh = &repair.navmeshes[0];
        assert_eq!(mesh.water.len(), mesh.added.len());
        assert!(!mesh.water.is_empty());
    }

    #[test]
    fn an_open_edge_the_net_cannot_have_is_counted() {
        // Every edge of the hole is in the net.
        let plain = run(&near(vec![ring_and_deck()], None));
        assert_eq!(plain.unkept, 0);
        // A sliver of another mesh lies across the hole: seen from above
        // its open edges cross the hole's west and east edges, which are
        // kept first.
        let sliver = mesh(
            0x200,
            vec![[350, 440, 0], [650, 440, 0], [500, 460, 0]],
            vec![[0, 1, 2]],
        );
        let crossed = run(&near(vec![ring_and_deck(), sliver], None));
        assert!(crossed.unkept > 0, "the edges not kept are told");
        // The same on every run.
        assert_eq!(
            run(&near(
                vec![
                    ring_and_deck(),
                    mesh(
                        0x200,
                        vec![[350, 440, 0], [650, 440, 0], [500, 460, 0]],
                        vec![[0, 1, 2]],
                    )
                ],
                None
            ))
            .unkept,
            crossed.unkept
        );
    }

    #[test]
    fn knowing_the_water_changes_the_flags_and_nothing_else() {
        // What follows where characters go takes the repair without the
        // water, what is written takes it with: the same meshes, the same
        // triangles and the same count of edges not kept.
        let sliver = mesh(
            0x200,
            vec![[350, 440, 0], [650, 440, 0], [500, 460, 0]],
            vec![[0, 1, 2]],
        );
        let near = near(vec![ring_and_deck(), sliver], None);
        let (object, bounds) = hull();
        let hidden = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let carried = carried(&hidden, &near);
        let dry = repair(&near, &hidden, &carried);
        let all: BTreeSet<u32> = (0..64).collect();
        let wet = repair_swimming(&near, &hidden, &carried, &[all.clone(), all.clone()]);
        assert!(dry.unkept > 0);
        assert_eq!(wet.unkept, dry.unkept);
        let without_water = |repair: &PathsRepair| {
            let mut repair = repair.clone();
            for mesh in &mut repair.navmeshes {
                mesh.water.clear();
            }
            repair
        };
        assert_eq!(without_water(&wet), without_water(&dry));
        // With the moves too, the count stays.
        let moved = repair_with_moves_swimming(&near, &hidden, &carried, &[], &[], &[], &[all]);
        assert_eq!(moved.unkept, dry.unkept);
    }

    #[test]
    fn where_nothing_is_around_nothing_is_laid_and_paths_go_around() {
        // Only the deck, and a pier of another mesh that leads onto it.
        let full = ring_and_deck();
        let mut deck = mesh(0x100, full.vertices.clone(), vec![[8, 9, 10], [8, 10, 11]]);
        deck.doors.clear();
        let mut pier = mesh(
            0x200,
            vec![
                [420, 300, 200],
                [580, 300, 200],
                [580, 420, 200],
                [420, 420, 200],
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        );
        pier.edges[1][1] = Beyond::Link {
            navmesh: id("Skyrim.esm", 0x100),
            triangle: 0,
        };
        let repair = run(&near(vec![deck, pier], None));
        assert_eq!(repair.removed(), 2);
        assert_eq!(repair.added(), 0);
        assert_eq!(repair.bare, 1);
        // The pier no longer leads onto the deck, and loses nothing.
        let pier = repair
            .navmeshes
            .iter()
            .find(|mesh| mesh.navmesh == 1)
            .unwrap();
        assert_eq!(pier.after.edges[1][1], Beyond::Nothing);
        assert!(pier.removed.is_empty());
    }

    #[test]
    fn a_hole_across_two_meshes_is_joined_with_links_both_ways() {
        // The ring's left side in a second mesh.
        let full = ring_and_deck();
        let mut triangles = full.triangles.clone();
        let left_side: Vec<[u32; 3]> = triangles.drain(6..8).collect();
        let right = mesh(0x100, full.vertices.clone(), triangles);
        let left = mesh(0x300, full.vertices.clone(), left_side);
        let repair = run(&near(vec![right, left], None));
        assert_eq!(repair.added(), 4);
        let mut links = 0;
        for mesh in &repair.navmeshes {
            for (number, edges) in mesh.after.edges.iter().enumerate() {
                for edge in edges {
                    let Beyond::Link { navmesh, triangle } = edge else {
                        continue;
                    };
                    links += 1;
                    let other = repair
                        .navmeshes
                        .iter()
                        .find(|other| &other.after.id == navmesh)
                        .unwrap();
                    let back = Beyond::Link {
                        navmesh: mesh.after.id.clone(),
                        triangle: u32::try_from(number).unwrap(),
                    };
                    assert!(other.after.edges[*triangle as usize].contains(&back));
                }
            }
        }
        assert!(links >= 2);
    }

    #[test]
    fn versions_the_game_does_not_use_are_left_alone() {
        let mut unused = ring_and_deck();
        unused.used = false;
        assert_eq!(run(&near(vec![unused], None)), PathsRepair::default());
    }

    proptest! {
        #[test]
        fn never_panics_on_odd_meshes(
            vertices in prop::collection::vec(any::<[i16; 3]>(), 0..12),
            triangles in prop::collection::vec(any::<[u8; 3]>(), 0..12),
        ) {
            let vertices: Vec<[i32; 3]> = vertices
                .iter()
                .map(|v| [i32::from(v[0]) / 32 + 500, i32::from(v[1]) / 32 + 500, i32::from(v[2]) / 64])
                .collect();
            let triangles: Vec<[u32; 3]> = triangles.iter().map(|t| t.map(|v| u32::from(v) % 14)).collect();
            let _ = run(&near(vec![mesh(0x100, vertices, triangles)], Some(0)));
        }

        #[test]
        fn carrying_never_panics_on_odd_meshes_and_moves(
            vertices in prop::collection::vec(any::<[i16; 3]>(), 0..14),
            triangles in prop::collection::vec(any::<[u8; 3]>(), 0..14),
            offset in any::<[i16; 3]>(),
            turn in -720i32..720,
            door in any::<u8>(),
        ) {
            let vertices: Vec<[i32; 3]> = vertices
                .iter()
                .map(|v| [i32::from(v[0]) / 32 + 1000, i32::from(v[1]) / 32 + 700, i32::from(v[2]) / 256 + 40])
                .collect();
            let triangles: Vec<[u32; 3]> = triangles.iter().map(|t| t.map(|v| u32::from(v) % 16)).collect();
            let mut shape = mesh(0x100, vertices, triangles);
            shape.doors = vec![(u32::from(door) % 16, id("Docks.esp", 0x810))];
            let near = near(vec![shape, bank_and_deck_in(0x200)], None);
            let (pier, bounds) = pier();
            let (door_object, door_bounds) = column(0x810, [1000, 300, 0]);
            let moved = [
                Moved {
                    object: Hidden { object: &pier, mesh: None, bounds: Some(&bounds), kind: None },
                    offset: offset.map(|value| f64::from(value) / 16.0),
                    turn: f64::from(turn),
                },
                Moved {
                    object: Hidden { object: &door_object, mesh: None, bounds: Some(&door_bounds), kind: None },
                    offset: offset.map(|value| f64::from(value) / 64.0),
                    turn: 0.0,
                },
            ];
            let objects: Vec<Hidden<'_>> = moved.iter().map(|each| Hidden { ..each.object }).collect();
            let carried = carried(&objects, &near);
            let repair = repair_with_moves(&near, &[], &[], &moved, &carried, &[]);
            // Whatever comes out keeps every triangle's number and links
            // only to triangles that are there.
            for mesh in &repair.navmeshes {
                let before = &near.navmeshes[mesh.navmesh];
                prop_assert!(mesh.after.triangles.len() >= before.triangles.len());
                prop_assert_eq!(mesh.after.edges.len(), mesh.after.triangles.len());
            }
        }
    }

    /// A bank on the land, sloping up to 44 units at its northern edge,
    /// from x 0 to 2000, and a deck of a pier at that height joined to it
    /// in the middle, from x 900 to 1100 and y 400 to 1000: triangles 6
    /// and 7, the deck meeting triangle 3 along y 400.
    fn bank_and_deck_in(local_id: u32) -> NavmeshShape {
        let vertices = vec![
            [0, 0, 0],
            [900, 0, 0],
            [1100, 0, 0],
            [2000, 0, 0],
            [0, 400, 44],
            [900, 400, 44],
            [1100, 400, 44],
            [2000, 400, 44],
            [1100, 1000, 44],
            [900, 1000, 44],
        ];
        let triangles = vec![
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [5, 6, 8],
            [5, 8, 9],
        ];
        mesh(local_id, vertices, triangles)
    }

    fn bank_and_deck() -> NavmeshShape {
        bank_and_deck_in(0x100)
    }

    /// The pier under the deck: a box from 60 units under the land to 36
    /// above it.
    fn pier() -> (PlacedObject, Bounds) {
        let (mut object, _) = hull();
        object.id = id("Docks.esp", 0x820);
        object.position = [1000, 700, 0];
        let bounds = Bounds {
            min: [-100, -300, -60],
            max: [100, 300, 36],
        };
        (object, bounds)
    }

    /// A column 60 units wide and 300 high standing on the land.
    fn column(local_id: u32, position: [i32; 3]) -> (PlacedObject, Bounds) {
        let (mut object, _) = hull();
        object.id = id("Docks.esp", local_id);
        object.position = position;
        let bounds = Bounds {
            min: [-30, -30, 0],
            max: [30, 30, 300],
        };
        (object, bounds)
    }

    /// Moves the pier of [`pier`] by `offset` and `turn` over `near`.
    fn move_pier(near: &NearHidden, offset: [f64; 3], turn: f64) -> PathsRepair {
        let (object, bounds) = pier();
        let moved = [Moved {
            object: Hidden {
                object: &object,
                mesh: None,
                bounds: Some(&bounds),
                kind: None,
            },
            offset,
            turn,
        }];
        let objects = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let carried = carried(&objects, near);
        repair_with_moves(near, &[], &[], &moved, &carried, &[])
    }

    fn corners(shape: &NavmeshShape, triangle: u32) -> [[i32; 3]; 3] {
        shape.triangles[triangle as usize].map(|vertex| shape.vertices[vertex as usize])
    }

    #[test]
    fn a_turn_carries_points_as_the_game_places_the_object() {
        let (object, bounds) = pier();
        let mut turned = object.clone();
        // 30 degrees, in thousandths of a radian, as the game counts.
        turned.rotation = [0, 0, 524];
        turned.position = [1100, 650, 10];
        let moved = Moved {
            object: Hidden {
                object: &object,
                mesh: None,
                bounds: Some(&bounds),
                kind: None,
            },
            offset: [100.0, -50.0, 10.0],
            turn: 0.524_f64.to_degrees(),
        };
        let corner = [100, 300, 36];
        let before = crate::objects::placed_points(&object, &[corner]).unwrap()[0];
        let after = crate::objects::placed_points(&turned, &[corner]).unwrap()[0];
        let carried = moved.carry(before);
        for axis in 0..3 {
            assert!(
                (carried[axis] - after[axis]).abs() < 0.01,
                "{carried:?} {after:?}"
            );
        }
    }

    #[test]
    fn a_deck_nudged_along_its_seam_goes_along_and_stays_joined() {
        let near = near(vec![bank_and_deck()], None);
        let repair = move_pier(&near, [35.0, 0.0, 0.0], 0.0);
        assert_eq!(
            repair.carried,
            vec![CarriedAlong {
                moved: 0,
                triangles: 2,
                seams: 1,
                kept: 1,
                rejoined: 0,
                open: 0,
            }]
        );
        let mesh = &repair.navmeshes[0];
        assert_eq!(mesh.moved, BTreeSet::from([6, 7]));
        assert!(mesh.removed.is_empty() && mesh.added.is_empty());
        let after = &mesh.after;
        // The far end goes along; the corners on the bank stay.
        assert_eq!(after.vertices[8], [1135, 1000, 44]);
        assert_eq!(after.vertices[9], [935, 1000, 44]);
        assert_eq!(after.vertices[5], [900, 400, 44]);
        assert_eq!(after.edges, near.navmeshes[0].edges);
    }

    #[test]
    fn a_deck_moved_far_goes_along_and_where_it_stood_is_laid_on_the_land() {
        let near = near(vec![bank_and_deck()], None);
        let repair = move_pier(&near, [600.0, 0.0, 0.0], 0.0);
        let mesh = &repair.navmeshes[0];
        let after = &mesh.after;
        // The deck keeps its numbers and stands where the pier now stands.
        assert_eq!(mesh.moved, BTreeSet::from([6, 7]));
        assert_eq!(
            corners(after, 6),
            [[1500, 400, 44], [1700, 400, 44], [1700, 1000, 44]]
        );
        assert_eq!(corners(after, 7)[2], [1500, 1000, 44]);
        // The bank keeps its corners; the deck has corners of its own.
        assert_eq!(corners(after, 3), corners(&near.navmeshes[0], 3));
        assert_eq!(after.triangles[6][0], 10);
        // The deck no longer leads onto where the bank was beside it, nor
        // the bank onto where the deck was; where the pier stood, new
        // triangles on the land join the bank.
        assert_eq!(after.edges[6][0], Beyond::Nothing);
        let Beyond::Triangle(new) = after.edges[3][1] else {
            panic!("the bank leads nowhere where the deck was");
        };
        assert!(new >= 8);
        assert!(mesh.added.contains(&new));
        for number in &mesh.added {
            let middle = corners(after, *number).map(|corner| corner.map(f64::from));
            let middle = centroid(&middle);
            // Nothing is laid where the pier now stands.
            assert!(!(middle[0] > 1500.0 && middle[0] < 1700.0 && middle[1] > 400.0));
        }
        assert_eq!(
            repair.carried,
            vec![CarriedAlong {
                moved: 0,
                triangles: 2,
                seams: 1,
                kept: 0,
                rejoined: 0,
                open: 1,
            }]
        );
    }

    #[test]
    fn a_deck_lifted_a_little_stays_joined_and_one_lifted_far_leads_nowhere() {
        let near = near(vec![bank_and_deck()], None);
        let lifted = move_pier(&near, [0.0, 0.0, 10.0], 0.0);
        assert_eq!(lifted.carried[0].kept, 1);
        let after = &lifted.navmeshes[0].after;
        assert_eq!(after.vertices[8], [1100, 1000, 54]);
        assert_eq!(after.vertices[5], [900, 400, 44]);

        let high = move_pier(&near, [0.0, 0.0, 200.0], 0.0);
        assert_eq!(high.carried[0].open, 1);
        let after = &high.navmeshes[0].after;
        assert_eq!(after.edges[6][0], Beyond::Nothing);
        assert_eq!(after.edges[3][1], Beyond::Nothing);
        assert_eq!(corners(after, 6)[0], [900, 400, 244]);
    }

    #[test]
    fn a_column_moved_onto_the_bank_cuts_out_what_it_stands_on() {
        let near = near(vec![bank_and_deck()], None);
        // From off the paths to the middle of triangle 5, (1400, 266).
        let (object, bounds) = column(0x830, [1400, -500, 0]);
        let moved = [Moved {
            object: Hidden {
                object: &object,
                mesh: None,
                bounds: Some(&bounds),
                kind: None,
            },
            offset: [0.0, 766.0, 0.0],
            turn: 0.0,
        }];
        let repair = repair_with_moves(&near, &[], &[], &moved, &[], &[]);
        let mesh = &repair.navmeshes[0];
        assert_eq!(mesh.blocked, BTreeSet::from([5]));
        assert_eq!(mesh.removed, BTreeSet::from([5]));
        assert_eq!(mesh.after.edges[5], [const { Beyond::Nothing }; 3]);
        assert_eq!(repair.carried, Vec::new());
        // Its place is laid anew around the column, joined to the bank on
        // both sides where triangle 5 met it.
        assert!(mesh.added.len() > 4, "{:?}", mesh.added);
        let after = &mesh.after;
        for number in &mesh.added {
            let [x, y, _] = centroid(&corners(after, *number).map(|corner| corner.map(f64::from)));
            assert!(
                (x - 1400.0).abs() > 30.0 || (y - 266.0).abs() > 30.0,
                "a new triangle at {x}, {y} under the column"
            );
        }
        for (triangle, edge) in [(4usize, 2usize), (2, 1)] {
            let Beyond::Triangle(new) = after.edges[triangle][edge] else {
                panic!("triangle {triangle} leads nowhere where 5 was");
            };
            assert!(mesh.added.contains(&new));
        }
    }

    #[test]
    fn a_moved_door_takes_its_entry_to_the_triangle_in_front_of_it() {
        let mut shape = bank_and_deck();
        // A door on the wall south of the bank, its entry on triangle 0.
        let door = id("Docks.esp", 0x840);
        shape.doors = vec![(0, door.clone())];
        let near = near(vec![shape], None);
        let (object, bounds) = column(0x840, [600, -40, 0]);
        let moved = [Moved {
            object: Hidden {
                object: &object,
                mesh: None,
                bounds: Some(&bounds),
                kind: None,
            },
            offset: [1100.0, 0.0, 0.0],
            turn: 0.0,
        }];
        let repair = repair_with_moves(&near, &[], &[], &moved, &[], &[]);
        assert_eq!(
            repair.doors_followed,
            vec![DoorFollowed {
                door: door.clone(),
                from: (0, 0),
                to: (0, 4),
            }]
        );
        assert_eq!(repair.navmeshes[0].after.doors, vec![(4, door)]);
        assert_eq!(repair.doors_left, Vec::new());
    }

    #[test]
    fn what_stays_around_gets_no_new_paths() {
        let near = near(vec![bank_and_deck()], None);
        let (object, bounds) = pier();
        let (rock, rock_bounds) = column(0x850, [1000, 520, 0]);
        let moved = [Moved {
            object: Hidden {
                object: &object,
                mesh: None,
                bounds: Some(&bounds),
                kind: None,
            },
            offset: [600.0, 0.0, 0.0],
            turn: 0.0,
        }];
        let objects = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let carried = carried(&objects, &near);
        let standing = [Hidden {
            object: &rock,
            mesh: None,
            bounds: Some(&rock_bounds),
            kind: None,
        }];
        let repair = repair_with_moves(&near, &[], &[], &moved, &carried, &standing);
        let after = &repair.navmeshes[0].after;
        for number in &repair.navmeshes[0].added {
            let middle = centroid(&corners(after, *number).map(|corner| corner.map(f64::from)));
            assert!(
                (middle[0] - 1000.0).hypot(middle[1] - 520.0) > 30.0,
                "a new triangle at {middle:?} in the rock"
            );
        }
    }
}
