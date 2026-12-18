//! Joining what erosion cut apart: the ground a door stands on and the
//! floors of a stair, reached through a passage so narrow that erosion took
//! all of it away.
//!
//! Erosion takes away every floor within a character's radius of a wall. A
//! walkway, a gap in a wall or the foot of a stair in a doorway no wider than
//! two radii is gone entirely, and a character who can stand and walk there
//! no longer has a way from one side to the other. [`Floors::put_back_bridges`]
//! puts back short passages; this puts back the floors along the shortest
//! way, however long (up to a limit), between two groups that matter: the one
//! a door or a marker stands on, and those that are a large part of the paths.
//! It also stands a floor under a door that erosion left none under.

use std::collections::{HashMap, VecDeque};

use super::{Floor, Floors, find, to_f64, whole_up};
use crate::navmesh_gen::Settings;
use crate::navmesh_gen::raster::Heightfield;

/// How many times the groups are looked at again after a way was put back.
const PASSES: usize = 4;

/// How far, in game units, ground may lie from a door and still be the
/// door's: a triangle that near is given to the door.
const NEAR_SEED: f64 = 160.0;

/// How much higher or lower, in game units, ground may lie than a door and
/// still be the door's.
const NEAR_SEED_HEIGHT: f64 = 140.0;

/// How far from an edge a floor taken away must have lain for a way to run
/// through it, twice the columns, about: a doorway as wide as two radii is a
/// way, a slit is none.
const MOST_NARROW: u16 = 4;

/// How many columns around the floor put back under a door come back with
/// it.
const PATCH: i64 = 1;

/// A group that is no seed's matters as a source of a way if it has at least
/// this share of the floors of the largest group (one in so many).
const LARGE_ONE_IN: usize = 30;

/// What the connecting needs to know of the floors that were left out for
/// other reasons than erosion.
pub(crate) struct Joining<'a> {
    /// The links the floors had before erosion.
    pub(crate) before: &'a [[Option<u32>; 4]],
    /// How far each floor lay from an edge before erosion, twice the columns,
    /// about: a way is made only through floors that were not at one.
    pub(crate) clearance: &'a [u16],
    /// Floors that no way is made through: left out as a wood.
    pub(crate) left_out: &'a [bool],
    /// The doors and markers, in game coordinates.
    pub(crate) seeds: &'a [[f64; 3]],
    /// How many floors a group needs to be large.
    pub(crate) least: usize,
    /// How long a way may be, in columns; 0 for none.
    pub(crate) steps: i32,
}

impl Floors {
    /// Stands a floor under every door that erosion left none within reach of,
    /// and puts back the floors along the way from the group a door stands
    /// on, or a large group, to the nearest other that matters: the net (the
    /// largest group) first.
    pub(crate) fn connect_groups(
        &mut self,
        field: &Heightfield,
        settings: &Settings,
        joining: &Joining<'_>,
    ) {
        if joining.steps < 1 {
            return;
        }
        self.link(self.agent, self.climb);
        let (group, sizes, _) = self.groups(&[]);
        let large: Vec<bool> = group
            .iter()
            .map(|own| sizes.get(*own).copied().unwrap_or(0) >= joining.least)
            .collect();
        let seeded = self.stand_at_seeds(field, settings, joining.seeds, &large);
        self.link(self.agent, self.climb);
        for _ in 0..PASSES {
            if !self.one_pass(joining, &seeded) {
                break;
            }
            self.link(self.agent, self.climb);
        }
        for floor in &mut self.all {
            floor.region = 0;
        }
        self.regions.clear();
    }

    /// Joins every group that matters to another once. Whether a way was put
    /// back.
    fn one_pass(&mut self, joining: &Joining<'_>, seeded: &[u32]) -> bool {
        let (group, sizes, marked) = self.groups(seeded);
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
            // The net first; failing that, the nearest group that matters.
            let Some((path, other)) = self
                .way_to_another(joining, &classes, &start, &|other| other == net)
                .or_else(|| {
                    self.way_to_another(joining, &classes, &start, &|other| {
                        class_matters.get(other).copied().unwrap_or(false)
                    })
                })
            else {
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

    /// Makes sure that a floor stands at each seed: where every floor within
    /// reach of one was taken away, the nearest comes back, with a few around
    /// it. The numbers of the floors a seed stands on.
    fn stand_at_seeds(
        &mut self,
        field: &Heightfield,
        settings: &Settings,
        seeds: &[[f64; 3]],
        large: &[bool],
    ) -> Vec<u32> {
        let mut standing = Vec::new();
        for seed in seeds {
            let Some((column, row)) = field.column_at(seed[0], seed[1]) else {
                continue;
            };
            let unit = field.unit(seed[2]);
            let away = |floor: &Floor| {
                let at = [
                    field.origin[0] + (to_f64(floor.x) + 0.5) * settings.cell,
                    field.origin[1] + (to_f64(floor.y) + 0.5) * settings.cell,
                ];
                (at[0] - seed[0]).hypot(at[1] - seed[1])
                    + f64::from((floor.floor - unit).abs()) * settings.height * 0.25
            };
            // The floors of the door's own spot, with how far they lie.
            let mut near: Vec<(f64, u32)> = Vec::new();
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let Some((first, count)) = self.first_of(column + dx, row + dy) else {
                        continue;
                    };
                    near.extend((first..first.saturating_add(count)).filter_map(|number| {
                        let floor = self.get(number)?;
                        ((floor.floor - unit).abs() <= self.agent).then(|| (away(floor), number))
                    }));
                }
            }
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let alive_here: Vec<u32> = near
                .iter()
                .filter(|(_, number)| self.get(*number).is_some_and(|floor| floor.alive))
                .map(|(_, number)| *number)
                .collect();
            if !alive_here.is_empty() {
                standing.extend(alive_here);
                continue;
            }
            // Ground near enough to be the door's, for a triangle to be
            // given to it, is standing enough if it is part of a large group.
            let ground = self.ground_near(field, settings, *seed, &away);
            if let Some(number) = ground {
                standing.push(number);
                if large.get(index(number)).copied().unwrap_or(false) {
                    continue;
                }
            }
            if let Some((_, number)) = near.first().copied() {
                standing.extend(self.stand_back(number));
            }
        }
        standing
    }

    /// Puts back the floor `number` and the floors of the columns around it
    /// that a step can reach from it; their numbers.
    fn stand_back(&mut self, number: u32) -> Vec<u32> {
        let mut patch = vec![number];
        if let Some(base) = self
            .get(number)
            .map(|floor| (floor.x, floor.y, floor.floor))
        {
            for dy in -PATCH..=PATCH {
                for dx in -PATCH..=PATCH {
                    let Some((first, count)) = self.first_of(base.0 + dx, base.1 + dy) else {
                        continue;
                    };
                    patch.extend((first..first.saturating_add(count)).filter(|other| {
                        self.get(*other)
                            .is_some_and(|other| (other.floor - base.2).abs() <= self.climb)
                    }));
                }
            }
        }
        for number in &patch {
            if let Some(floor) = self.all.get_mut(index(*number)) {
                floor.alive = true;
            }
        }
        patch
    }

    /// The nearest floor that stays within the reach of a door at `seed`: the
    /// one whose triangle the door is given.
    fn ground_near(
        &self,
        field: &Heightfield,
        settings: &Settings,
        seed: [f64; 3],
        away: &dyn Fn(&Floor) -> f64,
    ) -> Option<u32> {
        let (column, row) = field.column_at(seed[0], seed[1])?;
        let columns = i64::from(whole_up(NEAR_SEED / settings.cell));
        let unit = field.unit(seed[2]);
        let high = whole_up(NEAR_SEED_HEIGHT / settings.height);
        let mut best: Option<(f64, u32)> = None;
        for dy in -columns..=columns {
            for dx in -columns..=columns {
                let Some((first, count)) = self.first_of(column + dx, row + dy) else {
                    continue;
                };
                for number in first..first.saturating_add(count) {
                    let Some(floor) = self.get(number) else {
                        continue;
                    };
                    let far = away(floor);
                    if floor.alive
                        && (floor.floor - unit).abs() <= high
                        && far <= NEAR_SEED
                        && best.is_none_or(|(known, _)| far < known)
                    {
                        best = Some((far, number));
                    }
                }
            }
        }
        best.map(|(_, number)| number)
    }

    /// The groups of floors that are linked: the group of each floor
    /// (`usize::MAX` for a floor taken away), how many floors each has, and
    /// whether a floor of `seeded` is in it.
    fn groups(&self, seeded: &[u32]) -> (Vec<usize>, Vec<usize>, Vec<bool>) {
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
        let mut number_of: HashMap<usize, usize> = HashMap::new();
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
    fn way_to_another(
        &self,
        joining: &Joining<'_>,
        classes: &Classes<'_>,
        start: &[u32],
        wanted: &dyn Fn(usize) -> bool,
    ) -> Option<(Vec<u32>, usize)> {
        let mut parent: HashMap<u32, u32> = HashMap::new();
        let mut queue: VecDeque<(u32, i32)> = VecDeque::new();
        for number in start {
            parent.insert(*number, u32::MAX);
            queue.push_back((*number, 0));
        }
        while let Some((here, taken)) = queue.pop_front() {
            if taken >= joining.steps {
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
                if parent.contains_key(beyond) || left_out {
                    continue;
                }
                let Some(floor) = self.get(*beyond) else {
                    continue;
                };
                let room = joining.clearance.get(index(*beyond)).copied().unwrap_or(0);
                if !floor.alive && room < MOST_NARROW {
                    continue;
                }
                parent.insert(*beyond, here);
                if floor.alive {
                    let other = classes.class_of(*beyond);
                    if other.is_some_and(|other| other != classes.from && wanted(other)) {
                        let mut path = Vec::new();
                        let mut at = here;
                        while at != u32::MAX && classes.class_of(at) != Some(classes.from) {
                            path.push(at);
                            at = parent.get(&at).copied().unwrap_or(u32::MAX);
                        }
                        return other.map(|other| (path, other));
                    }
                }
                queue.push_back((*beyond, taken + 1));
            }
        }
        None
    }
}

/// The groups of floors as classes of groups that were joined in a pass.
struct Classes<'a> {
    /// The group of each floor, `usize::MAX` for one taken away.
    group: &'a [usize],
    /// The class (the group all joined ones lead to) of each group.
    roots: &'a [usize],
    /// The class the way starts from.
    from: usize,
}

impl Classes<'_> {
    /// The class a floor is in, if it is still there.
    fn class_of(&self, floor: u32) -> Option<usize> {
        let group = *self.group.get(index(floor))?;
        self.roots.get(group).copied()
    }
}

/// A floor number as an index.
fn index(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}
