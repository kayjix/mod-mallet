//! A generator of navigation meshes in the way of Recast and the Creation
//! Kit (ADR 0119): from the solid world, the paths characters walk on.
//!
//! 1. **Voxels** ([`raster`]). The land's and the models' triangles are
//!    cut into columns of a few game units; each column keeps the solid
//!    stretches of height in it. A stretch whose top faces up no steeper
//!    than characters walk is a floor. Where the columns lost a floor between
//!    two others a step apart (the riser of a stair, a crack, a threshold),
//!    paths made from nothing get one ([`bridge`]).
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

#![allow(clippy::many_single_char_names)]

pub(crate) mod bridge;
pub(crate) mod contour;
pub(crate) mod field;
pub(crate) mod raster;
pub(crate) mod triangulate;
pub(crate) mod wooded;

pub(crate) use triangulate::{RegionMesh, Side};

/// The ceiling over the highest floor of a column, in units of height:
/// nothing hangs over it.
pub(crate) const SKY: i32 = i32::MAX / 4;

/// How far from a door, seen from above in game units, a triangle may lie to
/// be its door triangle. The generator keeps ground that near a door
/// (`field::connect`) and the callers give the door the nearest triangle
/// within it (`navmesh_repair::generate`), so the two must be one number;
/// they were two constants of the same value before. Set with the generator
/// of ADR 0119 and not swept against the benchmark.
pub(crate) const DOOR_REACH: f64 = 160.0;

/// How far above or below a door, in game units, the middle of its door
/// triangle may lie: more than a character's height (128), less than a
/// storey. Shared as [`DOOR_REACH`] is, and as little measured.
pub(crate) const DOOR_HEIGHT: f64 = 140.0;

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
    /// The steepest slope of the land a path is laid on, in degrees: the
    /// game's paths leave steep ground out that a character could still walk.
    pub(crate) land_slope: f64,
    /// The spacing of the land's grid, in game units: a triangle whose corners
    /// all lie on it is land (the game's height grid is the only thing that
    /// does); 0 for none.
    pub(crate) land_grid: f64,
    /// How far, in columns, a simplified outline may lie from the traced
    /// one.
    pub(crate) simplify: f64,
    /// Points inside a region every this many columns.
    pub(crate) sample: i64,
    /// Regions of fewer floors than this are left out unless a seed
    /// stands on them.
    pub(crate) min_region: usize,
    /// Regions smaller than this many square game units are left out of paths
    /// made from nothing (`Input::rooted`) unless a seed stands on them or
    /// they join two larger regions: patches of rock and scree.
    pub(crate) min_area: f64,
    /// How far, in game units, a triangle may lie above or below the ground
    /// before a point is added there.
    pub(crate) height_error: f64,
    /// How high above a floor something solid still counts as a roof, in
    /// game units.
    pub(crate) roof_height: f64,
    /// The share of a region's floors under a roof at which paths made from
    /// nothing leave the whole region out (unless a seed stands on it).
    pub(crate) roof_share: f64,
    /// Whether the faces of models count as floors from both sides.
    pub(crate) both_ways: bool,
    /// Ground is left out of paths made from nothing where obstacles make up
    /// at least this share of the columns around it (a wood); 0 for never.
    pub(crate) wood_share: f64,
    /// How far around a floor, in game units, the obstacles are counted.
    pub(crate) wood_radius: f64,
    /// The largest thing, in square game units, that is an obstacle.
    pub(crate) wood_thing: f64,
    /// How close, in game units, to a door or marker ground is spared.
    pub(crate) wood_spare: f64,
    /// How far, in game units, a narrow passage may run that is put back to
    /// join a door or a large group of floors to the rest.
    pub(crate) connect_reach: f64,
    /// How far, in game units, a narrow passage may run that is put back to
    /// join a door to the net: stairs and corridors are longer than a gap.
    pub(crate) door_reach: f64,
}

impl Settings {
    /// The humanoids of Skyrim: about 128 units tall, 24 wide in half, a
    /// step of 44 units. The numbers were tried against the benchmark of the
    /// reference places (the feature book of the paths has the sweeps): a
    /// slope of 44 degrees for models and 36 for the land, a radius of 24,
    /// outlines simplified to 32 units, a wood from a tenth of obstacles.
    /// The slope limits the repair uses beside these two are in
    /// [`crate::navmesh_repair::limits`].
    pub(crate) fn skyrim(cell: f64) -> Self {
        Self {
            cell,
            height: 4.0,
            agent_height: 128.0,
            agent_radius: 24.0,
            climb: 44.0,
            slope: 44.0,
            land_slope: 36.0,
            land_grid: 128.0,
            simplify: 32.0 / cell,
            sample: 1000,
            min_region: 24,
            min_area: 25_600.0,
            height_error: 32.0,
            roof_height: 1200.0,
            roof_share: 0.5,
            both_ways: false,
            wood_share: 0.10,
            wood_radius: 96.0,
            wood_thing: 9_600.0,
            wood_spare: 160.0,
            connect_reach: 320.0,
            door_reach: 1600.0,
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
    /// Whether a region has to be part of a large group of regions or have a
    /// seed on it to stay: the roofs and ledges nobody gets to are left out.
    pub(crate) rooted: bool,
    /// Paths that exist already, to join: none for a place without any.
    pub(crate) seams: Option<&'a Seams<'a>>,
}

/// The paths that exist where new ones are laid, which the new ones are to
/// join (ADR 0119): where they run no floors are made, and the ends of their
/// open edges are corners of the triangles beside them.
pub(crate) struct Seams<'a> {
    /// Whether a point lies on paths that exist.
    pub(crate) covered: &'a dyn Fn([f64; 3]) -> bool,
    /// The ends of the open edges.
    pub(crate) points: &'a [[f64; 3]],
    /// The open edges, as numbers of [`Self::points`].
    pub(crate) segments: &'a [(usize, usize)],
}

/// Where the time of one build of paths went, in microseconds per stage. A
/// measure for probes and the debug log; it never changes what is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Timings {
    /// Reading the collision of the models and the land into triangles.
    pub collision: u64,
    /// Cutting the triangles into voxel columns (rasterising).
    pub voxels: u64,
    /// Filtering the columns: low obstacles, gaps between floors.
    pub filter: u64,
    /// Floors, erosion, regions and the drop of small ones.
    pub regions: u64,
    /// Tracing and simplifying the outlines.
    pub contours: u64,
    /// The polygon mesh: triangulating every region.
    pub mesh: u64,
    /// The checks of how well the mesh follows the floors.
    pub checks: u64,
    /// Joining the new meshes to each other, to the paths around and to
    /// doors; marking water.
    pub links: u64,
    /// The corner joints.
    pub joints: u64,
    /// The whole build, so that what no stage counts shows as the rest.
    pub total: u64,
}

impl Timings {
    /// What both together.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            collision: self.collision.saturating_add(other.collision),
            voxels: self.voxels.saturating_add(other.voxels),
            filter: self.filter.saturating_add(other.filter),
            regions: self.regions.saturating_add(other.regions),
            contours: self.contours.saturating_add(other.contours),
            mesh: self.mesh.saturating_add(other.mesh),
            checks: self.checks.saturating_add(other.checks),
            links: self.links.saturating_add(other.links),
            joints: self.joints.saturating_add(other.joints),
            total: self.total.saturating_add(other.total),
        }
    }

    /// The median of every stage over `runs` (the mean of the two middle ones
    /// where their number is even), each stage on its own: the total is the
    /// median of the totals, not the sum of the medians. Nothing for no runs.
    #[must_use]
    pub fn median(runs: &[Self]) -> Self {
        let of = |pick: fn(&Self) -> u64| -> u64 {
            let mut each: Vec<u64> = runs.iter().map(pick).collect();
            each.sort_unstable();
            let middle = each.len() / 2;
            match (
                each.get(middle),
                middle.checked_sub(1).and_then(|n| each.get(n)),
            ) {
                (Some(high), Some(low)) if each.len().is_multiple_of(2) => {
                    low.saturating_add(*high) / 2
                }
                (Some(high), _) => *high,
                _ => 0,
            }
        };
        Self {
            collision: of(|each| each.collision),
            voxels: of(|each| each.voxels),
            filter: of(|each| each.filter),
            regions: of(|each| each.regions),
            contours: of(|each| each.contours),
            mesh: of(|each| each.mesh),
            checks: of(|each| each.checks),
            links: of(|each| each.links),
            joints: of(|each| each.joints),
            total: of(|each| each.total),
        }
    }

    /// The stages by name, in the order of the build, then the rest no stage
    /// counts and the whole.
    #[must_use]
    pub fn stages(&self) -> [(&'static str, u64); 11] {
        let counted = self
            .collision
            .saturating_add(self.voxels)
            .saturating_add(self.filter)
            .saturating_add(self.regions)
            .saturating_add(self.contours)
            .saturating_add(self.mesh)
            .saturating_add(self.checks)
            .saturating_add(self.links)
            .saturating_add(self.joints);
        [
            ("collision", self.collision),
            ("voxels", self.voxels),
            ("filter", self.filter),
            ("regions", self.regions),
            ("contours", self.contours),
            ("mesh", self.mesh),
            ("checks", self.checks),
            ("links", self.links),
            ("joints", self.joints),
            ("rest", self.total.saturating_sub(counted)),
            ("total", self.total),
        ]
    }

    /// The stages as one line with their shares of the whole, for probes:
    /// `total 812 ms: voxels 310 ms (38 %), ...`.
    #[must_use]
    pub fn report(&self) -> String {
        use std::fmt::Write as _;
        let whole = self.total.max(1);
        let mut line = format!("total {} ms:", self.total / 1000);
        for (name, micros) in self.stages().iter().take(10) {
            let share = micros.saturating_mul(1000) / whole;
            let _ = write!(
                line,
                " {name} {} ms ({}.{} %)",
                micros / 1000,
                share / 10,
                share % 10
            );
        }
        line
    }
}

/// A stopwatch that hands out the microseconds since its last lap.
pub(crate) struct Lap(std::time::Instant);

impl Lap {
    /// Starts now.
    pub(crate) fn start() -> Self {
        Self(std::time::Instant::now())
    }

    /// The microseconds since the start or the last lap.
    pub(crate) fn lap(&mut self) -> u64 {
        let now = std::time::Instant::now();
        let spent = u64::try_from(now.duration_since(self.0).as_micros()).unwrap_or(u64::MAX);
        self.0 = now;
        spent
    }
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
#[allow(clippy::too_many_lines)]
pub(crate) fn generate(settings: &Settings, input: &Input<'_>) -> Option<Generated> {
    // No wood inside: pillars, furniture and rubble are no trees, and the
    // ground between them is where characters walk.
    let mut inside_settings;
    let settings = if input.cell_side.is_none() && settings.wood_share > 0.0 {
        inside_settings = settings.clone();
        inside_settings.wood_share = 0.0;
        &inside_settings
    } else {
        settings
    };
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
    let mut lap = Lap::start();
    let mut timings = Timings::default();
    let mut field = raster::Heightfield::new(
        settings,
        [input.min[0] - MARGIN, input.min[1] - MARGIN],
        [input.max[0] + MARGIN, input.max[1] + MARGIN],
        low - settings.height,
        high + settings.agent_height,
        MOST_COLUMNS,
    )?;
    field.add_all(settings, input.solids);
    timings.voxels = lap.lap();
    field.step_over_low_obstacles(units(settings.climb / settings.height));
    // Paths made from nothing: floors over the gaps between floors that are a
    // step apart, which the columns lost (a stair's riser, a crack, a
    // threshold). Next to paths that exist, the ground is left as it is.
    if input.seams.is_none() {
        field.bridge_gaps(
            units(settings.agent_height / settings.height),
            units(settings.climb / settings.height),
        );
    }
    timings.filter = lap.lap();
    let covered = input.seams.map(|seams| seams.covered);
    let mut floors = field::Floors::of(
        &field,
        settings,
        input.cell_side,
        covered,
        input.rooted,
        input.seeds,
    );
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
    let least = if input.rooted {
        let area = settings.cell * settings.cell;
        settings
            .min_region
            .max(usize::try_from(units(settings.min_area / area)).unwrap_or(0))
    } else {
        settings.min_region
    };
    floors.drop_small(
        least,
        input.rooted.then_some(reached.as_slice()),
        // Under open sky only: inside, everything lies under a roof.
        (input.rooted && input.cell_side.is_some()).then(|| {
            (
                units(settings.roof_height / settings.height),
                settings.roof_share,
            )
        }),
    );
    timings.regions = lap.lap();
    let outlines = contour::outlines(&field, &floors, settings);
    timings.contours = lap.lap();
    let triangulate::Triangulated {
        mut meshes,
        too_big,
        failed,
        unkept,
    } = triangulate::triangulate(&field, &floors, &outlines, settings, input.seams, &target);
    if cells.is_some() {
        meshes.retain(|mesh| target(mesh.cell));
    }
    timings.mesh = lap.lap();
    let stats = triangulate::fidelity(&field, &floors, &meshes, settings);
    timings.checks = lap.lap();
    Some(Generated {
        meshes,
        stats,
        too_big,
        failed,
        unkept,
        timings,
    })
}

/// What the generator made.
pub(crate) struct Generated {
    /// The triangles of every region.
    pub(crate) meshes: Vec<RegionMesh>,
    /// How well they follow the floors.
    pub(crate) stats: Stats,
    /// Whether a region was left out for having too many points: the ground
    /// there is missing from `meshes`.
    pub(crate) too_big: bool,
    /// Whether a region was left out because no net could be made through
    /// its points: the ground there is missing from `meshes`.
    pub(crate) failed: bool,
    /// How many edges of outlines, and of the paths beside the regions, the
    /// nets could not be made to have: there the triangles do not follow
    /// the outline, or do not join the paths.
    pub(crate) unkept: usize,
    /// Where the time went.
    pub(crate) timings: Timings,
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
