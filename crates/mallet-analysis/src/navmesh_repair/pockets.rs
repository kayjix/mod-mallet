//! Parts of the paths that the relay cut off (package 17).
//!
//! The paths of a region are cut out and laid anew, joined to the open edges
//! of what stays. Where the generator finds no floor that joins an open edge
//! (a landing eroded away beside a wall, a passage narrower than two wall
//! margins), the triangles that stay behind the cut hang together with each
//! other but no longer with the rest: a pocket, with its doors, chairs and
//! beds. Where the old paths led from the pocket to the rest through triangles
//! that were cut, and nothing the patch adds stands in their way, those are
//! given back: the way the game had is better than none.

use std::collections::{BTreeSet, VecDeque};

use crate::stable::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden};

use super::Built;

/// A triangle of a mesh, by the mesh's place in the list and its number.
type Node = (usize, u32);

/// Union of the nodes that hang together.
#[derive(Default)]
struct Parts {
    parent: HashMap<Node, Node>,
}

impl Parts {
    fn find(&mut self, node: Node) -> Node {
        let mut root = node;
        while let Some(up) = self.parent.get(&root).copied() {
            if up == root {
                break;
            }
            root = up;
        }
        // Compress the path.
        let mut at = node;
        while at != root {
            let next = self.parent.get(&at).copied().unwrap_or(root);
            self.parent.insert(at, root);
            at = next;
        }
        root
    }

    fn add(&mut self, node: Node) {
        self.parent.entry(node).or_insert(node);
    }

    fn join(&mut self, a: Node, b: Node) {
        self.add(a);
        self.add(b);
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.parent.insert(a, b);
        }
    }
}

/// The meshes of one net in a list, with where each triangle leads.
struct Net<'a> {
    shapes: Vec<Option<&'a NavmeshShape>>,
    removed: Vec<BTreeSet<u32>>,
    ids: HashMap<&'a RecordId, usize>,
    /// The triangles that lead onto each triangle.
    reverse: HashMap<Node, Vec<Node>>,
}

impl<'a> Net<'a> {
    fn new(shapes: Vec<Option<&'a NavmeshShape>>, removed: Vec<BTreeSet<u32>>) -> Self {
        let mut ids = HashMap::default();
        for (index, shape) in shapes.iter().enumerate() {
            if let Some(shape) = shape {
                ids.entry(&shape.id).or_insert(index);
            }
        }
        let mut net = Self {
            shapes,
            removed,
            ids,
            reverse: HashMap::default(),
        };
        let mut reverse: HashMap<Node, Vec<Node>> = HashMap::default();
        for (index, shape) in net.shapes.iter().enumerate() {
            let Some(shape) = shape else { continue };
            for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
                for next in net.beyond((index, number)) {
                    reverse.entry(next).or_default().push((index, number));
                }
            }
        }
        net.reverse = reverse;
        net
    }

    fn is_cut(&self, node: Node) -> bool {
        self.removed
            .get(node.0)
            .is_some_and(|cut| cut.contains(&node.1))
    }

    /// The triangles `node` leads to.
    fn beyond(&self, node: Node) -> Vec<Node> {
        let Some(shape) = self.shapes.get(node.0).copied().flatten() else {
            return Vec::new();
        };
        let Some(edges) = usize::try_from(node.1)
            .ok()
            .and_then(|number| shape.edges.get(number))
        else {
            return Vec::new();
        };
        edges
            .iter()
            .filter_map(|edge| match edge {
                Beyond::Nothing => None,
                Beyond::Triangle(number) => Some((node.0, *number)),
                Beyond::Link { navmesh, triangle } => {
                    self.ids.get(navmesh).map(|index| (*index, *triangle))
                }
            })
            .collect()
    }

    /// Every triangle that is not cut, grouped by what hangs together; edges
    /// are followed in both directions.
    fn parts(&self) -> Parts {
        let mut parts = Parts::default();
        for (index, shape) in self.shapes.iter().enumerate() {
            let Some(shape) = shape else { continue };
            for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
                let node = (index, number);
                if self.is_cut(node) {
                    continue;
                }
                parts.add(node);
                for next in self.beyond(node) {
                    if !self.is_cut(next) && self.shapes.get(next.0).is_some_and(Option::is_some) {
                        parts.join(node, next);
                    }
                }
            }
        }
        parts
    }
}

/// The paths before and after the cut, as nets and their parts, and the old
/// triangles that stay by the part of the old paths they lay in.
struct Split<'a> {
    old: Net<'a>,
    new_parts: Parts,
    by_old: HashMap<Node, Vec<Node>>,
}

fn split<'a>(near: &'a NearHidden, built: &'a Built) -> Split<'a> {
    let total = near.navmeshes.len() + built.created.len();
    let mut before: Vec<Option<&NavmeshShape>> = near
        .navmeshes
        .iter()
        .map(|shape| shape.used.then_some(shape))
        .collect();
    before.resize(total, None);
    let mut after = before.clone();
    let mut removed_after: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); total];
    for mesh in &built.repair.navmeshes {
        if let Some(slot) = after.get_mut(mesh.navmesh) {
            *slot = Some(&mesh.after);
        }
        if let Some(slot) = removed_after.get_mut(mesh.navmesh) {
            slot.clone_from(&mesh.removed);
        }
    }
    for (offset, mesh) in built.created.iter().enumerate() {
        if let Some(slot) = after.get_mut(near.navmeshes.len() + offset) {
            *slot = Some(&mesh.shape);
        }
    }
    // What stays of the old triangles: those not cut. New triangles lie
    // behind the old ones in a mesh.
    let old_count: Vec<u32> = (0..total)
        .map(|index| {
            near.navmeshes.get(index).map_or(0, |shape| {
                u32::try_from(shape.triangles.len()).unwrap_or(u32::MAX)
            })
        })
        .collect();
    let (old, new) = (
        Net::new(before, vec![BTreeSet::new(); total]),
        Net::new(after, removed_after),
    );
    let (mut old_parts, new_parts) = (old.parts(), new.parts());
    let mut by_old: HashMap<Node, Vec<Node>> = HashMap::default();
    // In the order of the triangles, not of the map: the way back is the
    // first shortest one, and which one that is depends on this order.
    let mut nodes: Vec<Node> = old_parts.parent.keys().copied().collect();
    nodes.sort_unstable();

    for node in nodes {
        let stays = old_count.get(node.0).is_some_and(|count| node.1 < *count)
            && !new.is_cut(node)
            && new.shapes.get(node.0).is_some_and(Option::is_some);
        if stays {
            let root = old_parts.find(node);
            by_old.entry(root).or_default().push(node);
        }
    }
    Split {
        old,
        new_parts,
        by_old,
    }
}

/// How many triangles of the old paths that stay lie outside the main part
/// of the new paths that their old part has most of: what the cut tore
/// away. A way to compare two repairs of one region.
/// The reference of [`super::torn::TornBase`].
#[cfg(test)]
pub(super) fn torn_away(near: &NearHidden, built: &Built) -> usize {
    let Split {
        mut new_parts,
        by_old,
        ..
    } = split(near, built);
    let mut torn = 0;
    for stayed in by_old.values() {
        let mut share: HashMap<Node, usize> = HashMap::default();
        for node in stayed {
            *share.entry(new_parts.find(*node)).or_default() += 1;
        }
        let most = share.values().copied().max().unwrap_or(0);
        torn += stayed.len().saturating_sub(most);
    }
    torn
}

/// The cut triangles to give back so that what hung together before the cut
/// does so after it: `allowed` are the triangles that may be given back
/// (cut for lying in the region only, and no changed solid stands in their
/// way). A part of the paths that stays and that was one with a larger part
/// before, and is cut off from it now, gets the shortest way back that the
/// old paths had over `allowed`.
pub(super) fn reconnect(
    near: &NearHidden,
    built: &Built,
    allowed: &BTreeSet<(usize, u32)>,
) -> BTreeSet<(usize, u32)> {
    let Split {
        old,
        mut new_parts,
        by_old,
    } = split(near, built);
    let mut give: BTreeSet<(usize, u32)> = BTreeSet::new();
    for stayed in by_old.values() {
        // How many of them lie in each part of the new paths.
        let mut share: HashMap<Node, usize> = HashMap::default();
        for node in stayed {
            let part = new_parts.find(*node);
            *share.entry(part).or_default() += 1;
        }
        if share.len() < 2 {
            continue;
        }
        let main = share
            .iter()
            .max_by_key(|(part, count)| (**count, **part))
            .map(|(part, _)| *part);
        let Some(main) = main else { continue };
        for part in share.keys().copied().filter(|part| *part != main) {
            let from: Vec<Node> = stayed
                .iter()
                .copied()
                .filter(|node| new_parts.find(*node) == part)
                .collect();
            let towards: HashSet<Node> = stayed
                .iter()
                .copied()
                .filter(|node| new_parts.find(*node) == main)
                .collect();
            give.extend(way_back(&old, &from, &towards, allowed));
        }
    }
    give
}

/// The cut triangles of the shortest way over `allowed` from any of `from`
/// to any of `towards`, through the links of the old paths.
fn way_back(
    old: &Net<'_>,
    from: &[Node],
    towards: &HashSet<Node>,
    allowed: &BTreeSet<(usize, u32)>,
) -> Vec<(usize, u32)> {
    let mut came: HashMap<Node, Node> = HashMap::default();
    let mut seen: HashSet<Node> = from.iter().copied().collect();
    let mut queue: VecDeque<Node> = from.iter().copied().collect();
    while let Some(node) = queue.pop_front() {
        let neighbours = old
            .beyond(node)
            .into_iter()
            .chain(old.reverse.get(&node).into_iter().flatten().copied());
        for next in neighbours {
            if seen.contains(&next) {
                continue;
            }
            if towards.contains(&next) {
                // Walk back to a start, collecting the cut triangles.
                let mut way = Vec::new();
                let mut at = node;
                while let Some(before) = came.get(&at).copied() {
                    way.push(at);
                    at = before;
                }
                if allowed.contains(&node) && !way.contains(&node) {
                    way.push(node);
                }
                return way
                    .into_iter()
                    .filter(|step| allowed.contains(step))
                    .collect();
            }
            if allowed.contains(&next) {
                seen.insert(next);
                came.insert(next, node);
                queue.push_back(next);
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::objects::Place;

    use super::super::{PathsRepair, RepairedNavmesh};
    use super::*;

    /// A strip of `count` triangles, each joined to the next, in one mesh.
    fn strip(count: u32, local: u32) -> NavmeshShape {
        let mut edges = Vec::new();
        for number in 0..count {
            let back = number
                .checked_sub(1)
                .map_or(Beyond::Nothing, Beyond::Triangle);
            let forward = if number + 1 < count {
                Beyond::Triangle(number + 1)
            } else {
                Beyond::Nothing
            };
            edges.push([back, forward, Beyond::Nothing]);
        }
        NavmeshShape {
            id: RecordId::new("Skyrim.esm", local),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("Skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices: Vec::new(),
            triangles: (0..count).map(|_| [0, 0, 0]).collect(),
            edges,
            doors: Vec::new(),
        }
    }

    /// The strip of `count` with the triangles `cut` taken out and leading
    /// nowhere, and nothing laid.
    fn cut_strip(count: u32, cut: &[u32]) -> (NearHidden, Built) {
        let mut after = strip(count, 0x100);
        for number in cut {
            if let Some(edges) = after.edges.get_mut(*number as usize) {
                *edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
            }
            if let Some(before) = number.checked_sub(1)
                && let Some(edges) = after.edges.get_mut(before as usize)
                && let Some(side) = edges.get_mut(1)
            {
                *side = Beyond::Nothing;
            }
            if let Some(edges) = after.edges.get_mut(*number as usize + 1)
                && let Some(side) = edges.get_mut(0)
            {
                *side = Beyond::Nothing;
            }
        }
        let repair = PathsRepair {
            navmeshes: vec![RepairedNavmesh {
                navmesh: 0,
                after,
                removed: cut.iter().copied().collect(),
                added: Vec::new(),
                water: BTreeSet::new(),
                moved: BTreeSet::new(),
                blocked: BTreeSet::new(),
            }],
            ..PathsRepair::default()
        };
        (
            NearHidden {
                navmeshes: vec![strip(count, 0x100)],
                ground: Vec::new(),
            },
            Built {
                repair,
                ..Built::default()
            },
        )
    }

    fn all(numbers: &[u32]) -> BTreeSet<(usize, u32)> {
        numbers.iter().map(|number| (0, *number)).collect()
    }

    #[test]
    fn a_part_cut_off_gets_the_way_the_old_paths_had() {
        let (near, built) = cut_strip(12, &[5, 6]);
        assert_eq!(
            reconnect(&near, &built, &all(&[5, 6])),
            all(&[5, 6]),
            "the two cut triangles join the two halves again"
        );
    }

    #[test]
    fn a_way_a_changed_solid_blocks_is_not_given_back() {
        let (near, built) = cut_strip(12, &[5, 6]);
        // 6 is blocked by something the patch brings in: no way back.
        assert!(reconnect(&near, &built, &all(&[5])).is_empty());
    }

    #[test]
    fn what_hung_together_after_the_cut_needs_nothing() {
        let (near, built) = cut_strip(12, &[]);
        assert!(reconnect(&near, &built, &all(&[5, 6])).is_empty());
    }

    #[test]
    fn paths_that_were_never_one_stay_apart() {
        // Two strips in two meshes with no link: cutting one changes nothing
        // for the other.
        let (mut near, built) = cut_strip(6, &[2]);
        near.navmeshes.push(strip(6, 0x200));
        let result = reconnect(&near, &built, &all(&[2]));
        // The halves of the first strip come back together over 2 only.
        assert_eq!(result, all(&[2]));
        assert!(result.iter().all(|(mesh, _)| *mesh == 0));
    }

    /// A corridor of `heights.len() - 1` squares of 256 units from 0,896 to
    /// the east, one triangle pair each, each corner row at the height given.
    fn corridor(local: u32, heights: &[i32]) -> NavmeshShape {
        let mut vertices = Vec::new();
        for (column, height) in (0i32..).zip(heights) {
            vertices.push([column * 256, 896, *height]);
            vertices.push([column * 256, 1152, *height]);
        }
        let squares = u32::try_from(heights.len().saturating_sub(1)).unwrap_or(0);
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        for square in 0..squares {
            let (a, b, c, d) = (square * 2, square * 2 + 1, square * 2 + 2, square * 2 + 3);
            triangles.push([a, c, d]);
            triangles.push([a, d, b]);
        }
        let mut edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
        for (index, triangle) in triangles.iter().enumerate() {
            for edge in 0..3 {
                let (from, to) = (triangle[edge], triangle[(edge + 1) % 3]);
                let other = triangles.iter().position(|other| {
                    (0..3).any(|side| other[side] == to && other[(side + 1) % 3] == from)
                });
                if let (Some(other), Some(slot)) = (
                    other.and_then(|other| u32::try_from(other).ok()),
                    edges.get_mut(index).and_then(|each| each.get_mut(edge)),
                ) {
                    *slot = Beyond::Triangle(other);
                }
            }
        }
        NavmeshShape {
            id: RecordId::new("Mod.esp", local),
            plugin: "Mod.esp".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("Skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    /// The real cause at the Rift Retreat tower and the Hammet places: the
    /// paths leave the flat land by a ramp, the land's floor lies over the
    /// foot of the ramp (so those triangles count as covered and stay cut)
    /// but no triangle of it joins the ramp's next edge, which lies 60 units
    /// higher: what lies beyond the cut is a part of the paths of its own.
    #[test]
    fn the_relay_gives_back_the_way_to_a_part_it_would_cut_off() {
        use mallet_core::facts::navmeshes::GroundCell;

        use super::super::Region;
        use super::super::relay::relay_swimming;

        // Flat at 0 for four squares, the foot of the ramp over two, then 60,
        // 160 and 200 up on a plateau.
        let heights = [0, 0, 0, 0, 0, 0, 60, 160, 200, 200, 200];
        let near = NearHidden {
            navmeshes: vec![corridor(0x800, &heights)],
            ground: vec![GroundCell {
                worldspace: RecordId::new("Skyrim.esm", 0x3C),
                x: 0,
                y: 0,
                heights: vec![0; 33 * 33],
                water: None,
            }],
        };
        let place = Place::Exterior {
            worldspace: RecordId::new("Skyrim.esm", 0x3C),
        };
        // The region cuts the squares 4 and 5 (the ramp's foot).
        let region = Region::around([[1050.0, 900.0], [1500.0, 1150.0]], 0.0).unwrap();
        let built = relay_swimming(&near, &place, &region, &[], &[], &[], &[]);
        // The land's floor was laid over the foot of the ramp and joins the
        // flat part only: the ramp and what lies beyond it would be a part of
        // its own, so the foot of the ramp is given back.
        assert_eq!(built.given_back, 4, "{built:?}");
        assert!(
            built
                .repair
                .navmeshes
                .iter()
                .all(|mesh| mesh.removed.is_empty()),
            "nothing of the way is cut: {built:?}"
        );
    }

    /// Two ways of the same length lead from one part to the other, over the
    /// cut triangle 2 or the cut triangle 3. The one given back is the same
    /// whatever order a hash map happens to visit the triangles in (each
    /// build of the nets starts its maps with other keys).
    #[test]
    fn of_two_equal_ways_back_the_same_one_is_given_every_time() {
        let link = Beyond::Triangle;
        let mut shape = strip(6, 0x100);
        shape.edges = vec![
            [link(1), link(2), Beyond::Nothing],
            [link(0), link(3), Beyond::Nothing],
            [link(0), link(4), Beyond::Nothing],
            [link(1), link(5), Beyond::Nothing],
            [link(5), link(2), Beyond::Nothing],
            [link(4), link(3), Beyond::Nothing],
        ];
        let near = NearHidden {
            navmeshes: vec![shape.clone()],
            ground: Vec::new(),
        };
        let built = Built {
            repair: PathsRepair {
                navmeshes: vec![RepairedNavmesh {
                    navmesh: 0,
                    after: shape,
                    removed: [2, 3].into_iter().collect(),
                    added: Vec::new(),
                    water: BTreeSet::new(),
                    moved: BTreeSet::new(),
                    blocked: BTreeSet::new(),
                }],
                ..PathsRepair::default()
            },
            ..Built::default()
        };
        let first = reconnect(&near, &built, &all(&[2, 3]));
        assert_eq!(first.len(), 1, "one way is enough: {first:?}");
        for _ in 0..40 {
            assert_eq!(reconnect(&near, &built, &all(&[2, 3])), first);
        }
    }
}
