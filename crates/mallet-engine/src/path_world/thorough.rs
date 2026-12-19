//! The thorough style of "Mallet your world": paths are laid anew over the
//! ground the cut leaves bare (dry ground characters can walk on, with no
//! paths that stay on it) and over the ground that a mod's paths lying not far
//! under it still serve, with the clean cut of [`crate::path_relay`]. Only
//! reads.

use std::collections::{BTreeMap, BTreeSet};

use mallet_analysis::paths_buried::bare::bare_ground;
use mallet_core::facts::RecordId;
use mallet_core::path_build::RelayProposal;
use mallet_core::paths_between::PathLocation;

use super::{Judged, Read};
use crate::ScanOptions;

/// What laying the ground a cut leaves bare anew would do: the proposal
/// with its box, checked on the setup as it is, and the box. `None` where
/// the cut leaves no ground bare there.
pub(super) fn relay_for(
    options: &ScanOptions,
    read: &Read,
    judged: &Judged,
) -> Option<(RelayProposal, [i32; 4])> {
    let PathLocation::Exterior { x, y, .. } = &read.location else {
        return None;
    };
    // What the place cuts, and what it leaves alone only because the ground
    // above would be left without paths: with paths laid anew it is not.
    let mut cut: BTreeMap<RecordId, BTreeSet<u32>> = judged.serving.clone();
    for (_, id, taken) in &judged.meshes {
        cut.entry(id.clone())
            .or_default()
            .extend(taken.iter().copied());
    }
    // Only what lies in this cell is laid for it; the cells beside have their own.
    let bare: Vec<[i32; 2]> = bare_ground(&read.near, &cut)
        .into_iter()
        .filter(|point| in_cell(point[0], point[1], *x, *y))
        .map(|point| round(point[0], point[1]))
        .collect();
    if bare.is_empty() {
        return None;
    }
    let build = crate::relay_proposal::relay_build(read.location.clone(), &bare, &[])?;
    let within = build.relay.as_ref().and_then(|relay| relay.within)?;
    let check = crate::path_build(options, &build);
    Some((RelayProposal::new(build, check), within))
}

/// Whether a relay may be kept for the place: it can be made, lays paths,
/// loses no place characters reach, and is rated good or okay.
pub(super) fn worth_laying(proposal: &RelayProposal) -> bool {
    proposal.offer_first && proposal.check.laid > 0 && proposal.check.lost.is_empty()
}

fn in_cell(east: f64, north: f64, x: i32, y: i32) -> bool {
    let cell = |value: f64| {
        #[allow(clippy::cast_possible_truncation)]
        let whole = (value / 4096.0).floor() as i32;
        whole
    };
    cell(east) == x && cell(north) == y
}

fn round(east: f64, north: f64) -> [i32; 2] {
    #[allow(clippy::cast_possible_truncation)]
    [east.round() as i32, north.round() as i32]
}
