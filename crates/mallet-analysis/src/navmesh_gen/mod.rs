//! A generator of navigation meshes in the way of Recast and the Creation
//! Kit (ADR 0119): from the solid world, the paths characters walk on.
//!
//! 1. **Voxels** ([`raster`]). The land's and the models' triangles are
//!    cut into columns of a few game units; each column keeps the solid
//!    stretches of height in it. A stretch whose top faces up no steeper
//!    than characters walk is a floor.
//! 2. **Floors** ([`field`]). A floor with room for a character above it;
//!    floors are linked where a character can step between them. The floors
//!    within a character's radius of an edge are taken away (erosion).
//!    What is left is cut into regions: linked floors in one outside cell.
//! 3. **Outlines** ([`contour`]). The edge of each region is traced and
//!    simplified.
//! 4. **Triangles** ([`triangulate`]). Over each region, a constrained
//!    triangulation keeping the outline's edges, with points inside that
//!    hold the heights of slopes.
//!
//! Joining to paths that exist, doors, water and the write into the
//! records belong to the callers (`navmesh_repair::generate`); this
//! module knows nothing of navigation meshes.

pub(crate) mod contour;
pub(crate) mod field;
pub(crate) mod raster;
pub(crate) mod triangulate;

pub(crate) use triangulate::{RegionMesh, Side};

/// A triangle of the solid world, in game units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tri {
    /// Its corners.
    pub(crate) corners: [[f64; 3]; 3],
}

/// What the generator is told about the characters and its own detail.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    /// The side of a column, in game units; a divisor of an outside cell's
    /// side (4096) so that cell borders lie between columns.
    pub(crate) cell: f64,
    /// The height of a unit of height, in game units.
    pub(crate) height: f64,
    /// How high a character is.
    pub(crate) agent_height: f64,
    /// How wide a character is, in half: how far paths keep from walls.
    pub(crate) agent_radius: f64,
    /// How high a step a character climbs.
    pub(crate) climb: f64,
    /// The steepest slope a character walks, in degrees.
    pub(crate) slope: f64,
    /// How far, in columns, a simplified outline may lie from the traced
    /// one.
    pub(crate) simplify: f64,
    /// Points inside a region every this many columns.
    pub(crate) sample: i64,
    /// Regions of fewer floors than this are left out unless a seed
    /// stands on them.
    pub(crate) min_region: usize,
    /// Whether the faces of models count as floors from both sides.
    pub(crate) both_ways: bool,
}

impl Settings {
    /// The humanoids of Skyrim: about 128 units tall, 25 wide in half, a
    /// step of 44 units.
    pub(crate) fn skyrim(cell: f64) -> Self {
        Self {
            cell,
            height: 4.0,
            agent_height: 128.0,
            agent_radius: 24.0,
            climb: 44.0,
            slope: 48.0,
            simplify: 1.3,
            sample: 12,
            min_region: 24,
            both_ways: false,
        }
    }
}

/// What is to be made paths of.
pub(crate) struct Input<'a> {
    /// Everything solid: the land, the models, in the world's
    /// coordinates.
    pub(crate) solids: &'a [Tri],
    /// The box paths are made for, west and south corner.
    pub(crate) min: [f64; 2],
    /// The box paths are made for, east and north corner.
    pub(crate) max: [f64; 2],
    /// The side of an outside cell, `None` inside.
    pub(crate) cell_side: Option<f64>,
    /// Places characters are to be able to stand at: doors, markers. Regions
    /// they stand on are kept however small.
    pub(crate) seeds: &'a [[f64; 3]],
}

/// The most columns of the heightfield: a square of about 4 cells at 8
/// units.
const MOST_COLUMNS: usize = 4_000_000;

/// How far beyond the box, in game units, the world is looked at so that
/// erosion at its border is right.
const MARGIN: f64 = 64.0;

/// Makes paths for the world of `input`: the triangles over every
/// region whose cell the box reaches. `None` where the box is too large or
/// empty.
pub(crate) fn generate(settings: &Settings, input: &Input<'_>) -> Option<Vec<RegionMesh>> {
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for tri in input.solids {
        for corner in &tri.corners {
            low = low.min(corner[2]);
            high = high.max(corner[2]);
        }
    }
    if !(low.is_finite() && high.is_finite() && low <= high) {
        return None;
    }
    let mut field = raster::Heightfield::new(
        settings,
        [input.min[0] - MARGIN, input.min[1] - MARGIN],
        [input.max[0] + MARGIN, input.max[1] + MARGIN],
        low - settings.height,
        high + settings.agent_height,
        MOST_COLUMNS,
    )?;
    for tri in input.solids {
        field.add(settings, tri);
    }
    field.step_over_low_obstacles(units(settings.climb / settings.height));
    let mut floors = field::Floors::of(&field, settings, input.cell_side);
    floors.seed(
        &field,
        input.seeds,
        units(settings.agent_height / settings.height),
    );
    floors.drop_small(settings.min_region);
    let outlines = contour::outlines(&field, &floors, settings);
    let mut meshes = triangulate::triangulate(&field, &floors, &outlines, settings);
    if let Some(side) = input.cell_side {
        let cells = |value: f64| -> i32 { whole_cell(value / side) };
        let (west, south) = (cells(input.min[0]), cells(input.min[1]));
        // The box's far edge belongs to the cell before it.
        let (east, north) = (cells(input.max[0] - 1.0), cells(input.max[1] - 1.0));
        meshes.retain(|mesh| {
            mesh.cell.0 >= west
                && mesh.cell.0 <= east
                && mesh.cell.1 >= south
                && mesh.cell.1 <= north
        });
    }
    Some(meshes)
}

#[allow(clippy::cast_possible_truncation)]
fn units(value: f64) -> i32 {
    value.ceil().clamp(0.0, f64::from(i32::MAX / 4)) as i32
}

#[allow(clippy::cast_possible_truncation)]
fn whole_cell(value: f64) -> i32 {
    value
        .floor()
        .clamp(f64::from(i32::MIN / 2), f64::from(i32::MAX / 2)) as i32
}

#[cfg(test)]
mod tests;
