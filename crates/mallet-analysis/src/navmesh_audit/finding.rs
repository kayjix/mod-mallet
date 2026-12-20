//! The finding about the damaged paths of one place.

use mallet_core::{Finding, Subject, kinds};

use super::CellAudit;

/// The key of an outside cell: the worldspace's internal name, then the
/// cell's column and row, as `world|x,y`. Never a form id.
#[must_use]
pub fn exterior_key(worldspace: &str, x: i32, y: i32) -> String {
    format!("{worldspace}|{x},{y}")
}

/// The key of an interior cell: `cell:` and its internal name.
#[must_use]
pub fn interior_key(editor_id: &str) -> String {
    format!("cell:{editor_id}")
}

/// The finding for the place `place` (see [`exterior_key`] and
/// [`interior_key`]), if its audit found buried triangles, triangles
/// inside objects or triangles in the air ([`CellAudit::is_damaged`]). It
/// is a note: it never counts against the health of a setup. Islands are
/// named only as how many the official version does not have.
#[must_use]
pub fn damaged_paths(place: &str, audit: &CellAudit) -> Option<Finding> {
    if !audit.is_damaged() {
        return None;
    }
    let number = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
    Some(
        Finding::new(
            &kinds::NAVMESHES_PATHS_DAMAGED,
            Subject::Place {
                place: place.to_owned(),
            },
        )
        .with_arg("place", place)
        .with_arg("buried", number(audit.buried()))
        .with_arg("inside", number(audit.inside()))
        .with_arg("floating", number(audit.floating()))
        .with_arg("islands", number(audit.new_islands())),
    )
}
