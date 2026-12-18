//! What a cut tears away from the old paths, measured fast (package 17).
//!
//! The overlap rule compares several versions of the same repair, and each
//! comparison asks how many triangles of the old paths that stay lie outside
//! the main part of the new paths that their old part has most of
//! (`pockets::torn_away` says it in one function and is the reference of the
//! tests). The old paths do not change between two versions, so this keeps
//! their parts once and counts the new parts on dense arrays.

use crate::stable::HashMap;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};

use super::Built;

/// A union of numbered nodes.
struct Union {
    parent: Vec<u32>,
}

impl Union {
    fn new(count: usize) -> Self {
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        Self {
            parent: (0..count).collect(),
        }
    }

    fn find(&mut self, node: u32) -> u32 {
        let mut at = node;
        while let Some(up) = self.parent.get(usize::try_from(at).unwrap_or(usize::MAX)) {
            if *up == at {
                break;
            }
            at = *up;
        }
        // Compress the path.
        let mut walk = node;
        while walk != at {
            let slot = usize::try_from(walk).unwrap_or(usize::MAX);
            let next = self.parent.get(slot).copied().unwrap_or(at);
            if let Some(parent) = self.parent.get_mut(slot) {
                *parent = at;
            }
            walk = next;
        }
        at
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b
            && let Some(slot) = self
                .parent
                .get_mut(usize::try_from(a).unwrap_or(usize::MAX))
        {
            *slot = b;
        }
    }
}

/// The meshes of one net, numbered from 0 with their triangles one after the
/// other.
struct Dense<'a> {
    /// Each mesh by its place in the list (`None`: not part of this net).
    shapes: Vec<Option<&'a NavmeshShape>>,
    /// The number of the first triangle of each mesh.
    starts: Vec<usize>,
    /// How many triangles in all.
    total: usize,
    /// Each mesh by identity: the first of equals.
    ids: HashMap<&'a RecordId, usize>,
}

impl<'a> Dense<'a> {
    fn new(shapes: Vec<Option<&'a NavmeshShape>>) -> Self {
        let mut starts = Vec::with_capacity(shapes.len());
        let mut total = 0;
        let mut ids = HashMap::default();
        for (index, shape) in shapes.iter().enumerate() {
            starts.push(total);
            if let Some(shape) = shape {
                total += shape.triangles.len();
                ids.entry(&shape.id).or_insert(index);
            }
        }
        Self {
            shapes,
            starts,
            total,
            ids,
        }
    }

    /// The number of a triangle, `None` where the mesh is not part of the
    /// net or lacks the triangle.
    fn number(&self, mesh: usize, triangle: u32) -> Option<usize> {
        let shape = self.shapes.get(mesh).copied().flatten()?;
        let triangle = usize::try_from(triangle).ok()?;
        (triangle < shape.triangles.len())
            .then(|| self.starts.get(mesh).map(|start| start + triangle))
            .flatten()
    }

    /// Where the edge `beyond` of a triangle in `mesh` leads.
    fn lead(&self, mesh: usize, beyond: &Beyond) -> Option<usize> {
        match beyond {
            Beyond::Nothing => None,
            Beyond::Triangle(number) => self.number(mesh, *number),
            Beyond::Link { navmesh, triangle } => {
                let index = *self.ids.get(navmesh)?;
                self.number(index, *triangle)
            }
        }
    }

    /// The parts that hang together, leaving out the triangles `cut` says.
    fn parts(&self, cut: &[bool]) -> Union {
        let mut union = Union::new(self.total);
        for (mesh, shape) in self.shapes.iter().enumerate() {
            let Some(shape) = shape else { continue };
            let Some(start) = self.starts.get(mesh).copied() else {
                continue;
            };
            for (number, edges) in shape.edges.iter().enumerate().take(shape.triangles.len()) {
                let node = start + number;
                if cut.get(node).copied().unwrap_or(false) {
                    continue;
                }
                for beyond in edges {
                    if let Some(next) = self.lead(mesh, beyond)
                        && !cut.get(next).copied().unwrap_or(false)
                    {
                        union.join(
                            u32::try_from(node).unwrap_or(u32::MAX),
                            u32::try_from(next).unwrap_or(u32::MAX),
                        );
                    }
                }
            }
        }
        union
    }
}

/// The parts of the old paths, kept for comparing versions of one repair.
pub(super) struct TornBase {
    /// The number of the first triangle of each mesh of the old paths.
    starts: Vec<usize>,
    /// For each old triangle, the part of the old paths it lies in.
    part: Vec<u32>,
    /// How many triangles each mesh of the old paths has.
    lengths: Vec<usize>,
}

impl TornBase {
    /// The parts of the paths of `near` the game uses.
    pub(super) fn new(near: &NearHidden) -> Self {
        let shapes: Vec<Option<&NavmeshShape>> = near
            .navmeshes
            .iter()
            .map(|shape| shape.used.then_some(shape))
            .collect();
        let old = Dense::new(shapes);
        let mut parts = old.parts(&vec![false; old.total]);
        let part = (0..old.total)
            .map(|node| parts.find(u32::try_from(node).unwrap_or(u32::MAX)))
            .collect();
        let lengths = old
            .shapes
            .iter()
            .map(|shape| shape.map_or(0, |shape| shape.triangles.len()))
            .collect();
        Self {
            starts: old.starts,
            part,
            lengths,
        }
    }

    /// How many triangles of the old paths that stay lie outside the main
    /// part of the new paths that their old part has most of, in the paths
    /// `built` makes.
    pub(super) fn torn_away(&self, near: &NearHidden, built: &Built) -> usize {
        let total = near.navmeshes.len() + built.created.len();
        let mut shapes: Vec<Option<&NavmeshShape>> = near
            .navmeshes
            .iter()
            .map(|shape| shape.used.then_some(shape))
            .collect();
        shapes.resize(total, None);
        for mesh in &built.repair.navmeshes {
            if let Some(slot) = shapes.get_mut(mesh.navmesh) {
                *slot = Some(&mesh.after);
            }
        }
        for (offset, mesh) in built.created.iter().enumerate() {
            if let Some(slot) = shapes.get_mut(near.navmeshes.len() + offset) {
                *slot = Some(&mesh.shape);
            }
        }
        let new = Dense::new(shapes);
        let mut cut = vec![false; new.total];
        for mesh in &built.repair.navmeshes {
            for number in &mesh.removed {
                if let Some(node) = new.number(mesh.navmesh, *number)
                    && let Some(slot) = cut.get_mut(node)
                {
                    *slot = true;
                }
            }
        }
        let mut union = new.parts(&cut);
        // Of each part of the old paths, in which part of the new ones each
        // triangle that stays lies.
        let mut stayed: Vec<(u32, u32)> = Vec::new();
        for (mesh, length) in self.lengths.iter().enumerate() {
            let Some(old_start) = self.starts.get(mesh).copied() else {
                continue;
            };
            for number in 0..*length {
                let Some(node) = new.number(mesh, u32::try_from(number).unwrap_or(u32::MAX)) else {
                    continue;
                };
                if cut.get(node).copied().unwrap_or(false) {
                    continue;
                }
                let Some(old) = self.part.get(old_start + number).copied() else {
                    continue;
                };
                stayed.push((old, union.find(u32::try_from(node).unwrap_or(u32::MAX))));
            }
        }
        stayed.sort_unstable();
        let mut torn = 0;
        let mut at = 0;
        while let Some((old, _)) = stayed.get(at).copied() {
            let end = stayed.get(at..).map_or(at + 1, |rest| {
                at + rest.partition_point(|each| each.0 == old)
            });
            let group = stayed.get(at..end).unwrap_or_default();
            let (mut most, mut run, mut last) = (0, 0, None);
            for (_, part) in group {
                if last == Some(*part) {
                    run += 1;
                } else {
                    last = Some(*part);
                    run = 1;
                }
                most = most.max(run);
            }
            torn += group.len().saturating_sub(most);
            at = end.max(at + 1);
        }
        torn
    }
}
