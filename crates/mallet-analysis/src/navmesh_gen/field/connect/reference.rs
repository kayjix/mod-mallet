//! The joining of groups as it was made before it was made faster, kept as
//! the reference the quick version is compared with.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::super::Floors;
use super::{Classes, FAR_WEIGHT, Joining, LARGE_ONE_IN, MOST_NARROW, PASSES, Reach, WIDE, index};
use crate::forest::root as find;
use crate::navmesh_gen::Settings;
use crate::navmesh_gen::raster::Heightfield;
use crate::stable::HashMap;

impl Floors {
    /// Stands a floor under every door that erosion left none within reach of,
    /// and puts back the floors along the way from the group a door stands
    /// on, or a large group, to the nearest other that matters: the net (the
    /// largest group) first.
    pub(in crate::navmesh_gen::field) fn reference_connect_groups(
        &mut self,
        field: &Heightfield,
        settings: &Settings,
        joining: &Joining<'_>,
    ) {
        if joining.steps < 1 {
            return;
        }
        self.reference_link(self.agent, self.climb);
        let (group, sizes, _) = self.reference_groups(&[]);
        let large: Vec<bool> = group
            .iter()
            .map(|own| sizes.get(*own).copied().unwrap_or(0) >= joining.least)
            .collect();
        let seeded = self.stand_at_seeds(field, settings, joining.seeds, &large);
        self.reference_link(self.agent, self.climb);
        for _ in 0..PASSES {
            if !self.reference_one_pass(joining, &seeded) {
                break;
            }
            self.reference_link(self.agent, self.climb);
        }
        for floor in &mut self.all {
            floor.region = 0;
        }
        self.regions.clear();
    }

    /// Joins every group that matters to another once. Whether a way was put
    /// back.
    #[allow(clippy::too_many_lines)]
    fn reference_one_pass(&mut self, joining: &Joining<'_>, seeded: &[u32]) -> bool {
        let (group, sizes, marked) = self.reference_groups(seeded);
        let Some(main) = sizes
            .iter()
            .enumerate()
            .max_by_key(|(_, size)| **size)
            .map(|(number, _)| number)
        else {
            return false;
        };
        let size_of = |number: usize| sizes.get(number).copied().unwrap_or(0);
        let is_marked = |number: usize| marked.get(number).copied().unwrap_or(false);
        let matters = |number: usize| is_marked(number) || size_of(number) >= joining.least;
        let mut order: Vec<usize> = (0..sizes.len())
            .filter(|number| {
                *number != main
                    && (is_marked(*number)
                        || (matters(*number)
                            && size_of(*number).saturating_mul(LARGE_ONE_IN) >= size_of(main)))
            })
            .collect();
        // The groups of doors first, then the larger.
        order.sort_by_key(|number| (!is_marked(*number), std::cmp::Reverse(size_of(*number))));
        let mut changed = false;
        // The floors of each group, once, and which groups were joined to
        // which in this pass: `group` does not change while ways are put
        // back, so a way found later must not join what an earlier one
        // already joined.
        let mut members: Vec<Vec<u32>> = vec![Vec::new(); sizes.len()];
        for (floor, own) in group.iter().enumerate() {
            if let (Some(list), Ok(floor)) = (members.get_mut(*own), u32::try_from(floor)) {
                list.push(floor);
            }
        }
        let mut merged: Vec<usize> = (0..sizes.len()).collect();
        for number in order {
            let roots: Vec<usize> = (0..sizes.len())
                .map(|each| find(&mut merged, each))
                .collect();
            let from = roots.get(number).copied().unwrap_or(number);
            let net = roots.get(main).copied().unwrap_or(main);
            if from == net {
                continue;
            }
            // A class of groups that were joined matters as a whole.
            let mut class_matters = vec![false; sizes.len()];
            for (each, root) in roots.iter().enumerate() {
                if let Some(slot) = class_matters.get_mut(*root) {
                    *slot |= matters(each);
                }
            }
            let start: Vec<u32> = roots
                .iter()
                .enumerate()
                .filter(|(_, root)| **root == from)
                .filter_map(|(each, _)| members.get(each))
                .flatten()
                .copied()
                .collect();
            let classes = Classes {
                group: &group,
                roots: &roots,
                from,
            };
            // The net first; failing that, the nearest group that matters. A
            // door's group gets longer ways, and in the end ways through a wood.
            let near = Reach {
                steps: joining.steps,
                woods: false,
                narrow: MOST_NARROW,
                weigh: 0,
            };
            let is_net = |other: usize| other == net;
            let does_matter = |other: usize| class_matters.get(other).copied().unwrap_or(false);
            let mut found = self
                .reference_way_to_another(joining, &classes, &start, &is_net, near)
                .or_else(|| {
                    self.reference_way_to_another(joining, &classes, &start, &does_matter, near)
                });
            if found.is_none() && is_marked(number) {
                let far = Reach {
                    steps: joining.door_steps.max(joining.steps),
                    woods: false,
                    narrow: 0,
                    weigh: FAR_WEIGHT,
                };
                let wood = Reach { woods: true, ..far };
                found = self
                    .reference_way_to_another(joining, &classes, &start, &is_net, far)
                    .or_else(|| {
                        self.reference_way_to_another(joining, &classes, &start, &is_net, wood)
                    })
                    .or_else(|| {
                        self.reference_way_to_another(joining, &classes, &start, &does_matter, wood)
                    });
            }
            let Some((path, other)) = found else {
                continue;
            };
            // A way one column wide is no polygon to speak of: the floors
            // beside it, which were taken away too, come back with it.
            for floor in path {
                let beside = joining
                    .before
                    .get(index(floor))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .copied();
                for number in std::iter::once(floor).chain(beside) {
                    if let Some(floor) = self.all.get_mut(index(number)) {
                        floor.alive = true;
                    }
                }
            }
            changed = true;
            if let Some(slot) = merged.get_mut(from) {
                *slot = other;
            }
        }
        changed
    }

    /// The groups of floors that are linked: the group of each floor
    /// (`usize::MAX` for a floor taken away), how many floors each has, and
    /// whether a floor of `seeded` is in it.
    fn reference_groups(&self, seeded: &[u32]) -> (Vec<usize>, Vec<usize>, Vec<bool>) {
        let mut parent: Vec<usize> = (0..self.all.len()).collect();
        for (number, floor) in self.all.iter().enumerate() {
            if !floor.alive {
                continue;
            }
            for beyond in floor.links.iter().flatten() {
                let other = index(*beyond);
                if self.all.get(other).is_some_and(|other| other.alive) {
                    let (a, b) = (find(&mut parent, number), find(&mut parent, other));
                    if let Some(slot) = parent.get_mut(a) {
                        *slot = b;
                    }
                }
            }
        }
        let mut number_of: HashMap<usize, usize> = HashMap::default();
        let mut group = vec![usize::MAX; self.all.len()];
        let mut sizes: Vec<usize> = Vec::new();
        for (number, floor) in self.all.iter().enumerate() {
            if !floor.alive {
                continue;
            }
            let root = find(&mut parent, number);
            let known = *number_of.entry(root).or_insert_with(|| {
                sizes.push(0);
                sizes.len() - 1
            });
            if let Some(slot) = group.get_mut(number) {
                *slot = known;
            }
            if let Some(size) = sizes.get_mut(known) {
                *size += 1;
            }
        }
        let mut marked = vec![false; sizes.len()];
        for number in seeded {
            if let Some(known) = group.get(index(*number)).copied()
                && let Some(slot) = marked.get_mut(known)
            {
                *slot = true;
            }
        }
        (group, sizes, marked)
    }

    /// The floors to put back to join the group `from` to the nearest other
    /// group that `wanted` says, within the steps, and that group's number.
    pub(super) fn reference_way_to_another(
        &self,
        joining: &Joining<'_>,
        classes: &Classes<'_>,
        start: &[u32],
        wanted: &dyn Fn(usize) -> bool,
        reach: Reach,
    ) -> Option<(Vec<u32>, usize)> {
        // For each floor reached: what the way to it costs, how many columns
        // it is, and the floor before it.
        let mut known: HashMap<u32, (u32, i32, u32)> = HashMap::default();
        let mut queue: BinaryHeap<Reverse<(u32, u32, u32)>> = BinaryHeap::new();
        let mut sequence = 0u32;
        for number in start {
            known.insert(*number, (0, 0, u32::MAX));
            queue.push(Reverse((0, sequence, *number)));
            sequence += 1;
        }
        while let Some(Reverse((cost, _, here))) = queue.pop() {
            let Some(&(best, taken, _)) = known.get(&here) else {
                continue;
            };
            if cost > best {
                continue;
            }
            let class = classes.class_of(here);
            if let Some(other) = class
                && other != classes.from
                && wanted(other)
                && self.get(here).is_some_and(|floor| floor.alive)
            {
                let mut path = Vec::new();
                let mut at = known.get(&here).map_or(u32::MAX, |known| known.2);
                while at != u32::MAX && classes.class_of(at) != Some(classes.from) {
                    path.push(at);
                    at = known.get(&at).map_or(u32::MAX, |known| known.2);
                }
                return Some((path, other));
            }
            if taken >= reach.steps {
                continue;
            }
            for beyond in joining
                .before
                .get(index(here))
                .into_iter()
                .flatten()
                .flatten()
            {
                let left_out = joining
                    .left_out
                    .get(index(*beyond))
                    .copied()
                    .unwrap_or(false);
                if left_out && !reach.woods {
                    continue;
                }
                let Some(floor) = self.get(*beyond) else {
                    continue;
                };
                let room = joining.clearance.get(index(*beyond)).copied().unwrap_or(0);
                if !floor.alive && room < reach.narrow {
                    continue;
                }
                // Floors nearer an edge than a character keeps cost more, so
                // that a way takes the roomier floors where there are any.
                let tight = if floor.alive {
                    0
                } else {
                    u32::from(WIDE.saturating_sub(room))
                };
                let next = cost + 1 + reach.weigh * tight;
                if known.get(beyond).is_some_and(|known| known.0 <= next) {
                    continue;
                }
                known.insert(*beyond, (next, taken + 1, here));
                queue.push(Reverse((next, sequence, *beyond)));
                sequence += 1;
            }
        }
        None
    }
}
