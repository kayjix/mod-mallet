//! Which class each triangle of a mesh belongs to: what the audit of a cell
//! judges it by.

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};
use mallet_core::facts::objects::Place;

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::walkways::{Ground, Hidden};

use super::index::SurfaceIndex;
use super::{Rules, surface_of_collision, surface_of_floor, surface_of_unread_solid};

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
}

/// The surfaces and land a cell's triangles are judged against.
pub(super) struct Judge<'a> {
    ground: Ground<'a>,
    world: Option<&'a RecordId>,
    floors: SurfaceIndex,
    solids: SurfaceIndex,
    unread: SurfaceIndex,
    rules: &'a Rules,
}

/// What was found of one triangle besides its class.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Notes {
    /// The land under the triangle is not known.
    pub(super) no_land: bool,
    /// The middle lies shallow in the ground: between
    /// [`Rules::shallow_from`] and [`Rules::buried_below`].
    pub(super) shallow: bool,
}

impl<'a> Judge<'a> {
    pub(super) fn new(
        place: &'a Place,
        ground: &'a [GroundCell],
        objects: &[Hidden<'_>],
        rules: &'a Rules,
    ) -> Self {
        let here = || {
            objects
                .iter()
                .filter(|hidden| &hidden.object.place == place)
        };
        Self {
            ground: Ground::of_cells(ground),
            world: match place {
                Place::Exterior { worldspace } => Some(worldspace),
                Place::Interior { .. } => None,
            },
            floors: SurfaceIndex::new(here().filter_map(surface_of_floor).collect()),
            solids: SurfaceIndex::new(
                here()
                    .filter_map(|hidden| surface_of_collision(hidden))
                    .collect(),
            ),
            unread: SurfaceIndex::new(here().filter_map(surface_of_unread_solid).collect()),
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
            && self
                .solids
                .near(low, high, 0.0)
                .any(|surface| surface.encloses_triangle(corners));
        if !buried && !inside {
            return (Class::Healthy, notes);
        }
        // A floor is no damage, however deep the land lies over it.
        if self
            .floors
            .near([middle[0], middle[1]], [middle[0], middle[1]], 0.0)
            .any(|surface| surface.carries_anywhere(middle))
        {
            return (Class::Carried, notes);
        }
        (if buried { Class::Buried } else { Class::Inside }, notes)
    }

    /// Whether the middle lies where an object stands whose model was not
    /// read: over its footprint and between its lowest and highest corner,
    /// a little widened.
    fn in_unread(&self, middle: Point, low: [f64; 2], high: [f64; 2]) -> bool {
        self.unread.near(low, high, 0.0).any(|surface| {
            let (least, most) = surface.bounds();
            surface.covers(middle[0], middle[1], 0.0)
                && middle[2] >= least[2] - super::BELOW
                && middle[2] <= most[2] + super::ABOVE
        })
    }

    /// Whether every corner and the middle lie more than
    /// [`Rules::buried_below`] under the land. Notes where the land is not
    /// known and where the middle lies a little in it.
    fn buried(&self, corners: [Point; 3], middle: Point, notes: &mut Notes) -> bool {
        let Some(world) = self.world else {
            return false;
        };
        let mut depths = Vec::with_capacity(4);
        for point in corners.iter().chain(std::iter::once(&middle)) {
            match self.ground.height(world, point[0], point[1]) {
                Some(land) => depths.push(land - point[2]),
                None => {
                    notes.no_land = true;
                    return false;
                }
            }
        }
        notes.shallow = depths
            .last()
            .is_some_and(|depth| *depth > self.rules.shallow_from);
        depths.iter().all(|depth| *depth > self.rules.buried_below)
    }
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
