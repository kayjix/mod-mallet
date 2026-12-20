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

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::{Floor, Floors, SEED_WINDOW, apart, to_f64, whole_up};
use crate::forest::{join, root};
use crate::navmesh_gen::Settings;
use crate::navmesh_gen::raster::Heightfield;

/// How many times the groups are looked at again after a way was put back.
const PASSES: usize = 4;

/// How far, in game units, ground may lie from a door and still be the
/// door's: a triangle that near is given to the door, so this is the reach
/// the door triangle is looked for in.
const NEAR_SEED: f64 = crate::navmesh_gen::DOOR_REACH;

/// How much higher or lower, in game units, ground may lie than a door and
/// still be the door's.
const NEAR_SEED_HEIGHT: f64 = crate::navmesh_gen::DOOR_HEIGHT;

/// How far from an edge a floor taken away must have lain for a way to run
/// through it, twice the columns, about: a doorway as wide as two radii is a
/// way, a slit is none.
const MOST_NARROW: u16 = 4;

/// How much a floor nearer an edge than a character keeps costs more on the
/// way to a door that is far from the net.
const FAR_WEIGHT: u32 = 3;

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
    /// Floors left out as a wood: no way runs through one, but for the last
    /// tries of a door's group. A floor beside a way comes back with it
    /// whether it was left out as a wood or not (see `one_pass`).
    pub(crate) left_out: &'a [bool],
    /// The doors and markers, in game coordinates.
    pub(crate) seeds: &'a [[f64; 3]],
    /// How many floors a group needs to be large.
    pub(crate) least: usize,
    /// How long a way may be, in columns; 0 for none.
    pub(crate) steps: i32,
    /// How long a way may be that joins the group of a door, in columns.
    pub(crate) door_steps: i32,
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
        let mut known = Known::new();
        for _ in 0..PASSES {
            if !self.one_pass(joining, &seeded, &mut known) {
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
    #[allow(clippy::too_many_lines)]
    fn one_pass(&mut self, joining: &Joining<'_>, seeded: &[u32], known: &mut Known) -> bool {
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
                .map(|each| root(&mut merged, each))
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
                .way_to_another(joining, &classes, &start, &is_net, near, known)
                .or_else(|| {
                    self.way_to_another(joining, &classes, &start, &does_matter, near, known)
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
                    .way_to_another(joining, &classes, &start, &is_net, far, known)
                    .or_else(|| {
                        self.way_to_another(joining, &classes, &start, &is_net, wood, known)
                    })
                    .or_else(|| {
                        self.way_to_another(joining, &classes, &start, &does_matter, wood, known)
                    });
            }
            let Some((path, other)) = found else {
                continue;
            };
            // A way one column wide is no polygon to speak of: the floors
            // beside it, which were taken away too, come back with it. That
            // holds for a floor left out as a wood as well, though the way
            // itself kept out of the wood: the strip is one column to each
            // side, and a way that hugs a wood's edge would else be the
            // sliver this widening is there to prevent. What is a wood is a
            // share of obstacles around a floor measured against a limit,
            // not a wall: the column beside the way is ground a character
            // can stand on either way, and no floor further in comes back
            // (the tests `a_way_beside_a_wood_*` hold it to that).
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
                    + f64::from(apart(floor.floor, unit)) * settings.height * 0.25
            };
            // The floors of the door's own spot, with how far they lie.
            let mut near: Vec<(f64, u32)> = Vec::new();
            for dy in -SEED_WINDOW..=SEED_WINDOW {
                for dx in -SEED_WINDOW..=SEED_WINDOW {
                    let Some((first, count)) = self.first_of(column + dx, row + dy) else {
                        continue;
                    };
                    near.extend((first..first.saturating_add(count)).filter_map(|number| {
                        let floor = self.get(number)?;
                        (apart(floor.floor, unit) <= self.agent).then(|| (away(floor), number))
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

    /// Puts back the floor `number` and every floor of the columns around it
    /// ([`PATCH`] each way) that lies within a step of its height, whether
    /// the two were linked or not; their numbers.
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
                            .is_some_and(|other| apart(other.floor, base.2) <= self.climb)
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
                        && apart(floor.floor, unit) <= high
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
                    join(&mut parent, number, other);
                }
            }
        }
        let mut number_of: Vec<usize> = vec![usize::MAX; self.all.len()];
        let mut group = vec![usize::MAX; self.all.len()];
        let mut sizes: Vec<usize> = Vec::new();
        for (number, floor) in self.all.iter().enumerate() {
            if !floor.alive {
                continue;
            }
            let own = root(&mut parent, number);
            let known = match number_of.get_mut(own) {
                Some(slot) if *slot != usize::MAX => *slot,
                Some(slot) => {
                    sizes.push(0);
                    *slot = sizes.len() - 1;
                    *slot
                }
                None => continue,
            };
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
    /// `known` holds what the search learns of the floors and is left as it
    /// was found, empty.
    fn way_to_another(
        &self,
        joining: &Joining<'_>,
        classes: &Classes<'_>,
        start: &[u32],
        wanted: &dyn Fn(usize) -> bool,
        reach: Reach,
        known: &mut Known,
    ) -> Option<(Vec<u32>, usize)> {
        let found = self.search_way(joining, classes, start, wanted, reach, known);
        known.clear();
        found
    }

    fn search_way(
        &self,
        joining: &Joining<'_>,
        classes: &Classes<'_>,
        start: &[u32],
        wanted: &dyn Fn(usize) -> bool,
        reach: Reach,
        known: &mut Known,
    ) -> Option<(Vec<u32>, usize)> {
        // For each floor reached: what the way to it costs, how many columns
        // it is, and the floor before it.
        known.fit(self.all.len());
        let mut waiting: Vec<Reverse<(u32, u32, u32)>> = Vec::with_capacity(start.len());
        let mut sequence = 0u32;
        for number in start {
            known.set(*number, (0, 0, u32::MAX));
            waiting.push(Reverse((0, sequence, *number)));
            sequence += 1;
        }
        let mut queue = BinaryHeap::from(waiting);
        while let Some(Reverse((cost, _, here))) = queue.pop() {
            let Some((best, taken, _)) = known.get(here) else {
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
                let mut at = known.get(here).map_or(u32::MAX, |known| known.2);
                while at != u32::MAX && classes.class_of(at) != Some(classes.from) {
                    path.push(at);
                    at = known.get(at).map_or(u32::MAX, |known| known.2);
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
                if known.get(*beyond).is_some_and(|known| known.0 <= next) {
                    continue;
                }
                known.set(*beyond, (next, taken + 1, here));
                queue.push(Reverse((next, sequence, *beyond)));
                sequence += 1;
            }
        }
        None
    }
}

/// What a search for a way knows of the floors it reached, as a list of every
/// floor that is only filled in for the floors reached, so that a search
/// pays for those and not for all the floors; a floor is unknown until set.
pub(crate) struct Known {
    cells: Vec<(u32, i32, u32)>,
    touched: Vec<u32>,
}

impl Known {
    /// Knowing nothing yet.
    pub(crate) fn new() -> Self {
        Self {
            cells: Vec::new(),
            touched: Vec::new(),
        }
    }

    /// Room for `floors` floors, all unknown.
    fn fit(&mut self, floors: usize) {
        if self.cells.len() < floors {
            self.cells.resize(floors, UNKNOWN);
        }
    }

    /// The cost, columns and floor before of a floor, if it was reached.
    fn get(&self, floor: u32) -> Option<(u32, i32, u32)> {
        self.cells
            .get(index(floor))
            .copied()
            .filter(|cell| cell.0 != u32::MAX)
    }

    fn set(&mut self, floor: u32, what: (u32, i32, u32)) {
        if let Some(cell) = self.cells.get_mut(index(floor)) {
            *cell = what;
            self.touched.push(floor);
        }
    }

    /// Forgets every floor.
    fn clear(&mut self) {
        for floor in std::mem::take(&mut self.touched) {
            if let Some(cell) = self.cells.get_mut(index(floor)) {
                *cell = UNKNOWN;
            }
        }
    }
}

/// A floor no search has reached.
const UNKNOWN: (u32, i32, u32) = (u32::MAX, 0, u32::MAX);

/// How far, and through what, a way may run.
#[derive(Clone, Copy)]
struct Reach {
    /// How many columns.
    steps: i32,
    /// Whether it may run through floors left out as a wood.
    woods: bool,
    /// How near an edge a floor taken away may have lain, twice the columns.
    narrow: u16,
    /// How much more a column costs for each step of twice a column that the
    /// floor lies nearer an edge than [`WIDE`].
    weigh: u32,
}

/// How far from an edge a floor lies that is no narrower than a character,
/// twice the columns, about.
const WIDE: u16 = 6;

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

#[cfg(test)]
mod reference;

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::stable::HashMap;

    /// A small deterministic generator of numbers, so that the cases are the
    /// same on every run.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self, below: u32) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            u32::try_from((self.0 >> 33) % u64::from(below.max(1))).unwrap_or(0)
        }
    }

    /// The breadth-first search that the way to another group was before it
    /// became a cheapest-way search (commit a112245): kept here to hold the
    /// new one to it, with the weight at 0.
    fn breadth_first(
        floors: &Floors,
        joining: &Joining<'_>,
        classes: &Classes<'_>,
        start: &[u32],
        wanted: &dyn Fn(usize) -> bool,
    ) -> Option<(Vec<u32>, usize)> {
        let mut parent: HashMap<u32, u32> = HashMap::default();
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
                let Some(floor) = floors.get(*beyond) else {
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

    /// A grid of `width` by `depth` floors, one in each column, some taken
    /// away, in groups.
    fn grid(dice: &mut Dice, width: i64, depth: i64) -> (Floors, Vec<[Option<u32>; 4]>) {
        let mut all = Vec::new();
        let mut before = Vec::new();
        let at = |x: i64, y: i64| -> Option<u32> {
            (x >= 0 && y >= 0 && x < width && y < depth)
                .then(|| u32::try_from(x + y * width).ok())
                .flatten()
        };
        for y in 0..depth {
            for x in 0..width {
                all.push(Floor {
                    x,
                    y,
                    floor: 0,
                    ceiling: crate::navmesh_gen::SKY,
                    links: [None; 4],
                    region: 0,
                    alive: dice.next(10) < 6,
                });
                let mut links = [None; 4];
                for (slot, (dx, dy)) in links.iter_mut().zip(super::super::DIRECTIONS) {
                    // A few walls: no link where one stands.
                    if dice.next(12) != 0 {
                        *slot = at(x + dx, y + dy);
                    }
                }
                before.push(links);
            }
        }
        let columns = (0..width * depth)
            .map(|number| (u32::try_from(number).unwrap_or(0), 1))
            .collect();
        (
            Floors {
                width,
                depth,
                columns,
                all,
                regions: Vec::new(),
                agent: 32,
                climb: 11,
                linked: None,
            },
            before,
        )
    }

    #[test]
    fn a_way_with_no_weight_is_the_breadth_first_way_of_old() {
        let mut dice = Dice(0x00C0_FFEE);
        let mut found_some = 0;
        for case in 0..400 {
            let (width, depth) = (6 + i64::from(dice.next(10)), 6 + i64::from(dice.next(10)));
            let (floors, before) = grid(&mut dice, width, depth);
            let count = floors.all.len();
            let groups = 2 + dice.next(4) as usize;
            let group: Vec<usize> = floors
                .all
                .iter()
                .map(|floor| {
                    if floor.alive {
                        dice.next(u32::try_from(groups).unwrap_or(2)) as usize
                    } else {
                        usize::MAX
                    }
                })
                .collect();
            let clearance: Vec<u16> = (0..count)
                .map(|_| u16::try_from(dice.next(9)).unwrap_or(0))
                .collect();
            let left_out: Vec<bool> = (0..count).map(|_| dice.next(8) == 0).collect();
            let roots: Vec<usize> = (0..groups).collect();
            let from = dice.next(u32::try_from(groups).unwrap_or(2)) as usize;
            let classes = Classes {
                group: &group,
                roots: &roots,
                from,
            };
            let joining = Joining {
                before: &before,
                clearance: &clearance,
                left_out: &left_out,
                seeds: &[],
                least: 1,
                steps: 2 + i32::try_from(dice.next(14)).unwrap_or(2),
                door_steps: 0,
            };
            let start: Vec<u32> = (0..count)
                .filter(|number| group.get(*number) == Some(&from))
                .filter_map(|number| u32::try_from(number).ok())
                .collect();
            let target = dice.next(u32::try_from(groups).unwrap_or(2)) as usize;
            let wanted = |other: usize| other == target || target == from;
            let old = breadth_first(&floors, &joining, &classes, &start, &wanted);
            let new = floors.way_to_another(
                &joining,
                &classes,
                &start,
                &wanted,
                Reach {
                    steps: joining.steps,
                    woods: false,
                    narrow: MOST_NARROW,
                    weigh: 0,
                },
                &mut Known::new(),
            );
            found_some += usize::from(old.is_some());
            assert_eq!(old, new, "case {case}");
        }
        assert!(found_some > 40, "only {found_some} cases found a way");
    }

    /// Two blocks of floors that stay, two columns wide at the west and the
    /// east edge of a grid nine columns wide and seven deep, and between
    /// them floors taken away, with every link they had before. The middle
    /// row (3) lay far enough from an edge for a way; the rows south of it
    /// did not. `wood` says which of the floors taken away were left out as
    /// a wood.
    #[allow(clippy::type_complexity)]
    fn two_blocks(
        wood: &dyn Fn(i64, i64) -> bool,
    ) -> (Floors, Vec<[Option<u32>; 4]>, Vec<u16>, Vec<bool>) {
        let (width, depth) = (9i64, 7i64);
        let at = |x: i64, y: i64| -> Option<u32> {
            (x >= 0 && y >= 0 && x < width && y < depth)
                .then(|| u32::try_from(x + y * width).ok())
                .flatten()
        };
        let (mut all, mut before, mut clearance, mut left_out) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for y in 0..depth {
            for x in 0..width {
                let between = (2..=6).contains(&x);
                all.push(Floor {
                    x,
                    y,
                    floor: 0,
                    ceiling: crate::navmesh_gen::SKY,
                    links: [None; 4],
                    region: 0,
                    alive: !between,
                });
                let mut links = [None; 4];
                for (slot, (dx, dy)) in links.iter_mut().zip(super::super::DIRECTIONS) {
                    *slot = at(x + dx, y + dy);
                }
                before.push(links);
                clearance.push(if y >= 3 { 8 } else { 0 });
                left_out.push(between && wood(x, y));
            }
        }
        let columns = (0..width * depth)
            .map(|number| (u32::try_from(number).unwrap_or(0), 1))
            .collect();
        let mut floors = Floors {
            width,
            depth,
            columns,
            all,
            regions: Vec::new(),
            agent: 32,
            climb: 11,
            linked: None,
        };
        floors.link(32, 11);
        (floors, before, clearance, left_out)
    }

    /// Which rows of the columns between the blocks have floors that stay.
    fn rows_between(floors: &Floors) -> Vec<Vec<i64>> {
        (2..=6)
            .map(|x| {
                floors
                    .all
                    .iter()
                    .filter(|floor| floor.x == x && floor.alive)
                    .map(|floor| floor.y)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_way_beside_a_wood_brings_back_the_column_beside_it_and_none_further_in() {
        // The wood lies north of the middle row. The way runs along its
        // edge and never in it; with the floors beside it, it is three
        // columns wide, one of them the wood's first. Without that one it
        // would be two wide here, and one wide between two woods: the sliver
        // the widening is there to prevent. Nothing further in comes back.
        let (mut floors, before, clearance, left_out) = two_blocks(&|_, y| y >= 4);
        let joining = Joining {
            before: &before,
            clearance: &clearance,
            left_out: &left_out,
            seeds: &[],
            least: 1,
            steps: 12,
            door_steps: 0,
        };
        assert!(floors.one_pass(&joining, &[], &mut Known::new()));
        assert_eq!(rows_between(&floors), vec![vec![2, 3, 4]; 5]);
    }

    #[test]
    fn a_way_does_not_run_through_a_wood_for_a_group_no_door_stands_on() {
        // The wood takes the middle row too: there is no way but through
        // it, and none is made. The floors left out stay out.
        let (mut floors, before, clearance, left_out) = two_blocks(&|_, y| y >= 3);
        let joining = Joining {
            before: &before,
            clearance: &clearance,
            left_out: &left_out,
            seeds: &[],
            least: 1,
            steps: 12,
            door_steps: 12,
        };
        assert!(!floors.one_pass(&joining, &[], &mut Known::new()));
        assert_eq!(rows_between(&floors), vec![Vec::<i64>::new(); 5]);
        // A door's group is joined through the wood when nothing else
        // does: the last of its tries.
        let door = [0u32];
        assert!(floors.one_pass(&joining, &door, &mut Known::new()));
        assert!(rows_between(&floors).iter().all(|rows| !rows.is_empty()));
    }

    /// On any grid, for groups no door stands on: a floor left out as a wood
    /// comes back only as the floor beside a floor that stays and is none of
    /// the wood's (a way runs over floors taken away and over floors of
    /// groups it passes).
    #[test]
    fn a_way_beside_a_wood_brings_back_wood_only_right_beside_it() {
        let mut dice = Dice(0x0D5_0D5);
        let mut back = 0;
        for case in 0..400 {
            let (width, depth) = (6 + i64::from(dice.next(10)), 6 + i64::from(dice.next(10)));
            let (mut floors, before) = grid(&mut dice, width, depth);
            let count = floors.all.len();
            let clearance: Vec<u16> = (0..count)
                .map(|_| u16::try_from(dice.next(9)).unwrap_or(0))
                .collect();
            let left_out: Vec<bool> = floors
                .all
                .iter()
                .map(|floor| !floor.alive && dice.next(3) == 0)
                .collect();
            floors.link(32, 11);
            let joining = Joining {
                before: &before,
                clearance: &clearance,
                left_out: &left_out,
                seeds: &[],
                least: 1,
                steps: 2 + i32::try_from(dice.next(14)).unwrap_or(2),
                door_steps: 0,
            };
            let was: Vec<bool> = floors.all.iter().map(|floor| floor.alive).collect();
            floors.one_pass(&joining, &[], &mut Known::new());
            for (number, floor) in floors.all.iter().enumerate() {
                if was[number] || !floor.alive || !left_out[number] {
                    continue;
                }
                back += 1;
                // A floor that stays, is no wood, and had this one beside it
                // before erosion.
                let beside_a_way = floors.all.iter().enumerate().any(|(other, way)| {
                    way.alive
                        && !left_out[other]
                        && before[other]
                            .iter()
                            .flatten()
                            .any(|beyond| index(*beyond) == number)
                });
                assert!(beside_a_way, "case {case}: floor {number} came back alone");
            }
        }
        assert!(back > 20, "only {back} floors of a wood came back");
    }

    /// The search that keeps what it learns in a list of all floors is the
    /// search that keeps it in a hash map, for every reach, and leaves
    /// nothing behind for the next search.
    #[test]
    fn the_quick_way_is_the_old_way() {
        let mut dice = Dice(0x5EED_0001);
        let mut known = Known::new();
        let mut found_some = 0;
        for case in 0..600 {
            let (width, depth) = (6 + i64::from(dice.next(12)), 6 + i64::from(dice.next(12)));
            let (floors, before) = grid(&mut dice, width, depth);
            let count = floors.all.len();
            let groups = 2 + dice.next(4) as usize;
            let group: Vec<usize> = floors
                .all
                .iter()
                .map(|floor| {
                    if floor.alive {
                        dice.next(u32::try_from(groups).unwrap_or(2)) as usize
                    } else {
                        usize::MAX
                    }
                })
                .collect();
            let clearance: Vec<u16> = (0..count)
                .map(|_| u16::try_from(dice.next(9)).unwrap_or(0))
                .collect();
            let left_out: Vec<bool> = (0..count).map(|_| dice.next(8) == 0).collect();
            let roots: Vec<usize> = (0..groups).collect();
            let from = dice.next(u32::try_from(groups).unwrap_or(2)) as usize;
            let classes = Classes {
                group: &group,
                roots: &roots,
                from,
            };
            let joining = Joining {
                before: &before,
                clearance: &clearance,
                left_out: &left_out,
                seeds: &[],
                least: 1,
                steps: 2 + i32::try_from(dice.next(14)).unwrap_or(2),
                door_steps: 0,
            };
            let start: Vec<u32> = (0..count)
                .filter(|number| group.get(*number) == Some(&from))
                .filter_map(|number| u32::try_from(number).ok())
                .collect();
            let target = dice.next(u32::try_from(groups).unwrap_or(2)) as usize;
            let wanted = |other: usize| other == target || target == from;
            let reach = Reach {
                steps: joining.steps,
                woods: dice.next(2) == 0,
                narrow: u16::try_from(dice.next(7)).unwrap_or(0),
                weigh: dice.next(5),
            };
            let old = floors.reference_way_to_another(&joining, &classes, &start, &wanted, reach);
            let new = floors.way_to_another(&joining, &classes, &start, &wanted, reach, &mut known);
            found_some += usize::from(old.is_some());
            assert_eq!(old, new, "case {case}");
            assert!(
                known.touched.is_empty(),
                "case {case}: left something behind"
            );
        }
        assert!(found_some > 100, "only {found_some} cases found a way");
    }
}
