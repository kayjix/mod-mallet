//! Whole dead parts: buried triangles that join across a cell border are
//! cut together ("Mallet your world").
//!
//! [`super::buried`] judges one mesh. A triangle that leads on to another
//! mesh is protected there, because cutting it would change the other mesh.
//! A stretch of paths lying deep under the ground or the water that crosses
//! the border of a cell is so cut in pieces, and what lies along the border
//! stays behind. This module looks at all the meshes of a stretch of the
//! world at once: a buried triangle whose links all lead to buried
//! triangles that are cut too is no longer protected by them. A link into
//! paths that stay (a triangle that is protected for another reason, lies
//! on a floor or is not buried, or a mesh that was not read) still protects
//! it, and then the protected triangle's neighbours across the link are kept
//! too, link by link, until only a part that nothing live leads into or out
//! of is left: a dead part.

use std::collections::{BTreeMap, BTreeSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape};

use super::Buried;

/// One mesh the game uses, with what [`super::buried`] found in it.
#[derive(Debug, Clone, Copy)]
pub struct PartMesh<'a> {
    /// The mesh.
    pub shape: &'a NavmeshShape,
    /// What was found in it.
    pub buried: &'a Buried,
}

/// A dead part: triangles joined by edges and links that nothing alive
/// leads into or out of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    /// The triangles by mesh.
    pub triangles: BTreeMap<RecordId, BTreeSet<u32>>,
}

impl Part {
    /// How many triangles the part has.
    #[must_use]
    pub fn size(&self) -> usize {
        self.triangles.values().map(BTreeSet::len).sum()
    }
}

/// What the dead parts of a stretch of the world are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parts {
    /// Every triangle to cut, by mesh: the candidates of [`Buried`] and the
    /// ones freed.
    pub cut: BTreeMap<RecordId, BTreeSet<u32>>,
    /// Of those, the ones only a link had kept, by mesh: what a mesh judged
    /// alone leaves behind.
    pub freed: BTreeMap<RecordId, BTreeSet<u32>>,
    /// The dead parts, biggest first; a part that holds a freed triangle
    /// crosses a border.
    pub parts: Vec<Part>,
}

type Node = (usize, u32);

/// The links of every mesh: where each triangle leads on to, and who leads
/// onto it.
struct Links {
    forward: BTreeMap<Node, Vec<Option<Node>>>,
    backward: BTreeMap<Node, Vec<Node>>,
}

impl Links {
    fn of(meshes: &[PartMesh<'_>]) -> Self {
        let by_id: BTreeMap<&RecordId, usize> = meshes
            .iter()
            .enumerate()
            .map(|(at, mesh)| (&mesh.shape.id, at))
            .collect();
        let mut forward: BTreeMap<Node, Vec<Option<Node>>> = BTreeMap::new();
        let mut backward: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
        for (at, mesh) in meshes.iter().enumerate() {
            for (number, edges) in (0u32..).zip(&mesh.shape.edges) {
                for beyond in edges {
                    let Beyond::Link { navmesh, triangle } = beyond else {
                        continue;
                    };
                    let here = (at, number);
                    // A mesh that is not among those read is unknown, and
                    // an unknown neighbour keeps the triangle.
                    let there = by_id.get(navmesh).map(|other| (*other, *triangle));
                    forward.entry(here).or_default().push(there);
                    if let Some(there) = there {
                        backward.entry(there).or_default().push(here);
                    }
                }
            }
        }
        Self { forward, backward }
    }

    /// The triangles `node` is joined to across a border, or `None` where
    /// one of them lies in a mesh that was not read.
    fn neighbours(&self, node: Node) -> Option<Vec<Node>> {
        let mut found = Vec::new();
        for next in self.forward.get(&node).into_iter().flatten() {
            found.push((*next)?);
        }
        found.extend(self.backward.get(&node).into_iter().flatten().copied());
        Some(found)
    }
}

/// Finds the dead parts of `meshes`, the meshes the game uses of one stretch
/// of the world with what [`super::buried`] found in each. A cut triangle's
/// links must all lead to triangles that are cut too.
#[must_use]
pub fn dead_parts(meshes: &[PartMesh<'_>]) -> Parts {
    let links = Links::of(meshes);
    // The triangles that may go: the candidates, and the ones a link alone
    // holds back.
    let mut cut: BTreeSet<Node> = BTreeSet::new();
    let mut pending: BTreeSet<Node> = BTreeSet::new();
    for (at, mesh) in meshes.iter().enumerate() {
        for number in &mesh.buried.candidates {
            cut.insert((at, *number));
        }
        for number in &mesh.buried.pending {
            cut.insert((at, *number));
            pending.insert((at, *number));
        }
    }
    // Take out what leads into paths that stay, and what that leads on to.
    let mut work: Vec<Node> = cut.iter().copied().collect();
    while let Some(node) = work.pop() {
        if !cut.contains(&node) {
            continue;
        }
        let stays = match links.neighbours(node) {
            None => true,
            Some(next) => next.iter().any(|other| !cut.contains(other)),
        };
        if !stays {
            continue;
        }
        cut.remove(&node);
        pending.remove(&node);
        // Whoever leads onto it, or is led onto by it, must be looked at
        // again.
        work.extend(
            links
                .forward
                .get(&node)
                .into_iter()
                .flatten()
                .flatten()
                .chain(links.backward.get(&node).into_iter().flatten())
                .filter(|other| cut.contains(other))
                .copied(),
        );
    }
    let mut parts = join(meshes, &links, &cut);
    parts.sort_by(|a, b| b.size().cmp(&a.size()).then_with(|| a.cmp_key(b)));
    let by_mesh = |set: &BTreeSet<Node>| {
        let mut out: BTreeMap<RecordId, BTreeSet<u32>> = BTreeMap::new();
        for (at, number) in set {
            if let Some(mesh) = meshes.get(*at) {
                out.entry(mesh.shape.id.clone())
                    .or_default()
                    .insert(*number);
            }
        }
        out
    };
    Parts {
        cut: by_mesh(&cut),
        freed: by_mesh(&pending),
        parts,
    }
}

impl Part {
    /// A key to order equal-sized parts by.
    fn cmp_key(&self, other: &Self) -> std::cmp::Ordering {
        let first = |part: &Self| {
            part.triangles
                .iter()
                .next()
                .and_then(|(id, numbers)| Some((id.clone(), *numbers.iter().next()?)))
        };
        first(self).cmp(&first(other))
    }
}

/// The nodes of `cut` in groups that lead onto each other along an edge or a
/// link.
fn join(meshes: &[PartMesh<'_>], links: &Links, cut: &BTreeSet<Node>) -> Vec<Part> {
    let mut seen: BTreeSet<Node> = BTreeSet::new();
    let mut out = Vec::new();
    for start in cut {
        if !seen.insert(*start) {
            continue;
        }
        let mut group = vec![*start];
        let mut at = 0;
        while let Some(&node) = group.get(at) {
            at += 1;
            let (mesh, number) = node;
            let inside = meshes
                .get(mesh)
                .and_then(|mesh| mesh.shape.edges.get(usize::try_from(number).ok()?))
                .into_iter()
                .flatten()
                .filter_map(|beyond| match beyond {
                    Beyond::Triangle(other) => Some((mesh, *other)),
                    _ => None,
                });
            let across = links
                .forward
                .get(&node)
                .into_iter()
                .flatten()
                .flatten()
                .chain(links.backward.get(&node).into_iter().flatten())
                .copied();
            for next in inside.chain(across) {
                if cut.contains(&next) && seen.insert(next) {
                    group.push(next);
                }
            }
        }
        let mut part = Part::default();
        for (mesh, number) in group {
            if let Some(mesh) = meshes.get(mesh) {
                part.triangles
                    .entry(mesh.shape.id.clone())
                    .or_default()
                    .insert(number);
            }
        }
        out.push(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::objects::Place;

    use super::*;

    fn id(number: u32) -> RecordId {
        RecordId::new("skyrim.esm", number)
    }

    /// A mesh of `count` triangles in a row, each leading onto the next, the
    /// last one linked to `link` (a mesh and triangle) where given, and the
    /// first one linked to `back`.
    fn row(
        number: u32,
        count: u32,
        back: Option<(u32, u32)>,
        link: Option<(u32, u32)>,
    ) -> NavmeshShape {
        let mut shape = NavmeshShape {
            id: id(number),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: id(0x3C),
            },
            place_name: None,
            vertices: vec![[0, 0, 0]; 3],
            triangles: vec![[0, 1, 2]; usize::try_from(count).unwrap_or_default()],
            edges: Vec::new(),
            doors: Vec::new(),
        };
        for at in 0..count {
            let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
            if at > 0 {
                edges[0] = Beyond::Triangle(at - 1);
            } else if let Some((mesh, triangle)) = back {
                edges[0] = Beyond::Link {
                    navmesh: id(mesh),
                    triangle,
                };
            }
            if at + 1 < count {
                edges[1] = Beyond::Triangle(at + 1);
            } else if let Some((mesh, triangle)) = link {
                edges[1] = Beyond::Link {
                    navmesh: id(mesh),
                    triangle,
                };
            }
            shape.edges.push(edges);
        }
        shape
    }

    fn found(candidates: &[u32], pending: &[u32]) -> Buried {
        Buried {
            candidates: candidates.to_vec(),
            pending: pending.to_vec(),
            ..Buried::default()
        }
    }

    #[test]
    fn a_dead_part_across_a_border_is_cut_whole() {
        // Mesh 1 (triangles 0..3) and mesh 2 (0..3) join at 1:2 and 2:0; all
        // of them are buried, the two at the border only held by the link.
        let first = row(1, 3, None, Some((2, 0)));
        let second = row(2, 3, Some((1, 2)), None);
        let (a, b) = (found(&[0, 1], &[2]), found(&[1, 2], &[0]));
        let parts = dead_parts(&[
            PartMesh {
                shape: &first,
                buried: &a,
            },
            PartMesh {
                shape: &second,
                buried: &b,
            },
        ]);
        assert_eq!(parts.cut.get(&id(1)).map(BTreeSet::len), Some(3));
        assert_eq!(parts.cut.get(&id(2)).map(BTreeSet::len), Some(3));
        assert_eq!(parts.freed.get(&id(1)), Some(&BTreeSet::from([2])));
        assert_eq!(parts.freed.get(&id(2)), Some(&BTreeSet::from([0])));
        assert_eq!(parts.parts.len(), 1);
        assert_eq!(parts.parts.first().map(Part::size), Some(6));
    }

    #[test]
    fn a_link_into_paths_that_stay_keeps_the_triangle_and_what_leads_to_it() {
        // Mesh 2 is not buried at all: the link keeps mesh 1's triangle 2.
        let first = row(1, 3, None, Some((2, 0)));
        let second = row(2, 3, Some((1, 2)), None);
        let (a, b) = (found(&[0, 1], &[2]), found(&[], &[]));
        let parts = dead_parts(&[
            PartMesh {
                shape: &first,
                buried: &a,
            },
            PartMesh {
                shape: &second,
                buried: &b,
            },
        ]);
        // Mesh 1's candidates are still cut, as when judged alone.
        assert_eq!(
            parts.cut.get(&id(1)),
            Some(&BTreeSet::from([0, 1])),
            "{parts:?}"
        );
        assert!(parts.freed.is_empty());
    }

    #[test]
    fn a_link_to_a_mesh_that_was_not_read_keeps_the_triangle() {
        let first = row(1, 3, None, Some((9, 0)));
        let a = found(&[0, 1], &[2]);
        let parts = dead_parts(&[PartMesh {
            shape: &first,
            buried: &a,
        }]);
        assert_eq!(parts.cut.get(&id(1)), Some(&BTreeSet::from([0, 1])));
        assert!(parts.freed.is_empty());
    }

    #[test]
    fn a_chain_of_links_is_kept_back_to_its_start_by_one_live_end() {
        // 1 -> 2 -> 3, 3 is protected for another reason (not pending, not a
        // candidate): the triangles that lead to it stay too.
        let first = row(1, 1, None, Some((2, 0)));
        let second = row(2, 1, Some((1, 0)), Some((3, 0)));
        let third = row(3, 1, Some((2, 0)), None);
        let (a, b, c) = (found(&[], &[0]), found(&[], &[0]), found(&[], &[]));
        let parts = dead_parts(&[
            PartMesh {
                shape: &first,
                buried: &a,
            },
            PartMesh {
                shape: &second,
                buried: &b,
            },
            PartMesh {
                shape: &third,
                buried: &c,
            },
        ]);
        assert!(parts.cut.is_empty(), "{parts:?}");
    }

    #[test]
    fn a_one_sided_link_counts_from_both_sides() {
        // Mesh 1's last triangle leads onto mesh 2's first; mesh 2 does not
        // lead back. Mesh 2's triangle is not buried: mesh 1's stays.
        let first = row(1, 2, None, Some((2, 0)));
        let second = row(2, 2, None, None);
        let (a, b) = (found(&[0], &[1]), found(&[], &[]));
        let parts = dead_parts(&[
            PartMesh {
                shape: &first,
                buried: &a,
            },
            PartMesh {
                shape: &second,
                buried: &b,
            },
        ]);
        assert_eq!(parts.cut.get(&id(1)), Some(&BTreeSet::from([0])));
        // And the other way round: a live triangle that leads onto a
        // buried one keeps it.
        let third = row(3, 2, None, None);
        let fourth = row(4, 2, None, Some((3, 1)));
        let (c, d) = (found(&[0], &[1]), found(&[], &[]));
        let parts = dead_parts(&[
            PartMesh {
                shape: &third,
                buried: &c,
            },
            PartMesh {
                shape: &fourth,
                buried: &d,
            },
        ]);
        assert_eq!(parts.cut.get(&id(3)), Some(&BTreeSet::from([0])));
    }
}
