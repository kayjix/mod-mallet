//! The proposal for a place with no safe repair (package 17): the paths of
//! the region laid anew, checked, with the generator's tier, so that the
//! window can offer it before the path tools. Only reads.

use mallet_core::ObjectRef;
use mallet_core::path_build::{PathBuild, PathRelay, RelayProposal};
use mallet_core::paths_between::{PathConflict, PathLocation, PathStack, PathState};

use crate::ScanOptions;

/// How far, in game units, the region reaches beyond the places that say
/// where it lies: those of [`mallet_analysis::navmesh_repair::REGION_MARGIN`]
/// and room for the paths around them.
const AROUND_PLACES: i32 = 512;

/// How far from a move, in game units (about 29 m), the paths conflicts of
/// its cell are taken into the region laid anew: the window's
/// `CONFLICT_REACH` is the same number (a shared test keeps them equal).
pub const CONFLICT_REACH: i32 = 2048;

/// The points (east, north) of the paths conflicts of the cell `location`
/// near `around`: the places lost on its broken meshes and the corners of its
/// stacked triangles, within [`CONFLICT_REACH`] of `around`. A region laid
/// anew around a move takes them in, so that what two mods laid there is
/// joined into one net and not only what lies under the moved objects.
pub fn conflict_points(
    location: &PathLocation,
    conflicts: &[PathConflict],
    stacks: &[PathStack],
    around: [i32; 2],
) -> Vec<[i32; 2]> {
    let near = |x: i32, y: i32| {
        f64::from(x - around[0]).hypot(f64::from(y - around[1])) <= f64::from(CONFLICT_REACH)
    };
    let mut points = Vec::new();
    for conflict in conflicts.iter().filter(|each| &each.location == location) {
        if let PathState::Broken { lost, .. } = &conflict.state {
            for place in lost {
                let [x, y, _] = place.destination.position;
                if near(x, y) {
                    points.push([x, y]);
                }
            }
        }
    }
    for stack in stacks.iter().filter(|each| &each.location == location) {
        for corners in stack.first_triangles.iter().chain(&stack.second_triangles) {
            for [x, y, _] in corners {
                if near(*x, *y) {
                    points.push([*x, *y]);
                }
            }
        }
    }
    points
}

/// The choice that lays the region around `objects` that were moved at
/// `around` anew, with the paths conflicts of the cell near the move
/// ([`conflict_points`]) taken into the region. `None` where nothing says where.
pub fn relay_build_around(
    location: PathLocation,
    around: [i32; 2],
    objects: &[ObjectRef],
    conflicts: &[PathConflict],
    stacks: &[PathStack],
) -> Option<PathBuild> {
    let mut places = vec![around];
    places.extend(conflict_points(&location, conflicts, stacks, around));
    relay_build(location, &places, objects)
}

/// The choice that lays the region around `places` (east, north) and
/// `objects` anew, `None` where nothing says where.
pub fn relay_build(
    location: PathLocation,
    places: &[[i32; 2]],
    objects: &[ObjectRef],
) -> Option<PathBuild> {
    let within = (!places.is_empty()).then(|| {
        let west = places.iter().map(|place| place[0]).min().unwrap_or(0);
        let east = places.iter().map(|place| place[0]).max().unwrap_or(0);
        let south = places.iter().map(|place| place[1]).min().unwrap_or(0);
        let north = places.iter().map(|place| place[1]).max().unwrap_or(0);
        [
            west.saturating_sub(AROUND_PLACES),
            south.saturating_sub(AROUND_PLACES),
            east.saturating_add(AROUND_PLACES),
            north.saturating_add(AROUND_PLACES),
        ]
    });
    if within.is_none() && objects.is_empty() {
        return None;
    }
    Some(PathBuild {
        location,
        plugin: String::new(),
        objects: objects.to_vec(),
        relay: Some(PathRelay {
            within,
            ..PathRelay::default()
        }),
    })
}

/// Lays the region of a place with no safe repair anew in memory and
/// returns the choice that keeps it with its check and tier: what the
/// window offers first. `places` are the doors, markers or triangles that
/// say where the trouble is; `objects` the objects in conflict, if any.
/// `None` where nothing says where. Nothing is written.
pub fn relay_proposal(
    options: &ScanOptions,
    location: PathLocation,
    places: &[[i32; 2]],
    objects: &[ObjectRef],
) -> Option<RelayProposal> {
    let build = relay_build(location, places, objects)?;
    let check = crate::path_build(options, &build);
    Some(RelayProposal::new(build, check))
}

#[cfg(test)]
mod tests {
    use mallet_core::path_build::PathQualityTier;
    use serde::Deserialize;

    use super::*;

    fn outside() -> PathLocation {
        PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 19,
            y: -18,
        }
    }

    #[test]
    fn the_region_is_the_box_around_the_places() {
        let build = relay_build(outside(), &[[100, 200], [300, -50]], &[]).unwrap();
        let relay = build.relay.clone().unwrap();
        assert_eq!(relay.within, Some([-412, -562, 812, 712]));
        assert_eq!(build.key(), "relay|tamriel 19,-18");
    }

    /// The cases the window's `conflictPoints` reads too
    /// (`apps/desktop/test/paths-relay-conflicts.test.ts`).
    #[derive(Deserialize)]
    struct Shared {
        location: PathLocation,
        around: [i32; 2],
        conflicts: Vec<PathConflict>,
        stacks: Vec<PathStack>,
        expected: Vec<[i32; 2]>,
    }

    fn shared() -> Shared {
        serde_json::from_str(include_str!("../tests/data/conflict-points.json")).unwrap()
    }

    #[test]
    fn the_conflicts_of_the_cell_near_a_move_give_their_points() {
        let case = shared();
        let points = conflict_points(&case.location, &case.conflicts, &case.stacks, case.around);
        assert_eq!(points, case.expected);
    }

    #[test]
    fn the_region_around_a_move_takes_the_conflicts_in() {
        let case = shared();
        let plain = relay_build(case.location.clone(), &[case.around], &[]).unwrap();
        let widened = relay_build_around(
            case.location.clone(),
            case.around,
            &[],
            &case.conflicts,
            &case.stacks,
        )
        .unwrap();
        let (plain, widened) = (
            plain.relay.unwrap().within.unwrap(),
            widened.relay.unwrap().within.unwrap(),
        );
        assert_eq!(plain, [-512, -512, 512, 512]);
        assert_eq!(widened, [-512, -512, 2560, 722]);
        // The same box as the window makes of the same points.
        let mut points = vec![case.around];
        points.extend(case.expected.clone());
        assert_eq!(
            relay_build(case.location, &points, &[])
                .unwrap()
                .relay
                .unwrap()
                .within
                .unwrap(),
            widened
        );
    }

    #[test]
    fn nothing_says_where_gives_no_proposal() {
        assert!(relay_build(outside(), &[], &[]).is_none());
    }

    #[test]
    fn a_good_or_okay_result_is_offered_first() {
        let build = relay_build(outside(), &[[0, 0]], &[]).unwrap();
        let mut check =
            crate::path_build::refused(&build, mallet_core::path_build::PathBuildRefusal::NotRead);
        let proposal = RelayProposal::new(build.clone(), check.clone());
        assert!(!proposal.offer_first, "a refused one is not");
        check.refusal = None;
        check.quality = Some(mallet_core::path_build::PathBuildQuality {
            tier: PathQualityTier::Okay,
            coverage: 70,
            clearance: 85,
            reached: 1,
            of: 1,
            lost: 0,
            leans_on_old: 0,
        });
        assert!(RelayProposal::new(build, check).offer_first);
    }
}
