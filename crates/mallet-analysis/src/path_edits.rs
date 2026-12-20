//! Small edits of the paths that the user makes by hand (ADR 0098):
//! connect, block, fill and attach a door.
//!
//! Each edit changes the versions of the navigation meshes the game uses,
//! read with the cells around (without Mod Mallet's own plugins of paths),
//! in the representation of the analyses ([`NavmeshShape`]), so that
//! where characters get to can be followed before and after (ADR 0059)
//! and the records written as ADR 0058's repairs are (new triangles
//! numbered after the old, triangles taken out kept but leading nowhere).
//!
//! An edit is made whole or not at all. Before it counts, the result is
//! checked: new triangles run anticlockwise, are not steeper than
//! characters walk and lie on no path that is there already; every edge
//! that changed leads onto a triangle that leads back, in the same mesh or
//! a neighbouring one; a door is attached only near it and only where
//! characters do not step through it yet. What fails says why, in a
//! [`PathEditRefusal`].
//!
//! Nothing here generates paths for a cell: a strip between two edges, a
//! filled outline and a door entry are as far as it goes. Cover, ledges
//! and the navigation info map stay the Creation Kit's (ADR 0058).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::Place;
use mallet_core::grid::cell_of;
use mallet_core::path_edits::{
    ConnectTo, PathEdge, PathEdit, PathEditRefusal, PathTool, PathTriangle,
};
use mallet_core::paths_between::PathLocation;
use mallet_core::reach::DestinationKind;

use crate::contact::Point;
use crate::geometry::mesh_vertex as vertex;
use crate::tin::{Tin, orient};
use crate::walkways::Ground;

/// The longest strip [`PathTool::Connect`] lays, seen from above, in game
/// units: about 30 metres.
pub const MAX_STRIP: f64 = 2048.0;

/// The widest outline [`PathTool::Fill`] fills, seen from above, in game
/// units: half a cell.
pub const MAX_FILL_SPAN: f64 = 2048.0;

/// The most triangles one edit takes out or lays.
pub const MAX_TRIANGLES: usize = 512;

/// The most points of an outline.
pub const MAX_OUTLINE: usize = 64;

/// How far from a door, seen from above, a triangle may lie to become
/// where characters step through it: about three and a half metres, as
/// ADR 0059 reaches a destination.
pub const DOOR_REACH: f64 = 256.0;

/// How far above or below a door a triangle may lie to be attached.
const DOOR_HEIGHT: f64 = 128.0;

/// The length of each piece of a strip, in game units.
const STRIP_STEP: f64 = 256.0;

/// How wide a strip ends in front of a door, at most and at least.
const DOOR_WIDTH: [f64; 2] = [64.0, 160.0];

/// Nearer than this to a door, a strip is a single triangle.
const DOOR_NEAR: f64 = 64.0;

/// How far above or below the land a point may lie to count as on it.
const AT_THE_BASE: f64 = 64.0;

/// How far above or below a path a new triangle would lie on it.
const ON_A_PATH: f64 = 96.0;

/// How close to a corner of the paths a point of an outline is moved onto
/// it, seen from above.
const SNAP: f64 = 48.0;

/// The spacing of points on the land inside an outline.
const LAND_STEP: f64 = 128.0;

/// How close to another point, or to the outline, a point on the land may
/// lie.
const MIN_SPACING: f64 = 48.0;

/// The least share of a new triangle's slope that points up: about 60
/// degrees of slope, steeper than characters walk. The repair's limit.
const MIN_UPWARD: f64 = crate::navmesh_repair::limits::MIN_UPWARD;

/// New triangles smaller than this, in square game units, are not laid. The
/// repair's limit.
const MIN_AREA: f64 = crate::navmesh_repair::limits::MIN_AREA;

/// How far two triangles may reach into each other, in game units, and
/// still count as side by side: corners are whole units.
const TOUCH: f64 = 1.0;

/// The most triangles or corners a mesh can hold: their numbers are
/// written in 16 bits, the largest meaning "none".
const MESH_LIMIT: usize = 0xFFFF;

/// Below this, numbers count as zero.
const EPSILON: f64 = 1e-9;

/// One mesh as the edits leave it.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedMesh {
    /// The mesh: the same triangles in the same order, new ones after.
    /// Triangles in [`Self::removed`] lead nowhere.
    pub after: NavmeshShape,
    /// The triangles taken out.
    pub removed: BTreeSet<u32>,
    /// The new triangles that lie in water.
    pub water: BTreeSet<u32>,
    /// Door entries added: triangle and door.
    pub doors_in: Vec<(u32, RecordId)>,
}

/// What one edit did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// The edit with the triangles and edges it names found: numbers and
    /// corners as in the meshes now.
    pub edit: PathEdit,
    /// The meshes it changed, by their place among the meshes read.
    pub touched: BTreeSet<usize>,
    /// The triangles it took out.
    pub removed: Vec<(usize, u32)>,
    /// The triangles it laid.
    pub added: Vec<(usize, u32)>,
    /// The triangles it made where characters step through a door.
    pub door_triangles: Vec<(usize, u32)>,
    /// The doors it concerns: attached, or on triangles taken out.
    pub doors: Vec<RecordId>,
}

/// Applies edits, one after the other, to the meshes read.
pub struct Editor<'a> {
    near: &'a NearHidden,
    destinations: &'a [PlacedDestination],
    used: HashMap<&'a RecordId, usize>,
    meshes: BTreeMap<usize, EditedMesh>,
    /// By mesh, the triangles the plugins flag as water (characters swim there).
    swimming: Vec<BTreeSet<u32>>,
}

impl<'a> Editor<'a> {
    /// An editor of the meshes in `near` (every version, those the game
    /// uses marked) with the places characters walk to there.
    pub fn new(near: &'a NearHidden, destinations: &'a [PlacedDestination]) -> Self {
        Self {
            near,
            destinations,
            used: near
                .navmeshes
                .iter()
                .enumerate()
                .filter(|(_, shape)| shape.used)
                .map(|(index, shape)| (&shape.id, index))
                .collect(),
            meshes: BTreeMap::new(),
            swimming: Vec::new(),
        }
    }

    /// Tells the editor which triangles of each mesh of `near` the plugins
    /// flag as water (by the number of the mesh): a triangle laid where one of
    /// them was taken out is water too.
    #[must_use]
    pub fn with_swimming(mut self, swimming: &[BTreeSet<u32>]) -> Self {
        self.swimming = swimming.to_vec();
        self
    }

    /// Makes `edit`, or says why it is refused; a refused edit changes
    /// nothing.
    pub fn apply(&mut self, edit: &PathEdit) -> Result<Applied, PathEditRefusal> {
        self.apply_with(edit, &|_| Ok(()))
    }

    /// Makes `edit` if it can be made and `accept` agrees with what it
    /// does, or says why not; a refused edit changes nothing.
    pub fn apply_with(
        &mut self,
        edit: &PathEdit,
        accept: &dyn Fn(&Applied) -> Result<(), PathEditRefusal>,
    ) -> Result<Applied, PathEditRefusal> {
        let mut work = Work {
            near: self.near,
            destinations: self.destinations,
            used: &self.used,
            swimming: &self.swimming,
            ground: Ground::new(self.near),
            meshes: self.meshes.clone(),
            applied: Applied {
                edit: edit.clone(),
                touched: BTreeSet::new(),
                removed: Vec::new(),
                added: Vec::new(),
                door_triangles: Vec::new(),
                doors: Vec::new(),
            },
            changed_edges: Vec::new(),
        };
        work.run()?;
        work.check()?;
        accept(&work.applied)?;
        let Work {
            meshes, applied, ..
        } = work;
        self.meshes = meshes;
        Ok(applied)
    }

    /// The meshes the edits changed, by their place among those read.
    pub fn edited(&self) -> &BTreeMap<usize, EditedMesh> {
        &self.meshes
    }

    /// The versions the game uses of the meshes read, as the edits leave
    /// them.
    pub fn used_shapes(&self) -> Vec<NavmeshShape> {
        self.near
            .navmeshes
            .iter()
            .enumerate()
            .filter(|(_, shape)| shape.used)
            .map(|(index, shape)| {
                self.meshes
                    .get(&index)
                    .map_or_else(|| shape.clone(), |mesh| mesh.after.clone())
            })
            .collect()
    }

    /// The mesh at `index` as the edits leave it.
    pub fn shape(&self, index: usize) -> Option<&NavmeshShape> {
        self.meshes
            .get(&index)
            .map(|mesh| &mesh.after)
            .or_else(|| self.near.navmeshes.get(index))
    }
}

/// A mesh named as `plugin:NUMBER`, the number hexadecimal.
pub fn navmesh_id(navmesh: &str) -> Option<RecordId> {
    let (plugin, number) = navmesh.rsplit_once(':')?;
    Some(RecordId::new(plugin, u32::from_str_radix(number, 16).ok()?))
}

/// The corners of `triangle` of `shape`, in whole game units.
pub fn corners_of(shape: &NavmeshShape, triangle: u32) -> Option<[[i32; 3]; 3]> {
    let corners = shape.triangles.get(usize::try_from(triangle).ok()?)?;
    let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
    Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
}

/// An open edge of the paths, beyond which new triangles are laid: the
/// directed edge a new triangle has there runs from `from` to `to`.
#[derive(Debug, Clone, Copy)]
struct Side {
    mesh: usize,
    triangle: u32,
    edge: usize,
    /// The mesh's vertex at the new edge's start.
    from: u32,
    /// The mesh's vertex at its end.
    to: u32,
}

/// One edit being made, on copies of the meshes.
struct Work<'a, 'b> {
    near: &'a NearHidden,
    destinations: &'a [PlacedDestination],
    used: &'b HashMap<&'a RecordId, usize>,
    swimming: &'b [BTreeSet<u32>],
    ground: Ground<'a>,
    meshes: BTreeMap<usize, EditedMesh>,
    applied: Applied,
    /// Edges of triangles that were there before the edit and now lead
    /// onto new ones: mesh, triangle, edge.
    changed_edges: Vec<(usize, u32, usize)>,
}

impl Work<'_, '_> {
    /// Whether a new triangle with the middle `at` replaces a swimming one
    /// taken out by an edit.
    fn replaces_swimming(&self, at: Point) -> bool {
        let mut swum: Vec<[Point; 3]> = Vec::new();
        for (index, edited) in &self.meshes {
            let (Some(before), Some(water)) =
                (self.near.navmeshes.get(*index), self.swimming.get(*index))
            else {
                continue;
            };
            for number in edited
                .removed
                .iter()
                .filter(|number| water.contains(number))
            {
                if let Some(corners) = corners_of(before, *number) {
                    swum.push(corners.map(|corner| corner.map(f64::from)));
                }
            }
        }
        crate::navmesh_repair::over_swimming(&swum, at)
    }

    fn run(&mut self) -> Result<(), PathEditRefusal> {
        match self.applied.edit.tool.clone() {
            PathTool::Block { triangles } => self.block(&triangles),
            PathTool::AttachDoor { door, triangle } => {
                self.attach_door(&object_id(&door), triangle.as_ref())
            }
            PathTool::Connect { from, to } => self.connect(&from, &to),
            PathTool::Fill { outline } => self.fill(&outline),
        }
    }

    fn shape(&self, index: usize) -> Option<&NavmeshShape> {
        self.meshes
            .get(&index)
            .map(|mesh| &mesh.after)
            .or_else(|| self.near.navmeshes.get(index))
    }

    fn edit(&mut self, index: usize) -> Option<&mut EditedMesh> {
        if !self.meshes.contains_key(&index) {
            let shape = self.near.navmeshes.get(index)?.clone();
            self.meshes.insert(
                index,
                EditedMesh {
                    after: shape,
                    removed: BTreeSet::new(),
                    water: BTreeSet::new(),
                    doors_in: Vec::new(),
                },
            );
        }
        self.applied.touched.insert(index);
        self.meshes.get_mut(&index)
    }

    fn is_removed(&self, index: usize, triangle: u32) -> bool {
        self.meshes
            .get(&index)
            .is_some_and(|mesh| mesh.removed.contains(&triangle))
    }

    /// The meshes the game uses, in the order read.
    fn used_meshes(&self) -> Vec<usize> {
        let mut meshes: Vec<usize> = self.used.values().copied().collect();
        meshes.sort_unstable();
        meshes
    }

    /// The triangles of the meshes the game uses in `place` that are part
    /// of the paths, with their corners.
    fn live_triangles(&self, place: &Place) -> Vec<(usize, u32, [Point; 3])> {
        let mut found = Vec::new();
        for index in self.used_meshes() {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            if &shape.place != place {
                continue;
            }
            for (number, corners) in (0u32..).zip(&shape.triangles) {
                if self.is_removed(index, number) {
                    continue;
                }
                if let Some(points) = points_of(shape, *corners) {
                    found.push((index, number, points));
                }
            }
        }
        found
    }

    /// The triangle `wanted` names, by number where its corners agree,
    /// else by its corners; the reference is brought up to date.
    fn find_triangle(&self, wanted: &mut PathTriangle) -> Result<(usize, u32), PathEditRefusal> {
        let not_found = || PathEditRefusal::NotFound {
            navmesh: wanted.navmesh.clone(),
            triangle: wanted.triangle,
        };
        let id = navmesh_id(&wanted.navmesh).ok_or_else(not_found)?;
        let index = *self.used.get(&id).ok_or_else(not_found)?;
        let shape = self.shape(index).ok_or_else(not_found)?;
        let number = match wanted.corners {
            None => wanted.triangle,
            Some(corners) if corners_of(shape, wanted.triangle) == Some(corners) => wanted.triangle,
            Some(corners) => (0u32..)
                .zip(&shape.triangles)
                .map(|(number, _)| number)
                .find(|number| {
                    corners_of(shape, *number).is_some_and(|found| same_corners(found, corners))
                })
                .ok_or_else(not_found)?,
        };
        let corners = corners_of(shape, number).ok_or_else(not_found)?;
        if self.is_removed(index, number) {
            return Err(PathEditRefusal::TakenOut {
                navmesh: wanted.navmesh.clone(),
                triangle: number,
            });
        }
        wanted.triangle = number;
        wanted.corners = Some(corners);
        Ok((index, number))
    }

    /// The open edge `wanted` names, as [`Self::find_triangle`] finds a
    /// triangle.
    fn find_edge(&self, wanted: &mut PathEdge) -> Result<(usize, u32, usize), PathEditRefusal> {
        let not_found = || PathEditRefusal::NotFound {
            navmesh: wanted.navmesh.clone(),
            triangle: wanted.triangle,
        };
        let id = navmesh_id(&wanted.navmesh).ok_or_else(not_found)?;
        let index = *self.used.get(&id).ok_or_else(not_found)?;
        let shape = self.shape(index).ok_or_else(not_found)?;
        let edge_of = |number: u32, edge: usize| -> Option<[[i32; 3]; 2]> {
            let corners = corners_of(shape, number)?;
            Some([*corners.get(edge)?, *corners.get((edge + 1) % 3)?])
        };
        let edge = usize::from(wanted.edge);
        let (number, edge) = match wanted.corners {
            None => (wanted.triangle, edge),
            Some(ends) if edge_of(wanted.triangle, edge) == Some(ends) => (wanted.triangle, edge),
            Some(ends) => (0u32..)
                .zip(&shape.triangles)
                .find_map(|(number, _)| {
                    (0..3)
                        .find(|edge| edge_of(number, *edge) == Some(ends))
                        .map(|edge| (number, edge))
                })
                .ok_or_else(not_found)?,
        };
        let ends = edge_of(number, edge).ok_or_else(not_found)?;
        if self.is_removed(index, number) {
            return Err(PathEditRefusal::TakenOut {
                navmesh: wanted.navmesh.clone(),
                triangle: number,
            });
        }
        let open = shape
            .edges
            .get(usize::try_from(number).map_err(|_| not_found())?)
            .and_then(|edges| edges.get(edge))
            .is_some_and(|beyond| *beyond == Beyond::Nothing);
        if !open {
            return Err(PathEditRefusal::EdgeNotOpen);
        }
        let edge_number = u8::try_from(edge).map_err(|_| not_found())?;
        wanted.triangle = number;
        wanted.edge = edge_number;
        wanted.corners = Some(ends);
        Ok((index, number, edge))
    }

    // ----- Block -----

    fn block(&mut self, triangles: &[PathTriangle]) -> Result<(), PathEditRefusal> {
        if triangles.is_empty() {
            return Err(PathEditRefusal::NothingSelected);
        }
        if triangles.len() > MAX_TRIANGLES {
            return Err(PathEditRefusal::TooLarge {
                size: count(triangles.len()),
                most: count(MAX_TRIANGLES),
            });
        }
        let mut found: Vec<PathTriangle> = triangles.to_vec();
        let mut cut: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
        for wanted in &mut found {
            let (index, number) = self.find_triangle(wanted)?;
            cut.entry(index).or_default().insert(number);
        }
        self.applied.edit.tool = PathTool::Block { triangles: found };
        self.cut(&cut);
        Ok(())
    }

    /// Takes the triangles in `cut` out of the paths: nothing leads onto
    /// them or away from them, in their mesh or from a neighbouring one,
    /// and their doors are lost.
    fn cut(&mut self, cut: &BTreeMap<usize, BTreeSet<u32>>) {
        let ids: HashMap<RecordId, &BTreeSet<u32>> = cut
            .iter()
            .filter_map(|(index, triangles)| {
                Some((self.near.navmeshes.get(*index)?.id.clone(), triangles))
            })
            .collect();
        for index in self.used_meshes() {
            let empty = BTreeSet::new();
            let own = cut.get(&index).unwrap_or(&empty);
            let leads_onto_cut = |beyond: &Beyond| match beyond {
                Beyond::Nothing => false,
                Beyond::Triangle(other) => own.contains(other),
                Beyond::Link { navmesh, triangle } => {
                    ids.get(navmesh).is_some_and(|cut| cut.contains(triangle))
                }
            };
            let Some(shape) = self.shape(index) else {
                continue;
            };
            if own.is_empty() && !shape.edges.iter().flatten().any(leads_onto_cut) {
                continue;
            }
            let own = own.clone();
            let mut lost = Vec::new();
            let Some(mesh) = self.edit(index) else {
                continue;
            };
            for (number, edges) in (0u32..).zip(mesh.after.edges.iter_mut()) {
                for edge in edges.iter_mut() {
                    let onto_cut = match &*edge {
                        Beyond::Nothing => false,
                        Beyond::Triangle(other) => own.contains(other),
                        Beyond::Link { navmesh, triangle } => {
                            ids.get(navmesh).is_some_and(|cut| cut.contains(triangle))
                        }
                    };
                    if own.contains(&number) || onto_cut {
                        *edge = Beyond::Nothing;
                    }
                }
            }
            mesh.after.doors.retain(|(triangle, door)| {
                let keep = !own.contains(triangle);
                if !keep {
                    lost.push(door.clone());
                }
                keep
            });
            mesh.doors_in
                .retain(|(triangle, _)| !own.contains(triangle));
            mesh.removed.extend(own.iter().copied());
            for number in &own {
                self.applied.removed.push((index, *number));
            }
            for door in lost {
                if !self.applied.doors.contains(&door) {
                    self.applied.doors.push(door);
                }
            }
        }
    }

    // ----- Attach a door -----

    /// The door `id` among the places characters walk to, if characters do
    /// not step through it yet. With `place`, the door must stand there:
    /// the paths of one place never lead to a door of another, however near
    /// their coordinates are.
    fn free_door(
        &self,
        id: &RecordId,
        place: Option<&Place>,
    ) -> Result<&PlacedDestination, PathEditRefusal> {
        let door = self
            .destinations
            .iter()
            .find(|destination| destination.id == *id && destination.kind == DestinationKind::Door)
            .ok_or(PathEditRefusal::DoorNotFound)?;
        if place.is_some_and(|place| *place != door.place) {
            return Err(PathEditRefusal::DoorElsewhere);
        }
        for index in self.used_meshes() {
            let Some(shape) = self.shape(index) else {
                continue;
            };
            let attached = shape
                .doors
                .iter()
                .any(|(triangle, named)| named == id && !self.is_removed(index, *triangle));
            if attached {
                return Err(PathEditRefusal::DoorAttached);
            }
        }
        Ok(door)
    }

    fn attach_door(
        &mut self,
        id: &RecordId,
        triangle: Option<&PathTriangle>,
    ) -> Result<(), PathEditRefusal> {
        let door = self.free_door(id, None)?;
        let at = door.position.map(f64::from);
        let place = door.place.clone();
        let (index, number) = if let Some(wanted) = triangle {
            let mut wanted = wanted.clone();
            let (index, number) = self.find_triangle(&mut wanted)?;
            if self.shape(index).is_some_and(|shape| shape.place != place) {
                return Err(PathEditRefusal::DoorElsewhere);
            }
            let near = self
                .shape(index)
                .and_then(|shape| points_of(shape, *shape.triangles.get(as_index(number)?)?))
                .and_then(|corners| door_distance(corners, at));
            if near.is_none() {
                return Err(PathEditRefusal::NoTriangleNear);
            }
            if let PathTool::AttachDoor { triangle, .. } = &mut self.applied.edit.tool {
                *triangle = Some(wanted);
            }
            (index, number)
        } else {
            let nearest = self
                .live_triangles(&place)
                .into_iter()
                .filter_map(|(index, number, corners)| {
                    Some((door_distance(corners, at)?, index, number))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .ok_or(PathEditRefusal::NoTriangleNear)?;
            (nearest.1, nearest.2)
        };
        self.add_door(index, number, id);
        Ok(())
    }

    fn add_door(&mut self, index: usize, number: u32, door: &RecordId) {
        if let Some(mesh) = self.edit(index) {
            mesh.after.doors.push((number, door.clone()));
            mesh.doors_in.push((number, door.clone()));
        }
        self.applied.door_triangles.push((index, number));
        if !self.applied.doors.contains(door) {
            self.applied.doors.push(door.clone());
        }
    }

    // ----- Connect -----

    // One strip from start to end, in the order it is laid.
    #[allow(clippy::too_many_lines)]
    fn connect(&mut self, from: &PathEdge, to: &ConnectTo) -> Result<(), PathEditRefusal> {
        let mut from = from.clone();
        let (from_mesh, from_triangle, from_edge) = self.find_edge(&mut from)?;
        let from_side = self.side_of(from_mesh, from_triangle, from_edge)?;
        let place = self
            .shape(from_mesh)
            .map(|shape| shape.place.clone())
            .ok_or(PathEditRefusal::NotRead)?;
        let world = world_of(&place);
        let (a0, a1) = self.ends(from_mesh, from_triangle, from_edge)?;

        let mut points = Points::default();
        let mut sides: BTreeMap<(usize, usize), Side> = BTreeMap::new();
        // The new triangles' edge along `from` runs from a1 to a0.
        let (r0, l0) = (points.add(a1), points.add(a0));
        sides.insert((r0, l0), from_side);
        let mut door = None;
        let (far_left, far_right, far_side) = match to {
            ConnectTo::Edge { edge } => {
                let mut edge = edge.clone();
                let (mesh, triangle, number) = self.find_edge(&mut edge)?;
                if (mesh, triangle, number) == (from_mesh, from_triangle, from_edge) {
                    return Err(PathEditRefusal::EdgesDoNotFace);
                }
                let side = self.side_of(mesh, triangle, number)?;
                let (b0, b1) = self.ends(mesh, triangle, number)?;
                self.applied.edit.tool = PathTool::Connect {
                    from: from.clone(),
                    to: ConnectTo::Edge { edge },
                };
                // Along `to`, the new edge runs from b1 to b0.
                (b1, b0, Some(side))
            }
            ConnectTo::Door { door: wanted } => {
                let id = object_id(wanted);
                let placed = self.free_door(&id, Some(&place))?;
                let mut at = placed.position.map(f64::from);
                if let Some(height) = self.land(world, at)
                    && (at[2] - height).abs() <= AT_THE_BASE
                {
                    at[2] = height;
                }
                self.applied.edit.tool = PathTool::Connect {
                    from: from.clone(),
                    to: to.clone(),
                };
                door = Some(id);
                // The door must lie beyond the edge.
                if orient(a1, a0, at) <= MIN_AREA {
                    return Err(PathEditRefusal::EdgesDoNotFace);
                }
                let middle = midpoint(a0, a1);
                if flat_distance(middle, at) < DOOR_NEAR {
                    // So near that one triangle reaches it.
                    (at, at, None)
                } else {
                    let (left, right) = door_ends(a0, a1, at);
                    (left, right, None)
                }
            }
        };
        let length = flat_distance(a0, far_left).max(flat_distance(a1, far_right));
        if length > MAX_STRIP {
            return Err(PathEditRefusal::TooLarge {
                size: whole_units(length),
                most: whole_units(MAX_STRIP),
            });
        }
        // On the ground where both ends lie on it.
        let on_ground = [a0, a1, far_left, far_right]
            .iter()
            .all(|point| self.on_land(world, *point));
        let rows = rows_between(length);
        let mut lefts = vec![l0];
        let mut rights = vec![r0];
        for row in 1..=rows {
            let share = f64::from(row) / f64::from(rows);
            let mut left = lerp(a0, far_left, share);
            let mut right = lerp(a1, far_right, share);
            if on_ground && row < rows {
                for point in [&mut left, &mut right] {
                    if let Some(height) = self.land(world, *point) {
                        point[2] = height;
                    }
                }
            }
            lefts.push(points.add(left));
            rights.push(points.add(right));
        }
        let (Some(&last_left), Some(&last_right)) = (lefts.last(), rights.last()) else {
            return Err(PathEditRefusal::EdgesDoNotFace);
        };
        if let Some(side) = far_side {
            sides.insert((last_left, last_right), side);
        }
        let mut triangles: Vec<[usize; 3]> = Vec::new();
        // How many triangles the row laid last has: one where it runs to a
        // point, else two.
        let mut last_row = 0;
        for ((left, right), (next_left, next_right)) in lefts
            .iter()
            .zip(&rights)
            .zip(lefts.iter().skip(1).zip(rights.iter().skip(1)))
        {
            let quad = quad_triangles(&points.points, *right, *left, *next_left, *next_right)
                .ok_or(PathEditRefusal::EdgesDoNotFace)?;
            last_row = quad.len();
            triangles.extend(quad);
        }
        if triangles.is_empty() {
            return Err(PathEditRefusal::EdgesDoNotFace);
        }
        let owners = self.owners(&place, &points.points, &triangles, &sides, from_mesh)?;
        let laid = self.lay(&points.points, &triangles, &sides, &owners)?;
        if let Some(id) = door {
            // Characters step through the door on the strip's last row:
            // the triangles are laid row by row, so its are the last.
            let last: Vec<(usize, u32)> = laid.iter().rev().take(last_row).copied().collect();
            for (index, number) in last {
                self.add_door(index, number, &id);
            }
        }
        Ok(())
    }

    /// The open edge `edge` of `triangle` in `mesh` as the side of new
    /// triangles beyond it.
    fn side_of(&self, mesh: usize, triangle: u32, edge: usize) -> Result<Side, PathEditRefusal> {
        let corners = self
            .shape(mesh)
            .and_then(|shape| shape.triangles.get(as_index(triangle)?))
            .ok_or(PathEditRefusal::NotRead)?;
        let (Some(&start), Some(&end)) = (corners.get(edge), corners.get((edge + 1) % 3)) else {
            return Err(PathEditRefusal::NotRead);
        };
        Ok(Side {
            mesh,
            triangle,
            edge,
            from: end,
            to: start,
        })
    }

    /// The two ends of `edge` of `triangle` in `mesh`, from its first
    /// corner to its second.
    fn ends(
        &self,
        mesh: usize,
        triangle: u32,
        edge: usize,
    ) -> Result<(Point, Point), PathEditRefusal> {
        let shape = self.shape(mesh).ok_or(PathEditRefusal::NotRead)?;
        let corners = shape
            .triangles
            .get(as_index(triangle).ok_or(PathEditRefusal::NotRead)?)
            .ok_or(PathEditRefusal::NotRead)?;
        let (Some(&start), Some(&end)) = (corners.get(edge), corners.get((edge + 1) % 3)) else {
            return Err(PathEditRefusal::NotRead);
        };
        Ok((
            vertex(shape, start).ok_or(PathEditRefusal::NotRead)?,
            vertex(shape, end).ok_or(PathEditRefusal::NotRead)?,
        ))
    }

    fn land(&self, world: Option<&RecordId>, point: Point) -> Option<f64> {
        world.and_then(|world| self.ground.height(world, point[0], point[1]))
    }

    fn on_land(&self, world: Option<&RecordId>, point: Point) -> bool {
        self.land(world, point)
            .is_some_and(|height| (point[2] - height).abs() <= AT_THE_BASE)
    }

    // ----- Fill -----

    // One outline from start to end, in the order it is filled.
    #[allow(clippy::too_many_lines)]
    fn fill(&mut self, outline: &[[i32; 3]]) -> Result<(), PathEditRefusal> {
        if outline.len() > MAX_OUTLINE {
            return Err(PathEditRefusal::TooLarge {
                size: count(outline.len()),
                most: count(MAX_OUTLINE),
            });
        }
        let mut polygon: Vec<Point> = Vec::new();
        for point in outline {
            let point = point.map(f64::from);
            if polygon.last() != Some(&point) {
                polygon.push(point);
            }
        }
        if polygon.len() > 1 && polygon.first() == polygon.last() {
            polygon.pop();
        }
        if polygon.len() < 3 {
            return Err(PathEditRefusal::BadOutline);
        }
        let area = signed_area(&polygon);
        if area.abs() < MIN_AREA * 100.0 || crosses_itself(&polygon) {
            return Err(PathEditRefusal::BadOutline);
        }
        if area < 0.0 {
            polygon.reverse();
        }
        let span = span_of(&polygon);
        if span > MAX_FILL_SPAN {
            return Err(PathEditRefusal::TooLarge {
                size: whole_units(span),
                most: whole_units(MAX_FILL_SPAN),
            });
        }
        let place = self
            .place_of(&self.applied.edit.location)
            .ok_or(PathEditRefusal::NoMeshThere)?;
        let world = world_of(&place).cloned();
        let world = world.as_ref();
        let on_ground = polygon.iter().all(|point| self.on_land(world, *point));
        if on_ground {
            for point in &mut polygon {
                if let Some(height) = self.land(world, *point) {
                    point[2] = height;
                }
            }
        }
        let (low, high) = polygon
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), point| {
                (low.min(point[2]), high.max(point[2]))
            });
        let at_height = |point: Point| -> bool {
            match self.land(world, point) {
                Some(height) if on_ground => (point[2] - height).abs() <= AT_THE_BASE,
                _ => point[2] >= low - AT_THE_BASE && point[2] <= high + AT_THE_BASE,
            }
        };
        let live = self.live_triangles(&place);

        // The open edges of the paths along and inside the outline.
        let mut open: Vec<(Side, Point, Point)> = Vec::new();
        for (index, number, _) in &live {
            let Some(shape) = self.shape(*index) else {
                continue;
            };
            let Some(edges) = shape.edges.get(as_index(*number).unwrap_or(usize::MAX)) else {
                continue;
            };
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond != Beyond::Nothing {
                    continue;
                }
                let Ok(side) = self.side_of(*index, *number, edge) else {
                    continue;
                };
                let Ok((start, end)) = self.ends(*index, *number, edge) else {
                    continue;
                };
                let within = |point: Point| {
                    at_height(point)
                        && (inside(&polygon, point) || boundary_distance(&polygon, point) <= SNAP)
                };
                if within(start) && within(end) {
                    // The new triangle's edge runs from end to start.
                    open.push((side, end, start));
                }
            }
        }
        // The outline's points move onto corners of the paths near them.
        let corners: Vec<Point> = open.iter().flat_map(|(_, a, b)| [*a, *b]).collect();
        for point in &mut polygon {
            if let Some(corner) = corners
                .iter()
                .filter(|corner| (corner[2] - point[2]).abs() <= AT_THE_BASE)
                .min_by(|a, b| flat_distance(**a, *point).total_cmp(&flat_distance(**b, *point)))
                && flat_distance(*corner, *point) <= SNAP
            {
                *point = *corner;
            }
        }
        let mut points = Points::default();
        // Two points of the outline that moved onto the same corner are
        // one point of the ring.
        let mut ring: Vec<usize> = polygon.iter().map(|point| points.add(*point)).collect();
        ring.dedup();
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        if ring.len() < 3 {
            return Err(PathEditRefusal::BadOutline);
        }
        let mut sides: BTreeMap<(usize, usize), Side> = BTreeMap::new();
        for (side, from, to) in &open {
            let (a, b) = (points.add(*from), points.add(*to));
            // An open edge whose ends are one point is nothing to run
            // along: it is left out, not taken for an edge that is cut.
            if a != b {
                sides.insert((a, b), *side);
            }
        }
        if on_ground {
            for point in land_points(&polygon, &|point| self.land(world, point)) {
                let crowded = points
                    .points
                    .iter()
                    .any(|other| flat_distance(*other, point) < MIN_SPACING)
                    || boundary_distance(&polygon, point) < MIN_SPACING;
                let on_path = live.iter().any(|(_, _, corners)| {
                    height_in(*corners, point)
                        .is_some_and(|height| (height - point[2]).abs() <= ON_A_PATH)
                });
                if !crowded && !on_path {
                    points.add(point);
                }
            }
        }
        let mut tin = Tin::new(points.points.clone()).ok_or(PathEditRefusal::BadOutline)?;
        // The net must run along the outline and along every open edge it
        // is to join: where it cannot, what is cut out of it is not the
        // area asked for, or leaves a seam nobody crosses. The sides are
        // kept in the order of their corners, the same on every run.
        for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            if !tin.keep(*a, *b) {
                return Err(PathEditRefusal::BadOutline);
            }
        }
        for (a, b) in sides.keys() {
            if !tin.keep(*a, *b) {
                return Err(PathEditRefusal::CutsAcrossEdge);
            }
        }
        tin.even_out();

        let kept: Vec<[usize; 3]> = tin
            .triangles()
            .into_iter()
            .filter(|triangle| {
                let Some(corners) = corners_at(&tin.points, triangle) else {
                    return false;
                };
                inside(&polygon, centroid(&corners))
                    && orient(corners[0], corners[1], corners[2]) > 2.0 * MIN_AREA
                    && upward(corners) >= MIN_UPWARD
                    && !live.iter().any(|(_, _, other)| overlap(corners, *other))
            })
            .collect();
        // Only parts that join the paths around: others nobody reaches.
        let joined = joined_parts(&kept, &sides);
        if joined.is_empty() {
            return Err(PathEditRefusal::JoinsNothing);
        }
        if joined.len() > MAX_TRIANGLES {
            return Err(PathEditRefusal::TooLarge {
                size: count(joined.len()),
                most: count(MAX_TRIANGLES),
            });
        }
        // The mesh read first among those of the sides, on every run.
        let fallback = sides
            .values()
            .map(|side| side.mesh)
            .min()
            .ok_or(PathEditRefusal::JoinsNothing)?;
        let owners = self.owners(&place, &tin.points, &joined, &sides, fallback)?;
        self.lay(&tin.points, &joined, &sides, &owners)?;
        Ok(())
    }

    /// Where a location lies among the meshes read: the worldspace of the
    /// meshes of its cell outside, the cell of its meshes inside.
    fn place_of(&self, location: &PathLocation) -> Option<Place> {
        self.used_meshes().into_iter().find_map(|index| {
            let shape = self.near.navmeshes.get(index)?;
            let name = shape.place_name.as_deref()?;
            let matches = match location {
                PathLocation::Exterior { world, .. } => name
                    .rsplit_once(' ')
                    .is_some_and(|(named, _)| named.eq_ignore_ascii_case(world)),
                PathLocation::Interior { cell } => name.eq_ignore_ascii_case(cell),
            };
            matches.then(|| shape.place.clone())
        })
    }

    // ----- Laying triangles -----

    /// Which mesh each new triangle goes into. Outside, a mesh of the cell
    /// its middle lies in, the one with most of the `sides`, else
    /// `preferred` if it lies there, else the largest, else the one read
    /// last; inside, the mesh with most sides (of equals the one read
    /// first), else `preferred`.
    fn owners(
        &self,
        place: &Place,
        points: &[Point],
        triangles: &[[usize; 3]],
        sides: &BTreeMap<(usize, usize), Side>,
        preferred: usize,
    ) -> Result<Vec<usize>, PathEditRefusal> {
        let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
        for side in sides.values() {
            *counts.entry(side.mesh).or_default() += 1;
        }
        if world_of(place).is_none() {
            let most = counts
                .iter()
                .max_by_key(|(index, count)| (**count, std::cmp::Reverse(**index)))
                .map_or(preferred, |(index, _)| *index);
            return Ok(vec![most; triangles.len()]);
        }
        let mut by_cell: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for index in self.used_meshes() {
            if let Some(shape) = self.shape(index)
                && &shape.place == place
                && let Some(cell) = cell_of_mesh(shape)
            {
                by_cell.entry(cell).or_default().push(index);
            }
        }
        triangles
            .iter()
            .map(|triangle| {
                let corners = corners_at(points, triangle).ok_or(PathEditRefusal::NotRead)?;
                let [x, y, _] = centroid(&corners);
                let meshes = by_cell
                    .get(&(cell_of(x), cell_of(y)))
                    .ok_or(PathEditRefusal::NoMeshThere)?;
                meshes
                    .iter()
                    .max_by_key(|index| {
                        (
                            counts.get(*index).copied().unwrap_or_default(),
                            **index == preferred,
                            self.shape(**index).map_or(0, |shape| shape.triangles.len()),
                            // Of equals, the mesh read last.
                            **index,
                        )
                    })
                    .copied()
                    .ok_or(PathEditRefusal::NoMeshThere)
            })
            .collect()
    }

    /// Writes `triangles` (anticlockwise, through `points`) into the meshes
    /// `owners` names, joined to each other and to the `sides` of the
    /// paths around, with links where they lie in different meshes.
    /// Returns where each was laid.
    #[allow(clippy::too_many_lines)]
    fn lay(
        &mut self,
        points: &[Point],
        triangles: &[[usize; 3]],
        sides: &BTreeMap<(usize, usize), Side>,
        owners: &[usize],
    ) -> Result<Vec<(usize, u32)>, PathEditRefusal> {
        // Numbers of the new triangles.
        let mut numbers = Vec::with_capacity(triangles.len());
        let mut next: BTreeMap<usize, usize> = BTreeMap::new();
        for owner in owners {
            let number = match next.get(owner) {
                Some(number) => *number,
                None => self
                    .shape(*owner)
                    .map(|shape| shape.triangles.len())
                    .ok_or(PathEditRefusal::NotRead)?,
            };
            if number >= MESH_LIMIT - 1 {
                return Err(PathEditRefusal::TooManyTriangles);
            }
            numbers.push(u32::try_from(number).map_err(|_| PathEditRefusal::TooManyTriangles)?);
            next.insert(*owner, number + 1);
        }
        // The vertices the meshes have at the sides' corners.
        let mut vertices: HashMap<(usize, usize), u32> = HashMap::new();
        for (&(from, to), side) in sides {
            vertices.insert((side.mesh, from), side.from);
            vertices.insert((side.mesh, to), side.to);
        }
        let mut beyond_edge: HashMap<(usize, usize), usize> = HashMap::new();
        for (index, triangle) in triangles.iter().enumerate() {
            for edge in directed_edges(triangle) {
                beyond_edge.insert(edge, index);
            }
        }
        let ids: BTreeMap<usize, RecordId> = owners
            .iter()
            .chain(sides.values().map(|side| &side.mesh))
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
        let mut laid = Vec::with_capacity(triangles.len());
        for ((triangle, owner), number) in triangles.iter().zip(owners).zip(&numbers) {
            let mut corners = [0u32; 3];
            for (slot, point) in corners.iter_mut().zip(triangle) {
                if let Some(vertex) = vertices.get(&(*owner, *point)) {
                    *slot = *vertex;
                    continue;
                }
                let at = points
                    .get(*point)
                    .copied()
                    .ok_or(PathEditRefusal::NotRead)?;
                let mesh = self.edit(*owner).ok_or(PathEditRefusal::NotRead)?;
                if mesh.after.vertices.len() >= MESH_LIMIT - 1 {
                    return Err(PathEditRefusal::TooManyTriangles);
                }
                let vertex = u32::try_from(mesh.after.vertices.len())
                    .map_err(|_| PathEditRefusal::TooManyTriangles)?;
                mesh.after.vertices.push(whole_point(at));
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
                    if let Some(link) = beyond(*owner, side.mesh, side.triangle) {
                        *slot = link;
                    }
                    if let Some(back) = beyond(side.mesh, *owner, *number) {
                        let mesh = self.edit(side.mesh).ok_or(PathEditRefusal::NotRead)?;
                        if let Some(old) = mesh
                            .after
                            .edges
                            .get_mut(as_index(side.triangle).unwrap_or(usize::MAX))
                            .and_then(|edges| edges.get_mut(side.edge))
                        {
                            *old = back;
                        }
                        self.changed_edges
                            .push((side.mesh, side.triangle, side.edge));
                    }
                }
            }
            let in_water = corners_at(points, triangle).is_some_and(|corners| {
                let [x, y, z] = centroid(&corners);
                self.shape(*owner)
                    .and_then(|shape| world_of(&shape.place))
                    .and_then(|world| self.ground.water(world, x, y))
                    .is_some_and(|surface| z < surface)
                    || self.replaces_swimming([x, y, z])
            });
            let mesh = self.edit(*owner).ok_or(PathEditRefusal::NotRead)?;
            mesh.after.triangles.push(corners);
            mesh.after.edges.push(edges);
            if in_water {
                mesh.water.insert(*number);
            }
            self.applied.added.push((*owner, *number));
            laid.push((*owner, *number));
        }
        Ok(laid)
    }

    // ----- Checks -----

    /// Whether the result holds together; see the module's documentation.
    // The checks in the order the module explains them.
    #[allow(clippy::too_many_lines)]
    fn check(&self) -> Result<(), PathEditRefusal> {
        let mut steep = false;
        let mut overlapping = 0u32;
        let added: HashSet<(usize, u32)> = self.applied.added.iter().copied().collect();
        // Every triangle that is part of the paths in the places touched,
        // by place.
        let places: BTreeSet<Place> = self
            .applied
            .touched
            .iter()
            .filter_map(|index| Some(self.shape(*index)?.place.clone()))
            .collect();
        let live: Vec<(usize, u32, [Point; 3])> = places
            .iter()
            .flat_map(|place| self.live_triangles(place))
            .collect();
        for (owner, number) in &self.applied.added {
            let Some(corners) = self
                .shape(*owner)
                .and_then(|shape| points_of(shape, *shape.triangles.get(as_index(*number)?)?))
            else {
                return Err(PathEditRefusal::Inconsistent { count: 1 });
            };
            if orient(corners[0], corners[1], corners[2]) <= 2.0 * MIN_AREA {
                return Err(PathEditRefusal::EdgesDoNotFace);
            }
            if upward(corners) < MIN_UPWARD {
                steep = true;
            }
            let lies_on = live.iter().any(|(index, other_number, other)| {
                (index, other_number) != (owner, number)
                    && !(added.contains(&(*index, *other_number))
                        && (index, other_number) > (owner, number))
                    && overlap(corners, *other)
            });
            if lies_on {
                overlapping += 1;
            }
        }
        if steep {
            return Err(PathEditRefusal::TooSteep);
        }
        if overlapping > 0 {
            return Err(PathEditRefusal::Overlaps { count: overlapping });
        }
        // Every edge that changed leads onto a triangle that leads back.
        let mut wrong = 0u32;
        let edges = self
            .applied
            .added
            .iter()
            .flat_map(|(mesh, number)| (0..3).map(move |edge| (*mesh, *number, edge)))
            .chain(self.changed_edges.iter().copied());
        for (mesh, number, edge) in edges {
            if !self.leads_back(mesh, number, edge) {
                wrong += 1;
            }
        }
        if wrong > 0 {
            return Err(PathEditRefusal::Inconsistent { count: wrong });
        }
        for index in &self.applied.touched {
            let Some(mesh) = self.meshes.get(index) else {
                continue;
            };
            if mesh.after.triangles.len() >= MESH_LIMIT || mesh.after.vertices.len() >= MESH_LIMIT {
                return Err(PathEditRefusal::TooManyTriangles);
            }
            let fits = mesh.doors_in.iter().all(|(triangle, _)| {
                as_index(*triangle).is_some_and(|at| at < mesh.after.triangles.len())
                    && !mesh.removed.contains(triangle)
            });
            if !fits {
                return Err(PathEditRefusal::Inconsistent { count: 1 });
            }
        }
        Ok(())
    }

    /// Whether `edge` of triangle `number` of `mesh` leads nowhere, or onto
    /// a triangle that leads back over the same two corners.
    fn leads_back(&self, mesh: usize, number: u32, edge: usize) -> bool {
        let Some(shape) = self.shape(mesh) else {
            return false;
        };
        let Some(index) = as_index(number) else {
            return false;
        };
        let (Some(corners), Some(edges)) = (shape.triangles.get(index), shape.edges.get(index))
        else {
            return false;
        };
        let (Some(&start), Some(&end), Some(beyond)) = (
            corners.get(edge),
            corners.get((edge + 1) % 3),
            edges.get(edge),
        ) else {
            return false;
        };
        let (Some(start_at), Some(end_at)) = (vertex(shape, start), vertex(shape, end)) else {
            return false;
        };
        let (other_mesh, other, back) = match beyond {
            Beyond::Nothing => return true,
            Beyond::Triangle(other) => (mesh, *other, Beyond::Triangle(number)),
            Beyond::Link { navmesh, triangle } => {
                let Some(other_mesh) = self.used.get(navmesh) else {
                    // A mesh that was not read: nothing to check.
                    return true;
                };
                (
                    *other_mesh,
                    *triangle,
                    Beyond::Link {
                        navmesh: shape.id.clone(),
                        triangle: number,
                    },
                )
            }
        };
        if self.is_removed(other_mesh, other) {
            return false;
        }
        let Some(other_shape) = self.shape(other_mesh) else {
            return false;
        };
        let Some(other_index) = as_index(other) else {
            return false;
        };
        let (Some(other_corners), Some(other_edges)) = (
            other_shape.triangles.get(other_index),
            other_shape.edges.get(other_index),
        ) else {
            return false;
        };
        (0..3).any(|back_edge| {
            let (Some(&a), Some(&b), Some(leads)) = (
                other_corners.get(back_edge),
                other_corners.get((back_edge + 1) % 3),
                other_edges.get(back_edge),
            ) else {
                return false;
            };
            let (Some(a_at), Some(b_at)) = (vertex(other_shape, a), vertex(other_shape, b)) else {
                return false;
            };
            *leads == back && same_point(a_at, end_at) && same_point(b_at, start_at)
        })
    }
}

// ----- Points and shapes -----

/// Points, each once by its position in whole game units.
#[derive(Default)]
struct Points {
    points: Vec<Point>,
    known: HashMap<[i32; 3], usize>,
}

impl Points {
    fn add(&mut self, point: Point) -> usize {
        let key = whole_point(point);
        if let Some(index) = self.known.get(&key) {
            return *index;
        }
        self.points.push(key.map(f64::from));
        let index = self.points.len() - 1;
        self.known.insert(key, index);
        index
    }
}

/// The two triangles of the four-sided piece of a strip whose corners run
/// anticlockwise `a`, `b`, `c`, `d`, by the diagonal that keeps both
/// anticlockwise, the shorter if both do; one triangle where two corners
/// are the same. `None` if the piece twists.
fn quad_triangles(
    points: &[Point],
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> Option<Vec<[usize; 3]>> {
    let at = |index: usize| points.get(index).copied();
    let good = |triangle: [usize; 3]| -> Option<bool> {
        Some(orient(at(triangle[0])?, at(triangle[1])?, at(triangle[2])?) > 2.0 * MIN_AREA)
    };
    // Two corners in one spot: the piece runs to a point there, as a strip
    // does at a door close by (`c` and `d`).
    if a == d || b == c || c == d {
        let triangle = if b == c { [a, b, d] } else { [a, b, c] };
        return good(triangle)?.then(|| vec![triangle]);
    }
    let first = [[a, b, c], [a, c, d]];
    let second = [[a, b, d], [b, c, d]];
    let first_good = good(first[0])? && good(first[1])?;
    let second_good = good(second[0])? && good(second[1])?;
    match (first_good, second_good) {
        (true, true) => {
            if flat_distance(at(a)?, at(c)?) <= flat_distance(at(b)?, at(d)?) {
                Some(first.to_vec())
            } else {
                Some(second.to_vec())
            }
        }
        (true, false) => Some(first.to_vec()),
        (false, true) => Some(second.to_vec()),
        (false, false) => None,
    }
}

/// How many pieces a strip of `length` is cut into.
fn rows_between(length: f64) -> u32 {
    let rows = (length / STRIP_STEP).ceil();
    if rows.is_finite() && rows >= 1.0 {
        whole_units(rows).clamp(1, 64)
    } else {
        1
    }
}

/// The ends of a strip in front of the door at `door`, coming from the
/// edge from `a0` to `a1`: across the way to the door, the end on `a0`'s
/// side first.
fn door_ends(a0: Point, a1: Point, door: Point) -> (Point, Point) {
    let middle = midpoint(a0, a1);
    let (dx, dy) = (door[0] - middle[0], door[1] - middle[1]);
    let length = dx.hypot(dy).max(EPSILON);
    // Across the way, to the left of it.
    let across = [-dy / length, dx / length];
    let width = flat_distance(a0, a1).clamp(DOOR_WIDTH[0], DOOR_WIDTH[1]) / 2.0;
    let left = [
        door[0] + across[0] * width,
        door[1] + across[1] * width,
        door[2],
    ];
    let right = [
        door[0] - across[0] * width,
        door[1] - across[1] * width,
        door[2],
    ];
    // `a0` lies on the left of the way when the strip runs from a1-a0
    // towards the door with new triangles on its left.
    let a0_left = (a0[0] - middle[0]) * across[0] + (a0[1] - middle[1]) * across[1] >= 0.0;
    if a0_left {
        (left, right)
    } else {
        (right, left)
    }
}

/// How far `door` lies from a triangle with `corners` to be attached to
/// it, seen from above; `None` if too far or too high above or below it.
fn door_distance(corners: [Point; 3], door: Point) -> Option<f64> {
    let flat = flat_distance_to_triangle(corners, door);
    let middle = centroid(&corners);
    let height = (middle[2] - door[2]).abs();
    (flat <= DOOR_REACH && height <= DOOR_HEIGHT).then_some(flat + height / 4.0)
}

/// How far `point` lies from the triangle `corners`, seen from above: 0
/// inside it.
fn flat_distance_to_triangle(corners: [Point; 3], point: Point) -> f64 {
    let [a, b, c] = corners;
    let inside =
        orient(a, b, point) >= 0.0 && orient(b, c, point) >= 0.0 && orient(c, a, point) >= 0.0;
    if inside {
        return 0.0;
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(from, to)| segment_distance(*from, *to, point))
        .fold(f64::MAX, f64::min)
}

/// How far `point` lies from the segment from `a` to `b`, seen from above.
fn segment_distance(a: Point, b: Point, point: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let share = if length < EPSILON {
        0.0
    } else {
        (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    (a[0] + share * dx - point[0]).hypot(a[1] + share * dy - point[1])
}

/// Whether two triangles overlap, seen from above, more than touching,
/// and lie within a step of each other in height.
fn overlap(first: [Point; 3], second: [Point; 3]) -> bool {
    let range = |corners: &[Point; 3]| {
        corners
            .iter()
            .fold((f64::MAX, f64::MIN), |(low, high), point| {
                (low.min(point[2]), high.max(point[2]))
            })
    };
    let ((low_a, high_a), (low_b, high_b)) = (range(&first), range(&second));
    if low_a > high_b + ON_A_PATH || low_b > high_a + ON_A_PATH {
        return false;
    }
    // Two convex shapes overlap unless a line along one of their edges
    // separates them.
    for corners in [&first, &second] {
        for edge in 0..3 {
            let (Some(a), Some(b)) = (corners.get(edge), corners.get((edge + 1) % 3)) else {
                continue;
            };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            if length < EPSILON {
                continue;
            }
            let normal = [-dy / length, dx / length];
            let project = |corners: &[Point; 3]| {
                corners
                    .iter()
                    .map(|point| point[0] * normal[0] + point[1] * normal[1])
                    .fold((f64::MAX, f64::MIN), |(low, high), value| {
                        (low.min(value), high.max(value))
                    })
            };
            let ((low_first, high_first), (low_second, high_second)) =
                (project(&first), project(&second));
            if high_first <= low_second + TOUCH || high_second <= low_first + TOUCH {
                return false;
            }
        }
    }
    true
}

/// The new triangles that hang together with at least one of the `sides`.
fn joined_parts(
    triangles: &[[usize; 3]],
    sides: &BTreeMap<(usize, usize), Side>,
) -> Vec<[usize; 3]> {
    let mut by_edge: HashMap<(usize, usize), usize> = HashMap::new();
    for (index, triangle) in triangles.iter().enumerate() {
        for edge in directed_edges(triangle) {
            by_edge.insert(edge, index);
        }
    }
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    let mut queue: Vec<usize> = triangles
        .iter()
        .enumerate()
        .filter(|(_, triangle)| {
            directed_edges(triangle)
                .iter()
                .any(|edge| sides.contains_key(edge))
        })
        .map(|(index, _)| index)
        .collect();
    while let Some(index) = queue.pop() {
        if !reached.insert(index) {
            continue;
        }
        let Some(triangle) = triangles.get(index) else {
            continue;
        };
        for (a, b) in directed_edges(triangle) {
            if let Some(other) = by_edge.get(&(b, a))
                && !reached.contains(other)
            {
                queue.push(*other);
            }
        }
    }
    reached
        .into_iter()
        .filter_map(|index| triangles.get(index).copied())
        .collect()
}

/// Points on the land every [`LAND_STEP`] units inside `polygon`.
fn land_points(polygon: &[Point], land: &dyn Fn(Point) -> Option<f64>) -> Vec<Point> {
    let (Some(min), Some(max)) = (
        polygon
            .iter()
            .copied()
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), 0.0]),
        polygon
            .iter()
            .copied()
            .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1]), 0.0]),
    ) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let start = [
        (min[0] / LAND_STEP).ceil() * LAND_STEP,
        (min[1] / LAND_STEP).ceil() * LAND_STEP,
    ];
    let mut y = start[1];
    while y <= max[1] && found.len() < MAX_TRIANGLES {
        let mut x = start[0];
        while x <= max[0] && found.len() < MAX_TRIANGLES {
            let point = [x, y, 0.0];
            if inside(polygon, point)
                && let Some(height) = land(point)
            {
                found.push([x, y, height]);
            }
            x += LAND_STEP;
        }
        y += LAND_STEP;
    }
    found
}

/// Whether `point` lies inside `polygon`, seen from above.
fn inside(polygon: &[Point], point: Point) -> bool {
    let mut within = false;
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < x {
                within = !within;
            }
        }
    }
    within
}

/// How far `point` lies from the outline `polygon`, seen from above.
fn boundary_distance(polygon: &[Point], point: Point) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| segment_distance(*a, *b, point))
        .fold(f64::MAX, f64::min)
}

/// Twice the area of `polygon` seen from above; positive when it runs
/// anticlockwise.
fn signed_area(polygon: &[Point]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum()
}

/// Whether two sides of `polygon` that do not follow each other cross.
fn crosses_itself(polygon: &[Point]) -> bool {
    let count = polygon.len();
    let sides: Vec<(Point, Point)> = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| (*a, *b))
        .collect();
    for (first, (a, b)) in sides.iter().enumerate() {
        for (second, (c, d)) in sides.iter().enumerate().skip(first + 2) {
            if first == 0 && second == count - 1 {
                continue;
            }
            let crosses = orient(*a, *b, *c) * orient(*a, *b, *d) < 0.0
                && orient(*c, *d, *a) * orient(*c, *d, *b) < 0.0;
            if crosses {
                return true;
            }
        }
    }
    false
}

/// The larger side of the box around `polygon`, seen from above.
fn span_of(polygon: &[Point]) -> f64 {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for point in polygon {
        low = [low[0].min(point[0]), low[1].min(point[1])];
        high = [high[0].max(point[0]), high[1].max(point[1])];
    }
    (high[0] - low[0]).max(high[1] - low[1])
}

/// The height of the plane through `corners` at `point`, if it lies
/// inside them seen from above.
fn height_in(corners: [Point; 3], point: Point) -> Option<f64> {
    let [a, b, c] = corners;
    let det = orient(a, b, c);
    if det.abs() < EPSILON {
        return None;
    }
    let first = orient(b, c, point) / det;
    let second = orient(c, a, point) / det;
    let third = 1.0 - first - second;
    [first, second, third]
        .iter()
        .all(|share| *share >= -EPSILON)
        .then_some(first * a[2] + second * b[2] + third * c[2])
}

fn points_of(shape: &NavmeshShape, corners: [u32; 3]) -> Option<[Point; 3]> {
    Some([
        vertex(shape, corners[0])?,
        vertex(shape, corners[1])?,
        vertex(shape, corners[2])?,
    ])
}

fn corners_at(points: &[Point], triangle: &[usize; 3]) -> Option<[Point; 3]> {
    Some([
        points.get(triangle[0]).copied()?,
        points.get(triangle[1]).copied()?,
        points.get(triangle[2]).copied()?,
    ])
}

/// The three edges of a triangle, each from a corner to the next.
fn directed_edges(triangle: &[usize; 3]) -> [(usize, usize); 3] {
    let [a, b, c] = *triangle;
    [(a, b), (b, c), (c, a)]
}

/// Whether two triangles have the same corners, from whichever corner on.
fn same_corners(first: [[i32; 3]; 3], second: [[i32; 3]; 3]) -> bool {
    (0..3).any(|turn| (0..3).all(|at| first.get((at + turn) % 3) == second.get(at)))
}

/// Whether two points lie within a game unit of each other.
fn same_point(a: Point, b: Point) -> bool {
    (a[0] - b[0]).abs() <= 1.0 && (a[1] - b[1]).abs() <= 1.0 && (a[2] - b[2]).abs() <= 1.0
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
    lerp(a, b, 0.5)
}

fn lerp(a: Point, b: Point, share: f64) -> Point {
    [
        a[0] + (b[0] - a[0]) * share,
        a[1] + (b[1] - a[1]) * share,
        a[2] + (b[2] - a[2]) * share,
    ]
}

fn flat_distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The worldspace of an outside place.
fn world_of(place: &Place) -> Option<&RecordId> {
    match place {
        Place::Exterior { worldspace } => Some(worldspace),
        Place::Interior { .. } => None,
    }
}

/// The outside cell a mesh lies in: that of the middle of the box around
/// its vertices.
fn cell_of_mesh(shape: &NavmeshShape) -> Option<(i32, i32)> {
    let first = shape.vertices.first()?;
    let (mut low, mut high) = (*first, *first);
    for vertex in &shape.vertices {
        low = [low[0].min(vertex[0]), low[1].min(vertex[1]), 0];
        high = [high[0].max(vertex[0]), high[1].max(vertex[1]), 0];
    }
    Some((
        cell_of(f64::midpoint(f64::from(low[0]), f64::from(high[0]))),
        cell_of(f64::midpoint(f64::from(low[1]), f64::from(high[1]))),
    ))
}

/// A record as the window names objects.
fn object_id(object: &mallet_core::ObjectRef) -> RecordId {
    RecordId::new(&object.plugin, object.local_id)
}

fn as_index(number: u32) -> Option<usize> {
    usize::try_from(number).ok()
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// A length rounded to whole game units.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_units(value: f64) -> u32 {
    // Clamped before converting.
    value.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// A point in whole game units.
#[allow(clippy::cast_possible_truncation)]
fn whole_point(point: Point) -> [i32; 3] {
    // Clamped before converting; coordinates of the games are far inside.
    point.map(|value| {
        if value.is_finite() {
            value.round().clamp(-1.0e9, 1.0e9) as i32
        } else {
            0
        }
    })
}

#[cfg(test)]
#[path = "path_edits_tests.rs"]
mod tests;
