//! The surfaces and land the triangles of a cell are judged against, and
//! the class each triangle falls into.

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};
use mallet_core::facts::objects::{BaseKind, Place};

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::paths_buried::floating::{HELD_ABOVE, HELD_REACH, SWIM_DEPTH};
use crate::walkways::{Ground, Hidden, RAISED, Surface};

use super::Rules;
use super::holes::{
    Hole, INTENTIONAL_SHARE, OBSTACLE_REACH, WOOD_RADIUS, WOOD_SHARE, middle_of, sample, share,
};
use super::index::{Entry, SurfaceIndex};

/// What a triangle is, to the audit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    /// Nothing wrong, or nothing the rules call wrong.
    Healthy,
    /// Lies on a surface that carries it: a floor, not damage, wherever the
    /// land lies and whatever encloses it.
    Carried,
    /// Lies clearly under the land and nothing carries it.
    Buried,
    /// Lies inside a solid object and nothing carries it.
    Inside,
    /// Lies where a solid object stands whose model was not read.
    NotJudged,
    /// Hangs high in the air over the land and the water and nothing carries
    /// it: no object under it, no ground near.
    Floating,
}

/// What was found of one triangle besides its class.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Notes {
    /// The land under the triangle is not known.
    pub(super) no_land: bool,
    /// The middle lies shallow in the ground: between
    /// [`Rules::shallow_from`] and [`Rules::buried_below`].
    pub(super) shallow: bool,
    /// How far the shallowest of the middle and the corners lies under the
    /// land, in game units, where the land is known (outside).
    pub(super) least_depth: Option<f64>,
    /// The middle lies under the water of its cell: a path to swim on, not
    /// judged against the land.
    pub(super) wet: bool,
}

/// The land and the objects around a stretch of the world, built once and
/// asked about for every cell in it. A tile of the world is read once, its
/// scene is built once, and each of its cells is audited against it
/// ([`super::audit_cell`]); building it is most of the work, so it is not
/// repeated per cell. A scene is shared between threads: it is not changed
/// by asking.
pub struct Scene<'a> {
    ground: Ground<'a>,
    world: Option<RecordId>,
    index: SurfaceIndex,
    pub(super) rules: &'a Rules,
}

impl<'a> Scene<'a> {
    /// The scene of `place`: its `ground` (outside; a cell's land and the
    /// cells next to it), and the `objects` in it that characters bump into.
    /// Objects of another place are left out. `natural` tells the pieces of
    /// landscape among them: rocks, cliffs, mountains, trees and snow
    /// drifts. The game's own paths run through such pieces in many places,
    /// and their models are open shells, so a path in one is not called
    /// inside an object; they still carry paths and stand in the way of holes. Models that were read count
    /// by their collision where they have one, else by the shape drawn; a
    /// solid object whose model was not read counts by its box, as a place
    /// that cannot be judged.
    #[must_use]
    pub fn new(
        place: &Place,
        ground: &'a [GroundCell],
        objects: &[Hidden<'_>],
        natural: &dyn Fn(&Hidden<'_>) -> bool,
        rules: &'a Rules,
    ) -> Self {
        let entries = objects
            .iter()
            .filter(|hidden| &hidden.object.place == place)
            .filter_map(|hidden| entry_of(hidden, natural(hidden)))
            .collect();
        Self {
            ground: Ground::of_cells(ground),
            world: match place {
                Place::Exterior { worldspace } => Some(worldspace.clone()),
                Place::Interior { .. } => None,
            },
            index: SurfaceIndex::new(entries),
            rules,
        }
    }

    /// The class of the triangle with `corners`, and what else is known.
    pub(super) fn class(&self, corners: [Point; 3]) -> (Class, Notes) {
        let middle = triangle_middle(&corners);
        let (low, high) = flat_box(&corners);
        let mut notes = Notes::default();
        // Not judged first: where the model is unknown nothing is cut,
        // whatever else looks wrong.
        if self.in_unread(middle, low, high) {
            return (Class::NotJudged, notes);
        }
        let buried = self.buried(corners, middle, &mut notes);
        let inside = !buried
            && self.index.near(low, high, 0.0).any(|entry| {
                entry.solid && entry.surface.enclosed_points(corners) >= self.rules.inside_points
            });
        if !buried && !inside {
            if self.hangs(corners, middle, low, high) {
                return (Class::Floating, notes);
            }
            return (Class::Healthy, notes);
        }
        // A floor is no damage, however deep the land lies over it.
        let point = [middle[0], middle[1]];
        if self
            .index
            .near(point, point, 0.0)
            .any(|entry| entry.floor && entry.surface.carries_anywhere(middle))
        {
            return (Class::Carried, notes);
        }
        (if buried { Class::Buried } else { Class::Inside }, notes)
    }

    /// Whether the triangle hangs in the air: every corner and the middle lie
    /// more than [`Rules::floating_above`] over the land and the water of their
    /// cell, and no object near carries or lies under it. Where the land is not
    /// known, or the triangle lies inside, nothing is said.
    fn hangs(&self, corners: [Point; 3], middle: Point, low: [f64; 2], high: [f64; 2]) -> bool {
        let Some(world) = self.world.as_ref() else {
            return false;
        };
        let points = [corners[0], corners[1], corners[2], middle];
        for point in points {
            let Some(land) = self.ground.height(world, point[0], point[1]) else {
                return false;
            };
            let water = self.ground.water(world, point[0], point[1]);
            let floor = water.map_or(land, |water| water.max(land));
            if point[2] - floor <= self.rules.floating_above {
                return false;
            }
        }
        // Anything with a floor that stands under or around the triangle
        // holds it: a bridge, a deck, a roof, a tower's stairs.
        !self.index.near(low, high, HELD_REACH).any(|entry| {
            let (least, most) = entry.surface.bounds();
            (entry.floor || entry.unread)
                && points.iter().any(|point| {
                    entry.surface.covers(point[0], point[1], HELD_REACH)
                        && point[2] >= least[2] - HELD_REACH
                        && point[2] <= most[2] + HELD_ABOVE
                })
        })
    }

    /// Whether the middle lies where an object stands whose model was not
    /// read: over its footprint and between its lowest and highest corner,
    /// a little widened.
    fn in_unread(&self, middle: Point, low: [f64; 2], high: [f64; 2]) -> bool {
        self.index.near(low, high, 0.0).any(|entry| {
            let (least, most) = entry.surface.bounds();
            entry.unread
                && entry.surface.covers(middle[0], middle[1], 0.0)
                && middle[2] >= least[2] - super::BELOW
                && middle[2] <= most[2] + super::ABOVE
        })
    }

    /// Whether every corner and the middle lie more than
    /// [`Rules::buried_below`] under the land. Notes where the land is not
    /// known and where the middle lies a little in it.
    fn buried(&self, corners: [Point; 3], middle: Point, notes: &mut Notes) -> bool {
        let Some(world) = self.world.as_ref() else {
            return false;
        };
        // A path that lies under the water is one to swim on; the ground of
        // the deep sea is not what its meshes were made against. Only one
        // parked far under the sea floor is buried all the same.
        let wet = self
            .ground
            .water(world, middle[0], middle[1])
            .is_some_and(|water| middle[2] < water);
        notes.wet = wet;
        let mut depths = Vec::with_capacity(4);
        for point in corners.iter().chain(std::iter::once(&middle)) {
            let Some((land, relief)) = self.ground.height_and_relief(world, point[0], point[1])
            else {
                notes.no_land = true;
                return false;
            };
            // How far under the land, less what the slope of the land explains:
            // the game draws the land in triangles, not as a blend of four
            // points.
            depths.push(land - point[2] - relief * self.rules.relief_share);
        }
        notes.shallow = depths
            .last()
            .is_some_and(|depth| *depth > self.rules.shallow_from);
        let least = depths.iter().copied().fold(f64::MAX, f64::min);
        notes.least_depth = Some(least);
        least
            > if wet {
                self.rules.buried_below.max(SWIM_DEPTH)
            } else {
                self.rules.buried_below
            }
    }

    /// Whether the hole whose ground `region` a repair would cover is
    /// meant to be there (see [`Hole`]). A hole without any ground to cover
    /// has nothing to fill, so it is not a gap.
    #[must_use]
    pub fn judge_hole(&self, region: &[[Point; 3]]) -> Hole {
        let points = sample(region);
        let Some(middle) = middle_of(&points) else {
            return Hole::Obstacle;
        };
        if !self.index.has_obstacles() {
            return Hole::Gap;
        }
        let near = points
            .iter()
            .filter(|point| self.is_near(point[0], point[1], OBSTACLE_REACH))
            .count();
        if share(near, points.len()) >= INTENTIONAL_SHARE {
            return Hole::Obstacle;
        }
        if self.wood_around(middle) {
            Hole::Wood
        } else {
            Hole::Gap
        }
    }

    /// Whether an obstacle lies over or within `margin` of `x`, `y`.
    fn is_near(&self, x: f64, y: f64, margin: f64) -> bool {
        self.index
            .near([x, y], [x, y], margin)
            .any(|entry| entry.obstacle && entry.surface.covers(x, y, margin))
    }

    /// Whether obstacles cover [`WOOD_SHARE`] of the ground within
    /// [`WOOD_RADIUS`] of `middle`.
    fn wood_around(&self, middle: [f64; 2]) -> bool {
        let steps = 6u8;
        let mut tried = 0usize;
        let mut covered = 0usize;
        for column in 0..=steps {
            for row in 0..=steps {
                let offset =
                    |step: u8| (f64::from(step) / f64::from(steps) * 2.0 - 1.0) * WOOD_RADIUS;
                let (dx, dy) = (offset(column), offset(row));
                if dx.hypot(dy) > WOOD_RADIUS {
                    continue;
                }
                tried += 1;
                if self.is_near(middle[0] + dx, middle[1] + dy, 0.0) {
                    covered += 1;
                }
            }
        }
        share(covered, tried) >= WOOD_SHARE
    }
}

/// What one object is to the audit; `None` where it is nothing to it.
fn entry_of(hidden: &Hidden<'_>, natural: bool) -> Option<Entry> {
    if let Some(mesh) = hidden.mesh {
        // The collision where the model has one, else the shape drawn.
        let surface = Surface::of(hidden)?;
        let collides = mesh.collision.is_some();
        let tall = tall(&surface);
        return Some(Entry {
            surface,
            floor: true,
            // A piece of landscape is no solid to lie inside of.
            solid: collides && !natural,
            unread: false,
            obstacle: collides && tall,
        });
    }
    if !hidden.kind.is_some_and(BaseKind::box_is_solid) {
        return None;
    }
    let surface = Surface::of(hidden)?;
    let tall = tall(&surface);
    Some(Entry {
        surface,
        floor: false,
        solid: false,
        unread: true,
        obstacle: tall,
    })
}

/// Whether a surface is higher than a rug: nobody steps onto it as onto
/// the ground.
fn tall(surface: &Surface) -> bool {
    let (low, high) = surface.bounds();
    high[2] - low[2] >= RAISED
}

/// The corners of the box around the triangle, seen from above.
fn flat_box(corners: &[Point; 3]) -> ([f64; 2], [f64; 2]) {
    let fold = |axis: usize, pick: fn(f64, f64) -> f64, start: f64| {
        corners
            .iter()
            .map(|corner| corner.get(axis).copied().unwrap_or_default())
            .fold(start, pick)
    };
    (
        [fold(0, f64::min, f64::MAX), fold(1, f64::min, f64::MAX)],
        [fold(0, f64::max, f64::MIN), fold(1, f64::max, f64::MIN)],
    )
}

/// The corners of the triangles of `shape`, by number, `None` where a
/// corner does not exist.
pub(super) fn all_corners(shape: &NavmeshShape) -> Vec<Option<[Point; 3]>> {
    shape
        .triangles
        .iter()
        .map(|triangle| mesh_corners(shape, *triangle))
        .collect()
}
