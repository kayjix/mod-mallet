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

use std::collections::{BTreeMap, BTreeSet};

use crate::stable::HashMap;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{
    Beyond, GroundCell, NavmeshShape, NearHidden, PlacedDestination,
};
use mallet_core::facts::objects::Place;
use mallet_core::grid::cell_of;
use mallet_core::reach::DestinationKind;

use super::step_across::Spots;
use super::{Built, Laid, OpenEdge, PathsRepair, RepairedNavmesh, Work, centroid};
use crate::contact::Point;
use crate::geometry::mesh_vertex;
use crate::navmesh_gen::{self, Input, Seams, Settings, Side, Tri};
use crate::walkways::{Ground, Hidden, Surface};

/// The side of an outside cell, in game units
/// ([`mallet_core::grid::CELL_SIDE`], as the generator counts).
const CELL_SIDE: f64 = 4096.0;

/// The most triangles or vertices of one mesh: the numbers are two bytes
/// (65,535 at most), and this stays well under it.
const MOST_IN_A_MESH: usize = 60_000;

/// How much two edges along a cell border, or two corners at one spot, may
/// differ in height and still be one: a little more than a step (the
/// generator's 44 units).
const BORDER_STEP: i32 = 48;

/// The side of the finer columns, in game units.
const FINE_COLUMN: f64 = 8.0;

/// The side of the columns where the finer ones would be too many.
const COARSE_COLUMN: f64 = 16.0;

/// The most columns for the finer columns: beyond them the generator works
/// with the coarser. A cell has 262,144 of the finer columns, so this is six
/// and a half cells; the generator itself refuses more than 4 million.
const FINE_COLUMNS: f64 = 1_700_000.0;

/// The generator's settings for the box from `min` to `max`: the finer
/// columns where they are not too many.
fn settings_for(min: [f64; 2], max: [f64; 2]) -> Settings {
    let columns = ((max[0] - min[0]) / FINE_COLUMN) * ((max[1] - min[1]) / FINE_COLUMN);
    Settings::skyrim(if columns <= FINE_COLUMNS {
        FINE_COLUMN
    } else {
        COARSE_COLUMN
    })
}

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

/// Makes the meshes of `generation`: one for each of its cells, or one for
/// an interior. It does not ask whether a cell has a mesh already: the
/// caller hands in only cells without one ([`cells_with_meshes`] tells
/// which have), and the meshes of `near` are only linked to along the cell
/// borders.
#[allow(clippy::too_many_lines)]
pub fn generate(generation: &Generation<'_>) -> Built {
    let mut lap = navmesh_gen::Lap::start();
    let started = std::time::Instant::now();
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
    // What stands there, once: the generator's solids and what the corner
    // joints are tried against.
    let surfaces: Vec<Surface> = generation
        .solids
        .iter()
        .filter(|hidden| !hidden.is_opening())
        .filter_map(Surface::of_collision)
        .collect();
    let mut solids: Vec<Tri> = surfaces
        .iter()
        .flat_map(|surface| surface.triangles().iter())
        .map(|corners| Tri { corners: *corners })
        .collect();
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
    let collision = lap.lap();
    let settings = settings_for(min, max);
    let Some(generated) = navmesh_gen::generate(
        &settings,
        &Input {
            solids: &solids,
            min,
            max,
            cell_side: outside.then_some(CELL_SIDE),
            seeds: &seeds,
            rooted: true,
            seams: None,
        },
    ) else {
        return Built {
            too_large: true,
            ..Built::default()
        };
    };
    // A region too large for the generator, or one it could make no net
    // for, is a hole in the paths, not a place without any: refuse rather
    // than write the hole.
    if generated.too_big || generated.failed {
        return Built {
            too_large: true,
            ..Built::default()
        };
    }
    let quality = rated(generated.stats);
    lap.lap();
    let mut created = assemble(generation, &generated.meshes);
    if created.iter().any(|mesh| {
        mesh.shape.triangles.len() > MOST_IN_A_MESH || mesh.shape.vertices.len() > MOST_IN_A_MESH
    }) {
        return Built {
            too_large: true,
            ..Built::default()
        };
    }
    let mut repair = link_borders(generation, &mut created);
    repair.unkept = generated.unkept;
    add_doors(generation, &mut created);
    mark_water(generation, &mut created);
    let links = lap.lap();
    let mut built = Built {
        repair,
        too_large: false,
        created,
        quality: Some(quality),
        inside_buildings: 0,
        given_back: 0,
        overlap_millis: 0,
        steps_across: 0,
        restored: BTreeSet::new(),
        joints: super::Joints::default(),
        timings: navmesh_gen::Timings {
            collision,
            links,
            total: micros(started),
            ..generated.timings
        },
    };
    // Fans of new paths that meet at a corner only are joined by a triangle.
    super::joints::join_built(&mut built, &super::joints::blocked_by(&surfaces));
    built
}

/// The microseconds since `started`.
fn micros(started: std::time::Instant) -> u64 {
    u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX)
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
pub(super) fn land(
    ground: &[GroundCell],
    world: &RecordId,
    min: [f64; 2],
    max: [f64; 2],
) -> Vec<Tri> {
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
                triangles.push(Tri { corners: [a, b, c] });
                triangles.push(Tri { corners: [a, c, d] });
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
        // Only the cells asked for: the box around them may hold cells that
        // have a mesh of the game's, and nothing is laid over those.
        if matches!(generation.place, Place::Exterior { .. })
            && !generation.cells.contains(&region.cell)
        {
            continue;
        }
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
            // A number that does not fit (more than four thousand million
            // corners or triangles) becomes 0 or the last number here; such
            // a mesh is far over [`MOST_IN_A_MESH`] and is refused as too
            // large by the caller before anything reads these.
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
    let side = mallet_core::grid::CELL_SIDE;
    let height = i32::midpoint(a[2], b[2]);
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

/// The key of an edge between two regions: its two ends.
type EdgeKey = ([i32; 2], [i32; 2]);

/// Links the new meshes along cell borders, to each other and to the
/// game's meshes of the neighbouring cells.
#[allow(clippy::too_many_lines)]
fn link_borders(generation: &Generation<'_>, created: &mut [CreatedMesh]) -> PathsRepair {
    let mut links: Vec<(usize, u32, usize, RecordId, u32)> = Vec::new();
    // Edges that lead onto a triangle of the same mesh, on the other side
    // of a border between two regions.
    let mut inner: Vec<(usize, u32, usize, u32)> = Vec::new();
    let mut done: BTreeSet<(usize, u32, usize)> = BTreeSet::new();
    // The edges between two regions have the same ends on both sides.
    let mut by_ends: HashMap<EdgeKey, Vec<(usize, u32, usize, i32)>> = HashMap::default();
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
                i32::midpoint(a[2], b[2]),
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
    for edge in &new_edges {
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
        let triangles = created.iter().enumerate().flat_map(|(index, mesh)| {
            (0u32..)
                .zip(&mesh.shape.triangles)
                .filter_map(move |(number, _)| {
                    Some((index, number, triangle_of(&mesh.shape, number)?))
                })
        });
        if let Some((index, number)) = door_triangle(at, triangles)
            && let Some(mesh) = created.get_mut(index)
        {
            mesh.shape.doors.push((number, door.id.clone()));
        }
    }
}

/// The triangle a door at `at` gets as its door triangle: of `triangles`
/// (each with the mesh it belongs to, its number and its corners), the one
/// nearest to the door seen from above, within [`navmesh_gen::DOOR_REACH`]
/// of it and with its middle within [`navmesh_gen::DOOR_HEIGHT`] of its
/// height; the first of two that lie as near. Its mesh and number.
fn door_triangle(
    at: Point,
    triangles: impl Iterator<Item = (usize, u32, [Point; 3])>,
) -> Option<(usize, u32)> {
    let mut best: Option<(f64, usize, u32)> = None;
    for (mesh, number, corners) in triangles {
        let middle = centroid(&corners);
        if (middle[2] - at[2]).abs() > navmesh_gen::DOOR_HEIGHT {
            continue;
        }
        let away = distance_to_triangle(&corners, at);
        if away <= navmesh_gen::DOOR_REACH && best.is_none_or(|(known, _, _)| away < known) {
            best = Some((away, mesh, number));
        }
    }
    best.map(|(_, mesh, number)| (mesh, number))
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

/// The paths that stay, to ask whether a point lies on them.
pub(super) struct PathIndex {
    triangles: Vec<[[f64; 3]; 3]>,
    buckets: HashMap<(i64, i64), Vec<usize>>,
}

/// The side of a bucket of [`PathIndex`].
const BUCKET: f64 = 64.0;

impl PathIndex {
    pub(super) fn new(triangles: Vec<[[f64; 3]; 3]>) -> Self {
        let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::default();
        for (number, corners) in triangles.iter().enumerate() {
            let (low, high) =
                corners
                    .iter()
                    .fold(([f64::MAX; 2], [f64::MIN; 2]), |(low, high), corner| {
                        (
                            [low[0].min(corner[0]), low[1].min(corner[1])],
                            [high[0].max(corner[0]), high[1].max(corner[1])],
                        )
                    });
            for x in bucket_of(low[0])..=bucket_of(high[0]) {
                for y in bucket_of(low[1])..=bucket_of(high[1]) {
                    buckets.entry((x, y)).or_default().push(number);
                }
            }
        }
        Self { triangles, buckets }
    }

    /// Whether `x`, `y` lies in a triangle seen from above, whatever its
    /// height, or within `margin` of one along the axes.
    pub(super) fn over(&self, x: f64, y: f64, margin: f64) -> bool {
        [
            [x, y],
            [x - margin, y],
            [x + margin, y],
            [x, y - margin],
            [x, y + margin],
        ]
        .iter()
        .any(|[x, y]| {
            let key = (bucket_of(*x), bucket_of(*y));
            self.buckets.get(&key).is_some_and(|numbers| {
                numbers.iter().any(|number| {
                    self.triangles
                        .get(*number)
                        .is_some_and(|corners| height_in(corners, [*x, *y, 0.0]).is_some())
                })
            })
        })
    }

    /// Whether `point` lies on a triangle seen from above, at about its
    /// height (a step).
    pub(super) fn covers(&self, point: [f64; 3]) -> bool {
        let key = (bucket_of(point[0]), bucket_of(point[1]));
        self.buckets.get(&key).is_some_and(|numbers| {
            numbers.iter().any(|number| {
                self.triangles.get(*number).is_some_and(|corners| {
                    height_in(corners, point)
                        .is_some_and(|z| (z - point[2]).abs() <= super::build::CLIMB)
                })
            })
        })
    }
}

#[allow(clippy::cast_possible_truncation)]
fn bucket_of(value: f64) -> i64 {
    (value / BUCKET).floor().clamp(-1.0e9, 1.0e9) as i64
}

/// The height of a triangle over `point`, if the point lies in it seen from
/// above.
fn height_in(corners: &[[f64; 3]; 3], point: [f64; 3]) -> Option<f64> {
    let [a, b, c] = *corners;
    let total = crate::tin::orient(a, b, c);
    if total.abs() < 1e-9 {
        return None;
    }
    let first = crate::tin::orient(b, c, point) / total;
    let second = crate::tin::orient(c, a, point) / total;
    let third = 1.0 - first - second;
    (first >= -1e-9 && second >= -1e-9 && third >= -1e-9)
        .then_some(first * a[2] + second * b[2] + third * c[2])
}

/// Which corners of the new triangles lie at each spot (whole game units,
/// seen from above): the list of corners itself is the caller's, and this
/// finds a corner in it by where it lies.
#[derive(Default)]
struct BySpot(HashMap<(i64, i64), Vec<usize>>);

impl super::step_across::Spots for BySpot {
    /// The number of the corner at `at` among `corners`, added where there
    /// is none yet at its spot within [`BORDER_STEP`] of its height.
    fn corner_at(&mut self, at: Point, corners: &mut Vec<Point>) -> usize {
        let known = self.0.entry(place_key(at)).or_default();
        if let Some(found) = known.iter().find(|number| {
            corners
                .get(**number)
                .is_some_and(|other| (other[2] - at[2]).abs() <= f64::from(BORDER_STEP))
        }) {
            return *found;
        }
        corners.push(at);
        known.push(corners.len() - 1);
        corners.len() - 1
    }

    /// Takes the corners from number `length` on out of `corners` and out of
    /// the spots, as if they had never been asked for.
    fn forget_from(&mut self, length: usize, corners: &mut Vec<Point>) {
        for at in corners.iter().skip(length) {
            let key = place_key(*at);
            if let Some(known) = self.0.get_mut(&key) {
                known.retain(|number| *number < length);
                if known.is_empty() {
                    self.0.remove(&key);
                }
            }
        }
        corners.truncate(length);
    }
}

/// A corner's spot rounded to whole game units.
#[allow(clippy::cast_possible_truncation)]
fn place_key(at: Point) -> (i64, i64) {
    // Coordinates of the games are far inside the range.
    (
        at[0].round().clamp(-1.0e9, 1.0e9) as i64,
        at[1].round().clamp(-1.0e9, 1.0e9) as i64,
    )
}

/// Paths made new where a mod placed objects, in cells that have paths
/// already (ADR 0119): the triangles the objects stand in are taken out;
/// the generator makes paths over the ground there and over what the
/// objects carry; and what joins the paths around, along their open edges,
/// is laid into their meshes.
#[allow(clippy::too_many_lines)]
pub fn join(near: &NearHidden, new: &[Hidden<'_>], around: &[Hidden<'_>]) -> Built {
    join_swimming(near, new, around, &[])
}

/// As [`join`], knowing which triangles of each mesh of `near` are flagged
/// as water (`swimming`, by the number of the mesh): characters swim there,
/// so such a triangle is not counted as lying inside a building, and the new
/// triangles that take the place of a swimming one are water too.
#[allow(clippy::too_many_lines)]
pub fn join_swimming(
    near: &NearHidden,
    new: &[Hidden<'_>],
    around: &[Hidden<'_>],
    swimming: &[BTreeSet<u32>],
) -> Built {
    let Some(place) = new.first().map(|object| &object.object.place) else {
        return Built::default();
    };
    let here = |object: &&Hidden<'_>| &object.object.place == place && !object.is_opening();
    let new: Vec<Surface> = new
        .iter()
        .filter(here)
        .filter_map(Surface::of_collision)
        .collect();
    let around: Vec<Surface> = around
        .iter()
        .filter(here)
        .filter_map(Surface::of_collision)
        .collect();
    let mut work = Work::new(near);
    let mut carved: Vec<[Point; 3]> = Vec::new();
    let mut swum: Vec<[Point; 3]> = Vec::new();
    let mut inside = 0usize;
    for index in work.used_in(place) {
        let Some(shape) = near.navmeshes.get(index) else {
            continue;
        };
        let taken = super::stood_in(shape, &new);
        for number in &taken {
            if let Some(corners) = triangle_of(shape, *number) {
                carved.push(corners);
                if swimming
                    .get(index)
                    .is_some_and(|water| water.contains(number))
                {
                    swum.push(corners);
                } else if new
                    .iter()
                    .chain(&around)
                    .any(|surface| surface.encloses_triangle(corners))
                {
                    inside += 1;
                }
            }
        }
        if !taken.is_empty() {
            work.removed
                .entry(index)
                .or_default()
                .extend(taken.iter().copied());
            work.blocked.entry(index).or_default().extend(taken);
        }
    }
    work.cut();

    // Where paths are made: around the objects and what was taken out.
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for surface in &new {
        let (least, most) = surface.bounds();
        low = [low[0].min(least[0]), low[1].min(least[1])];
        high = [high[0].max(most[0]), high[1].max(most[1])];
    }
    for corners in &carved {
        for corner in corners {
            low = [low[0].min(corner[0]), low[1].min(corner[1])];
            high = [high[0].max(corner[0]), high[1].max(corner[1])];
        }
    }
    if !(low[0] <= high[0] && low[1] <= high[1]) {
        return Built::default();
    }
    let reach = super::build::AROUND;
    let (min, max) = (
        [low[0] - reach, low[1] - reach],
        [high[0] + reach, high[1] + reach],
    );
    let solids: Vec<Tri> = new
        .iter()
        .chain(&around)
        .flat_map(|surface| surface.triangles().iter())
        .map(|corners| Tri { corners: *corners })
        .collect();
    let mut built = lay_over(
        work,
        near,
        place,
        (min, max),
        solids,
        &carved,
        &[],
        None,
        None,
    );
    built.inside_buildings = u32::try_from(inside).unwrap_or(u32::MAX);
    let (blocks_new, blocks_around) = (
        super::joints::blocked_by(&new),
        super::joints::blocked_by(&around),
    );
    super::joints::join_built(&mut built, &|corners| {
        blocks_new(corners) || blocks_around(corners)
    });
    // After the joints, so that a triangle laid over swimming ground between
    // two dry neighbours is flagged as water too.
    super::relay::mark_swimming(&mut built, &swum);
    built
}

/// Makes paths over the box `window` (west and south corner, east and north
/// corner) of `place`, over the land, `solids` (the surfaces that stand
/// there) and `ground_taken_out` (what the paths taken out said was ground), joined to
/// the open edges of the paths of `work` that stay, and lays what joins them
/// into the meshes. The door entries `work` took out go to the new triangles
/// beside the doors of `doors`, where there are any. With `wanted`, paths
/// are made only where it says so (a point of the ground). With `brought`,
/// a stretch that lies on what the patch brings is laid though no open edge
/// reaches it, with the step onto it where one can be taken
/// ([`super::step_across`]).
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub(super) fn lay_over(
    mut work: Work<'_>,
    near: &NearHidden,
    place: &Place,
    window: ([f64; 2], [f64; 2]),
    mut solids: Vec<Tri>,
    ground_taken_out: &[[Point; 3]],
    doors: &[PlacedDestination],
    wanted: Option<&dyn Fn([f64; 3]) -> bool>,
    brought: Option<&super::step_across::Brought<'_>>,
) -> Built {
    let mut lap = navmesh_gen::Lap::start();
    let started = std::time::Instant::now();
    let (min, max) = window;
    let (world, outside) = match place {
        Place::Exterior { worldspace } => (Some(worldspace), true),
        Place::Interior { .. } => (None, false),
    };
    if let Some(world) = world {
        solids.extend(land(&near.ground, world, min, max));
    }
    // What the game's paths said was ground where objects stand now: the
    // floor where there is no land, as inside.
    solids.extend(
        ground_taken_out
            .iter()
            .map(|corners| Tri { corners: *corners }),
    );
    solids.retain(|tri| overlaps(tri, min, max));
    let still = remaining(&work, place, min, max);
    // The paths that stay are ground too, so that the ground beside them does
    // not look like an edge, whatever the land says.
    solids.extend(still.iter().map(|corners| Tri { corners: *corners }));
    let paths = PathIndex::new(still.clone());
    let (points, segments, sides) = open_edges_of(&work, place, min, max);
    // Ground where no paths are wanted is left out as ground with paths is.
    let covered =
        |point: [f64; 3]| paths.covers(point) || wanted.is_some_and(|wanted| !wanted(point));
    let collision = lap.lap();
    let settings = settings_for(min, max);
    let Some(generated) = navmesh_gen::generate(
        &settings,
        &Input {
            solids: &solids,
            min,
            max,
            cell_side: outside.then_some(CELL_SIDE),
            seeds: &[],
            rooted: false,
            seams: Some(&Seams {
                covered: &covered,
                points: &points,
                segments: &segments,
            }),
        },
    ) else {
        return Built {
            too_large: true,
            ..Built::default()
        };
    };
    // A region too large for the generator, or one it could make no net
    // for, is a hole in the paths, not a place without any: refuse rather
    // than write the hole.
    if generated.too_big || generated.failed {
        return Built {
            too_large: true,
            ..Built::default()
        };
    }
    lap.lap();
    // One list of corners for all regions: where two regions meet, the
    // corners are the same, so that their triangles join.
    let mut corners: Vec<Point> = Vec::new();
    let mut by_spot = BySpot::default();
    let mut triangles: Vec<[usize; 3]> = Vec::new();
    for mesh in &generated.meshes {
        let numbers: Vec<usize> = mesh
            .vertices
            .iter()
            .map(|vertex| by_spot.corner_at(*vertex, &mut corners))
            .collect();
        for triangle in &mesh.triangles {
            let (Some(a), Some(b), Some(c)) = (
                numbers.get(triangle[0]),
                numbers.get(triangle[1]),
                numbers.get(triangle[2]),
            ) else {
                continue;
            };
            if a != b && b != c && a != c {
                triangles.push([*a, *b, *c]);
            }
        }
    }
    // The open edges the new triangles lie beside.
    let mut side_map: HashMap<(usize, usize), &OpenEdge> = HashMap::default();
    for side in &sides {
        let (Some(from), Some(to)) = (
            nearest(&corners, &by_spot, side.from),
            nearest(&corners, &by_spot, side.to),
        ) else {
            continue;
        };
        if from != to {
            side_map.insert((from, to), side);
        }
    }
    let ground = Ground::new(near);
    let mut laid = Vec::new();
    // What the patch brings and no open edge reaches (the deck of a boat it
    // moved): kept, and joined by a step where an edge of the paths faces it.
    let stepped = brought.map(|brought| {
        // What the paths said was ground is something to stand on too.
        let old_ground = PathIndex::new(still.iter().chain(ground_taken_out).copied().collect());
        let supported = |point: Point| (brought.supported)(point) || old_ground.covers(point);
        let brought = super::step_across::Brought {
            carries: brought.carries,
            blocked: brought.blocked,
            supported: &supported,
            in_body: brought.in_body,
        };
        super::step_across::step_across(
            &mut corners,
            &mut triangles,
            &mut side_map,
            &sides,
            &still,
            place,
            doors,
            &brought,
            &mut by_spot,
        )
    });
    let kept: BTreeSet<usize> = stepped
        .as_ref()
        .map_or_default(|stepped| stepped.kept.iter().copied().collect());
    for group in super::groups_of(&triangles) {
        if !super::joins_a_side(&triangles, &group, &side_map)
            && !group.iter().any(|number| kept.contains(number))
        {
            continue;
        }
        let group_triangles: Vec<[usize; 3]> = group
            .iter()
            .filter_map(|number| triangles.get(*number).copied())
            .collect();
        let joined = group_triangles
            .iter()
            .flat_map(super::directed_edges)
            .filter(|edge| side_map.contains_key(edge))
            .count();
        let middles: Vec<Point> = group_triangles
            .iter()
            .filter_map(|triangle| Some(super::centroid(&super::corners_of(&corners, triangle)?)))
            .collect();
        work.lay(
            place,
            &corners,
            &group_triangles,
            &side_map,
            world.map(|world| (world, &ground)),
        );
        laid.push(Laid {
            place: place.clone(),
            centre: super::centroid(&middles),
            triangles: group_triangles.len(),
            joined,
        });
    }
    let reattached = reattach_doors(&mut work, place, doors);
    let mut repair = work.finish(laid, 0, Vec::new(), super::carry::Carry::default());
    repair.doors_reattached = reattached;
    repair.unkept += generated.unkept;
    Built {
        repair,
        too_large: false,
        created: Vec::new(),
        quality: Some(rated(generated.stats)),
        inside_buildings: 0,
        given_back: 0,
        overlap_millis: 0,
        steps_across: stepped.map_or(0, |stepped| {
            u32::try_from(stepped.steps).unwrap_or(u32::MAX)
        }),
        restored: BTreeSet::new(),
        joints: super::Joints::default(),
        timings: navmesh_gen::Timings {
            collision,
            links: lap.lap(),
            total: micros(started),
            ..generated.timings
        },
    }
}

/// Gives the door entries that were taken out with their triangles the new
/// triangle next to their door, as the Creation Kit does
/// ([`door_triangle`]). A door
/// without a new triangle beside it stays lost. Returns the doors given one.
fn reattach_doors(
    work: &mut Work<'_>,
    place: &Place,
    doors: &[PlacedDestination],
) -> Vec<RecordId> {
    let mut moved = Vec::new();
    let lost: Vec<RecordId> = work.lost_doors.iter().cloned().collect();
    for door in lost {
        let Some(at) = doors
            .iter()
            .find(|each| {
                each.id == door && each.kind == DestinationKind::Door && &each.place == place
            })
            .map(|each| each.position.map(f64::from))
        else {
            continue;
        };
        let triangles = work.added.iter().flat_map(|(owner, numbers)| {
            let shape = work.shape(*owner);
            numbers
                .iter()
                .filter_map(move |number| Some((*owner, *number, triangle_of(shape?, *number)?)))
        });
        let Some((owner, number)) = door_triangle(at, triangles) else {
            continue;
        };
        if let Some(shape) = work.edit(owner) {
            shape.doors.push((number, door.clone()));
            work.lost_doors.remove(&door);
            moved.push(door);
        }
    }
    moved
}

/// The corner nearest to `at` among those at about its spot, if any.
fn nearest(corners: &[Point], by_spot: &BySpot, at: Point) -> Option<usize> {
    let key = place_key(at);
    let mut best: Option<(f64, usize)> = None;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for number in by_spot
                .0
                .get(&(key.0 + dx, key.1 + dy))
                .into_iter()
                .flatten()
            {
                let Some(other) = corners.get(*number) else {
                    continue;
                };
                let off = (other[0] - at[0]).hypot(other[1] - at[1]) + (other[2] - at[2]).abs();
                if off <= 3.0 && best.is_none_or(|(known, _)| off < known) {
                    best = Some((off, *number));
                }
            }
        }
    }
    best.map(|(_, number)| number)
}

/// The corners of triangle `number` of `shape`.
pub fn triangle_of(shape: &NavmeshShape, number: u32) -> Option<[Point; 3]> {
    let corners = shape.triangles.get(usize::try_from(number).ok()?)?;
    Some([
        mesh_vertex(shape, corners[0])?,
        mesh_vertex(shape, corners[1])?,
        mesh_vertex(shape, corners[2])?,
    ])
}

/// The triangles of the paths in `place` that stay, near the box.
fn remaining(work: &Work<'_>, place: &Place, min: [f64; 2], max: [f64; 2]) -> Vec<[Point; 3]> {
    let mut found = Vec::new();
    for index in work.used_in(place) {
        let Some(shape) = work.shape(index) else {
            continue;
        };
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if work.is_removed(index, number) {
                continue;
            }
            if let Some(corners) = triangle_of(shape, number)
                && corners.iter().any(|[x, y, _]| {
                    *x >= min[0] - 64.0
                        && *x <= max[0] + 64.0
                        && *y >= min[1] - 64.0
                        && *y <= max[1] + 64.0
                })
            {
                found.push(corners);
            }
        }
    }
    found
}

/// The open edges of the paths in `place` near the box, turned so that
/// their open side lies on the left, as the ends of those edges (without
/// doubles) and the edges between those.
fn open_edges_of(
    work: &Work<'_>,
    place: &Place,
    min: [f64; 2],
    max: [f64; 2],
) -> (Vec<Point>, Vec<(usize, usize)>, Vec<OpenEdge>) {
    let mut points: Vec<Point> = Vec::new();
    let mut known: HashMap<[i64; 3], usize> = HashMap::default();
    let mut segments = Vec::new();
    let mut sides = Vec::new();
    for index in work.used_in(place) {
        let Some(shape) = work.shape(index) else {
            continue;
        };
        for (number, (corners, edges)) in (0u32..).zip(shape.triangles.iter().zip(&shape.edges)) {
            if work.is_removed(index, number) {
                continue;
            }
            for (edge, beyond) in edges.iter().enumerate() {
                if *beyond != Beyond::Nothing {
                    continue;
                }
                let (Some(&start), Some(&end)) = (corners.get(edge), corners.get((edge + 1) % 3))
                else {
                    continue;
                };
                let (Some(from), Some(to)) = (mesh_vertex(shape, start), mesh_vertex(shape, end))
                else {
                    continue;
                };
                let near = |[x, y, _]: Point| {
                    x >= min[0] - 32.0
                        && x <= max[0] + 32.0
                        && y >= min[1] - 32.0
                        && y <= max[1] + 32.0
                };
                if !near(from) && !near(to) {
                    continue;
                }
                // The triangle lies left of its edge; the open side right.
                let mut number_of = |at: Point| -> usize {
                    *known.entry(at.map(super::whole)).or_insert_with(|| {
                        points.push(at);
                        points.len() - 1
                    })
                };
                let (first, second) = (number_of(to), number_of(from));
                segments.push((first, second));
                sides.push(OpenEdge {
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
    (points, segments, sides)
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::navmeshes::GroundCell;
    use mallet_core::facts::objects::{BaseKind, Bounds, PlacedObject};

    use super::*;

    #[test]
    fn corners_that_are_forgotten_are_gone_from_the_list_and_from_their_spots() {
        let mut spots = BySpot::default();
        let mut corners: Vec<Point> = Vec::new();
        let first = spots.corner_at([10.0, 20.0, 0.0], &mut corners);
        // The same spot within a step of its height is the same corner.
        assert_eq!(spots.corner_at([10.2, 19.8, 30.0], &mut corners), first);
        // A storey higher it is another, and so is another spot.
        let above = spots.corner_at([10.0, 20.0, 300.0], &mut corners);
        let beside = spots.corner_at([500.0, 20.0, 0.0], &mut corners);
        assert_eq!((first, above, beside), (0, 1, 2));
        // Taken back to the first: the two added since are forgotten.
        spots.forget_from(1, &mut corners);
        assert_eq!(corners, vec![[10.0, 20.0, 0.0]]);
        assert_eq!(nearest(&corners, &spots, [500.0, 20.0, 0.0]), None);
        assert_eq!(nearest(&corners, &spots, [10.0, 20.0, 0.0]), Some(0));
        // Asked for again they are new corners, with the next numbers.
        assert_eq!(spots.corner_at([10.0, 20.0, 300.0], &mut corners), 1);
        assert_eq!(spots.corner_at([500.0, 20.0, 0.0], &mut corners), 2);
        assert_eq!(spots.0.values().map(Vec::len).sum::<usize>(), 3);
    }

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("Skyrim.esm", 0x3C),
        }
    }

    /// The game's paths: a square of 1,024 units from 0,0 in squares of 256,
    /// two triangles each, joined where they meet.
    fn ground() -> NavmeshShape {
        let (step, count) = (256, 4u32);
        let mut vertices = Vec::new();
        for row in 0..=count {
            for column in 0..=count {
                vertices.push([
                    i32::try_from(column).unwrap() * step,
                    i32::try_from(row).unwrap() * step,
                    0,
                ]);
            }
        }
        let at = |column: u32, row: u32| row * (count + 1) + column;
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        for row in 0..count {
            for column in 0..count {
                triangles.push([
                    at(column, row),
                    at(column + 1, row),
                    at(column + 1, row + 1),
                ]);
                triangles.push([
                    at(column, row),
                    at(column + 1, row + 1),
                    at(column, row + 1),
                ]);
            }
        }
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
            id: id("Skyrim.esm", 0x210),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: outside(),
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    /// A wall 400 long, 16 thick and 200 high across the middle of a row.
    fn wall() -> (PlacedObject, Bounds) {
        let object = PlacedObject {
            id: id("Walls.esp", 0x800),
            plugin: "Walls.esp".to_owned(),
            base: id("Walls.esp", 0x801),
            place: outside(),
            position: [512, 640, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        (
            object,
            Bounds {
                min: [-200, -8, 0],
                max: [200, 8, 200],
            },
        )
    }

    fn near(land: bool) -> NearHidden {
        NearHidden {
            navmeshes: vec![ground()],
            ground: if land {
                vec![GroundCell {
                    worldspace: id("Skyrim.esm", 0x3C),
                    x: 0,
                    y: 0,
                    heights: vec![0; 33 * 33],
                    water: None,
                }]
            } else {
                Vec::new()
            },
        }
    }

    fn joined(land: bool) -> Built {
        let (object, bounds) = wall();
        let hidden = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        join(&near(land), &hidden, &[])
    }

    fn flat_land(cells: &[(i32, i32)]) -> NearHidden {
        NearHidden {
            navmeshes: Vec::new(),
            ground: cells
                .iter()
                .map(|(x, y)| GroundCell {
                    worldspace: id("Skyrim.esm", 0x3C),
                    x: *x,
                    y: *y,
                    heights: vec![0; 33 * 33],
                    water: None,
                })
                .collect(),
        }
    }

    fn generated(
        near: &NearHidden,
        cells: &[(i32, i32)],
        destinations: &[PlacedDestination],
    ) -> Built {
        let cells: BTreeSet<(i32, i32)> = cells.iter().copied().collect();
        generate(&Generation {
            near,
            place: &outside(),
            cells: &cells,
            solids: &[],
            destinations,
            own: "Mod Mallet - Paths.esp",
        })
    }

    #[test]
    fn two_cells_of_flat_land_get_two_meshes_linked_along_their_border() {
        let cells = [(0, 0), (1, 0)];
        let built = generated(&flat_land(&cells), &cells, &[]);
        assert_eq!(built.created.len(), 2);
        let ids: Vec<RecordId> = built
            .created
            .iter()
            .map(|mesh| mesh.shape.id.clone())
            .collect();
        assert_ne!(ids[0], ids[1]);
        for mesh in &built.created {
            let links: Vec<&RecordId> = mesh
                .shape
                .edges
                .iter()
                .flatten()
                .filter_map(|beyond| match beyond {
                    Beyond::Link { navmesh, .. } => Some(navmesh),
                    _ => None,
                })
                .collect();
            assert!(links.len() > 4, "links across the border: {}", links.len());
            assert!(links.iter().all(|navmesh| **navmesh != mesh.shape.id));
        }
        // The links lead onto triangles whose edge lies along the border.
        let first = &built.created[0].shape;
        let second = &built.created[1].shape;
        for (number, edges) in first.edges.iter().enumerate() {
            for (edge, beyond) in edges.iter().enumerate() {
                let Beyond::Link { navmesh, triangle } = beyond else {
                    continue;
                };
                assert_eq!(navmesh, &second.id);
                let back = &second.edges[*triangle as usize];
                assert!(back.iter().any(|beyond| matches!(
                    beyond,
                    Beyond::Link { navmesh, triangle } if *navmesh == first.id && *triangle as usize == number
                )), "the link of edge {edge} is answered");
            }
        }
        let quality = built.quality.unwrap();
        assert!(
            quality.coverage >= 85 && quality.clearance >= 90,
            "{quality:?}"
        );
    }

    #[test]
    fn cells_not_asked_for_inside_the_box_get_no_mesh() {
        let land = [(0, 0), (1, 0), (2, 0)];
        let ask = [(0, 0), (2, 0)];
        let built = generated(&flat_land(&land), &ask, &[]);
        let made: BTreeSet<RecordId> = built
            .created
            .iter()
            .map(|mesh| mesh.shape.id.clone())
            .collect();
        assert_eq!(built.created.len(), 2, "{made:?}");
    }

    #[test]
    fn a_door_gets_the_triangle_next_to_it() {
        let door = PlacedDestination {
            id: id("Skyrim.esm", 0x900),
            plugin: "Skyrim.esm".to_owned(),
            kind: DestinationKind::Door,
            name: None,
            spoken: false,
            place: outside(),
            position: [2000, 2000, 0],
            leads_to: None,
        };
        let built = generated(
            &flat_land(&[(0, 0)]),
            &[(0, 0)],
            std::slice::from_ref(&door),
        );
        let mesh = &built.created[0].shape;
        assert_eq!(mesh.doors.len(), 1);
        assert_eq!(mesh.doors[0].1, door.id);
    }

    #[test]
    fn a_mesh_of_the_game_next_door_is_linked_both_ways() {
        // The game's paths in cell 0,0: the left half of a strip along the border.
        let mut near = flat_land(&[(0, 0), (1, 0)]);
        let mut next = ground();
        // Stretch the made-up square so that its east edge lies on x = 4096.
        for vertex in &mut next.vertices {
            vertex[0] += 4096 - 1024;
            vertex[1] += 1024;
        }
        near.navmeshes.push(next);
        let built = generated(&near, &[(1, 0)], &[]);
        assert_eq!(built.created.len(), 1);
        // The game's mesh changed by links onto the new one.
        assert_eq!(built.repair.navmeshes.len(), 1);
        let changed = &built.repair.navmeshes[0].after;
        assert!(changed.edges.iter().flatten().any(|beyond| matches!(
            beyond,
            Beyond::Link { navmesh, .. } if *navmesh == built.created[0].shape.id
        )));
    }

    #[test]
    fn paths_cut_by_a_wall_are_laid_around_it_on_the_land() {
        let built = joined(true);
        assert!(!built.too_large);
        assert!(built.repair.removed() > 0, "triangles are taken out");
        assert!(built.repair.added() > 0, "triangles are laid");
        assert_ne!(built.repair.laid.len(), 0, "and joined");
    }

    #[test]
    fn where_there_is_no_land_the_triangles_taken_out_are_the_ground() {
        let built = joined(false);
        assert!(built.repair.removed() > 0);
        assert!(built.repair.added() > 0);
        assert_ne!(built.repair.laid.len(), 0);
    }

    fn room() -> Place {
        Place::Interior {
            cell: id("House.esp", 0x10),
        }
    }

    /// A box standing in the interior `room`, from `min` to `max`.
    fn block(number: u32, min: [i32; 3], max: [i32; 3]) -> (PlacedObject, Bounds) {
        let object = PlacedObject {
            id: id("House.esp", 0x800 + number),
            plugin: "House.esp".to_owned(),
            base: id("House.esp", 0x900 + number),
            place: room(),
            position: [0, 0, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        (object, Bounds { min, max })
    }

    /// Whether some triangle of the made meshes holds the point `(x, y)`.
    #[allow(clippy::many_single_char_names)]
    fn paths_at(built: &Built, x: f64, y: f64) -> bool {
        built.created.iter().any(|mesh| {
            mesh.shape.triangles.iter().any(|corners| {
                let at = |index: u32| {
                    mesh.shape
                        .vertices
                        .get(usize::try_from(index).unwrap_or(usize::MAX))
                        .map(|v| (f64::from(v[0]), f64::from(v[1])))
                };
                let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2]))
                else {
                    return false;
                };
                let side = |p: (f64, f64), q: (f64, f64)| {
                    (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0)
                };
                let signs = [side(a, b), side(b, c), side(c, a)];
                signs.iter().all(|s| *s >= 0.0) || signs.iter().all(|s| *s <= 0.0)
            })
        })
    }

    /// Two rooms with a wall between them, and a door standing in the wall's
    /// doorway; the kind says what the door is.
    fn two_rooms(door_kind: Option<BaseKind>) -> Built {
        let blocks = [
            block(1, [0, 0, -32], [1200, 1000, 0]),
            block(2, [0, 0, 0], [1200, 24, 300]),
            block(3, [0, 976, 0], [1200, 1000, 300]),
            block(4, [0, 0, 0], [24, 1000, 300]),
            block(5, [1176, 0, 0], [1200, 1000, 300]),
            block(6, [588, 24, 0], [612, 400, 300]),
            block(7, [588, 600, 0], [612, 976, 300]),
            block(8, [588, 400, 0], [612, 600, 200]),
        ];
        let hidden: Vec<Hidden<'_>> = blocks
            .iter()
            .enumerate()
            .map(|(index, (object, bounds))| Hidden {
                object,
                mesh: None,
                bounds: Some(bounds),
                kind: if index == 7 { door_kind } else { None },
            })
            .collect();
        let place = room();
        generate(&Generation {
            near: &NearHidden::default(),
            place: &place,
            cells: &BTreeSet::new(),
            solids: &hidden,
            destinations: &[],
            own: "Mod Mallet - Paths.esp",
        })
    }

    #[test]
    fn a_closed_door_inside_is_an_opening_the_paths_run_through() {
        let built = two_rooms(Some(BaseKind::Door));
        assert!(paths_at(&built, 300.0, 500.0), "the room has paths");
        assert!(paths_at(&built, 900.0, 500.0), "so has the other");
        assert!(paths_at(&built, 600.0, 500.0), "and the doorway");
    }

    #[test]
    fn a_wall_that_is_no_door_stays_closed() {
        let built = two_rooms(None);
        assert!(!paths_at(&built, 600.0, 500.0));
    }

    #[test]
    fn a_door_outside_stays_a_wall() {
        let (mut object, bounds) = block(1, [0, 0, 0], [24, 100, 200]);
        object.place = outside();
        let door = Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: Some(BaseKind::Door),
        };
        assert!(!door.is_opening());
    }
}
