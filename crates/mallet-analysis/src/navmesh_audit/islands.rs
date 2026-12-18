//! Small islands of paths: pieces of a mesh that no path leads to.
//!
//! A piece of a mesh is an island when its triangles join each other but no
//! edge of it leads to a triangle of a neighbouring mesh, no door is on it,
//! and no door, marker, piece of furniture or other thing characters walk
//! to stands on or near it. Characters cannot step onto an island from
//! anywhere. The game has islands on purpose (a ledge for a creature, the
//! top of a rock only a quest reaches), so an island counts as damage only
//! where the official version of the mesh has none there. In the first
//! milestone they are counted and never touched.

use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};

use crate::contact::Point;
use crate::geometry::{mesh_corners, triangle_middle};

use super::protect::{Anchor, distance_to};

/// A piece of a mesh no path leads to.
#[derive(Debug, Clone, PartialEq)]
pub struct Island {
    /// The mesh, by its place in the list that was audited.
    pub mesh: usize,
    /// Its triangles, by number.
    pub triangles: Vec<u32>,
    /// Whether it is small: at most [`super::Rules::island_most_triangles`]
    /// triangles.
    pub small: bool,
    /// Whether the official version of the cell has an island at the same
    /// place; `None` where the official version is not known.
    pub in_official: Option<bool>,
    /// The middle of its triangles, seen from above, in game units.
    pub middle: [f64; 2],
}

/// The islands of `shape` (its place `mesh` in the list audited): pieces of
/// triangles joined by shared edges that have no link, door or `anchors`
/// within `near` game units.
pub(super) fn islands_of(
    mesh: usize,
    shape: &NavmeshShape,
    anchors: &[Anchor],
    near: f64,
    most_triangles: usize,
) -> Vec<Island> {
    let count = shape.triangles.len();
    let mut parent: Vec<usize> = (0..count).collect();
    let mut attached = vec![false; count];
    for (number, edges) in shape.edges.iter().enumerate().take(count) {
        for edge in edges {
            match edge {
                Beyond::Triangle(other) => {
                    let other = usize::try_from(*other).unwrap_or(usize::MAX);
                    if other < count {
                        join(&mut parent, number, other);
                    }
                }
                Beyond::Link { .. } => {
                    if let Some(flag) = attached.get_mut(number) {
                        *flag = true;
                    }
                }
                Beyond::Nothing => {}
            }
        }
    }
    for (triangle, _) in &shape.doors {
        if let Some(flag) = usize::try_from(*triangle)
            .ok()
            .and_then(|number| attached.get_mut(number))
        {
            *flag = true;
        }
    }
    // The pieces, by their root; a piece is attached if any triangle is.
    let mut pieces: std::collections::BTreeMap<usize, (Vec<u32>, bool)> =
        std::collections::BTreeMap::new();
    for (number, flag) in (0u32..).zip(&attached) {
        let root = find(&mut parent, usize::try_from(number).unwrap_or(0));
        let piece = pieces.entry(root).or_default();
        piece.0.push(number);
        piece.1 |= *flag;
    }
    let mut islands = Vec::new();
    for (triangles, attached) in pieces.into_values() {
        if attached {
            continue;
        }
        let corners: Vec<[Point; 3]> = triangles
            .iter()
            .filter_map(|number| {
                let triangle = shape.triangles.get(usize::try_from(*number).ok()?)?;
                mesh_corners(shape, *triangle)
            })
            .collect();
        // A piece without a single readable triangle says nothing.
        if corners.is_empty() {
            continue;
        }
        let explained = anchors.iter().any(|anchor| {
            let point = anchor.position.map(f64::from);
            corners
                .iter()
                .any(|corners| distance_to(corners, point) <= near)
        });
        if explained {
            continue;
        }
        let middles: Vec<Point> = corners.iter().map(triangle_middle).collect();
        islands.push(Island {
            mesh,
            small: triangles.len() <= most_triangles,
            triangles,
            in_official: None,
            middle: middle_of(&middles),
        });
    }
    islands
}

#[allow(clippy::cast_precision_loss)]
fn middle_of(points: &[Point]) -> [f64; 2] {
    let count = points.len().max(1) as f64;
    [
        points.iter().map(|p| p[0]).sum::<f64>() / count,
        points.iter().map(|p| p[1]).sum::<f64>() / count,
    ]
}

/// The root of `at` in the forest `parent`, flattening the way.
fn find(parent: &mut [usize], mut at: usize) -> usize {
    loop {
        let Some(up) = parent.get(at).copied() else {
            return at;
        };
        if up == at {
            return at;
        }
        let grand = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(at) {
            *slot = grand;
        }
        at = grand;
    }
}

fn join(parent: &mut [usize], first: usize, second: usize) {
    let (a, b) = (find(parent, first), find(parent, second));
    if a != b
        && let Some(slot) = parent.get_mut(a)
    {
        *slot = b;
    }
}
