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

use mallet_core::facts::navmeshes::{NearHidden, PlacedDestination};
use mallet_core::facts::objects::Place;

use super::generate::{lay_over, triangle_of};
use super::{Built, Work};
use crate::contact::Point;
use crate::navmesh_gen::Tri;
use crate::walkways::{Hidden, Surface};

/// How far beyond the objects that are in conflict the region reaches, in
/// game units (about 3.5 m): room for the paths around them to be laid right.
pub const REGION_MARGIN: f64 = 256.0;

/// How far beyond the region, in game units, paths inside a building are
/// still cut out with it.
const INSIDE_REACH: f64 = 512.0;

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
    let here = |object: &&Hidden<'_>| &object.object.place == place;
    let surfaces: Vec<Surface> = world
        .iter()
        .filter(here)
        .filter_map(Surface::of_collision)
        .collect();
    let mut work = Work::new(near);
    let mut low = region.min;
    let mut high = region.max;
    let mut carved: Vec<[Point; 3]> = Vec::new();
    let mut inside = 0usize;
    let beside = region.widened(INSIDE_REACH);
    for index in work.used_in(place) {
        let Some(shape) = near.navmeshes.get(index) else {
            continue;
        };
        let mut taken = Vec::new();
        for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
            let Some(corners) = triangle_of(shape, number) else {
                continue;
            };
            let middle = super::centroid(&corners);
            // Paths inside a building (a foundation, a wall) are cut out
            // wherever they lie near the region: nobody walks in them.
            let in_solid = beside.holds(middle)
                && surfaces
                    .iter()
                    .any(|surface| surface.encloses_triangle(corners));
            if in_solid {
                inside += 1;
            }
            if region.holds(middle) || in_solid {
                for corner in corners {
                    low = [low[0].min(corner[0]), low[1].min(corner[1])];
                    high = [high[0].max(corner[0]), high[1].max(corner[1])];
                }
                taken.push(number);
                carved.push(corners);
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
        return Built::default();
    }
    work.cut();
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
    let mut built = lay_over(work, near, place, window, solids, &ground, destinations);
    built.inside_buildings = inside;
    built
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
        let (step, count) = (256, 4u32);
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
        };
        let surface = Surface::of(&hidden).unwrap();
        assert!(!surface.encloses([512.0, 640.0, 0.0]), "on its top");
        assert!(surface.encloses([512.0, 640.0, -60.0]), "in it");
        assert!(!surface.encloses([512.0, 700.0, -60.0]), "beside it");
    }
}
