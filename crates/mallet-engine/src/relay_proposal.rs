//! The proposal for a place with no safe repair (package 17): the paths of
//! the region laid anew, checked, with the generator's tier, so that the
//! window can offer it before the path tools. Only reads.

use mallet_core::ObjectRef;
use mallet_core::path_build::{PathBuild, PathRelay, RelayProposal};
use mallet_core::paths_between::PathLocation;

use crate::ScanOptions;

/// How far, in game units, the region reaches beyond the places that say
/// where it lies: those of [`mallet_analysis::navmesh_repair::REGION_MARGIN`]
/// and room for the paths around them.
const AROUND_PLACES: i32 = 512;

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
        });
        assert!(RelayProposal::new(build, check).offer_first);
    }
}
