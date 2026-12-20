//! What belongs together: the objects of a mod that are held up only by
//! what moves (ADR 0117's support, as the passages use it), so that
//! nothing is left floating in the air when a group is set down elsewhere.

use std::collections::{BTreeSet, HashMap};

use super::{Body, Scene};

/// The side of the squares objects are sorted into, in game units.
const SQUARE: f64 = 512.0;

/// An object whose lowest point lies this close above the land, or below
/// it, stands on the ground and stays with it (about 1.4 m).
const ON_LAND: f64 = 96.0;

/// An object rests on another when its underside lies this close to the
/// other's top (about 23 cm).
const REST: f64 = 16.0;

/// An object is set into another when this share of it lies inside.
const EMBEDDED: f64 = 0.25;

/// An object hangs from another when it is at most this share of its
/// length and touches it within this distance.
const HANG: f64 = 0.5;

/// ... within this distance, in game units.
const HANG_GAP: f64 = 8.0;

/// A flat part at least this wide is ground rather than structure: a
/// floor, a slab, a road (about 7 m).
const GROUND_WIDE: f64 = 490.0;

/// ... flat being at most this share of its width tall.
const GROUND_FLAT: f64 = 1.0 / 6.0;

/// What a group takes along lies within this distance of its parts, in
/// game units (about 6 m).
const MARGIN: f64 = 420.0;

/// The bodies sorted into squares of the world, to find what is near.
pub(super) struct Index {
    squares: HashMap<(i64, i64), Vec<usize>>,
    /// The bodies too large for squares ([`MOST_SQUARES`]): near
    /// everything, so that none is found only at one of its ends.
    large: Vec<usize>,
    /// How many bodies there are.
    count: usize,
}

/// How many squares a box may reach into each way and still be sorted
/// into them. A larger one would fill the grid; it is compared with every
/// body instead.
const MOST_SQUARES: i64 = 64;

impl Index {
    /// Sorts the bodies by the squares their boxes reach into.
    pub(super) fn new(bodies: &[Body]) -> Self {
        let mut squares: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let mut large = Vec::new();
        for (at, body) in bodies.iter().enumerate() {
            match squares_of(body.low, body.high, 0.0) {
                Some(keys) => {
                    for key in keys {
                        squares.entry(key).or_default().push(at);
                    }
                }
                None => large.push(at),
            }
        }
        Self {
            squares,
            large,
            count: bodies.len(),
        }
    }

    /// The bodies whose squares meet the box `low` to `high` grown by
    /// `margin`, each once and in order.
    pub(super) fn near(&self, low: [f64; 3], high: [f64; 3], margin: f64) -> Vec<usize> {
        let Some(keys) = squares_of(low, high, margin) else {
            // A box larger than the squares hold: every body is asked.
            return (0..self.count).collect();
        };
        let found: BTreeSet<usize> = keys
            .filter_map(|key| self.squares.get(&key))
            .flatten()
            .chain(&self.large)
            .copied()
            .collect();
        found.into_iter().collect()
    }
}

/// The squares a box reaches into; `None` for a box that reaches into more
/// than [`MOST_SQUARES`] each way, which is larger than any building.
fn squares_of(
    low: [f64; 3],
    high: [f64; 3],
    margin: f64,
) -> Option<impl Iterator<Item = (i64, i64)>> {
    let square = |value: f64| whole((value / SQUARE).floor());
    let (x0, x1) = (square(low[0] - margin), square(high[0] + margin));
    let (y0, y1) = (square(low[1] - margin), square(high[1] + margin));
    if x1 - x0 > MOST_SQUARES || y1 - y0 > MOST_SQUARES {
        return None;
    }
    Some((x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y))))
}

#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i64 {
    // Bounded by the size of the world, far inside i64.
    value.clamp(-1.0e12, 1.0e12) as i64
}

/// How one body holds up another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    Embedded,
    Rests,
    Hangs,
}

/// How `holder` holds up `held`, if it does.
fn holds(holder: &Body, held: &Body) -> Option<Hold> {
    let overlap = |a: (f64, f64), b: (f64, f64)| (a.1.min(b.1) - a.0.max(b.0)).max(0.0);
    let across_x = overlap((held.low[0], held.high[0]), (holder.low[0], holder.high[0]));
    let across_y = overlap((held.low[1], held.high[1]), (holder.low[1], holder.high[1]));
    let across_z = overlap((held.low[2], held.high[2]), (holder.low[2], holder.high[2]));
    let size = |body: &Body| {
        (body.high[0] - body.low[0]).max(1.0)
            * (body.high[1] - body.low[1]).max(1.0)
            * (body.high[2] - body.low[2]).max(1.0)
    };
    if across_x * across_y * across_z >= EMBEDDED * size(held) {
        return Some(Hold::Embedded);
    }
    let footprint = (held.high[0] - held.low[0]).max(1.0) * (held.high[1] - held.low[1]).max(1.0);
    let height = (holder.high[2] - holder.low[2]).max(1.0);
    if across_x * across_y >= 0.1 * footprint
        && (held.low[2] - holder.high[2]).abs() <= REST
        && f64::midpoint(held.low[2], held.high[2]) >= holder.low[2] + 0.25 * height
    {
        return Some(Hold::Rests);
    }
    let gap = |a: (f64, f64), b: (f64, f64)| (a.0.max(b.0) - a.1.min(b.1)).max(0.0);
    let touching = gap((held.low[0], held.high[0]), (holder.low[0], holder.high[0])) <= HANG_GAP
        && gap((held.low[1], held.high[1]), (holder.low[1], holder.high[1])) <= HANG_GAP
        && gap((held.low[2], held.high[2]), (holder.low[2], holder.high[2])) <= HANG_GAP;
    (touching && held.length <= HANG * holder.length && held.high[2] <= holder.high[2] + HANG_GAP)
        .then_some(Hold::Hangs)
}

/// Whether a body is ground: wide and flat. Whether it is part of a
/// structure is not looked at here.
pub(super) fn is_ground(body: &Body) -> bool {
    let width = body.length;
    let thick = body.high[2] - body.low[2];
    width >= GROUND_WIDE && thick <= width * GROUND_FLAT
}

/// The objects of the group that `seeds` start, as indices into the
/// scene: `seeds` and, link by link, the objects of the same mod that are
/// held up only by what is in the group, standing neither on the land nor
/// on a floor of their own. Pieces of landscape never go along.
pub(super) fn grow(
    scene: &Scene<'_>,
    bodies: &[Body],
    index: &Index,
    seeds: &BTreeSet<usize>,
    owner: &str,
) -> BTreeSet<usize> {
    let mut group = seeds.clone();
    loop {
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        for body in group.iter().filter_map(|&at| bodies.get(at)) {
            low = super::shapes::lower(low, body.low);
            high = super::shapes::upper(high, body.high);
        }
        let mut added = Vec::new();
        for candidate in index.near(low, high, MARGIN) {
            if group.contains(&candidate) {
                continue;
            }
            let (Some(body), Some(object)) = (bodies.get(candidate), scene.objects.get(candidate))
            else {
                continue;
            };
            if object.natural || object.owner != owner || stands_on_land(scene, body) {
                continue;
            }
            if held_only_by(scene, bodies, index, candidate, &group) {
                added.push(candidate);
            }
        }
        if added.is_empty() {
            return group;
        }
        group.extend(added);
    }
}

/// Whether a body's lowest point lies within reach of the land under it.
fn stands_on_land(scene: &Scene<'_>, body: &Body) -> bool {
    let [x, y, _] = body.obb.centre;
    scene
        .ground
        .height(x, y)
        .is_some_and(|land| body.low[2] <= land + ON_LAND)
}

/// Whether the bodies that hold `candidate` up are not none and are all
/// in the group. A body of another mod that only stands in it does not
/// hold it: where two mods build into each other, what one mod put on its
/// own structure is also inside the other's, and goes with its own.
fn held_only_by(
    scene: &Scene<'_>,
    bodies: &[Body],
    index: &Index,
    candidate: usize,
    group: &BTreeSet<usize>,
) -> bool {
    let Some(held) = bodies.get(candidate) else {
        return false;
    };
    let mut held_by_any = false;
    for other in index.near(held.low, held.high, HANG_GAP) {
        if other == candidate {
            continue;
        }
        let Some(holder) = bodies.get(other) else {
            continue;
        };
        let Some(how) = holds(holder, held) else {
            continue;
        };
        let strangers = scene
            .objects
            .get(other)
            .zip(scene.objects.get(candidate))
            .is_some_and(|(a, b)| a.owner != b.owner);
        if how == Hold::Embedded && strangers && !group.contains(&other) {
            continue;
        }
        if !group.contains(&other) {
            return false;
        }
        held_by_any = true;
    }
    held_by_any
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::separation::tests::{boxed, scene_of};

    #[test]
    fn what_rests_on_the_group_goes_along_and_what_stands_on_something_else_stays() {
        // A deck, a crate on it, a crate on another mod's pier.
        let objects = vec![
            boxed("boat", 1, [0.0, 0.0, 0.0], [400.0, 100.0, 20.0]),
            boxed("boat", 2, [0.0, 0.0, 20.0], [30.0, 30.0, 30.0]),
            boxed("pier", 3, [1000.0, 0.0, 0.0], [400.0, 100.0, 20.0]),
            boxed("boat", 4, [1000.0, 0.0, 20.0], [30.0, 30.0, 30.0]),
        ];
        let scene = scene_of(objects);
        let bodies = scene.bodies();
        let index = Index::new(&bodies);
        let group = grow(&scene, &bodies, &index, &BTreeSet::from([0]), "boat.esp");
        assert_eq!(group, BTreeSet::from([0, 1]));
    }

    #[test]
    fn a_very_large_body_is_found_from_its_far_end() {
        // A quay 40,000 units long: more squares than a body is sorted
        // into. A crate on its far end still finds it, and it finds the
        // crate.
        let objects = vec![
            boxed("quay", 1, [20_000.0, 0.0, 0.0], [40_000.0, 200.0, 20.0]),
            boxed("boat", 2, [39_000.0, 0.0, 20.0], [30.0, 30.0, 30.0]),
        ];
        let scene = scene_of(objects);
        let bodies = scene.bodies();
        let index = Index::new(&bodies);
        assert_eq!(index.large, vec![0]);
        let (low, high) = (bodies[1].low, bodies[1].high);
        assert_eq!(index.near(low, high, 8.0), vec![0, 1]);
        assert_eq!(index.near(bodies[0].low, bodies[0].high, 8.0), vec![0, 1]);
        // What rests on the quay goes along with it.
        let group = grow(&scene, &bodies, &index, &BTreeSet::from([0]), "quay.esp");
        assert!(group.contains(&0), "{group:?}");
    }

    #[test]
    fn a_flat_wide_object_is_ground_and_a_box_is_not() {
        let scene = scene_of(vec![
            boxed("a", 1, [0.0, 0.0, 0.0], [800.0, 800.0, 10.0]),
            boxed("a", 2, [0.0, 0.0, 0.0], [100.0, 100.0, 100.0]),
        ]);
        let bodies = scene.bodies();
        assert!(bodies.first().is_some_and(is_ground));
        assert!(!bodies.get(1).is_some_and(is_ground));
    }
}
