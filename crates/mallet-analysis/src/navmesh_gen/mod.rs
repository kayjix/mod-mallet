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
    /// Whether it is a piece of the land: a floor it makes is ground.
    pub(crate) land: bool,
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
            agent_height: tuned("MALLET_GEN_HEIGHT", 128.0),
            agent_radius: tuned("MALLET_GEN_RADIUS", 24.0),
            climb: tuned("MALLET_GEN_CLIMB", 44.0),
            slope: tuned("MALLET_GEN_SLOPE", 44.0),
            simplify: tuned("MALLET_GEN_SIMPLIFY", 2.0),
            sample: tuned("MALLET_GEN_SAMPLE", 16.0) as i64,
            min_region: tuned("MALLET_GEN_MIN", 24.0) as usize,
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
    /// Whether a region has to hold some of the land (or a seed) to stay:
    /// the roofs and ledges nobody gets to are left out.
    pub(crate) rooted: bool,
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
pub(crate) fn generate(settings: &Settings, input: &Input<'_>) -> Option<Generated> {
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
    let cells = input.cell_side.map(|side| {
        let cell = |value: f64| whole_cell(value / side);
        // The box's far edge belongs to the cell before it.
        (
            cell(input.min[0]),
            cell(input.min[1]),
            cell(input.max[0] - 1.0),
            cell(input.max[1] - 1.0),
        )
    });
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
    let started = std::time::Instant::now();
    let debug = std::env::var_os("MALLET_GEN_DEBUG").is_some();
    let mut floors = field::Floors::of(&field, settings, input.cell_side);
    if debug {
        eprintln!("floors {} in {:?}", floors.all.len(), started.elapsed());
    }
    floors.seed(
        &field,
        input.seeds,
        units(settings.agent_height / settings.height),
    );
    let target = |cell: (i32, i32)| match cells {
        Some((west, south, east, north)) => {
            cell.0 >= west && cell.0 <= east && cell.1 >= south && cell.1 <= north
        }
        None => true,
    };
    let reached = floors.reached();
    if std::env::var_os("MALLET_GEN_DEBUG").is_some() {
        for (index, region) in floors.regions.iter().enumerate() {
            let zs: Vec<i32> = floors
                .all
                .iter()
                .filter(|floor| floors.region_of_floor(floor) == Some(index))
                .map(|floor| floor.floor)
                .collect();
            let (lo, hi) = zs
                .iter()
                .fold((i32::MAX, i32::MIN), |(a, b), z| (a.min(*z), b.max(*z)));
            eprintln!(
                "region {index}: {} floors seeded {} reached {} z {}..{}",
                region.size,
                region.seeded,
                reached.get(index).copied().unwrap_or(false),
                field.z_of(lo),
                field.z_of(hi)
            );
        }
    }
    floors.drop_small(
        settings.min_region,
        input.rooted.then_some(reached.as_slice()),
    );
    let outlines = contour::outlines(&field, &floors, settings);
    if debug {
        eprintln!("outlines in {:?}", started.elapsed());
    }
    let mut meshes = triangulate::triangulate(&field, &floors, &outlines, settings);
    if debug {
        eprintln!("triangles in {:?}", started.elapsed());
    }
    if cells.is_some() {
        meshes.retain(|mesh| target(mesh.cell));
    }
    let stats = triangulate::fidelity(&field, &floors, &meshes, settings);
    Some(Generated { meshes, stats })
}

/// What the generator made.
pub(crate) struct Generated {
    /// The triangles of every region.
    pub(crate) meshes: Vec<RegionMesh>,
    /// How well they follow the floors.
    pub(crate) stats: Stats,
}

/// How well the triangles follow the floors they were made for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Stats {
    /// How many floors the regions with triangles have.
    pub(crate) floors: usize,
    /// How many of them lie under a triangle.
    pub(crate) covered: usize,
    /// How many columns the triangles cover.
    pub(crate) columns: usize,
    /// How many of those have a floor of the region at about the height of
    /// the triangle: the triangle keeps to the ground and away from walls.
    pub(crate) on_floor: usize,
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

pub(crate) fn tuned(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}
