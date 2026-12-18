//! Whether a way leads somewhere only through water (2026-12-18): characters
//! swim, so a way through swimming triangles counts as reaching a place, but
//! it is not the same as walking there, and the window says so. The paths
//! are looked at again with every swimming triangle left out; a place that
//! only the first look reaches is reached by swimming. Only reads.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mallet_analysis::navmesh_repair::{over_swimming, triangle_corners};
use mallet_analysis::reachability::{Outcome, Reach, Reachability, reachability};
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::reach::ReachChange;

use crate::reach::changes_of;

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

/// The same comparison of `before` and `after` as `real` (from
/// [`reachability`]), on dry ground only (`swum` is where characters swim):
/// the destinations of the longer ways of `real` that no dry way leads to
/// after the change (a way through water), and the
/// cut-off places of the dry look that `real` does not list at all, which
/// characters still reach by swimming. A place the game reaches only by
/// swimming already, before the change, is in neither: that is not the
/// change's doing.
pub(crate) fn swimming_reaches(
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    swum: &[[[f64; 3]; 3]],
    destinations: &[PlacedDestination],
    real: &Reachability,
) -> (HashSet<usize>, Vec<Reach>) {
    if swum.is_empty() {
        return (HashSet::new(), Vec::new());
    }
    let dried = reachability(&dry(before, swum), &dry(after, swum), destinations);
    // Water leaves a place without a dry way, and often without dry ground
    // to stand on: the dry look calls that gone as well as cut off.
    let cut_off = |reach: &&Reach| matches!(reach.outcome, Outcome::CutOff | Outcome::Gone);
    let by_swimming = real
        .reaches
        .iter()
        .filter(|reach| matches!(reach.outcome, Outcome::Longer { .. }))
        .filter(|reach| {
            dried
                .reaches
                .iter()
                .filter(cut_off)
                .any(|dry| dry.destination == reach.destination)
        })
        .map(|reach| reach.destination)
        .collect();
    let listed: HashSet<usize> = real.reaches.iter().map(|reach| reach.destination).collect();
    let only_dry = dried
        .reaches
        .iter()
        .filter(cut_off)
        .filter(|reach| !listed.contains(&reach.destination))
        .map(|reach| Reach {
            outcome: Outcome::CutOff,
            ..reach.clone()
        })
        .collect();
    (by_swimming, only_dry)
}

/// The changes of `found` for the window with the swimming mark set: on
/// the ones [`swimming_reaches`] finds reached through water, and the
/// cut-off places only the dry look lists, added as cut off by swimming.
pub(crate) fn marked_changes(
    before: &[NavmeshShape],
    after: &[NavmeshShape],
    swum: &[[[f64; 3]; 3]],
    destinations: &[PlacedDestination],
    found: &Reachability,
    cell: impl Fn(&PlacedDestination) -> String,
) -> Vec<ReachChange> {
    let (wet, only_dry) = swimming_reaches(before, after, swum, destinations, found);
    let swimming_ids: BTreeSet<&RecordId> = wet
        .iter()
        .filter_map(|index| destinations.get(*index))
        .map(|destination| &destination.id)
        .collect();
    let mut changes = changes_of(found, destinations, &BTreeMap::new(), &cell);
    for change in &mut changes {
        change.swimming = swimming_ids.iter().any(|id| {
            id.plugin == change.destination.object.plugin
                && id.local_id == change.destination.object.local_id
        });
    }
    let extra = Reachability {
        checked: 0,
        reaches: only_dry,
    };
    changes.extend(
        changes_of(&extra, destinations, &BTreeMap::new(), &cell)
            .into_iter()
            .map(|change| ReachChange {
                swimming: true,
                ..change
            }),
    );
    changes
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

    /// Four triangles: `strip`'s three along x, and a fourth, dry one beside
    /// them. Its edges are given by `edges`.
    fn with_bypass(edges: &[[Beyond; 3]; 4]) -> NavmeshShape {
        let mut shape = strip(0);
        let first = u32::try_from(shape.vertices.len()).unwrap_or(0);
        shape
            .vertices
            .extend([[100, 300, 0], [200, 300, 0], [100, 400, 0]]);
        shape.triangles.push([first, first + 1, first + 2]);
        shape.edges = edges.to_vec();
        shape.doors.clear();
        shape
    }

    /// A bed on the last triangle: no door, so no way leads out from it.
    fn bed() -> PlacedDestination {
        PlacedDestination {
            kind: DestinationKind::Furniture,
            leads_to: None,
            ..door()
        }
    }

    const NONE: Beyond = Beyond::Nothing;

    fn leaves() -> Beyond {
        Beyond::Link {
            navmesh: id(2),
            triangle: 0,
        }
    }

    /// Dry ground from the exit to the door's triangle, around the water.
    fn around_the_water() -> NavmeshShape {
        with_bypass(&[
            [leaves(), Beyond::Triangle(3), NONE],
            [NONE, NONE, NONE],
            [Beyond::Triangle(3), NONE, NONE],
            [Beyond::Triangle(0), Beyond::Triangle(2), NONE],
        ])
    }

    /// The way around is taken out: only the way through the water is left.
    fn through_the_water() -> NavmeshShape {
        let mut shape = strip(0);
        shape.doors.clear();
        shape
    }

    fn real_from(before: &NavmeshShape, after: &NavmeshShape) -> Reachability {
        reachability(
            std::slice::from_ref(before),
            std::slice::from_ref(after),
            &[bed()],
        )
    }

    #[test]
    fn a_place_cut_off_on_dry_ground_but_reached_by_swimming_is_marked() {
        let (before, after) = (around_the_water(), through_the_water());
        let swum = water_under_the_middle();
        let real = real_from(&before, &after);
        assert!(
            real.reaches.is_empty(),
            "swimming still reaches it: {real:?}"
        );
        let (longer, only_dry) = swimming_reaches(
            std::slice::from_ref(&before),
            std::slice::from_ref(&after),
            &swum,
            &[bed()],
            &real,
        );
        assert!(longer.is_empty());
        assert_eq!(only_dry.len(), 1);
        assert_eq!(
            only_dry.first().map(|reach| reach.outcome),
            Some(Outcome::CutOff)
        );
    }

    #[test]
    fn a_longer_way_through_the_water_is_marked() {
        let (before, after) = (around_the_water(), through_the_water());
        let swum = water_under_the_middle();
        let real = Reachability {
            checked: 1,
            reaches: vec![Reach {
                destination: 0,
                outcome: Outcome::Longer { from: 0 },
                before: None,
                after: None,
            }],
        };
        let (longer, only_dry) = swimming_reaches(
            std::slice::from_ref(&before),
            std::slice::from_ref(&after),
            &swum,
            &[bed()],
            &real,
        );
        assert!(longer.contains(&0));
        // Listed already, so it is not told twice.
        assert_eq!(only_dry.len(), 0);
    }

    #[test]
    fn without_water_or_without_a_change_nothing_is_marked() {
        let (before, after) = (around_the_water(), through_the_water());
        let real = real_from(&before, &after);
        let none = swimming_reaches(
            std::slice::from_ref(&before),
            std::slice::from_ref(&after),
            &[],
            &[bed()],
            &real,
        );
        assert!(none.0.is_empty() && none.1.is_empty());
        // The game reached it only by swimming before as well: not the change's doing.
        let swum = water_under_the_middle();
        let wet = through_the_water();
        let real = real_from(&wet, &wet);
        let (longer, only_dry) = swimming_reaches(
            std::slice::from_ref(&wet),
            std::slice::from_ref(&wet),
            &swum,
            &[bed()],
            &real,
        );
        assert!(longer.is_empty() && only_dry.is_empty());
    }

    fn named(_: &PlacedDestination) -> String {
        "Tamriel".to_owned()
    }

    #[test]
    fn a_cut_off_place_only_the_dry_look_lists_reaches_the_window_marked() {
        let (before, after) = (around_the_water(), through_the_water());
        let real = real_from(&before, &after);
        let changes = marked_changes(
            std::slice::from_ref(&before),
            std::slice::from_ref(&after),
            &water_under_the_middle(),
            &[bed()],
            &real,
            named,
        );
        assert_eq!(changes.len(), 1, "{changes:?}");
        let change = changes.first().unwrap();
        assert!(change.swimming);
        assert_eq!(change.destination.object.local_id, 0x10);
    }

    #[test]
    fn a_longer_way_through_the_water_is_marked_on_the_listed_change_once() {
        let (before, after) = (around_the_water(), through_the_water());
        let real = Reachability {
            checked: 1,
            reaches: vec![Reach {
                destination: 0,
                outcome: Outcome::Longer { from: 0 },
                before: None,
                after: None,
            }],
        };
        let changes = marked_changes(
            std::slice::from_ref(&before),
            std::slice::from_ref(&after),
            &water_under_the_middle(),
            &[bed()],
            &real,
            named,
        );
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert!(changes.first().unwrap().swimming);
    }

    #[test]
    fn without_water_the_changes_are_not_marked() {
        let (before, after) = (around_the_water(), through_the_water());
        let real = Reachability {
            checked: 1,
            reaches: vec![Reach {
                destination: 0,
                outcome: Outcome::CutOff,
                before: None,
                after: None,
            }],
        };
        let changes = marked_changes(
            std::slice::from_ref(&before),
            std::slice::from_ref(&after),
            &[],
            &[bed()],
            &real,
            named,
        );
        assert_eq!(changes.len(), 1);
        assert!(!changes.first().unwrap().swimming);
    }
}
