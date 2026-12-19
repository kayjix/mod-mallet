//! Ground a cut leaves bare ("Mallet your world", the thorough style).
//!
//! Where a mod raised the land over the game's paths, the paths lie buried
//! and are cut out; the new land above is dry ground characters can walk on,
//! and no path lies on it. That is what the thorough style lays paths anew
//! for. Ground over the water is no such place (the deep sea floor of a
//! harbour has paths of its own where the game wants them), and neither is
//! ground that is too steep to walk, or that other paths cover already.

use std::collections::{BTreeMap, BTreeSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::NearHidden;
use mallet_core::facts::objects::Place;

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};
use crate::walkways::Ground;

/// How steep the land may be, as the height between the four points of its
/// square of 128 units: about 50 degrees, the steepest characters walk.
pub const MOST_RELIEF: f64 = 150.0;

/// How far from the land, in game units, paths that stay count as covering
/// it: a step and a little more.
pub const COVERS_WITHIN: f64 = 192.0;

/// The middles, with the height of the land above each, of the triangles in
/// `cut` (by mesh) whose land above is dry, walkable and has no paths that
/// stay on it. The meshes are those of `near` that the game uses.
#[must_use]
pub fn bare_ground(near: &NearHidden, cut: &BTreeMap<RecordId, BTreeSet<u32>>) -> Vec<Point> {
    let ground = Ground::new(near);
    // The triangles that stay, seen from above: their boxes and corners.
    let mut staying: Vec<([f64; 2], [f64; 2], [Point; 3])> = Vec::new();
    for shape in near.navmeshes.iter().filter(|shape| shape.used) {
        let wanted = cut.get(&shape.id);
        for (number, triangle) in (0u32..).zip(&shape.triangles) {
            if wanted.is_some_and(|wanted| wanted.contains(&number)) {
                continue;
            }
            let Some(corners) = mesh_corners(shape, *triangle) else {
                continue;
            };
            staying.push((low(&corners), high(&corners), corners));
        }
    }
    let mut bare = Vec::new();
    for shape in near.navmeshes.iter().filter(|shape| shape.used) {
        let (Some(wanted), Place::Exterior { worldspace }) = (cut.get(&shape.id), &shape.place)
        else {
            continue;
        };
        for number in wanted {
            let Some(corners) = shape
                .triangles
                .get(usize::try_from(*number).unwrap_or(usize::MAX))
                .and_then(|triangle| mesh_corners(shape, *triangle))
            else {
                continue;
            };
            let middle = triangle_middle(&corners);
            let Some((land, relief)) = ground.height_and_relief(worldspace, middle[0], middle[1])
            else {
                continue;
            };
            let dry = ground
                .water(worldspace, middle[0], middle[1])
                .is_none_or(|water| land > water);
            if !dry || relief > MOST_RELIEF {
                continue;
            }
            let covered = staying.iter().any(|(low, high, corners)| {
                middle[0] >= low[0]
                    && middle[0] <= high[0]
                    && middle[1] >= low[1]
                    && middle[1] <= high[1]
                    && covers(corners, middle)
                    && (triangle_middle(corners)[2] - land).abs() <= COVERS_WITHIN
            });
            if !covered {
                bare.push([middle[0], middle[1], land]);
            }
        }
    }
    bare
}

/// How deep, in game units, water may stand over the land and characters still
/// walk it: they wade to about the knee and swim where it is deeper. At
/// Blackreach 3,4 paths lie under land that 2 to 28 units of water cover.
pub const WADE_DEPTH: f64 = 64.0;

/// The paths the game uses, to ask whether ground has any on it.
#[derive(Debug, Clone)]
pub struct Cover {
    /// Every triangle, seen from above: its box and corners.
    triangles: Vec<([f64; 2], [f64; 2], [Point; 3])>,
}

impl Cover {
    /// The triangles of the meshes of `near` that the game uses.
    #[must_use]
    pub fn new(near: &NearHidden) -> Self {
        let mut triangles = Vec::new();
        for shape in near.navmeshes.iter().filter(|shape| shape.used) {
            for triangle in &shape.triangles {
                if let Some(corners) = mesh_corners(shape, *triangle) {
                    triangles.push((low(&corners), high(&corners), corners));
                }
            }
        }
        Self { triangles }
    }

    /// The height of the land over `point` in `world` where that land is
    /// ground characters can walk on with no paths: dry or under water no
    /// deeper than [`WADE_DEPTH`], no steeper than [`MOST_RELIEF`], and no
    /// triangle lies on it (from [`super::BURIED_BY`]
    /// under it to [`COVERS_WITHIN`] over it). `None` where it is not, or
    /// where the land was not read.
    pub(crate) fn bare(&self, ground: &Ground<'_>, world: &RecordId, point: Point) -> Option<f64> {
        let (land, relief) = ground.height_and_relief(world, point[0], point[1])?;
        let walked = ground
            .water(world, point[0], point[1])
            .is_none_or(|water| water - land <= WADE_DEPTH);
        if !walked || relief > MOST_RELIEF {
            return None;
        }
        let covered = self.triangles.iter().any(|(low, high, corners)| {
            let height = triangle_middle(corners)[2];
            point[0] >= low[0]
                && point[0] <= high[0]
                && point[1] >= low[1]
                && point[1] <= high[1]
                && height >= land - super::BURIED_BY
                && height <= land + COVERS_WITHIN
                && covers(corners, point)
        });
        (!covered).then_some(land)
    }
}

fn low(corners: &[Point; 3]) -> [f64; 2] {
    [
        corners
            .iter()
            .map(|corner| corner[0])
            .fold(f64::MAX, f64::min),
        corners
            .iter()
            .map(|corner| corner[1])
            .fold(f64::MAX, f64::min),
    ]
}

fn high(corners: &[Point; 3]) -> [f64; 2] {
    [
        corners
            .iter()
            .map(|corner| corner[0])
            .fold(f64::MIN, f64::max),
        corners
            .iter()
            .map(|corner| corner[1])
            .fold(f64::MIN, f64::max),
    ]
}

/// Whether the point lies over the triangle, seen from above.
fn covers(corners: &[Point; 3], point: Point) -> bool {
    let side = |from: Point, to: Point| {
        (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
    };
    let (a, b, c) = (
        side(corners[0], corners[1]),
        side(corners[1], corners[2]),
        side(corners[2], corners[0]),
    );
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

#[cfg(test)]
#[allow(clippy::assert_is_empty)]
mod tests {
    use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};

    use super::*;

    fn id(number: u32) -> RecordId {
        RecordId::new("skyrim.esm", number)
    }

    fn world() -> RecordId {
        id(0x3C)
    }

    /// A triangle of 100 units at `z` over cell 0,0, and its number as the cut.
    fn mesh(number: u32, z: i32) -> NavmeshShape {
        NavmeshShape {
            id: id(number),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: world(),
            },
            place_name: None,
            vertices: vec![[100, 100, z], [200, 100, z], [100, 200, z]],
            triangles: vec![[0, 1, 2]],
            edges: vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]],
            doors: Vec::new(),
        }
    }

    fn land(height: i32, water: Option<i32>) -> GroundCell {
        GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![height; 33 * 33],
            water,
        }
    }

    fn near(shapes: Vec<NavmeshShape>, land: GroundCell) -> NearHidden {
        NearHidden {
            navmeshes: shapes,
            ground: vec![land],
        }
    }

    fn cut_of(number: u32) -> BTreeMap<RecordId, BTreeSet<u32>> {
        BTreeMap::from([(id(number), BTreeSet::from([0]))])
    }

    #[test]
    fn dry_flat_land_over_a_cut_path_is_bare() {
        let found = bare_ground(&near(vec![mesh(1, -500)], land(0, None)), &cut_of(1));
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn land_under_water_is_not_laid_anew() {
        let found = bare_ground(&near(vec![mesh(1, -500)], land(-300, Some(0))), &cut_of(1));
        assert!(found.is_empty());
    }

    #[test]
    fn paths_that_stay_on_the_land_cover_it() {
        // Another mesh lies on the land over the same spot.
        let found = bare_ground(
            &near(vec![mesh(1, -500), mesh(2, 10)], land(0, None)),
            &cut_of(1),
        );
        assert!(found.is_empty());
        // One far above it do not.
        let found = bare_ground(
            &near(vec![mesh(1, -500), mesh(2, 900)], land(0, None)),
            &cut_of(1),
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn land_too_steep_to_walk_is_left_bare() {
        let mut steep = land(0, None);
        for (at, height) in steep.heights.iter_mut().enumerate() {
            // A wall rising 400 units every point to the east.
            *height = i32::try_from(at % 33).unwrap_or_default() * 400;
        }
        let found = bare_ground(&near(vec![mesh(1, -500)], steep), &cut_of(1));
        assert!(found.is_empty());
    }
}
