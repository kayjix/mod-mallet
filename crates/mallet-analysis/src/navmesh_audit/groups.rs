//! Which buried triangles are worth calling damage: a stretch of path lying
//! in the ground, not a seam of the land.
//!
//! The calibration against the game's own paths found a shape that no mod
//! made and that the depth of one triangle alone cannot tell from damage:
//! **flecks**, one to three triangles in the ground at the border of a
//! stretch that stands on it. The game draws the land in triangles and the
//! audit blends four points of it; a seam of the two buries a corner now and
//! then. Cutting a triangle or two out of a road is a worse hole than the
//! fleck is a harm. A stretch of path that is really buried is a piece of
//! more than [`super::Rules::fleck_most_triangles`] triangles (triangles that
//! join by shared edges).
//!
//! Flecks are counted ([`super::MeshAudit::flecks`]) and never flagged. In
//! doubt, a path is left as it is.
//!
//! What this does **not** do is hide paths that lie far under the land, or a
//! mesh that is buried almost whole: the game has such meshes at the edge of
//! the world, but a mod that raises a mountain over a village buries meshes
//! the same way (Tamriel 44,-14 on the reference setup: 94 % and 90 % of two
//! meshes, 780 to 2,500 units deep). Nothing in the cell tells them apart;
//! what the game itself has is told by comparing with the game alone
//! ([`super::CellAudit::without_inherited`]), not by a depth.

use std::collections::BTreeSet;

use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};

use super::{MeshAudit, Rules};

/// Takes the flecks out of the buried triangles of `mesh` (of `shape`).
pub(super) fn settle(shape: &NavmeshShape, mesh: &mut MeshAudit, rules: &Rules) {
    if mesh.buried.is_empty() {
        return;
    }
    let buried: BTreeSet<u32> = mesh.buried.iter().copied().collect();
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut flecks: BTreeSet<u32> = BTreeSet::new();
    for &start in &buried {
        if !seen.insert(start) {
            continue;
        }
        // The stretch this triangle belongs to, by shared edges.
        let mut stretch = vec![start];
        let mut next = 0;
        while let Some(&number) = stretch.get(next) {
            next += 1;
            let Some(edges) = usize::try_from(number)
                .ok()
                .and_then(|index| shape.edges.get(index))
            else {
                continue;
            };
            for edge in edges {
                if let Beyond::Triangle(other) = edge
                    && buried.contains(other)
                    && seen.insert(*other)
                {
                    stretch.push(*other);
                }
            }
        }
        if stretch.len() <= rules.fleck_most_triangles {
            flecks.extend(stretch);
        }
    }
    mesh.flecks = u32::try_from(flecks.len()).unwrap_or(u32::MAX);
    let keep: Vec<bool> = mesh
        .buried
        .iter()
        .map(|number| !flecks.contains(number))
        .collect();
    let mut for_numbers = keep.iter();
    mesh.buried
        .retain(|_| for_numbers.next().copied().unwrap_or(true));
    let mut for_depths = keep.iter();
    mesh.buried_depths
        .retain(|_| for_depths.next().copied().unwrap_or(true));
}
