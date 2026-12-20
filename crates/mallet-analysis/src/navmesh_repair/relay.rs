//! Paths laid anew over a conflict region (package 2C, ADR 0119).
//!
//! Where stitching one mod's paths into another's fails (both changed the
//! same place, two meshes lie over each other, a winner replaced a mesh),
//! the world is taken as it looks after the patch and the paths of one
//! region of it are made again. The triangles of the paths the game uses
//! whose middle lies in the region are taken out as they are, kept at their
//! numbers and leading nowhere (the cut), and what the generator makes of the
//! world of the region is laid into the meshes, joined to the open edges the
//! cut leaves: shared border corners, links on both sides. The door entries
//! the cut takes out are given to the new triangles beside their doors.

use std::collections::BTreeSet;

use mallet_core::facts::navmeshes::{NearHidden, PlacedDestination};
use mallet_core::facts::objects::Place;

use super::generate::{lay_over, triangle_of};
use super::give_back::Changed;
use super::{Built, Work, overlap, pockets};
use crate::contact::Point;
use crate::navmesh_gen::Tri;
use crate::walkways::{Hidden, Surface};

/// How far beyond the objects that are in conflict the region reaches, in
/// game units (about 3.5 m): room for the paths around them to be laid right.
pub const REGION_MARGIN: f64 = 256.0;

/// How far beyond the region, in game units, paths inside a building are
/// still cut out with it.
const INSIDE_REACH: f64 = 512.0;

/// How far beside a triangle that was cut, in game units (a column and a
/// half), new paths are still wanted: the columns along its edge.
const FOOTPRINT_MARGIN: f64 = 12.0;

/// The box of paths to lay anew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// West and south corner.
    pub min: [f64; 2],
    /// East and north corner.
    pub max: [f64; 2],
}

impl Region {
    /// The box around `points` (east, north) and `margin` more on each side;
    /// `None` without points.
    pub fn around(points: impl IntoIterator<Item = [f64; 2]>, margin: f64) -> Option<Self> {
        let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
        for point in points {
            min = [min[0].min(point[0]), min[1].min(point[1])];
            max = [max[0].max(point[0]), max[1].max(point[1])];
        }
        (min[0] <= max[0] && min[1] <= max[1]).then_some(Self {
            min: [min[0] - margin, min[1] - margin],
            max: [max[0] + margin, max[1] + margin],
        })
    }

    /// The box around where `objects` stand (their visible surfaces, else
    /// the point they are placed at) and `margin` more on each side.
    pub fn of_objects(objects: &[Hidden<'_>], margin: f64) -> Option<Self> {
        let mut points: Vec<[f64; 2]> = Vec::new();
        for object in objects {
            if let Some(surface) = Surface::of(object) {
                let (least, most) = surface.bounds();
                points.push([least[0], least[1]]);
                points.push([most[0], most[1]]);
            } else {
                let [x, y, _] = object.object.position;
                points.push([f64::from(x), f64::from(y)]);
            }
        }
        Self::around(points, margin)
    }

    /// The box `margin` units larger on each side.
    fn widened(&self, margin: f64) -> Self {
        Self {
            min: [self.min[0] - margin, self.min[1] - margin],
            max: [self.max[0] + margin, self.max[1] + margin],
        }
    }

    fn holds(&self, point: Point) -> bool {
        point[0] >= self.min[0]
            && point[0] <= self.max[0]
            && point[1] >= self.min[1]
            && point[1] <= self.max[1]
    }

    /// Whether the box around the triangle with `corners` reaches into the
    /// region.
    fn touches(&self, corners: &[Point; 3]) -> bool {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for corner in corners {
            low = [low[0].min(corner[0]), low[1].min(corner[1])];
            high = [high[0].max(corner[0]), high[1].max(corner[1])];
        }
        high[0] >= self.min[0]
            && low[0] <= self.max[0]
            && high[1] >= self.min[1]
            && low[1] <= self.max[1]
    }
}

/// Lays the paths of `region` in `place` anew over `world`, the solid things
/// that stand there after the patch (hidden objects left out, moved ones at
/// their new place), and over the land. Where the world has no land there
/// (inside, or ground the game gives no heights for), what the paths taken
/// out said was ground stays ground, but for what lay on `gone`, the objects
/// the patch hides or moves away. `destinations` are the doors and markers
/// of the place: doors get their entries back.
///
/// Nothing is made where the region holds no triangle of the paths the game
/// uses: that is the business of [`super::generate`].
pub fn relay(
    near: &NearHidden,
    place: &Place,
    region: &Region,
    world: &[Hidden<'_>],
    gone: &[Hidden<'_>],
    destinations: &[PlacedDestination],
) -> Built {
    relay_swimming(near, place, region, world, gone, destinations, &[])
}

/// How far, in game units, a new triangle may lie below a swimming triangle
/// that was cut and still take its water flag (the bottom of the water).
const WATER_BELOW: f64 = 96.0;

/// How far it may lie above one: a deck or a hull top a little over the
/// water is dry, so this is only what the two meshes' heights differ by.
const WATER_ABOVE: f64 = 24.0;

/// As [`relay`], knowing which triangles of the paths characters swim in:
/// `swimming` holds, for each mesh of `near`, the triangles flagged as water
/// (as the plugins flag them). Characters swim there, over the bottom of a
/// harbour, so such a triangle is never cut as lying inside a building, and
/// the new triangles that take the place of a swimming one are water too.
///
/// A triangle that was cut because it lies in the region, and that nothing
/// new was laid over and that does not lie inside an object, is given back (the region is
/// laid once more with it left in): a hole where the generator found no
/// ground that joins the paths around is worse than the old triangle (the
/// foot of a tower of a mod, built into a cliff, is such a place; so is a
/// stretch of water the generator lays nothing over).
pub fn relay_swimming(
    near: &NearHidden,
    place: &Place,
    region: &Region,
    world: &[Hidden<'_>],
    gone: &[Hidden<'_>],
    destinations: &[PlacedDestination],
    swimming: &[BTreeSet<u32>],
) -> Built {
    relay_given_back(
        near,
        place,
        region,
        world,
        gone,
        destinations,
        swimming,
        None,
    )
}

/// As [`relay_swimming`], knowing the solids of the place as the game has
/// them before the patch (`before`): a cut triangle is given back unless a
/// solid that the patch adds or moves stands in its way (see
/// `give_back`). What stood there before, a cliff or a wall the old
/// triangle crossed in the game, does not block it. Without `before` a
/// triangle is kept out only where its middle lies inside a solid of the
/// world after the patch.
#[allow(clippy::too_many_arguments)]
pub fn relay_given_back(
    near: &NearHidden,
    place: &Place,
    region: &Region,
    world: &[Hidden<'_>],
    gone: &[Hidden<'_>],
    destinations: &[PlacedDestination],
    swimming: &[BTreeSet<u32>],
    before: Option<&[Hidden<'_>]>,
) -> Built {
    relay_thorough(
        near,
        place,
        region,
        world,
        gone,
        destinations,
        swimming,
        before,
        None,
    )
}

/// Whether the plugin of a mesh (the first name) was made knowing an object
/// of the plugin of the second name: its own, the game's, or one of a plugin
/// it builds on.
pub type Knew<'a> = &'a dyn Fn(&str, &str) -> bool;

/// As [`relay_given_back`], knowing who made what (`knew`), which makes the
/// cut clean around what stands in the paths:
///
/// - **What an unknown object stands in is cut with the region.** A triangle
///   of the paths that reaches into the region and that an object stands in
///   or runs through, an object the plugin of its mesh was made without (a
///   house another mod built over the game's paths), is taken out though its
///   middle lies outside, and is never given back: the paths there are laid
///   anew around the object. What the mesh's own author laid past his own
///   walls and the game's cliffs stays as he laid it.
/// - **New paths are laid only where paths were cut**, where an object the
///   patch hides or moves stood, and on what the patch brings into the place.
///   Ground the paths left out before (a rock, a fire, a steep bank) stays
///   left out, though the generator could lay a floor on it.
#[allow(clippy::too_many_arguments)]
pub fn relay_thorough(
    near: &NearHidden,
    place: &Place,
    region: &Region,
    world: &[Hidden<'_>],
    gone: &[Hidden<'_>],
    destinations: &[PlacedDestination],
    swimming: &[BTreeSet<u32>],
    before: Option<&[Hidden<'_>]>,
    knew: Option<Knew<'_>>,
) -> Built {
    let pass = |keep: &BTreeSet<(usize, u32)>| {
        relay_pass(
            near,
            place,
            region,
            world,
            gone,
            destinations,
            swimming,
            keep,
            before,
            knew,
        )
    };
    let (first, found) = pass(&BTreeSet::new());
    // Nothing laid at all is no region laid anew: the caller refuses it as it
    // is (nothing joins), not by giving everything back.
    if first.repair.added() == 0 {
        return first;
    }
    let mut keep = found.uncovered.clone();
    let mut built = first;
    if !keep.is_empty() {
        built = pass(&keep).0;
    }
    // Parts of the paths that the cut left behind with no way to the rest
    // get the way the old paths had (`pockets`); what that gives back can
    // cut off another part, so this looks again, a few times. What may be
    // given back is the first pass's answer in every round: it depends on
    // the region and on what stands there, not on what a pass laid, and a
    // later pass would only leave out what is kept already, which the way
    // back still has to cross.
    for _ in 0..POCKET_ROUNDS {
        let more = pockets::reconnect(near, &built, &found.allowed);
        let before_keep = keep.len();
        keep.extend(more);
        if keep.len() == before_keep {
            break;
        }
        built = pass(&keep).0;
    }
    // What was given back must not lie under what was laid.
    let started = std::time::Instant::now();
    overlap::stitch(near, &mut built, &keep);
    let spots = overlap::Spots::new(near, place, (region.min, region.max), destinations);
    let mut cut = overlap::settle(near, &mut built, &keep, &spots);
    // What stays over an old triangle: the corner of the new one moves out
    // from under it, then what still lies over is dropped where that costs
    // nothing.
    if super::ease::ease(near, &mut built) > 0 {
        overlap::stitch(near, &mut built, &keep);
    }
    cut.extend(overlap::settle_everything(near, &mut built, &keep, &spots));
    // What neither can spare: the new triangle is cut along the old one's edge.
    if super::trim::trim(near, &mut built, &spots) > 0 {
        overlap::stitch(near, &mut built, &keep);
    }
    // New paths that meet the paths around them at a corner only: joined.
    let solids: Vec<Surface> = world
        .iter()
        .filter(|object| &object.object.place == place && !object.is_opening())
        .filter_map(Surface::of_collision)
        .collect();
    // The joints lay triangles in the gaps between corners; where one lies
    // over an old triangle that stays it is taken out again.
    let before_joints: std::collections::BTreeMap<usize, u32> = built
        .repair
        .navmeshes
        .iter()
        .map(|mesh| {
            (
                mesh.navmesh,
                u32::try_from(mesh.after.triangles.len()).unwrap_or(u32::MAX),
            )
        })
        .collect();
    super::joints::join_built(&mut built, &super::joints::blocked_by(&solids));
    let over = overlap::drop_joined_over_kept(near, &mut built, &before_joints);
    built.joints.triangles = built.joints.triangles.saturating_sub(over);
    // Those corners stay joined at the corner only; no reason is named for
    // them, so `steep`, `solid` and `wide` stay as the joints found them.
    built.joints.left = built.joints.left.saturating_add(over);
    built.restored = keep.difference(&cut).copied().collect();
    built.given_back = u32::try_from(built.restored.len()).unwrap_or(u32::MAX);
    built.overlap_millis = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
    built
}

/// How many times the relay looks again for parts of the paths it cut off.
const POCKET_ROUNDS: usize = 3;

/// What one pass of the relay cut for lying in the region only.
#[derive(Debug, Default)]
struct Uncovered {
    /// Of those, the triangles that nothing new lies over and that no
    /// changed solid blocks.
    uncovered: BTreeSet<(usize, u32)>,
    /// Of those, the triangles that no changed solid blocks.
    allowed: BTreeSet<(usize, u32)>,
}
/// One pass of [`relay_swimming`] with the triangles of `keep` (mesh of
/// `near`, number) left in. Returns what was made and the triangles cut
/// because they lie in the region that no new triangle lies over and no
/// object holds.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn relay_pass(
    near: &NearHidden,
    place: &Place,
    region: &Region,
    world: &[Hidden<'_>],
    gone: &[Hidden<'_>],
    destinations: &[PlacedDestination],
    swimming: &[BTreeSet<u32>],
    keep: &BTreeSet<(usize, u32)>,
    before: Option<&[Hidden<'_>]>,
    knew: Option<Knew<'_>>,
) -> (Built, Uncovered) {
    let here = |object: &&Hidden<'_>| &object.object.place == place && !object.is_opening();
    // What stands there, and whose each thing is.
    let mut surfaces: Vec<Surface> = Vec::new();
    let mut owners: Vec<&str> = Vec::new();
    for object in world.iter().filter(here) {
        if let Some(surface) = Surface::of_collision(object) {
            surfaces.push(surface);
            owners.push(object.object.owner());
        }
    }
    let mut work = Work::new(near);
    let mut low = region.min;
    let mut high = region.max;
    let mut carved: Vec<[Point; 3]> = Vec::new();
    let mut swum: Vec<[Point; 3]> = Vec::new();
    // What was cut for lying in the region only, not for lying in a building.
    let mut region_cut: Vec<(usize, u32, [Point; 3])> = Vec::new();
    let mut inside = 0usize;
    let beside = region.widened(INSIDE_REACH);
    for index in work.used_in(place) {
        let Some(shape) = near.navmeshes.get(index) else {
            continue;
        };
        // What the plugin of this mesh was made without.
        let unknown: Vec<&Surface> = knew.map_or_else(Vec::new, |knew| {
            surfaces
                .iter()
                .zip(&owners)
                .filter(|(_, owner)| !knew(&shape.plugin, owner))
                .map(|(surface, _)| surface)
                .collect()
        });
        let mut taken = Vec::new();
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            if keep.contains(&(index, number)) {
                continue;
            }
            let Some(corners) = triangle_of(shape, number) else {
                continue;
            };
            let middle = super::centroid(&corners);
            // Paths inside a building (a foundation, a wall) are cut out
            // wherever they lie near the region: nobody walks in them.
            let swims = swimming
                .get(index)
                .is_some_and(|water| water.contains(&number));
            let in_solid = beside.holds(middle)
                && !swims
                && surfaces
                    .iter()
                    .any(|surface| surface.encloses_triangle(corners));
            if in_solid {
                inside += 1;
            }
            // An object its author did not know stands in it or runs through
            // it, and it reaches into the region.
            let stood_in = !swims
                && !unknown.is_empty()
                && region.touches(&corners)
                && unknown.iter().any(|surface| {
                    !surface.carries_anywhere(middle)
                        && (surface.blocks_any(corners) || surface.crosses(corners))
                });
            if region.holds(middle) || in_solid || stood_in {
                for corner in corners {
                    low = [low[0].min(corner[0]), low[1].min(corner[1])];
                    high = [high[0].max(corner[0]), high[1].max(corner[1])];
                }
                taken.push(number);
                carved.push(corners);
                if swims {
                    swum.push(corners);
                }
                if !in_solid && !stood_in {
                    region_cut.push((index, number, corners));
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
    if work.removed.is_empty() {
        return (Built::default(), Uncovered::default());
    }
    work.cut();
    let cut_corners = carved.clone();
    let inside = u32::try_from(inside).unwrap_or(u32::MAX);
    let reach = super::build::AROUND;
    let window = (
        [low[0] - reach, low[1] - reach],
        [high[0] + reach, high[1] + reach],
    );
    let has_land = match place {
        Place::Exterior { worldspace } => {
            !super::generate::land(&near.ground, worldspace, window.0, window.1).is_empty()
        }
        Place::Interior { .. } => false,
    };
    let ground: Vec<[Point; 3]> = if has_land {
        Vec::new()
    } else {
        let left: Vec<Surface> = gone.iter().filter_map(Surface::of_collision).collect();
        carved
            .into_iter()
            .filter(|corners| {
                let middle = super::centroid(corners);
                !left.iter().any(|surface| surface.carries_anywhere(middle))
            })
            .collect()
    };
    let solids: Vec<Tri> = surfaces
        .iter()
        .flat_map(|surface| surface.triangles().iter())
        .map(|corners| Tri { corners: *corners })
        .collect();
    let changed = before.map(|before| Changed::of(world, before, place));
    // Where new paths are wanted: where paths were cut, where something the
    // patch takes away stood, and on what it brings.
    let footprint = knew.map(|_| super::generate::PathIndex::new(cut_corners));
    let stood: Vec<Surface> = if knew.is_some() {
        gone.iter().filter_map(Surface::of_collision).collect()
    } else {
        Vec::new()
    };
    let wanted = |point: [f64; 3]| {
        footprint
            .as_ref()
            .is_none_or(|footprint| footprint.over(point[0], point[1], FOOTPRINT_MARGIN))
            || stood
                .iter()
                .any(|surface| surface.covers(point[0], point[1], FOOTPRINT_MARGIN))
            || changed
                .as_ref()
                .is_some_and(|changed| changed.carries(point))
    };
    // What the patch brings into the place gets paths though no open edge
    // reaches it, and the step onto it.
    let carries = |point: Point| {
        changed
            .as_ref()
            .is_some_and(|changed| changed.carries(point))
    };
    // A wall or a fence through a step at a knee's or a chest's height.
    let stands = |corners: [Point; 3]| surfaces.iter().any(|surface| surface.crosses(corners));
    // What lies in the column of a point of a step: a face of a solid from
    // `low` to `high` over the point.
    let face_between = |point: Point, low: f64, high: f64| {
        surfaces.iter().any(|surface| {
            surface
                .parts_near(point[0], point[1], 0.0)
                .iter()
                .filter_map(|part| super::build::plane_at(part, point[0], point[1]))
                .any(|height| height >= point[2] + low && height <= point[2] + high)
        })
    };
    let terrain = crate::walkways::Ground::new(near);
    let (under, step) = (super::step_across::UNDERFOOT, super::step_across::STEP);
    let supported = |point: Point| {
        face_between(point, -under, step)
            || match place {
                Place::Exterior { worldspace } => terrain
                    .height(worldspace, point[0], point[1])
                    .is_some_and(|height| height >= point[2] - under && height <= point[2] + step),
                Place::Interior { .. } => false,
            }
    };
    let in_body = |point: Point| face_between(point, step + 1.0, super::step_across::BODY);
    let brought = super::step_across::Brought {
        carries: &carries,
        blocked: &stands,
        supported: &supported,
        in_body: &in_body,
    };
    let mut built = lay_over(
        work,
        near,
        place,
        window,
        solids,
        &ground,
        destinations,
        knew.map(|_| &wanted as &dyn Fn([f64; 3]) -> bool),
        changed.as_ref().map(|_| &brought),
    );
    built.inside_buildings = inside;
    mark_swimming(&mut built, &swum);
    // What was cut and nothing new lies over: the generator found no ground
    // there that joins the paths around.
    let mut laid: Vec<[Point; 3]> = Vec::new();
    for mesh in &built.repair.navmeshes {
        for number in &mesh.added {
            if let Some(corners) = triangle_of(&mesh.after, *number) {
                laid.push(corners);
            }
        }
    }
    let laid = super::generate::PathIndex::new(laid);
    let free = |corners: &[Point; 3]| match &changed {
        Some(changed) => !changed.blocks(*corners),
        None => !surfaces
            .iter()
            .any(|surface| surface.encloses(super::centroid(corners))),
    };
    let uncovered = region_cut
        .iter()
        .filter(|(_, _, corners)| !laid.covers(super::centroid(corners)) && free(corners))
        .map(|(index, number, _)| (*index, *number))
        .collect();
    let allowed = region_cut
        .iter()
        .filter(|(_, _, corners)| free(corners))
        .map(|(index, number, _)| (*index, *number))
        .collect();
    (built, Uncovered { uncovered, allowed })
}

/// Flags as water the new triangles that lie where a swimming triangle was
/// cut: seen from above inside it, at most [`WATER_BELOW`] under and
/// [`WATER_ABOVE`] over its plane.
pub(super) fn mark_swimming(built: &mut Built, swum: &[[Point; 3]]) {
    mark_swimming_repair(&mut built.repair, swum);
}

/// Whether a new triangle with the middle `at` lies where one of the `swum`
/// triangles (swimming ones that were taken out) was: seen from above inside
/// it, at most [`WATER_BELOW`] under and [`WATER_ABOVE`] over its plane.
pub fn over_swimming(swum: &[[Point; 3]], at: Point) -> bool {
    swum.iter().any(|old| {
        super::build::plane_at(old, at[0], at[1])
            .is_some_and(|height| at[2] - height <= WATER_ABOVE && height - at[2] <= WATER_BELOW)
    })
}

/// As [`mark_swimming`], for the meshes of any repair.
pub(super) fn mark_swimming_repair(repair: &mut super::PathsRepair, swum: &[[Point; 3]]) {
    if swum.is_empty() {
        return;
    }
    for mesh in &mut repair.navmeshes {
        for number in &mesh.added {
            let Some(corners) = triangle_of(&mesh.after, *number) else {
                continue;
            };
            let [x, y, z] = super::centroid(&corners);
            let over_water = swum.iter().any(|old| {
                super::build::plane_at(old, x, y)
                    .is_some_and(|height| z - height <= WATER_ABOVE && height - z <= WATER_BELOW)
            });
            if over_water {
                mesh.water.insert(*number);
            }
        }
    }
}

/// The corners of the swimming triangles of `near` that `repair` takes out,
/// where [`mark_swimming_repair`] finds the new triangles that replace them.
pub(super) fn swimming_taken_out(
    near: &NearHidden,
    repair: &super::PathsRepair,
    swimming: &[BTreeSet<u32>],
) -> Vec<[Point; 3]> {
    let mut swum = Vec::new();
    for mesh in &repair.navmeshes {
        let (Some(before), Some(water)) =
            (near.navmeshes.get(mesh.navmesh), swimming.get(mesh.navmesh))
        else {
            continue;
        };
        for number in mesh.removed.iter().filter(|number| water.contains(number)) {
            if let Some(corners) = triangle_of(before, *number) {
                swum.push(corners);
            }
        }
    }
    swum
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::models::{CollisionMesh, ModelMesh};
    use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
    use mallet_core::facts::objects::{Bounds, PlacedObject};
    use mallet_core::reach::DestinationKind;

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("Skyrim.esm", 0x3C),
        }
    }

    /// Paths over a square of 1,024 units from 0,0, in squares of 256, two
    /// triangles each, joined where they meet, at `height`.
    fn ground(local_id: u32, plugin: &str, height: i32) -> NavmeshShape {
        ground_of(local_id, plugin, height, 4)
    }

    /// As [`ground`], `count` squares of 256 units on a side.
    fn ground_of(local_id: u32, plugin: &str, height: i32, count: u32) -> NavmeshShape {
        let step = 256;
        let mut vertices = Vec::new();
        for row in 0..=count {
            for column in 0..=count {
                vertices.push([
                    i32::try_from(column).unwrap() * step,
                    i32::try_from(row).unwrap() * step,
                    height,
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
            id: id(plugin, local_id),
            plugin: plugin.to_owned(),
            used: true,
            place: outside(),
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    fn near(meshes: Vec<NavmeshShape>) -> NearHidden {
        NearHidden {
            navmeshes: meshes,
            ground: vec![GroundCell {
                worldspace: id("Skyrim.esm", 0x3C),
                x: 0,
                y: 0,
                heights: vec![0; 33 * 33],
                water: None,
            }],
        }
    }

    /// A wall 400 long, 16 thick and 200 high across the middle.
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

    fn region() -> Region {
        Region::around([[256.0, 256.0], [768.0, 768.0]], 0.0).unwrap()
    }

    fn lay(near: &NearHidden, doors: &[PlacedDestination]) -> Built {
        let (object, bounds) = wall();
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        relay(near, &outside(), &region(), &world, &[], doors)
    }

    fn middle(shape: &NavmeshShape, number: u32) -> [f64; 3] {
        let corners = triangle_of(shape, number).unwrap();
        super::super::centroid(&corners)
    }

    #[test]
    fn a_region_is_cut_and_laid_around_what_stands_there() {
        let built = lay(&near(vec![ground(0x210, "Skyrim.esm", 0)]), &[]);
        assert!(!built.too_large);
        assert!(built.repair.removed() > 0, "the region is cut out");
        assert!(built.repair.added() > 0, "and laid again");
        assert!(!built.repair.laid.is_empty(), "joined to what stays");
        let quality = built.quality.unwrap();
        assert!(quality.coverage > 0, "{quality:?}");
        let mesh = &built.repair.navmeshes[0];
        // Nothing new stands in the wall.
        for number in &mesh.added {
            let [x, y, _] = middle(&mesh.after, *number);
            assert!(
                !(x > 312.0 && x < 712.0 && y > 632.0 && y < 648.0),
                "a new triangle stands in the wall at {x},{y}"
            );
        }
        // Every link of a new triangle is answered on the other side.
        for number in &mesh.added {
            let edges = &mesh.after.edges[*number as usize];
            for beyond in edges {
                if let Beyond::Triangle(other) = beyond {
                    assert!(
                        mesh.after.edges[*other as usize].contains(&Beyond::Triangle(*number)),
                        "triangle {number} leads onto {other} which does not lead back"
                    );
                }
            }
        }
    }

    #[test]
    fn two_meshes_over_each_other_become_one_net_in_the_region() {
        let built = lay(
            &near(vec![
                ground(0x210, "Skyrim.esm", 0),
                ground(0x800, "Mod.esp", 10),
            ]),
            &[],
        );
        // Triangles of both meshes are cut.
        let cut_in: Vec<usize> = built
            .repair
            .navmeshes
            .iter()
            .filter(|mesh| !mesh.removed.is_empty())
            .map(|mesh| mesh.navmesh)
            .collect();
        assert_eq!(cut_in.len(), 2, "both nets are cut: {cut_in:?}");
        // What is laid does not lie over itself: each new middle lies in one
        // new triangle only.
        let mut laid: Vec<[[f64; 3]; 3]> = Vec::new();
        for mesh in &built.repair.navmeshes {
            for number in &mesh.added {
                laid.push(triangle_of(&mesh.after, *number).unwrap());
            }
        }
        assert_ne!(laid.len(), 0);
        let inside = |corners: &[[f64; 3]; 3], at: [f64; 3]| {
            let side = |a: [f64; 3], b: [f64; 3]| {
                (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
            };
            let signs = [
                side(corners[0], corners[1]),
                side(corners[1], corners[2]),
                side(corners[2], corners[0]),
            ];
            signs.iter().all(|s| *s > 1e-6) || signs.iter().all(|s| *s < -1e-6)
        };
        for corners in &laid {
            let at = super::super::centroid(corners);
            let count = laid.iter().filter(|other| inside(other, at)).count();
            assert_eq!(count, 1, "stacked new triangles at {at:?}");
        }
    }

    /// What laying a stacked place gives (three meshes over each other, a
    /// wall across them), without the times, which differ from run to run
    /// and say nothing of what was made.
    fn stacked_place() -> Built {
        let mut built = lay(
            &near(vec![
                ground(0x210, "Skyrim.esm", 0),
                ground(0x800, "Mod.esp", 10),
                ground(0x900, "Other.esp", 400),
            ]),
            &[],
        );
        built.timings = super::super::Timings::default();
        built.overlap_millis = 0;
        built
    }

    /// The same input gives the same bytes every time, on one thread and on
    /// four at once: no loop over a hash map and no order of threads decides
    /// which of two equal ways or triangles is taken.
    #[test]
    fn a_stacked_place_is_built_the_same_every_time() {
        let first = stacked_place();
        assert!(first.repair.added() > 0, "something was laid");
        for _ in 0..4 {
            assert_eq!(stacked_place(), first, "a second run on this thread");
        }
        for threads in [1usize, 4] {
            let runs: Vec<Built> = std::thread::scope(|scope| {
                let handles: Vec<_> = (0..threads)
                    .map(|_| scope.spawn(|| (0..3).map(|_| stacked_place()).collect::<Vec<_>>()))
                    .collect();
                handles
                    .into_iter()
                    .flat_map(|handle| handle.join().unwrap_or_default())
                    .collect()
            });
            assert_eq!(runs.len(), threads * 3);
            for run in runs {
                assert_eq!(run, first, "{threads} thread(s)");
            }
        }
    }

    #[test]
    fn a_door_in_the_cut_gets_the_new_triangle_beside_it() {
        let mut mesh = ground(0x210, "Skyrim.esm", 0);
        // The triangle that holds the point 512,512 (first of the square 2,2).
        let number = (0..mesh.triangles.len())
            .find(|number| {
                let [x, y, _] = middle(&mesh, u32::try_from(*number).unwrap());
                (x - 512.0).abs() < 200.0 && (y - 512.0).abs() < 200.0
            })
            .unwrap();
        let door = PlacedDestination {
            id: id("Skyrim.esm", 0x900),
            plugin: "Skyrim.esm".to_owned(),
            kind: DestinationKind::Door,
            name: None,
            spoken: false,
            place: outside(),
            position: [512, 500, 0],
            leads_to: None,
        };
        mesh.doors
            .push((u32::try_from(number).unwrap(), door.id.clone()));
        let built = lay(&near(vec![mesh]), std::slice::from_ref(&door));
        assert_eq!(built.repair.doors_reattached, vec![door.id.clone()]);
        assert_eq!(built.repair.lost_doors, Vec::<RecordId>::new());
        let changed = &built.repair.navmeshes[0];
        let (on, _) = changed
            .after
            .doors
            .iter()
            .find(|(_, name)| *name == door.id)
            .expect("the entry is on a triangle");
        assert!(changed.added.contains(on), "on a new triangle");
    }

    #[test]
    fn a_door_with_nothing_laid_beside_it_stays_lost() {
        let mut mesh = ground(0x210, "Skyrim.esm", 0);
        mesh.doors.push((0, id("Skyrim.esm", 0x900)));
        // No destination is known for the door: it cannot be placed.
        let built = lay(&near(vec![mesh]), &[]);
        assert_eq!(built.repair.doors_reattached, Vec::<RecordId>::new());
        // The triangle 0 lies at the corner, outside the region: nothing cut.
        assert_eq!(built.repair.lost_doors, Vec::<RecordId>::new());
    }

    #[test]
    fn a_region_without_paths_changes_nothing() {
        let built = relay(
            &near(vec![ground(0x210, "Skyrim.esm", 0)]),
            &outside(),
            &Region::around([[3000.0, 3000.0]], 100.0).unwrap(),
            &[],
            &[],
            &[],
        );
        assert_eq!(built.repair.removed(), 0);
        assert_eq!(built.repair.navmeshes.len(), 0);
    }

    /// A solid block 200 by 200 by 120, its top at 100 over the paths at 0:
    /// the paths run inside its foundation.
    #[test]
    fn paths_inside_a_foundation_are_cut_and_counted() {
        let object = PlacedObject {
            id: id("Tower.esp", 0x800),
            plugin: "Tower.esp".to_owned(),
            base: id("Tower.esp", 0x801),
            place: outside(),
            position: [800, 800, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        let bounds = Bounds {
            min: [-300, -300, -80],
            max: [300, 300, 100],
        };
        let model = block(bounds.min, bounds.max);
        let world = [Hidden {
            object: &object,
            mesh: Some(&model),
            bounds: Some(&bounds),
            kind: None,
        }];
        // The region lies away from the block, 100 units short of it.
        let region = Region::around([[256.0, 256.0], [512.0, 512.0]], 0.0).unwrap();
        let built = relay(
            &near(vec![ground(0x210, "Skyrim.esm", 0)]),
            &outside(),
            &region,
            &world,
            &[],
            &[],
        );
        assert!(built.inside_buildings > 0, "{built:?}");
        let mesh = &built.repair.navmeshes[0];
        let cut_inside = mesh.removed.iter().any(|number| {
            let [x, y, _] = middle(&mesh.after, *number);
            x > 520.0 && y > 520.0
        });
        assert!(cut_inside, "a triangle in the foundation is cut");
    }

    /// A door inside is an opening, not a solid: the paths under a block
    /// that is a door are not cut for lying in a building, those under the
    /// same block as a fixed object are.
    #[test]
    fn a_door_inside_is_no_building_for_the_relay() {
        use mallet_core::facts::objects::BaseKind;
        let cell = Place::Interior {
            cell: id("Skyrim.esm", 0x77),
        };
        let object = PlacedObject {
            id: id("Door.esp", 0x800),
            plugin: "Door.esp".to_owned(),
            base: id("Door.esp", 0x801),
            place: cell.clone(),
            position: [800, 800, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        let bounds = Bounds {
            min: [-300, -300, -80],
            max: [300, 300, 100],
        };
        let model = block(bounds.min, bounds.max);
        let mut shape = ground(0x210, "Skyrim.esm", 0);
        shape.place = cell.clone();
        let region = Region::around([[256.0, 256.0], [512.0, 512.0]], 0.0).unwrap();
        let cut = |kind: Option<BaseKind>| {
            let world = [Hidden {
                object: &object,
                mesh: Some(&model),
                bounds: Some(&bounds),
                kind,
            }];
            relay(&near(vec![shape.clone()]), &cell, &region, &world, &[], &[]).inside_buildings
        };
        assert!(cut(None) > 0, "a fixed object cuts the paths under it");
        assert_eq!(cut(Some(BaseKind::Door)), 0, "a door does not");
    }

    /// The tower of [`paths_inside_a_foundation_are_cut_and_counted`], the
    /// world it stands in and the region short of it.
    fn tower_and_region() -> (PlacedObject, Bounds, ModelMesh, Region) {
        let object = PlacedObject {
            id: id("Tower.esp", 0x800),
            plugin: "Tower.esp".to_owned(),
            base: id("Tower.esp", 0x801),
            place: outside(),
            position: [800, 800, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        let bounds = Bounds {
            min: [-300, -300, -80],
            max: [300, 300, 100],
        };
        let model = block(bounds.min, bounds.max);
        let region = Region::around([[256.0, 256.0], [512.0, 512.0]], 0.0).unwrap();
        (object, bounds, model, region)
    }

    /// Swimming triangles are no foundation: characters swim there (a
    /// harbour's bottom under a pier), so they are not cut for lying inside.
    #[test]
    fn swimming_paths_are_never_cut_as_inside_a_building() {
        let (object, bounds, model, region) = tower_and_region();
        let world = [Hidden {
            object: &object,
            mesh: Some(&model),
            bounds: Some(&bounds),
            kind: None,
        }];
        let near = near(vec![ground(0x210, "Skyrim.esm", 0)]);
        let all: BTreeSet<u32> = (0..32).collect();
        let dry = relay(&near, &outside(), &region, &world, &[], &[]);
        assert!(dry.inside_buildings > 0);
        let wet = relay_swimming(
            &near,
            &outside(),
            &region,
            &world,
            &[],
            &[],
            std::slice::from_ref(&all),
        );
        assert_eq!(wet.inside_buildings, 0, "{wet:?}");
        let mesh = &wet.repair.navmeshes[0];
        assert!(
            mesh.removed.iter().all(|number| {
                let [x, y, _] = middle(&mesh.after, *number);
                x <= 520.0 || y <= 520.0
            }),
            "only the region is cut"
        );
    }

    /// A mod's tower over paths: building paths for it counts the triangles
    /// it takes out of its foundation, and not those that swim.
    #[test]
    fn building_paths_counts_what_lay_inside_the_tower() {
        let (object, bounds, model, _) = tower_and_region();
        let world = [Hidden {
            object: &object,
            mesh: Some(&model),
            bounds: Some(&bounds),
            kind: None,
        }];
        let near = near(vec![ground(0x210, "Skyrim.esm", 0)]);
        let dry = super::super::generate::join(&near, &world, &[]);
        assert!(dry.inside_buildings > 0, "{dry:?}");
        assert!(dry.repair.removed() >= usize::try_from(dry.inside_buildings).unwrap());
        let all: BTreeSet<u32> = (0..32).collect();
        let wet =
            super::super::generate::join_swimming(&near, &world, &[], std::slice::from_ref(&all));
        assert_eq!(wet.inside_buildings, 0, "{wet:?}");
        // Known limit, pinned: the swimming triangles the tower stands in are
        // still cut (the tower is built there), and nothing is laid in its
        // footprint, so that stretch of water is not laid again.
        let mesh = &wet.repair.navmeshes[0];
        assert!(
            !mesh.removed.is_empty(),
            "the swimming triangles under the tower are cut"
        );
        for number in &mesh.added {
            let [x, y, _] = middle(&mesh.after, *number);
            assert!(
                (x - 800.0).abs() > 300.0 || (y - 800.0).abs() > 300.0,
                "laid inside the footprint at {x},{y}"
            );
        }
    }

    /// What is laid where swimming paths were cut is water, and only there.
    #[test]
    fn the_paths_laid_where_characters_swam_are_water() {
        let (object, bounds) = wall();
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let near = near(vec![ground(0x210, "Skyrim.esm", 0)]);
        let dry = relay(&near, &outside(), &region(), &world, &[], &[]);
        assert!(dry.repair.navmeshes[0].water.is_empty());
        // Triangles 0 to 15 of the 32 swim: the southern two rows.
        let swimmers: BTreeSet<u32> = (0..16).collect();
        let wet = relay_swimming(
            &near,
            &outside(),
            &region(),
            &world,
            &[],
            &[],
            std::slice::from_ref(&swimmers),
        );
        let mesh = &wet.repair.navmeshes[0];
        assert!(!mesh.water.is_empty(), "the laid paths there are water");
        for number in &mesh.added {
            let [_, y, _] = middle(&mesh.after, *number);
            assert_eq!(
                mesh.water.contains(number),
                y < 512.0,
                "triangle {number} at {y}"
            );
        }
    }

    /// A deck or a hull top a little over the water is dry: of the laid
    /// triangles over a swimming one, only those at most a few units over
    /// its plane or somewhat under it are water.
    #[test]
    fn the_paths_laid_over_the_water_are_dry_when_they_lie_well_above_it() {
        let swum = [[0.0, 0.0, 0.0], [256.0, 0.0, 0.0], [0.0, 256.0, 0.0]];
        let mut built = Built::default();
        // A flat mesh at height 0 whose triangle 0 is the old one; the new
        // ones, in the footprint of the swimming triangle, at these heights.
        let mut after = ground(0x210, "Skyrim.esm", 0);
        let heights = [-60, -10, 0, 20, 40, 90];
        let first = u32::try_from(after.triangles.len()).unwrap();
        for (index, height) in heights.iter().enumerate() {
            let base = u32::try_from(after.vertices.len()).unwrap();
            let shift = i32::try_from(index).unwrap();
            after.vertices.push([10 + shift, 10, *height]);
            after.vertices.push([40 + shift, 10, *height]);
            after.vertices.push([10 + shift, 40, *height]);
            after.triangles.push([base, base + 1, base + 2]);
            after
                .edges
                .push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
        }
        let added: Vec<u32> = (first..first + 6).collect();
        built
            .repair
            .navmeshes
            .push(crate::navmesh_repair::RepairedNavmesh {
                navmesh: 0,
                after,
                removed: BTreeSet::new(),
                added,
                water: BTreeSet::new(),
                moved: BTreeSet::new(),
                blocked: BTreeSet::new(),
            });
        mark_swimming(&mut built, &[swum]);
        let water: Vec<(i32, bool)> = heights
            .iter()
            .zip(first..)
            .map(|(height, number)| (*height, built.repair.navmeshes[0].water.contains(&number)))
            .collect();
        assert_eq!(
            water,
            vec![
                (-60, true),
                (-10, true),
                (0, true),
                (20, true),
                (40, false),
                (90, false),
            ]
        );
    }

    /// A model whose collision is the box from `min` to `max`.
    fn block(min: [i32; 3], max: [i32; 3]) -> ModelMesh {
        let points = (0..8usize)
            .map(|corner| {
                let pick = |bit: usize, axis: usize| {
                    if corner & bit == 0 {
                        min[axis]
                    } else {
                        max[axis]
                    }
                };
                [pick(1, 0), pick(2, 1), pick(4, 2)]
            })
            .collect();
        let triangles = vec![
            [0, 1, 3],
            [0, 3, 2],
            [4, 5, 7],
            [4, 7, 6],
            [0, 1, 5],
            [0, 5, 4],
            [2, 3, 7],
            [2, 7, 6],
            [0, 2, 6],
            [0, 6, 4],
            [1, 3, 7],
            [1, 7, 5],
        ];
        ModelMesh {
            points: Vec::new(),
            triangles: Vec::new(),
            collision: Some(CollisionMesh { points, triangles }),
        }
    }

    /// Only the box of the object is known: nothing is cut for a guess.
    #[test]
    fn the_box_of_an_unread_model_cuts_no_path() {
        let (object, _) = wall();
        let bounds = Bounds {
            min: [-300, -300, -80],
            max: [300, 300, 100],
        };
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let region = Region::around([[256.0, 256.0], [512.0, 512.0]], 0.0).unwrap();
        let built = relay(
            &near(vec![ground(0x210, "Skyrim.esm", 0)]),
            &outside(),
            &region,
            &world,
            &[],
            &[],
        );
        assert_eq!(built.inside_buildings, 0);
    }

    #[test]
    fn paths_on_top_of_a_block_are_not_inside_it() {
        let (object, _) = wall();
        let bounds = Bounds {
            min: [-200, -8, -100],
            max: [200, 8, 0],
        };
        let model = block(bounds.min, bounds.max);
        let hidden = Hidden {
            object: &object,
            mesh: Some(&model),
            bounds: Some(&bounds),
            kind: None,
        };
        let surface = Surface::of(&hidden).unwrap();
        assert!(!surface.encloses([512.0, 640.0, 0.0]), "on its top");
        assert!(surface.encloses([512.0, 640.0, -60.0]), "in it");
        assert!(!surface.encloses([512.0, 700.0, -60.0]), "beside it");
    }

    /// The foot of a mod's tower, built into a cliff: the old paths there
    /// lie on a level the generator makes nothing on (here a platform in the
    /// air, no land under it). Cut and not laid again they would be a hole;
    /// they stay, and the net they belong to stays whole.
    #[test]
    fn what_the_generator_lays_nothing_over_is_given_back() {
        let near = near(vec![
            ground(0x210, "Skyrim.esm", 0),
            ground(0x800, "Mod.esp", 300),
        ]);
        let built = lay(&near, &[]);
        assert!(built.repair.added() > 0, "the ground is laid anew");
        let platform = built.repair.navmeshes.iter().find(|mesh| mesh.navmesh == 1);
        assert!(
            platform.is_none_or(|mesh| mesh.removed.is_empty()),
            "the platform's triangles are not cut: {platform:?}"
        );
        let ground_mesh = built
            .repair
            .navmeshes
            .iter()
            .find(|mesh| mesh.navmesh == 0)
            .unwrap();
        assert!(
            !ground_mesh.removed.is_empty(),
            "what is laid anew replaces the ground"
        );
    }

    /// The real cause at the foot of the Rift Retreat tower: there is land to
    /// stand on (a shelf of 150 units in the middle of the region, with cliffs
    /// around): no old edge that stays is near the floor on it in plan and in
    /// height, so the join rule leaves it out as an island and the shelf is
    /// a hole The old paths on the shelf are cut for lying in the
    /// region and nothing is laid over them: they stay.
    #[test]
    fn a_floor_no_old_edge_reaches_does_not_cost_the_old_paths_there() {
        // A shelf of 150 units in the middle of a region, cliffs around it:
        // old paths at 0 and at 300 run over it, and the land makes a floor
        // on it that no edge that stays is near (in plan and in height).
        let mut near = near(vec![
            ground_of(0x210, "Skyrim.esm", 0, 8),
            ground_of(0x800, "Mod.esp", 300, 8),
        ]);
        for row in 7..=9usize {
            for column in 7..=9usize {
                near.ground[0].heights[row * 33 + column] = 150;
            }
        }
        let region = Region::around([[512.0, 512.0], [1536.0, 1536.0]], 0.0).unwrap();
        let on_shelf = |shape: &NavmeshShape, number: u32| {
            let [x, y, _] = middle(shape, number);
            (896.0..1152.0).contains(&x) && (896.0..1152.0).contains(&y)
        };
        // The cause: laid once, the ground around is laid and the shelf is
        // not, so what was cut there is a hole.
        let (first, uncovered) = relay_pass(
            &near,
            &outside(),
            &region,
            &[],
            &[],
            &[],
            &[],
            &BTreeSet::new(),
            None,
            None,
        );
        assert!(first.repair.added() > 0, "the ground around is laid");
        assert!(
            uncovered.uncovered.iter().any(|(index, number)| near
                .navmeshes
                .get(*index)
                .is_some_and(|shape| on_shelf(shape, *number))),
            "the first pass leaves a hole on the shelf: {uncovered:?}"
        );
        // The fix: what nothing is laid over stays.
        let built = relay_swimming(&near, &outside(), &region, &[], &[], &[], &[]);
        assert!(built.repair.added() > 0);
        let cut_on_shelf: Vec<(usize, u32)> = built
            .repair
            .navmeshes
            .iter()
            .flat_map(|mesh| mesh.removed.iter().map(|number| (mesh.navmesh, *number)))
            .filter(|(index, number)| {
                near.navmeshes
                    .get(*index)
                    .is_some_and(|shape| on_shelf(shape, *number))
            })
            .collect();
        assert!(
            cut_on_shelf.is_empty(),
            "the old paths on the shelf stay: {cut_on_shelf:?}"
        );
    }

    /// A swimming stretch the generator lays no triangle over is simply not
    /// laid: its old triangles stay instead of a hole in the water.
    #[test]
    fn a_swimming_stretch_without_new_triangles_stays() {
        let (object, bounds) = wall();
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let near = near(vec![
            ground(0x210, "Skyrim.esm", 0),
            ground(0x800, "Mod.esp", -400),
        ]);
        let swimmers: BTreeSet<u32> = (0..32).collect();
        let built = relay_swimming(
            &near,
            &outside(),
            &region(),
            &world,
            &[],
            &[],
            &[BTreeSet::new(), swimmers],
        );
        let water = built.repair.navmeshes.iter().find(|mesh| mesh.navmesh == 1);
        assert!(
            water.is_none_or(|mesh| mesh.removed.is_empty()),
            "the swimming triangles stay: {water:?}"
        );
    }
}

#[cfg(test)]
mod give_back_tests {
    //! The rule of what is given back, over synthetic worlds: a game ground at
    //! 0 and a mod's platform of paths at 300 units in the air that the
    //! generator lays nothing over, and a wall of 400 units standing across it.

    use mallet_core::facts::RecordId;
    use mallet_core::facts::models::ModelMesh;
    use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
    use mallet_core::facts::objects::{Bounds, PlacedObject};

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("Skyrim.esm", 0x3C),
        }
    }

    /// Paths over 1,024 units from 0,0 in squares of 256 at `height`.
    fn net(local_id: u32, plugin: &str, height: i32) -> NavmeshShape {
        let (count, step) = (4u32, 256i32);
        let mut vertices = Vec::new();
        for row in 0..=count {
            for column in 0..=count {
                vertices.push([
                    i32::try_from(column).unwrap_or(0) * step,
                    i32::try_from(row).unwrap_or(0) * step,
                    height,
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
        let edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        let mut shape = NavmeshShape {
            id: id(plugin, local_id),
            plugin: plugin.to_owned(),
            used: true,
            place: outside(),
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        };
        for index in 0..shape.triangles.len() {
            for edge in 0..3 {
                let (a, b) = (
                    shape.triangles[index][edge],
                    shape.triangles[index][(edge + 1) % 3],
                );
                if let Some(other) = shape
                    .triangles
                    .iter()
                    .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
                {
                    shape.edges[index][edge] = Beyond::Triangle(u32::try_from(other).unwrap_or(0));
                }
            }
        }
        shape
    }

    fn near() -> NearHidden {
        NearHidden {
            navmeshes: vec![net(0x210, "Skyrim.esm", 0), net(0x800, "Mod.esp", 300)],
            ground: vec![GroundCell {
                worldspace: id("Skyrim.esm", 0x3C),
                x: 0,
                y: 0,
                heights: vec![0; 33 * 33],
                water: None,
            }],
        }
    }

    /// A wall 400 long, 16 thick and 400 high, its middle at `y`.
    fn wall(y: i32) -> PlacedObject {
        PlacedObject {
            id: id("Walls.esp", 0x800),
            plugin: "Walls.esp".to_owned(),
            base: id("Walls.esp", 0x801),
            place: outside(),
            position: [512, y, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        }
    }

    fn bounds() -> Bounds {
        Bounds {
            min: [-200, -8, 0],
            max: [200, 8, 400],
        }
    }

    fn hidden<'a>(object: &'a PlacedObject, bounds: &'a Bounds) -> Hidden<'a> {
        let none: Option<&ModelMesh> = None;
        Hidden {
            object,
            mesh: none,
            bounds: Some(bounds),
            kind: None,
        }
    }

    /// The middles of the platform's triangles that are cut, given the wall
    /// `after` the patch and `before` it (`None`: the wall was not there).
    fn cut(after: Option<i32>, before: Option<i32>) -> Vec<[f64; 3]> {
        cut_objects(
            after.map(wall).as_ref(),
            before.map(wall).as_ref(),
            &bounds(),
        )
    }

    /// As [`cut`], for any objects of the one model with `bounds`.
    fn cut_objects(
        after_object: Option<&PlacedObject>,
        before_object: Option<&PlacedObject>,
        bounds: &Bounds,
    ) -> Vec<[f64; 3]> {
        let region = Region::around([[256.0, 256.0], [768.0, 768.0]], 0.0).unwrap();
        let near = near();
        let after: Vec<Hidden<'_>> = after_object
            .iter()
            .map(|object| hidden(object, bounds))
            .collect();
        let before: Vec<Hidden<'_>> = before_object
            .iter()
            .map(|object| hidden(object, bounds))
            .collect();
        let built = relay_given_back(
            &near,
            &outside(),
            &region,
            &after,
            &[],
            &[],
            &[],
            Some(&before),
        );
        assert!(built.repair.added() > 0, "the ground is laid anew");
        let Some(platform) = built.repair.navmeshes.iter().find(|mesh| mesh.navmesh == 1) else {
            return Vec::new();
        };
        let Some(shape) = near.navmeshes.get(1) else {
            return Vec::new();
        };
        platform
            .removed
            .iter()
            .filter_map(|number| triangle_of(shape, *number))
            .map(|corners| super::super::centroid(&corners))
            .collect()
    }

    fn near_y(cuts: &[[f64; 3]], y: f64) -> usize {
        cuts.iter().filter(|at| (at[1] - y).abs() < 100.0).count()
    }

    #[test]
    fn a_wall_the_patch_adds_blocks_the_paths_it_stands_across() {
        let cuts = cut(Some(640), None);
        assert!(
            near_y(&cuts, 640.0) > 0,
            "cut where the wall stands: {cuts:?}"
        );
        assert_eq!(near_y(&cuts, 330.0), 0, "given back away from it: {cuts:?}");
    }

    #[test]
    fn a_wall_that_was_always_there_does_not_block() {
        let cuts = cut(Some(640), Some(640));
        assert!(
            cuts.is_empty(),
            "the old paths stood there in the game: {cuts:?}"
        );
    }

    #[test]
    fn a_moved_wall_frees_its_old_place_and_blocks_its_new_one() {
        let cuts = cut(Some(320), Some(640));
        assert!(near_y(&cuts, 320.0) > 0, "its new place blocks: {cuts:?}");
        assert_eq!(near_y(&cuts, 640.0), 0, "its old place is free: {cuts:?}");
    }

    #[test]
    fn a_wall_the_patch_hides_blocks_nothing() {
        let cuts = cut(None, Some(640));
        assert!(cuts.is_empty(), "{cuts:?}");
    }

    #[test]
    fn an_object_that_stands_only_above_the_paths_blocks_nothing() {
        // A beam from 700 to 1,100 units high over a platform at 300.
        let bounds = Bounds {
            min: [-200, -8, 700],
            max: [200, 8, 1100],
        };
        let cuts = cut_objects(Some(&wall(640)), None, &bounds);
        assert!(cuts.is_empty(), "{cuts:?}");
    }

    #[test]
    fn a_wall_the_patch_turns_or_scales_is_a_new_solid() {
        let mut turned = wall(640);
        turned.rotation = [0, 0, 1];
        let cuts = cut_objects(Some(&turned), Some(&wall(640)), &bounds());
        assert!(near_y(&cuts, 640.0) > 0, "turned: {cuts:?}");
        let mut grown = wall(640);
        grown.scale = 1500;
        let cuts = cut_objects(Some(&grown), Some(&wall(640)), &bounds());
        assert!(near_y(&cuts, 640.0) > 0, "scaled: {cuts:?}");
    }
}

#[cfg(test)]
mod thorough_tests {
    //! The clean cut of [`relay_thorough`]: what an object the paths'
    //! author did not know stands in goes with the region, and ground the
    //! paths left out stays left out.

    use mallet_core::facts::RecordId;
    use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
    use mallet_core::facts::objects::{Bounds, PlacedObject};

    use super::super::measure::measure;
    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("Skyrim.esm", 0x3C),
        }
    }

    /// The game's paths over a square of 1,280 units from 0,0, in squares of
    /// 256, two triangles each, on flat land, without the squares of `holes`
    /// (column, row).
    fn ground(holes: &[(u32, u32)]) -> NavmeshShape {
        let (step, count) = (256, 5u32);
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
                if holes.contains(&(column, row)) {
                    continue;
                }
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

    fn near(mesh: NavmeshShape) -> NearHidden {
        NearHidden {
            navmeshes: vec![mesh],
            ground: vec![GroundCell {
                worldspace: id("Skyrim.esm", 0x3C),
                x: 0,
                y: 0,
                heights: vec![0; 33 * 33],
                water: None,
            }],
        }
    }

    /// A wall of `plugin` 500 long, 16 thick and 200 high, across the middle
    /// of the third row of squares.
    fn wall(plugin: &str) -> (PlacedObject, Bounds) {
        let object = PlacedObject {
            id: id(plugin, 0x800),
            plugin: plugin.to_owned(),
            base: id(plugin, 0x801),
            place: outside(),
            position: [640, 640, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        (
            object,
            Bounds {
                min: [-250, -8, 0],
                max: [250, 8, 200],
            },
        )
    }

    /// The game's plugin knows its own objects only.
    fn knew(mesh: &str, owner: &str) -> bool {
        mesh.eq_ignore_ascii_case(owner)
    }

    fn lay(near: &NearHidden, region: &Region, world: &[Hidden<'_>], thorough: bool) -> Built {
        let known: Knew<'_> = &knew;
        relay_thorough(
            near,
            &outside(),
            region,
            world,
            &[],
            &[],
            &[],
            Some(world),
            thorough.then_some(known),
        )
    }

    /// Whether the wall runs through the triangle, seen from above: the
    /// triangle has corners on both sides of it between its two ends.
    fn crossed(corners: &[Point; 3]) -> bool {
        let south = corners.iter().any(|corner| corner[1] < 632.0);
        let north = corners.iter().any(|corner| corner[1] > 648.0);
        let east = corners.iter().any(|corner| corner[0] > 400.0);
        let west = corners.iter().any(|corner| corner[0] < 880.0);
        south && north && east && west
    }

    #[test]
    fn what_an_unknown_wall_runs_through_is_cut_though_its_middle_lies_outside() {
        let near = near(ground(&[]));
        let (object, bounds) = wall("House.esp");
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        // A thin box along the wall: no middle of a triangle lies in it.
        let region = Region::around([[400.0, 630.0], [880.0, 650.0]], 0.0).unwrap();
        let plain = lay(&near, &region, &world, false);
        assert_eq!(plain.repair.removed(), 0, "no middle lies in the region");
        let built = lay(&near, &region, &world, true);
        assert!(
            built.repair.removed() > 0,
            "what the wall runs through goes"
        );
        assert!(built.repair.added() > 0, "and the ground is laid again");
        let mesh = &built.repair.navmeshes[0];
        for number in 0..u32::try_from(mesh.after.triangles.len()).unwrap() {
            if mesh.removed.contains(&number) {
                continue;
            }
            let corners = triangle_of(&mesh.after, number).unwrap();
            let middle = super::super::centroid(&corners);
            // Not right at an end of the wall, where a triangle may pass it.
            if middle[0] > 430.0 && middle[0] < 850.0 {
                assert!(!crossed(&corners), "the wall runs through {corners:?}");
            }
        }
        // None of them is given back.
        assert_eq!(built.given_back, 0);
        let measured = measure(&near, &outside(), &built, &world, (region.min, region.max));
        assert_eq!(measured.blocked(), 0, "{}", measured.line());
        assert_eq!(measured.floating(), 0, "{}", measured.line());
        assert_eq!(measured.islands, 0, "{}", measured.line());
    }

    #[test]
    fn a_wall_the_paths_were_made_with_cuts_nothing_beyond_the_region() {
        let near = near(ground(&[]));
        // The game's own wall: its paths were laid knowing it.
        let (object, bounds) = wall("Skyrim.esm");
        let world = [Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }];
        let region = Region::around([[400.0, 630.0], [880.0, 650.0]], 0.0).unwrap();
        let built = lay(&near, &region, &world, true);
        assert_eq!(built.repair.removed(), 0);
    }

    /// The new triangles whose middle lies in the square of 256 units at
    /// column 1, row 1, well inside it.
    fn laid_in_the_hole(built: &Built) -> usize {
        built
            .repair
            .navmeshes
            .iter()
            .flat_map(|mesh| {
                mesh.added
                    .iter()
                    .filter_map(|number| triangle_of(&mesh.after, *number))
            })
            .filter(|corners| {
                let [x, y, _] = super::super::centroid(corners);
                x > 296.0 && x < 472.0 && y > 296.0 && y < 472.0
            })
            .count()
    }

    #[test]
    fn ground_the_paths_left_out_stays_left_out() {
        // The game's paths leave one square out (a rock stood there once, or
        // a fire): flat land the generator would lay a floor on.
        let near = near(ground(&[(1, 1)]));
        let region = Region::around([[128.0, 128.0], [900.0, 900.0]], 0.0).unwrap();
        let plain = lay(&near, &region, &[], false);
        assert!(plain.repair.added() > 0);
        assert!(
            laid_in_the_hole(&plain) > 0,
            "without the rule the hole is laid over"
        );
        let built = lay(&near, &region, &[], true);
        assert!(built.repair.added() > 0);
        assert_eq!(laid_in_the_hole(&built), 0, "the hole stays a hole");
        // Around the hole the generator's net cannot keep one edge (the
        // outline of the new ground and an open edge of the hole cross):
        // the count of the pass that is used reaches the repair.
        assert_eq!(built.repair.unkept, 1);
        // The rest is laid as before: nothing bare but the hole there was.
        let measured = measure(&near, &outside(), &built, &[], (region.min, region.max));
        assert_eq!(
            measured.holes.len(),
            measured.holes_before.len(),
            "{}",
            measured.line()
        );
    }
}

#[cfg(test)]
mod moved_tests {
    //! What a patch moves gets paths on its top ([`super::super::step_across`]):
    //! a pier of the game with paths at 200 units, no land under it, and a
    //! deck (a block 512 long with its top at 208) that the patch moves from
    //! far away to beside the pier's east edge.

    use std::collections::BTreeSet;

    use mallet_core::facts::RecordId;
    use mallet_core::facts::models::{CollisionMesh, ModelMesh};
    use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};
    use mallet_core::facts::objects::{Bounds, PlacedObject};

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId::new(plugin, local_id)
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("Skyrim.esm", 0x3C),
        }
    }

    /// The pier's paths: 1,024 units from 0,0 in squares of 256, at 200.
    fn pier() -> NavmeshShape {
        let (count, step) = (4u32, 256i32);
        let mut vertices = Vec::new();
        for row in 0..=count {
            for column in 0..=count {
                vertices.push([
                    i32::try_from(column).unwrap_or(0) * step,
                    i32::try_from(row).unwrap_or(0) * step,
                    200,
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
        let edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        let mut shape = NavmeshShape {
            id: id("Skyrim.esm", 0x210),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: outside(),
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        };
        for index in 0..shape.triangles.len() {
            for edge in 0..3 {
                let (a, b) = (
                    shape.triangles[index][edge],
                    shape.triangles[index][(edge + 1) % 3],
                );
                if let Some(other) = shape
                    .triangles
                    .iter()
                    .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
                {
                    shape.edges[index][edge] = Beyond::Triangle(u32::try_from(other).unwrap_or(0));
                }
            }
        }
        shape
    }

    /// A thing of `Boats.esp` whose west edge lies at `west`, its middle at
    /// 512 north.
    fn thing(west: i32) -> PlacedObject {
        PlacedObject {
            id: id("Boats.esp", 0x800),
            plugin: "Boats.esp".to_owned(),
            base: id("Boats.esp", 0x801),
            place: outside(),
            position: [west, 512, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        }
    }

    /// A box `long` east and `wide` north with its top at 208, hung 100 over
    /// nothing (too low a room under it to be a floor).
    fn shape_of(long: i32, wide: i32) -> (Bounds, ModelMesh) {
        let bounds = Bounds {
            min: [0, -wide / 2, 100],
            max: [long, wide / 2, 208],
        };
        let (min, max) = (bounds.min, bounds.max);
        let points = (0..8usize)
            .map(|corner| {
                let pick = |bit: usize, axis: usize| {
                    if corner & bit == 0 {
                        min[axis]
                    } else {
                        max[axis]
                    }
                };
                [pick(1, 0), pick(2, 1), pick(4, 2)]
            })
            .collect();
        let triangles = vec![
            [0, 1, 3],
            [0, 3, 2],
            [4, 5, 7],
            [4, 7, 6],
            [0, 1, 5],
            [0, 5, 4],
            [2, 3, 7],
            [2, 7, 6],
            [0, 2, 6],
            [0, 6, 4],
            [1, 3, 7],
            [1, 7, 5],
        ];
        let model = ModelMesh {
            points: Vec::new(),
            triangles: Vec::new(),
            collision: Some(CollisionMesh { points, triangles }),
        };
        (bounds, model)
    }

    /// The region around the pier's east end laid anew, with the thing of
    /// `size` (east, north) standing at `after` after the patch and at
    /// `before` before it.
    fn laid(after: i32, before: i32, size: (i32, i32)) -> Built {
        let near = NearHidden {
            navmeshes: vec![pier()],
            ground: Vec::new(),
        };
        let (bounds, model) = shape_of(size.0, size.1);
        let (now, then) = (thing(after), thing(before));
        let hidden = |object| Hidden {
            object,
            mesh: Some(&model),
            bounds: Some(&bounds),
            kind: None,
        };
        let world = [hidden(&now)];
        let was = [hidden(&then)];
        let region = Region::around([[768.0, 128.0], [1900.0, 896.0]], 0.0).unwrap();
        relay_given_back(
            &near,
            &outside(),
            &region,
            &world,
            &was,
            &[],
            &[],
            Some(&was),
        )
    }

    /// The new triangles east of `west`, by their numbers in the pier's mesh
    /// as the repair leaves it.
    fn on_the_thing(built: &Built, west: f64) -> Vec<u32> {
        let Some(mesh) = built.repair.navmeshes.first() else {
            return Vec::new();
        };
        mesh.added
            .iter()
            .copied()
            .filter(|number| {
                triangle_of(&mesh.after, *number)
                    .is_some_and(|corners| super::super::centroid(&corners)[0] > west)
            })
            .collect()
    }

    /// The triangles one walks to from triangle 0 of the pier, which stays.
    fn walked(built: &Built) -> BTreeSet<u32> {
        let mut seen = BTreeSet::from([0u32]);
        let Some(mesh) = built.repair.navmeshes.first() else {
            return seen;
        };
        let mut open = vec![0u32];
        while let Some(number) = open.pop() {
            for beyond in mesh.after.edges.get(number as usize).into_iter().flatten() {
                if let Beyond::Triangle(next) = beyond
                    && !mesh.removed.contains(next)
                    && seen.insert(*next)
                {
                    open.push(*next);
                }
            }
        }
        seen
    }

    fn apart(built: &Built) -> usize {
        built
            .repair
            .laid
            .iter()
            .filter(|laid| laid.joined == 0)
            .count()
    }

    #[test]
    fn a_deck_moved_beside_a_pier_gets_paths_and_the_step_onto_it() {
        // Twenty-four units of water between the pier's edge and the deck.
        let built = laid(1048, 6000, (512, 512));
        let deck = on_the_thing(&built, 1064.0);
        assert!(deck.len() >= 2, "paths on the deck: {deck:?}");
        assert!(built.steps_across >= 1, "a step from the pier");
        assert_eq!(apart(&built), 0, "nothing stays apart");
        let reached = walked(&built);
        assert!(
            deck.iter().all(|number| reached.contains(number)),
            "a character walks from the pier onto the deck"
        );
    }

    #[test]
    fn a_deck_out_of_a_step_s_reach_is_laid_and_stays_apart() {
        // Two hundred units of water: nobody steps across.
        let built = laid(1224, 6000, (512, 512));
        let deck = on_the_thing(&built, 1248.0);
        assert!(deck.len() >= 2, "paths on the deck all the same: {deck:?}");
        assert_eq!(built.steps_across, 0);
        assert_eq!(apart(&built), 1, "and they are counted as apart");
        let reached = walked(&built);
        assert!(deck.iter().all(|number| !reached.contains(number)));
    }

    #[test]
    fn a_deck_beyond_a_wide_stretch_of_water_stays_apart() {
        // Ninety-six units of water: the edges of the paths lie within reach
        // of each other, but nobody steps over that much of nothing.
        let built = laid(1120, 6000, (512, 512));
        let deck = on_the_thing(&built, 1136.0);
        assert!(deck.len() >= 2, "paths on the deck: {deck:?}");
        assert_eq!(built.steps_across, 0);
        assert_eq!(apart(&built), 1);
    }

    #[test]
    fn a_small_thing_moved_gets_no_paths_of_its_own() {
        // The top of a crate, a square metre and a half, off the pier.
        let built = laid(1224, 6000, (104, 104));
        assert_eq!(on_the_thing(&built, 1200.0), Vec::<u32>::new());
        assert_eq!(apart(&built), 0);
    }

    #[test]
    fn a_deck_the_patch_did_not_move_is_left_as_it_was() {
        // It stood there before: the game's paths never ran onto it.
        let built = laid(1224, 1224, (512, 512));
        assert_eq!(on_the_thing(&built, 1248.0), Vec::<u32>::new());
        assert_eq!(apart(&built), 0);
    }
}
