//! What the game's own paths already had: damage the official version of a
//! mesh has too is the game's, not a mod's.
//!
//! The game's paths are not clean: in the calibration, about one cell in
//! seventy of the game's own paths has a triangle the audit calls buried or
//! inside an object, mostly at the edge of the world. A mod did not do that
//! and a repair must not be offered for it. Where the official version of a
//! mesh is known and was audited against the official world (the land and the
//! objects of the game's own plugins), a triangle that is flagged in both and
//! has the same corners is inherited.

use std::collections::BTreeSet;

use mallet_core::facts::navmeshes::NavmeshShape;

use super::{CellAudit, MeshAudit};

type Corners = [[i32; 3]; 3];

/// The corners of triangle `number` of `shape`, in a fixed order.
fn corners_of(shape: &NavmeshShape, number: u32) -> Option<Corners> {
    let triangle = shape.triangles.get(usize::try_from(number).ok()?)?;
    let mut corners = [[0i32; 3]; 3];
    for (slot, index) in corners.iter_mut().zip(triangle) {
        *slot = *shape.vertices.get(usize::try_from(*index).ok()?)?;
    }
    corners.sort_unstable();
    Some(corners)
}

impl CellAudit {
    /// This audit without the triangles the official version has flagged
    /// too: `meshes` are the meshes this audit is of, `official` the
    /// official versions of them (meshes are matched by their record) and
    /// `official_audit` the audit of those. Islands and the counts of what
    /// was not judged stay as they are.
    #[must_use]
    pub fn without_inherited(
        &self,
        meshes: &[NavmeshShape],
        official: &[NavmeshShape],
        official_audit: &CellAudit,
    ) -> Self {
        let mut audit = self.clone();
        for mesh in &mut audit.meshes {
            let Some(shape) = meshes.get(mesh.mesh) else {
                continue;
            };
            let Some((slot, known)) = official
                .iter()
                .enumerate()
                .find(|(_, other)| other.id == shape.id)
            else {
                continue;
            };
            let flagged: BTreeSet<Corners> = official_audit
                .meshes
                .iter()
                .filter(|other| other.mesh == slot)
                .flat_map(|other| {
                    other
                        .buried
                        .iter()
                        .chain(&other.inside)
                        .chain(&other.floating)
                })
                .filter_map(|number| corners_of(known, *number))
                .collect();
            let fresh = |number: &u32| {
                corners_of(shape, *number).is_none_or(|corners| !flagged.contains(&corners))
            };
            let kept: Vec<bool> = mesh.buried.iter().map(fresh).collect();
            mesh.buried_depths = mesh
                .buried_depths
                .iter()
                .zip(&kept)
                .filter(|(_, keep)| **keep)
                .map(|(depth, _)| *depth)
                .collect();
            mesh.buried = mesh
                .buried
                .iter()
                .zip(&kept)
                .filter(|(_, keep)| **keep)
                .map(|(number, _)| *number)
                .collect();
            mesh.inside.retain(fresh);
            mesh.floating.retain(fresh);
            // What the game has too is no longer damaged here, so no cut is
            // refused for it either.
            let left: std::collections::HashSet<u32> =
                mesh.buried.iter().chain(&mesh.inside).copied().collect();
            mesh.protected.retain(|(number, _)| left.contains(number));
        }
        audit
    }
}

impl MeshAudit {
    /// Whether anything is flagged here: a buried triangle, one inside an
    /// object or one in the air. The one definition of "damaged";
    /// [`CellAudit::is_damaged`] asks it of every mesh.
    #[must_use]
    pub fn is_damaged(&self) -> bool {
        !self.buried.is_empty() || !self.inside.is_empty() || !self.floating.is_empty()
    }
}
