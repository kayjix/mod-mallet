//! New navigation meshes made by the generator (ADR 0119): for cells
//! where a mod placed objects or new land and no mesh exists.
//!
//! The land of the cells and the solid models in and around them (the
//! collision where a model has one, else what is drawn) are handed to the
//! generator ([`crate::navmesh_gen`]); what it makes becomes one new mesh
//! per cell, or one for an interior. Along the border of two cells the
//! meshes have the same corners and are linked, triangle to triangle;
//! where a neighbouring cell has a mesh of the game's, its open edges
//! along the border are linked to the new triangles and back (the mesh of
//! the neighbour changes by those links only). A door the place has gets
//! the triangle next to it as its door triangle, as the Creation Kit does.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{
    Beyond, GroundCell, NavmeshShape, NearHidden, PlacedDestination,
};
use mallet_core::facts::objects::Place;
use mallet_core::grid::cell_of;
use mallet_core::reach::DestinationKind;

use super::{Built, PathsRepair, RepairedNavmesh};
use crate::navmesh_gen::{self, Input, Settings, Side, Tri};
use crate::walkways::{Ground, Hidden, Surface};

/// The side of an outside cell, in game units.
const CELL_SIDE: f64 = 4096.0;

/// The most triangles or vertices of one mesh: the numbers are two bytes.
const MOST_IN_A_MESH: usize = 60_000;

/// How far from a door, seen from above, a triangle may lie to be its
/// door triangle.
const DOOR_REACH: f64 = 160.0;

/// How far above or below a door a door triangle may lie.
const DOOR_HEIGHT: f64 = 140.0;

/// How much two edges along a cell border may differ in height and still
/// be one way across.
const BORDER_STEP: i32 = 48;

/// The most columns for the finer columns of 8 units: beyond them the
/// generator works with 16.
const FINE_COLUMNS: f64 = 1_700_000.0;

/// A mesh the generator made, for a record that does not exist yet.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatedMesh {
    /// The mesh: a plugin of Mod Mallet's own, a new number, the cell or
    /// worldspace, triangles numbered as they are written.
    pub shape: NavmeshShape,
    /// The outside cell it lies in; `None` inside.
    pub cell: Option<(i32, i32)>,
    /// The triangles under water.
    pub water: BTreeSet<u32>,
    /// The edges (triangle, edge) that end at a drop.
    pub ledges: BTreeSet<(u32, usize)>,
    /// The edges (triangle, edge) that end at a wall.
    pub walls: BTreeSet<(u32, usize)>,
    /// The edges (triangle, edge) that lead on into the next region, which
    /// has the paths of the floor above or below, or of the next cell.
    pub portals: BTreeSet<(u32, usize)>,
}

/// What to make paths of and for.
pub struct Generation<'a> {
    /// The paths and the land as they are: neighbours to link to.
    pub near: &'a NearHidden,
    /// The worldspace or the interior cell.
    pub place: &'a Place,
    /// The outside cells to make meshes for.
    pub cells: &'a BTreeSet<(i32, i32)>,
    /// What stands there: models that are solid.
    pub solids: &'a [Hidden<'a>],
    /// The doors and other places characters walk to, in this place.
    pub destinations: &'a [PlacedDestination],
    /// The plugin the new meshes belong to, as the load order spells it.
    pub own: &'a str,
}

/// Makes the meshes of `generation`. Nothing is made for a cell that
/// already has a mesh of the game's among `near`.
pub fn generate(generation: &Generation<'_>) -> Built {
    let place = generation.place;
    let (world, outside) = match place {
        Place::Exterior { worldspace } => (Some(worldspace), true),
        Place::Interior { .. } => (None, false),
    };
    let cells: BTreeSet<(i32, i32)> = if outside {
        generation.cells.clone()
    } else {
        BTreeSet::new()
    };
    if outside && cells.is_empty() {
        return Built::default();
    }
    let mut solids: Vec<Tri> = Vec::new();
    for hidden in generation.solids {
        if let Some(surface) = Surface::of_collision(hidden) {
            solids.extend(surface.triangles().iter().map(|corners| Tri {
                corners: *corners,
                land: false,
            }));
        }
    }
    let (min, max) = if let (Some(first), Some(last)) = (cells.first(), cells.last()) {
        let low = cells
            .iter()
            .fold(*first, |(x, y), (cx, cy)| (x.min(*cx), y.min(*cy)));
        let high = cells
            .iter()
            .fold(*last, |(x, y), (cx, cy)| (x.max(*cx), y.max(*cy)));
        (
            [f64::from(low.0) * CELL_SIDE, f64::from(low.1) * CELL_SIDE],
            [
                f64::from(high.0 + 1) * CELL_SIDE,
                f64::from(high.1 + 1) * CELL_SIDE,
            ],
        )
    } else {
        // Inside: the box around the solids.
        let first = solids
            .first()
            .and_then(|tri| tri.corners.first().copied())
            .unwrap_or_default();
        let (mut low, mut high) = ([first[0], first[1]], [first[0], first[1]]);
        for tri in &solids {
            for corner in &tri.corners {
                low = [low[0].min(corner[0]), low[1].min(corner[1])];
                high = [high[0].max(corner[0]), high[1].max(corner[1])];
            }
        }
        (low, high)
    };
    if let Some(world) = world {
        solids.extend(land(&generation.near.ground, world, min, max));
    }
    solids.retain(|tri| overlaps(tri, min, max));
    let seeds: Vec<[f64; 3]> = generation
        .destinations
        .iter()
        .filter(|destination| {
            &destination.place == place
                && matches!(
                    destination.kind,
                    DestinationKind::Door | DestinationKind::MapMarker
                )
        })
        .map(|destination| destination.position.map(f64::from))
        .filter(|at| at[0] >= min[0] && at[0] <= max[0] && at[1] >= min[1] && at[1] <= max[1])
        .collect();
    let columns = ((max[0] - min[0]) / 8.0) * ((max[1] - min[1]) / 8.0);
    let settings = Settings::skyrim(if columns <= FINE_COLUMNS { 8.0 } else { 16.0 });
    let Some(generated) = navmesh_gen::generate(
        &settings,
        &Input {
            solids: &solids,
            min,
            max,
            cell_side: outside.then_some(CELL_SIDE),
            seeds: &seeds,
            rooted: true,
        },
    ) else {
        return Built {
            too_large: true,
            ..Built::default()
        };
    };
    let quality = rated(generated.stats);
    let mut created = assemble(generation, &generated.meshes);
    if created.iter().any(|mesh| {
        mesh.shape.triangles.len() > MOST_IN_A_MESH || mesh.shape.vertices.len() > MOST_IN_A_MESH
    }) {
        return Built {
            too_large: true,
            ..Built::default()
        };
    }
    let repair = link_borders(generation, &mut created);
    add_doors(generation, &mut created);
    mark_water(generation, &mut created);
    Built {
        repair,
        columns: 0,
        too_large: false,
        created,
        quality: Some(quality),
    }
}

/// How well the generated paths follow the ground they were made for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GeneratedQuality {
    /// How much of the walkable ground (floors the character could stand on
    /// after erosion) lies under a triangle, in percent.
    pub coverage: u32,
    /// How much of what the triangles cover is ground at about their height,
    /// away from walls, in percent.
    pub clearance: u32,
}

fn rated(stats: navmesh_gen::Stats) -> GeneratedQuality {
    let percent = |part: usize, whole: usize| -> u32 {
        if whole == 0 {
            return 0;
        }
        u32::try_from((part.saturating_mul(100)) / whole)
            .unwrap_or(100)
            .min(100)
    };
    GeneratedQuality {
        coverage: percent(stats.covered, stats.floors),
        clearance: percent(stats.on_floor, stats.columns),
    }
}

/// The outside cells in which the game's paths (the versions in use) have
/// a mesh of `place`, each by the middle of its box.
pub fn cells_with_meshes(near: &NearHidden, place: &Place) -> BTreeSet<(i32, i32)> {
    near.navmeshes
        .iter()
        .filter(|shape| shape.used && &shape.place == place)
        .filter_map(super::cell_of_mesh)
        .collect()
}

/// The triangles of the land of the cells of `world` that touch the box.
fn land(ground: &[GroundCell], world: &RecordId, min: [f64; 2], max: [f64; 2]) -> Vec<Tri> {
    let mut triangles = Vec::new();
    for cell in ground {
        if &cell.worldspace != world || cell.heights.len() != 33 * 33 {
            continue;
        }
        let (west, south) = (f64::from(cell.x) * CELL_SIDE, f64::from(cell.y) * CELL_SIDE);
        if west > max[0] + 128.0
            || west + CELL_SIDE < min[0] - 128.0
            || south > max[1] + 128.0
            || south + CELL_SIDE < min[1] - 128.0
        {
            continue;
        }
        let at = |column: usize, row: usize| -> Option<[f64; 3]> {
            let height = cell.heights.get(row * 33 + column)?;
            Some([
                west + 128.0 * f64::from(u32::try_from(column).ok()?),
                south + 128.0 * f64::from(u32::try_from(row).ok()?),
                f64::from(*height),
            ])
        };
        for row in 0..32 {
            for column in 0..32 {
                let (Some(a), Some(b), Some(c), Some(d)) = (
                    at(column, row),
                    at(column + 1, row),
                    at(column + 1, row + 1),
                    at(column, row + 1),
                ) else {
                    continue;
                };
                triangles.push(Tri {
                    corners: [a, b, c],
                    land: true,
                });
                triangles.push(Tri {
                    corners: [a, c, d],
                    land: true,
                });
            }
        }
    }
    triangles
}

/// Whether the triangle's box touches the box from `min` to `max`.
fn overlaps(tri: &Tri, min: [f64; 2], max: [f64; 2]) -> bool {
    let margin = 128.0;
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for corner in &tri.corners {
        low = [low[0].min(corner[0]), low[1].min(corner[1])];
        high = [high[0].max(corner[0]), high[1].max(corner[1])];
    }
    high[0] >= min[0] - margin
        && low[0] <= max[0] + margin
        && high[1] >= min[1] - margin
        && low[1] <= max[1] + margin
}

/// One new mesh per cell (one for an interior) of the generator's regions.
fn assemble(generation: &Generation<'_>, regions: &[navmesh_gen::RegionMesh]) -> Vec<CreatedMesh> {
    let mut by_cell: BTreeMap<(i32, i32), Vec<&navmesh_gen::RegionMesh>> = BTreeMap::new();
    for region in regions {
        by_cell.entry(region.cell).or_default().push(region);
    }
    let mut made: Vec<CreatedMesh> = Vec::new();
    let mut used_ids: BTreeSet<u32> = BTreeSet::new();
    for (cell, members) in by_cell {
        let outside = matches!(generation.place, Place::Exterior { .. });
        let id = new_id(generation, outside.then_some(cell), &mut used_ids);
        let mut shape = NavmeshShape {
            id,
            plugin: generation.own.to_owned(),
            used: true,
            place: generation.place.clone(),
            place_name: None,
            vertices: Vec::new(),
            triangles: Vec::new(),
            edges: Vec::new(),
            doors: Vec::new(),
        };
        let mut ledges = BTreeSet::new();
        let mut walls = BTreeSet::new();
        let mut portals = BTreeSet::new();
        for region in members {
            let base = u32::try_from(shape.triangles.len()).unwrap_or(u32::MAX);
            let first = u32::try_from(shape.vertices.len()).unwrap_or(u32::MAX);
            shape
                .vertices
                .extend(region.vertices.iter().map(|corner| corner.map(whole)));
            for (triangle, sides) in region.triangles.iter().zip(&region.sides) {
                let number = u32::try_from(shape.triangles.len()).unwrap_or(u32::MAX);
                let corner = |index: usize| first.saturating_add(u32::try_from(index).unwrap_or(0));
                shape.triangles.push([
                    corner(triangle[0]),
                    corner(triangle[1]),
                    corner(triangle[2]),
                ]);
                let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
                for (edge, (slot, side)) in edges.iter_mut().zip(sides).enumerate() {
                    match side {
                        Side::Triangle(other) => {
                            *slot = Beyond::Triangle(
                                base.saturating_add(u32::try_from(*other).unwrap_or(0)),
                            );
                        }
                        Side::Ledge => {
                            ledges.insert((number, edge));
                        }
                        Side::Wall => {
                            walls.insert((number, edge));
                        }
                        Side::Portal(_) => {
                            portals.insert((number, edge));
                        }
                    }
                }
                shape.edges.push(edges);
            }
        }
        made.push(CreatedMesh {
            shape,
            cell: outside.then_some(cell),
            water: BTreeSet::new(),
            ledges,
            walls,
            portals,
        });
    }
    made
}

/// A number for a new mesh that stays the same for the same place: the
/// form's number in the plugin, from a hash of the place.
fn new_id(
    generation: &Generation<'_>,
    cell: Option<(i32, i32)>,
    used: &mut BTreeSet<u32>,
) -> RecordId {
    let mut hash: u32 = 0x811C_9DC5;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
    };
    match generation.place {
        Place::Exterior { worldspace } => feed(worldspace.to_string().as_bytes()),
        Place::Interior { cell } => feed(cell.to_string().as_bytes()),
    }
    if let Some((x, y)) = cell {
        feed(&x.to_le_bytes());
        feed(&y.to_le_bytes());
    }
    let mut local = 0x0800 + hash % 0x00F0_0000;
    while !used.insert(local) {
        local += 1;
    }
    RecordId::new(generation.own, local)
}

/// The two ends of an edge of a triangle of `shape`.
fn ends(shape: &NavmeshShape, triangle: u32, edge: usize) -> Option<([i32; 3], [i32; 3])> {
    let corners = shape.triangles.get(usize::try_from(triangle).ok()?)?;
    let at = |index: usize| {
        let vertex = corners.get(index)?;
        shape.vertices.get(usize::try_from(*vertex).ok()?).copied()
    };
    Some((at(edge)?, at((edge + 1) % 3)?))
}

/// An edge that lies along a border of two cells.
struct Along {
    mesh: usize,
    triangle: u32,
    edge: usize,
    /// Whether the border runs along x (a line of constant y).
    horizontal: bool,
    /// The coordinate that is constant.
    line: i32,
    /// The ends along the border, low to high.
    from: i32,
    to: i32,
    height: i32,
}

/// The edge as lying along a cell border, if it does.
fn along(shape: &NavmeshShape, mesh: usize, triangle: u32, edge: usize) -> Option<Along> {
    let (a, b) = ends(shape, triangle, edge)?;
    let side = CELL_SIDE as i32;
    let height = (a[2] + b[2]) / 2;
    if a[0] == b[0] && a[0].rem_euclid(side) == 0 && a[1] != b[1] {
        return Some(Along {
            mesh,
            triangle,
            edge,
            horizontal: false,
            line: a[0],
            from: a[1].min(b[1]),
            to: a[1].max(b[1]),
            height,
        });
    }
    if a[1] == b[1] && a[1].rem_euclid(side) == 0 && a[0] != b[0] {
        return Some(Along {
            mesh,
            triangle,
            edge,
            horizontal: true,
            line: a[1],
            from: a[0].min(b[0]),
            to: a[0].max(b[0]),
            height,
        });
    }
    None
}

/// Links the new meshes along cell borders, to each other and to the
/// game's meshes of the neighbouring cells.
fn link_borders(generation: &Generation<'_>, created: &mut [CreatedMesh]) -> PathsRepair {
    let mut links: Vec<(usize, u32, usize, RecordId, u32)> = Vec::new();
    // Edges that lead onto a triangle of the same mesh, on the other side
    // of a border between two regions.
    let mut inner: Vec<(usize, u32, usize, u32)> = Vec::new();
    let mut done: BTreeSet<(usize, u32, usize)> = BTreeSet::new();
    // The edges between two regions have the same ends on both sides.
    type Key = ([i32; 2], [i32; 2]);
    let mut by_ends: HashMap<Key, Vec<(usize, u32, usize, i32)>> = HashMap::new();
    for (index, mesh) in created.iter().enumerate() {
        for (number, edge) in &mesh.portals {
            let Some((a, b)) = ends(&mesh.shape, *number, *edge) else {
                continue;
            };
            let (low, high) = if (a[0], a[1]) <= (b[0], b[1]) {
                ([a[0], a[1]], [b[0], b[1]])
            } else {
                ([b[0], b[1]], [a[0], a[1]])
            };
            by_ends.entry((low, high)).or_default().push((
                index,
                *number,
                *edge,
                (a[2] + b[2]) / 2,
            ));
        }
    }
    let mut pairs: Vec<_> = by_ends.into_values().collect();
    pairs.sort();
    for members in pairs {
        let [first, second] = members.as_slice() else {
            continue;
        };
        if (first.3 - second.3).abs() > BORDER_STEP {
            continue;
        }
        let (Some(one), Some(other)) = (created.get(first.0), created.get(second.0)) else {
            continue;
        };
        if first.0 == second.0 {
            inner.push((first.0, first.1, first.2, second.1));
            inner.push((second.0, second.1, second.2, first.1));
        } else {
            links.push((first.0, first.1, first.2, other.shape.id.clone(), second.1));
            links.push((second.0, second.1, second.2, one.shape.id.clone(), first.1));
        }
        done.insert((first.0, first.1, first.2));
        done.insert((second.0, second.1, second.2));
    }
    // Every open edge of the new meshes along a cell border that is not
    // linked yet.
    let mut new_edges: Vec<Along> = Vec::new();
    for (index, mesh) in created.iter().enumerate() {
        for (number, edges) in (0u32..).zip(&mesh.shape.edges) {
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond == Beyond::Nothing
                    && !done.contains(&(index, number, edge))
                    && let Some(found) = along(&mesh.shape, index, number, edge)
                {
                    new_edges.push(found);
                }
            }
        }
    }
    let linked: BTreeSet<usize> = BTreeSet::new();
    // Then the game's meshes next door: its open edges along the border.
    let mut theirs: Vec<(usize, Along)> = Vec::new();
    for (index, shape) in generation.near.navmeshes.iter().enumerate() {
        if !shape.used || &shape.place != generation.place {
            continue;
        }
        for (number, edges) in (0u32..).zip(&shape.edges) {
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond == Beyond::Nothing
                    && let Some(found) = along(shape, index, number, edge)
                {
                    theirs.push((index, found));
                }
            }
        }
    }
    let mut changed: BTreeMap<usize, NavmeshShape> = BTreeMap::new();
    let mut taken: BTreeSet<(usize, u32, usize)> = BTreeSet::new();
    for (position, edge) in new_edges.iter().enumerate() {
        if linked.contains(&position) {
            continue;
        }
        let mut best: Option<(i32, usize)> = None;
        for (index, (_, other)) in theirs.iter().enumerate() {
            if other.horizontal != edge.horizontal
                || other.line != edge.line
                || (other.height - edge.height).abs() > BORDER_STEP
                || taken.contains(&(other.mesh, other.triangle, other.edge))
            {
                continue;
            }
            let overlap = edge.to.min(other.to) - edge.from.max(other.from);
            if overlap > 0 && best.is_none_or(|(known, _)| overlap > known) {
                best = Some((overlap, index));
            }
        }
        let Some((_, index)) = best else {
            continue;
        };
        let Some((mesh, other)) = theirs.get(index) else {
            continue;
        };
        let (Some(new), Some(old)) = (created.get(edge.mesh), generation.near.navmeshes.get(*mesh))
        else {
            continue;
        };
        taken.insert((other.mesh, other.triangle, other.edge));
        links.push((
            edge.mesh,
            edge.triangle,
            edge.edge,
            old.id.clone(),
            other.triangle,
        ));
        let new_id = new.shape.id.clone();
        let target = changed.entry(*mesh).or_insert_with(|| old.clone());
        if let Some(slot) = usize::try_from(other.triangle)
            .ok()
            .and_then(|number| target.edges.get_mut(number))
            .and_then(|edges| edges.get_mut(other.edge))
        {
            *slot = Beyond::Link {
                navmesh: new_id,
                triangle: edge.triangle,
            };
        }
    }
    for (mesh, triangle, edge, other) in inner {
        if let Some(slot) = created
            .get_mut(mesh)
            .and_then(|mesh| mesh.shape.edges.get_mut(usize::try_from(triangle).ok()?))
            .and_then(|edges| edges.get_mut(edge))
        {
            *slot = Beyond::Triangle(other);
        }
    }
    for (mesh, triangle, edge, navmesh, other) in links {
        if let Some(slot) = created
            .get_mut(mesh)
            .and_then(|mesh| mesh.shape.edges.get_mut(usize::try_from(triangle).ok()?))
            .and_then(|edges| edges.get_mut(edge))
        {
            *slot = Beyond::Link {
                navmesh,
                triangle: other,
            };
        }
    }
    PathsRepair {
        navmeshes: changed
            .into_iter()
            .map(|(navmesh, after)| RepairedNavmesh {
                navmesh,
                after,
                removed: BTreeSet::new(),
                added: Vec::new(),
                water: BTreeSet::new(),
                moved: BTreeSet::new(),
                blocked: BTreeSet::new(),
            })
            .collect(),
        ..PathsRepair::default()
    }
}

/// Gives each door the triangle next to it as its door triangle.
fn add_doors(generation: &Generation<'_>, created: &mut [CreatedMesh]) {
    for door in generation
        .destinations
        .iter()
        .filter(|destination| destination.kind == DestinationKind::Door)
        .filter(|destination| &destination.place == generation.place)
    {
        let at = door.position.map(f64::from);
        let mut best: Option<(f64, usize, u32)> = None;
        for (index, mesh) in created.iter().enumerate() {
            for (number, corners) in (0u32..).zip(&mesh.shape.triangles) {
                let points: Vec<[f64; 3]> = corners
                    .iter()
                    .filter_map(|corner| {
                        let vertex = mesh.shape.vertices.get(usize::try_from(*corner).ok()?)?;
                        Some(vertex.map(f64::from))
                    })
                    .collect();
                let [a, b, c] = points.as_slice() else {
                    continue;
                };
                let middle = [
                    (a[0] + b[0] + c[0]) / 3.0,
                    (a[1] + b[1] + c[1]) / 3.0,
                    (a[2] + b[2] + c[2]) / 3.0,
                ];
                if (middle[2] - at[2]).abs() > DOOR_HEIGHT {
                    continue;
                }
                let away = distance_to_triangle(&[*a, *b, *c], at);
                if away <= DOOR_REACH && best.is_none_or(|(known, _, _)| away < known) {
                    best = Some((away, index, number));
                }
            }
        }
        if let Some((_, index, number)) = best
            && let Some(mesh) = created.get_mut(index)
        {
            mesh.shape.doors.push((number, door.id.clone()));
        }
    }
}

/// How far `point` lies from the triangle, seen from above.
fn distance_to_triangle(corners: &[[f64; 3]; 3], point: [f64; 3]) -> f64 {
    let [a, b, c] = *corners;
    let sign = |p: [f64; 3], q: [f64; 3]| {
        (q[0] - p[0]) * (point[1] - p[1]) - (q[1] - p[1]) * (point[0] - p[0])
    };
    let (first, second, third) = (sign(a, b), sign(b, c), sign(c, a));
    let inside = (first >= 0.0 && second >= 0.0 && third >= 0.0)
        || (first <= 0.0 && second <= 0.0 && third <= 0.0);
    if inside {
        return 0.0;
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|(p, q)| {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let length = dx * dx + dy * dy;
            let share = if length < 1e-9 {
                0.0
            } else {
                (((point[0] - p[0]) * dx + (point[1] - p[1]) * dy) / length).clamp(0.0, 1.0)
            };
            (point[0] - (p[0] + dx * share)).hypot(point[1] - (p[1] + dy * share))
        })
        .fold(f64::MAX, f64::min)
}

/// Marks the triangles below the water of their cell.
fn mark_water(generation: &Generation<'_>, created: &mut [CreatedMesh]) {
    let Place::Exterior { worldspace } = generation.place else {
        return;
    };
    let ground = Ground::new(generation.near);
    for mesh in created {
        for (number, corners) in (0u32..).zip(&mesh.shape.triangles) {
            let points: Vec<[f64; 3]> = corners
                .iter()
                .filter_map(|corner| {
                    Some(
                        mesh.shape
                            .vertices
                            .get(usize::try_from(*corner).ok()?)?
                            .map(f64::from),
                    )
                })
                .collect();
            let middle = super::centroid(&points);
            if ground
                .water(worldspace, middle[0], middle[1])
                .is_some_and(|surface| middle[2] < surface)
            {
                mesh.water.insert(number);
            }
        }
    }
}

/// A number rounded to a whole game unit.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i32 {
    value.round().clamp(-1.0e9, 1.0e9) as i32
}

/// The outside cells the box from `min` to `max` touches.
pub fn cells_of_box(min: [f64; 2], max: [f64; 2]) -> BTreeSet<(i32, i32)> {
    let mut cells = BTreeSet::new();
    for x in cell_of(min[0])..=cell_of(max[0]) {
        for y in cell_of(min[1])..=cell_of(max[1]) {
            cells.insert((x, y));
        }
    }
    cells
}
