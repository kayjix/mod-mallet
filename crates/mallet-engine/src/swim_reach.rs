//! Whether a way leads somewhere only through water (2026-12-18): characters
//! swim, so a way through swimming triangles counts as reaching a place, but
//! it is not the same as walking there, and the window says so. The paths
//! are looked at again with every swimming triangle left out; a place that
//! only the first look reaches is reached by swimming. Only reads.

use std::collections::{BTreeSet, HashMap};

use mallet_analysis::navmesh_repair::{over_swimming, triangle_corners};
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};

/// The corners of every triangle the plugins flag as water in `near`, of
/// every version read (`swimming` by mesh of `near`, as the reader gives
/// it): where characters swim, in either version of a mesh.
pub(crate) fn swimming_corners(
    near: &NearHidden,
    swimming: &[BTreeSet<u32>],
) -> Vec<[[f64; 3]; 3]> {
    near.navmeshes
        .iter()
        .zip(swimming)
        .flat_map(|(shape, water)| {
            water
                .iter()
                .filter_map(|number| triangle_corners(shape, *number))
        })
        .collect()
}

/// The middle of a triangle's corners.
fn middle(corners: &[[f64; 3]; 3]) -> [f64; 3] {
    let total = corners.iter().fold([0.0; 3], |sum, corner| {
        [sum[0] + corner[0], sum[1] + corner[1], sum[2] + corner[2]]
    });
    total.map(|value| value / 3.0)
}

/// `shapes` as dry ground only: every triangle that lies where one of `swum`
/// does (its middle inside, seen from above, and at most a step off its
/// plane) leads nowhere and is left by no way, and holds no door. Numbers
/// stay as they are.
pub(crate) fn dry(shapes: &[NavmeshShape], swum: &[[[f64; 3]; 3]]) -> Vec<NavmeshShape> {
    let wet: HashMap<&RecordId, BTreeSet<u32>> = shapes
        .iter()
        .map(|shape| {
            let water = (0u32..)
                .zip(&shape.triangles)
                .filter(|(number, _)| {
                    triangle_corners(shape, *number)
                        .is_some_and(|corners| over_swimming(swum, middle(&corners)))
                })
                .map(|(number, _)| number)
                .collect();
            (&shape.id, water)
        })
        .collect();
    shapes
        .iter()
        .map(|shape| {
            let own = wet.get(&shape.id);
            let is_wet = |set: Option<&BTreeSet<u32>>, number: u32| {
                set.is_some_and(|set| set.contains(&number))
            };
            let mut dry = shape.clone();
            for (number, edges) in (0u32..).zip(&mut dry.edges) {
                for edge in edges.iter_mut() {
                    let gone = is_wet(own, number)
                        || match edge {
                            Beyond::Nothing => false,
                            Beyond::Triangle(other) => is_wet(own, *other),
                            Beyond::Link { navmesh, triangle } => {
                                is_wet(wet.get(navmesh), *triangle)
                            }
                        };
                    if gone {
                        *edge = Beyond::Nothing;
                    }
                }
            }
            dry.doors.retain(|(number, _)| !is_wet(own, *number));
            dry
        })
        .collect()
}

/// Whether characters reach and use `door` over `after` but not over the
/// same paths without their swimming triangles (`dried`, from [`dry`]), and
/// the game's own paths (`before`) did not reach it either: the way there is
/// swimming, and it is what the repair makes of it. A door the game already
/// reaches only by swimming is not the repair's doing and is not marked.
pub(crate) fn only_by_swimming(
    after: &[NavmeshShape],
    dried: &[NavmeshShape],
    before: &[NavmeshShape],
    destinations: &[PlacedDestination],
    door: &RecordId,
) -> bool {
    let used = |shapes: &[NavmeshShape]| {
        let check = mallet_analysis::reachability::door_check(shapes, destinations, door);
        check.reached && check.through
    };
    used(after) && !used(dried) && !used(before)
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::objects::Place;
    use mallet_core::reach::DestinationKind;

    use super::*;

    fn id(number: u32) -> RecordId {
        RecordId {
            plugin: "a.esp".into(),
            local_id: number,
        }
    }

    /// Three triangles in a row along x, 100 units each, at height `z`:
    /// the first leaves the mesh, the last holds the door `0x10` that leads
    /// to a door `0x20` nobody read.
    fn strip(z: i32) -> NavmeshShape {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for step in 0..3i32 {
            let x = step * 100;
            let first = u32::try_from(vertices.len()).unwrap_or(0);
            vertices.extend([[x, 0, z], [x + 100, 0, z], [x, 100, z]]);
            triangles.push([first, first + 1, first + 2]);
        }
        NavmeshShape {
            id: id(1),
            plugin: "a.esp".into(),
            used: true,
            place: Place::Interior { cell: id(9) },
            place_name: None,
            vertices,
            triangles,
            edges: vec![
                [
                    Beyond::Link {
                        navmesh: id(2),
                        triangle: 0,
                    },
                    Beyond::Triangle(1),
                    Beyond::Nothing,
                ],
                [Beyond::Triangle(0), Beyond::Triangle(2), Beyond::Nothing],
                [Beyond::Triangle(1), Beyond::Nothing, Beyond::Nothing],
            ],
            doors: vec![(2, id(0x10))],
        }
    }

    fn door() -> PlacedDestination {
        PlacedDestination {
            id: id(0x10),
            plugin: "a.esp".into(),
            kind: DestinationKind::Door,
            name: None,
            spoken: false,
            place: Place::Interior { cell: id(9) },
            position: [250, 10, 0],
            // The other side was not read, so the game finds it there.
            leads_to: Some(id(0x20)),
        }
    }

    /// Water lies where the middle triangle does.
    fn water_under_the_middle() -> Vec<[[f64; 3]; 3]> {
        triangle_corners(&strip(0), 1).into_iter().collect()
    }

    /// The paths as the game has them: the middle triangle is not joined to the first.
    fn cut_off() -> NavmeshShape {
        let mut shape = strip(0);
        if let Some(edges) = shape.edges.get_mut(1) {
            *edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        }
        if let Some(edges) = shape.edges.first_mut() {
            edges[1] = Beyond::Nothing;
        }
        shape
    }

    #[test]
    fn a_door_behind_swimming_is_reached_only_by_swimming() {
        let shapes = [strip(0)];
        let dried = dry(&shapes, &water_under_the_middle());
        assert!(only_by_swimming(
            &shapes,
            &dried,
            &[cut_off()],
            &[door()],
            &id(0x10)
        ));
    }

    #[test]
    fn a_door_the_game_already_reaches_only_by_swimming_is_not_marked() {
        let shapes = [strip(0)];
        let dried = dry(&shapes, &water_under_the_middle());
        assert!(!only_by_swimming(
            &shapes,
            &dried,
            &shapes,
            &[door()],
            &id(0x10)
        ));
    }

    #[test]
    fn a_door_on_dry_ground_is_not_marked() {
        let shapes = [strip(0)];
        let dried = dry(&shapes, &[]);
        assert!(!only_by_swimming(
            &shapes,
            &dried,
            &[cut_off()],
            &[door()],
            &id(0x10)
        ));
        // Water lies far below: the triangles are not in it.
        let far: Vec<[[f64; 3]; 3]> = triangle_corners(&strip(-5000), 1).into_iter().collect();
        let dried = dry(&shapes, &far);
        assert!(!only_by_swimming(
            &shapes,
            &dried,
            &[cut_off()],
            &[door()],
            &id(0x10)
        ));
    }

    #[test]
    fn a_door_that_is_not_reached_at_all_is_not_marked() {
        // No way leads to the last triangle at all, wet or dry.
        let mut shape = strip(0);
        for number in [1, 2] {
            if let Some(edges) = shape.edges.get_mut(number) {
                *edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
            }
        }
        let shapes = [shape];
        let dried = dry(&shapes, &water_under_the_middle());
        assert!(!only_by_swimming(
            &shapes,
            &dried,
            &[cut_off()],
            &[door()],
            &id(0x10)
        ));
    }

    #[test]
    fn dry_leaves_the_swimming_triangle_without_ways_and_doors() {
        let wet: Vec<[[f64; 3]; 3]> = triangle_corners(&strip(0), 2).into_iter().collect();
        let dried = dry(&[strip(0)], &wet);
        let Some(shape) = dried.first() else {
            panic!("one mesh");
        };
        assert_eq!(shape.doors.len(), 0);
        assert_eq!(
            shape.edges.get(1).map(|edges| edges[1].clone()),
            Some(Beyond::Nothing)
        );
        assert_eq!(
            shape.edges.first().map(|edges| edges[1].clone()),
            Some(Beyond::Triangle(1))
        );
    }
}
