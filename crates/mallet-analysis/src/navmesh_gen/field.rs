//! The second step: the floors a character can stand on, eroded by the
//! character's width and cut into regions.
//!
//! Every walkable span with room for a character's height above it is a
//! *floor*. Floors in neighbouring columns are *linked* where a character
//! can step from one to the other: the heights differ by no more than a
//! step and the room between them is high enough. A floor with a side
//! that is not linked (a wall, a drop) is at an edge; floors closer to an
//! edge than the character's radius are taken away (*erosion*), so that
//! paths keep their distance from walls as the Creation Kit's do. The
//! rest is cut into regions: floors linked to each other, one outside cell
//! at a time, so that no region and no triangle reaches over the border
//! of a cell.

use super::raster::Heightfield;
use super::wooded;
use super::{SKY, Settings};
use crate::forest::{join, root};

mod connect;
#[cfg(test)]
mod reference;

/// The four sides of a column: west, north, east, south.
pub(crate) const DIRECTIONS: [(i64, i64); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

/// How many columns around the column of a door or marker a floor may stand
/// in and still be the one the seed stands on: three each way, a window of
/// seven by seven columns (56 game units at columns of 8). A door is placed
/// at its frame, a column or two beside the first floor erosion leaves.
pub(crate) const SEED_WINDOW: i64 = 3;

/// One floor of a column. Its heights are height units of the heightfield,
/// from 0 to at most half of what an `i32` holds ([`Heightfield::unit`]),
/// and [`SKY`] for no ceiling, so that the difference of two of them is a
/// number an `i32` holds; the differences are taken saturating all the same,
/// so that a floor made otherwise is no overflow.
#[allow(clippy::struct_field_names)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Floor {
    /// Its column, west to east.
    pub(crate) x: i64,
    /// Its column, south to north.
    pub(crate) y: i64,
    /// The height unit of the ground one stands on.
    pub(crate) floor: i32,
    /// The height unit of what hangs over it.
    pub(crate) ceiling: i32,
    /// The floor beyond each side ([`DIRECTIONS`]) one can step to.
    pub(crate) links: [Option<u32>; 4],
    /// Its region, 0 while it has none (and for ever, if it is taken away).
    pub(crate) region: u32,
    /// Whether it stays after erosion.
    pub(crate) alive: bool,
}

/// What is known of a region of floors.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Region {
    /// The outside cell it lies in; (0, 0) inside.
    pub(crate) cell: (i32, i32),
    /// How many floors it has.
    pub(crate) size: usize,
    /// Whether a seed (a door, a marker) stands on it.
    pub(crate) seeded: bool,
}

/// All the floors of a heightfield.
pub(crate) struct Floors {
    pub(crate) width: i64,
    pub(crate) depth: i64,
    /// The first floor of each column and how many it has.
    columns: Vec<(u32, u32)>,
    /// Every floor, column by column.
    pub(crate) all: Vec<Floor>,
    /// The regions, by number minus one.
    pub(crate) regions: Vec<Region>,
    agent: i32,
    climb: i32,
    /// The flags of the floors (whether they stay) when the links were last
    /// made, and the measures they were made with.
    linked: Option<(Vec<bool>, i32, i32)>,
}

impl Floors {
    /// The floors of `field`, linked, with those within the radius of an
    /// edge taken away, cut into regions. `cell_side` is the width of an
    /// outside cell, `None` inside; `bridges` puts back the floors erosion took
    /// away where they alone keep two nets apart (paths made from nothing).
    pub(crate) fn of(
        field: &Heightfield,
        settings: &Settings,
        cell_side: Option<f64>,
        covered: Option<&dyn Fn([f64; 3]) -> bool>,
        bridges: bool,
        seeds: &[[f64; 3]],
    ) -> Self {
        let agent = whole_up(settings.agent_height / settings.height);
        let climb = whole_up(settings.climb / settings.height);
        let mut floors = Self {
            width: field.width,
            depth: field.depth,
            columns: Vec::new(),
            all: Vec::new(),
            regions: Vec::new(),
            agent,
            climb,
            linked: None,
        };
        for y in 0..field.depth {
            for x in 0..field.width {
                let first = u32::try_from(floors.all.len()).unwrap_or(u32::MAX);
                let spans = field.spans(x, y);
                for (index, span) in spans.iter().enumerate() {
                    if !span.walk {
                        continue;
                    }
                    let ceiling = spans.get(index + 1).map_or(SKY, |next| next.min);
                    if ceiling.saturating_sub(span.max) < agent {
                        continue;
                    }
                    floors.all.push(Floor {
                        x,
                        y,
                        floor: span.max,
                        ceiling,
                        links: [None; 4],
                        region: 0,
                        alive: true,
                    });
                }
                let count = u32::try_from(floors.all.len())
                    .unwrap_or(u32::MAX)
                    .saturating_sub(first);
                floors.columns.push((first, count));
            }
        }
        floors.link(agent, climb);
        let wooded = if bridges {
            wooded::obstacle_share(&floors, settings)
        } else {
            Vec::new()
        };
        let before: Vec<[Option<u32>; 4]> = floors.all.iter().map(|floor| floor.links).collect();
        let radius = whole_up(settings.agent_radius / settings.cell);
        let clearance = floors.erode(radius);
        floors.put_back_bridges(
            field,
            settings,
            cell_side,
            &before,
            if bridges { radius.saturating_mul(2) } else { 0 },
        );
        if bridges {
            let left_out = floors.leave_out_woods(field, settings, &wooded, seeds);
            let least = settings.min_region.max(
                usize::try_from(whole_up(
                    settings.min_area / (settings.cell * settings.cell),
                ))
                .unwrap_or(0),
            );
            floors.connect_groups(
                field,
                settings,
                &connect::Joining {
                    before: &before,
                    clearance: &clearance,
                    left_out: &left_out,
                    seeds,
                    least,
                    steps: whole_up(settings.connect_reach / settings.cell),
                    door_steps: whole_up(settings.door_reach / settings.cell),
                },
            );
        }
        // Floors where paths run already are left to them, after the erosion
        // that was made with them there.
        if let Some(covered) = covered {
            for floor in &mut floors.all {
                let at = [
                    field.origin[0] + (to_f64(floor.x) + 0.5) * settings.cell,
                    field.origin[1] + (to_f64(floor.y) + 0.5) * settings.cell,
                    field.z_of(floor.floor),
                ];
                if covered(at) {
                    floor.alive = false;
                }
            }
        }
        floors.link(agent, climb);
        floors.cut_regions(field, settings, cell_side);
        floors
    }

    /// Takes away the floors that lie in a wood (their `share` of obstacles is
    /// at least [`Settings::wood_share`]), except those near a door or a marker.
    /// Which floors were left out.
    fn leave_out_woods(
        &mut self,
        field: &Heightfield,
        settings: &Settings,
        shares: &[f64],
        seeds: &[[f64; 3]],
    ) -> Vec<bool> {
        let mut left_out = vec![false; self.all.len()];
        // A share for every floor, or no floor is judged: shares for a part
        // of the floors would leave the rest in without a word.
        if settings.wood_share <= 0.0 || shares.len() != self.all.len() {
            return left_out;
        }
        for ((floor, share), out) in self.all.iter_mut().zip(shares).zip(&mut left_out) {
            if *share < settings.wood_share {
                continue;
            }
            let at = [
                field.origin[0] + (to_f64(floor.x) + 0.5) * settings.cell,
                field.origin[1] + (to_f64(floor.y) + 0.5) * settings.cell,
            ];
            let near = seeds
                .iter()
                .any(|seed| (seed[0] - at[0]).hypot(seed[1] - at[1]) < settings.wood_spare);
            if !near {
                floor.alive = false;
                *out = true;
            }
        }
        left_out
    }

    /// The floors of column `x`, `y`.
    pub(crate) fn column(&self, x: i64, y: i64) -> &[Floor] {
        if x < 0 || y < 0 || x >= self.width || y >= self.depth {
            return &[];
        }
        let Some((first, count)) = usize::try_from(x + y * self.width)
            .ok()
            .and_then(|index| self.columns.get(index))
            .copied()
        else {
            return &[];
        };
        let (Ok(first), Ok(count)) = (usize::try_from(first), usize::try_from(count)) else {
            return &[];
        };
        self.all.get(first..first + count).unwrap_or(&[])
    }

    /// The number of the first floor of a column, if it has any.
    fn first_of(&self, x: i64, y: i64) -> Option<(u32, u32)> {
        if x < 0 || y < 0 || x >= self.width || y >= self.depth {
            return None;
        }
        self.columns
            .get(usize::try_from(x + y * self.width).ok()?)
            .copied()
    }

    /// The floor numbered `index`.
    pub(crate) fn get(&self, index: u32) -> Option<&Floor> {
        self.all.get(usize::try_from(index).ok()?)
    }

    /// The floor beyond side `side` of `floor`, if one can step there.
    pub(crate) fn beyond(&self, floor: u32, side: usize) -> Option<u32> {
        self.get(floor)?.links.get(side).copied().flatten()
    }

    /// Links the floors that characters can step between, leaving out
    /// those taken away.
    ///
    /// A floor's links depend on its own flag and on those of the floors in
    /// the four columns beside it, so after the first call only the floors
    /// near a floor whose flag changed since the last call are looked at
    /// again; the links are the same as if all were.
    fn link(&mut self, agent: i32, climb: i32) {
        let now: Vec<bool> = self.all.iter().map(|floor| floor.alive).collect();
        let numbers: Vec<u32> = self.near_changes(&now, agent, climb).unwrap_or_else(|| {
            (0..self.all.len())
                .filter_map(|number| u32::try_from(number).ok())
                .collect()
        });
        let made: Vec<[Option<u32>; 4]> = numbers
            .iter()
            .map(|number| self.links_of(*number, agent, climb))
            .collect();
        for (number, found) in numbers.into_iter().zip(made) {
            if let Some(floor) = usize::try_from(number)
                .ok()
                .and_then(|number| self.all.get_mut(number))
            {
                floor.links = found;
            }
        }
        self.linked = Some((now, agent, climb));
    }

    /// The floors whose links must be made again because a flag changed since
    /// the last [`Self::link`], in order; `None` where all of them must be (the
    /// first call, other measures, or so many changes that looking at all is
    /// as quick).
    fn near_changes(&self, now: &[bool], agent: i32, climb: i32) -> Option<Vec<u32>> {
        let (was, was_agent, was_climb) = self.linked.as_ref()?;
        if *was_agent != agent || *was_climb != climb || was.len() != now.len() {
            return None;
        }
        let mut mark = vec![false; now.len()];
        let mut count = 0usize;
        for (number, (before, after)) in was.iter().zip(now).enumerate() {
            if before == after {
                continue;
            }
            let Some(floor) = self.all.get(number) else {
                continue;
            };
            for (dx, dy) in std::iter::once((0, 0)).chain(DIRECTIONS) {
                let Some((first, columns)) = self.first_of(floor.x + dx, floor.y + dy) else {
                    continue;
                };
                for other in first..first.saturating_add(columns) {
                    if let Some(slot) = usize::try_from(other)
                        .ok()
                        .and_then(|other| mark.get_mut(other))
                        && !*slot
                    {
                        *slot = true;
                        count += 1;
                    }
                }
            }
            if count.saturating_mul(2) > now.len() {
                return None;
            }
        }
        Some(
            mark.iter()
                .enumerate()
                .filter(|(_, marked)| **marked)
                .filter_map(|(number, _)| u32::try_from(number).ok())
                .collect(),
        )
    }

    /// The links of the floor `number`: the floor beyond each side that one
    /// can step to (the nearest in height, the lowest number on a tie).
    fn links_of(&self, number: u32, agent: i32, climb: i32) -> [Option<u32>; 4] {
        let mut found = [None; 4];
        let Some(floor) = self.get(number).filter(|floor| floor.alive) else {
            return found;
        };
        for (slot, (dx, dy)) in found.iter_mut().zip(DIRECTIONS) {
            let Some((first, count)) = self.first_of(floor.x + dx, floor.y + dy) else {
                continue;
            };
            let Some(column) = usize::try_from(first).ok().and_then(|first| {
                self.all
                    .get(first..first.saturating_add(usize::try_from(count).ok()?))
            }) else {
                continue;
            };
            let mut best: Option<(i32, u32)> = None;
            for (other, number) in column.iter().zip(first..) {
                let room = floor
                    .ceiling
                    .min(other.ceiling)
                    .saturating_sub(floor.floor.max(other.floor));
                let off = apart(other.floor, floor.floor);
                if other.alive
                    && off <= climb
                    && room >= agent
                    && best.is_none_or(|(known, _)| off < known)
                {
                    best = Some((off, number));
                }
            }
            *slot = best.map(|(_, number)| number);
        }
        found
    }

    /// Takes away the floors closer than `radius` columns to an edge. The
    /// distance of every floor to an edge, twice the columns, about, before the
    /// floors were taken away.
    fn erode(&mut self, radius: i32) -> Vec<u16> {
        let far = u16::MAX;
        let at = |distance: &[u16], number: u32| -> u16 {
            usize::try_from(number)
                .ok()
                .and_then(|number| distance.get(number))
                .copied()
                .unwrap_or(0)
        };
        let mut distance: Vec<u16> = self
            .all
            .iter()
            .map(|floor| {
                if floor.links.iter().any(Option::is_none) {
                    0
                } else {
                    far
                }
            })
            .collect();
        // Two sweeps over the floors, one each way, with 2 for a side and
        // 3 for a corner: twice the distance in columns, about.
        let sweeps: [(bool, [(usize, usize); 2]); 2] =
            [(true, [(0, 3), (3, 2)]), (false, [(2, 1), (1, 0)])];
        for (forward, sides) in sweeps {
            let numbers: Vec<usize> = if forward {
                (0..self.all.len()).collect()
            } else {
                (0..self.all.len()).rev().collect()
            };
            for number in numbers {
                let Some(floor) = self.all.get(number) else {
                    continue;
                };
                let mut best = distance.get(number).copied().unwrap_or(0);
                for (side, turn) in sides {
                    let Some(next) = floor.links.get(side).copied().flatten() else {
                        continue;
                    };
                    best = best.min(at(&distance, next).saturating_add(2));
                    let corner = self
                        .get(next)
                        .and_then(|next| next.links.get(turn).copied().flatten());
                    if let Some(corner) = corner {
                        best = best.min(at(&distance, corner).saturating_add(3));
                    }
                }
                if let Some(slot) = distance.get_mut(number) {
                    *slot = best;
                }
            }
        }
        let needed = u16::try_from(radius.max(0).saturating_mul(2)).unwrap_or(u16::MAX);
        for (floor, distance) in self.all.iter_mut().zip(&distance) {
            if *distance < needed {
                floor.alive = false;
            }
        }
        distance
    }

    /// Puts back the floors erosion took away where they were all that kept
    /// two groups of regions apart: a stair's foot in a doorway as narrow as
    /// two wall margins is eroded away entirely, and with it the way from the
    /// stair to the ground in front of it. A taken-away floor comes back when
    /// both groups lie within `reach` steps over `before`, the links the
    /// floors had before erosion. A character can stand there; it is only
    /// nearer a wall than paths usually keep.
    fn put_back_bridges(
        &mut self,
        field: &Heightfield,
        settings: &Settings,
        cell_side: Option<f64>,
        before: &[[Option<u32>; 4]],
        reach: i32,
    ) {
        if reach < 1 {
            return;
        }
        self.link(self.agent, self.climb);
        self.cut_regions(field, settings, cell_side);
        let mut group: Vec<usize> = (0..self.regions.len()).collect();
        for floor in &self.all {
            let Some(own) = self.region_of_floor(floor) else {
                continue;
            };
            for beyond in floor.links.iter().flatten() {
                if let Some(other) = self.region_of(*beyond) {
                    join(&mut group, own, other);
                }
            }
        }
        // For every floor, up to two groups within the steps taken so far.
        let mut label: Vec<[Option<usize>; 2]> = Vec::with_capacity(self.all.len());
        for floor in &self.all {
            let own = self
                .region_of_floor(floor)
                .filter(|_| floor.alive)
                .map(|region| root(&mut group, region));
            label.push([own, None]);
        }
        // Only the floors taken away take labels from their neighbours, each
        // round from the labels the round began with.
        let taken: Vec<usize> = self
            .all
            .iter()
            .enumerate()
            .filter(|(_, floor)| !floor.alive)
            .map(|(number, _)| number)
            .collect();
        for _ in 0..reach {
            let mut changes: Vec<(usize, [Option<usize>; 2])> = Vec::new();
            for number in &taken {
                let Some(first) = label.get(*number).copied() else {
                    continue;
                };
                let mut mine = first;
                for beyond in before.get(*number).into_iter().flatten().flatten() {
                    let Some(theirs) = usize::try_from(*beyond)
                        .ok()
                        .and_then(|beyond| label.get(beyond))
                    else {
                        continue;
                    };
                    for found in theirs.iter().flatten() {
                        if mine.contains(&Some(*found)) {
                            continue;
                        }
                        if let Some(slot) = mine.iter_mut().find(|slot| slot.is_none()) {
                            *slot = Some(*found);
                        }
                    }
                }
                if mine != first {
                    changes.push((*number, mine));
                }
            }
            if changes.is_empty() {
                break;
            }
            for (number, mine) in changes {
                if let Some(slot) = label.get_mut(number) {
                    *slot = mine;
                }
            }
        }
        for (floor, label) in self.all.iter_mut().zip(&label) {
            if !floor.alive && label.iter().all(Option::is_some) {
                floor.alive = true;
            }
        }
        for floor in &mut self.all {
            floor.region = 0;
        }
        self.regions.clear();
    }

    /// Numbers the regions: floors that are linked, in one cell. Regions
    /// of too few floors are dropped unless a seed stands on them.
    #[allow(clippy::too_many_lines)]
    fn cut_regions(&mut self, field: &Heightfield, settings: &Settings, cell_side: Option<f64>) {
        let cell_of = |floor: &Floor| -> (i32, i32) {
            let Some(side) = cell_side else {
                return (0, 0);
            };
            let x = field.origin[0] + (to_f64(floor.x) + 0.5) * settings.cell;
            let y = field.origin[1] + (to_f64(floor.y) + 0.5) * settings.cell;
            (cell_number(x / side), cell_number(y / side))
        };
        let cells: Vec<(i32, i32)> = self.all.iter().map(cell_of).collect();
        // How many floors lie below each floor in its column. A column of a
        // tall heightfield can hold more floors than a byte counts, and
        // floors that shared the last number would be taken in the order of
        // their numbers, not of their heights.
        let mut layers: Vec<u32> = Vec::with_capacity(self.all.len());
        let mut below = 0u32;
        let mut column = (i64::MIN, i64::MIN);
        for floor in &self.all {
            if (floor.x, floor.y) != column {
                column = (floor.x, floor.y);
                below = 0;
            }
            layers.push(below);
            below = below.saturating_add(1);
        }
        let place = |layer: u32| usize::try_from(layer).unwrap_or(usize::MAX);
        let layer_of = |number: usize| layers.get(number).copied().map_or(usize::MAX, place);
        // The floors by layer, the lowest first, by number within a layer.
        let most_layers = layers
            .iter()
            .copied()
            .max()
            .map_or(0, place)
            .saturating_add(1);
        let mut start_of = vec![0usize; most_layers.saturating_add(1)];
        for layer in &layers {
            if let Some(slot) = start_of.get_mut(place(*layer).saturating_add(1)) {
                *slot += 1;
            }
        }
        for layer in 1..start_of.len() {
            let before = start_of.get(layer - 1).copied().unwrap_or(0);
            if let Some(slot) = start_of.get_mut(layer) {
                *slot += before;
            }
        }
        let mut order = vec![0usize; self.all.len()];
        for (number, layer) in layers.iter().enumerate() {
            if let Some(next) = start_of.get_mut(place(*layer))
                && let Some(slot) = order.get_mut(*next)
            {
                *slot = number;
                *next += 1;
            }
        }
        let width = self.width;
        let column_of = |floor: &Floor| usize::try_from(floor.x + floor.y * width).unwrap_or(0);
        // The region that last took a floor of each column: a region has
        // only one floor in a column, so that regions do not lie over each
        // other seen from above.
        let mut owner: Vec<u32> = vec![0; usize::try_from(self.width * self.depth).unwrap_or(0)];
        let mut next = 1u32;
        // Floors waiting to be looked at, by layer: lower floors first, and
        // in the order they were found within a layer.
        let mut waiting: Vec<std::collections::VecDeque<usize>> =
            vec![std::collections::VecDeque::new(); most_layers];
        for start in order {
            let free = self
                .all
                .get(start)
                .is_some_and(|floor| floor.alive && floor.region == 0);
            if !free {
                continue;
            }
            let cell = cells.get(start).copied().unwrap_or((0, 0));
            // Lower floors first: what lies on the ground is one region, the
            // floors over it are others.
            let mut lowest = layer_of(start);
            let mut size = 0usize;
            if let Some(floor) = self.all.get_mut(start) {
                floor.region = next;
                if let Some(slot) = owner.get_mut(column_of(floor)) {
                    *slot = next;
                }
            }
            if let Some(queue) = waiting.get_mut(lowest) {
                queue.push_back(start);
            }
            loop {
                while waiting
                    .get(lowest)
                    .is_some_and(std::collections::VecDeque::is_empty)
                    && lowest.saturating_add(1) < waiting.len()
                {
                    lowest += 1;
                }
                let Some(number) = waiting
                    .get_mut(lowest)
                    .and_then(std::collections::VecDeque::pop_front)
                else {
                    break;
                };
                size += 1;
                let Some(floor) = self.all.get(number) else {
                    continue;
                };
                let neighbours = floor.links;
                for neighbour in neighbours.into_iter().flatten() {
                    let Ok(neighbour) = usize::try_from(neighbour) else {
                        continue;
                    };
                    if cells.get(neighbour).copied() != Some(cell) {
                        continue;
                    }
                    let Some(other) = self.all.get_mut(neighbour) else {
                        continue;
                    };
                    let used = owner.get(column_of(other)).copied() == Some(next);
                    if other.alive && other.region == 0 && !used {
                        other.region = next;
                        if let Some(slot) = owner.get_mut(column_of(other)) {
                            *slot = next;
                        }
                        let layer = layer_of(neighbour);
                        if let Some(queue) = waiting.get_mut(layer) {
                            queue.push_back(neighbour);
                        }
                        lowest = lowest.min(layer);
                    }
                }
            }
            self.regions.push(Region {
                cell,
                size,
                seeded: false,
            });
            next += 1;
        }
    }

    /// Marks the regions that stand at `seeds` (game coordinates) as
    /// seeded, within `reach` height units.
    pub(crate) fn seed(&mut self, field: &Heightfield, seeds: &[[f64; 3]], reach: i32) {
        for seed in seeds {
            let Some((column, row)) = field.column_at(seed[0], seed[1]) else {
                continue;
            };
            let unit = field.unit(seed[2]);
            for dy in -SEED_WINDOW..=SEED_WINDOW {
                for dx in -SEED_WINDOW..=SEED_WINDOW {
                    let found: Vec<u32> = self
                        .column(column + dx, row + dy)
                        .iter()
                        .filter(|floor| floor.alive && apart(floor.floor, unit) <= reach)
                        .map(|floor| floor.region)
                        .collect();
                    for region in found {
                        if let Some(region) = usize::try_from(region)
                            .ok()
                            .and_then(|region| region.checked_sub(1))
                            .and_then(|region| self.regions.get_mut(region))
                        {
                            region.seeded = true;
                        }
                    }
                }
            }
        }
    }

    /// Drops the regions of fewer than `least` floors, and those that lie
    /// under a roof (`roof`: its height and the share of the floors it must
    /// cover), that no seed stands
    /// on.
    pub(crate) fn drop_small(
        &mut self,
        least: usize,
        reached: Option<&[bool]>,
        roof: Option<(i32, f64)>,
    ) {
        let roofed = self.roofed(roof);
        let large: Vec<bool> = self
            .regions
            .iter()
            .enumerate()
            .map(|(index, region)| {
                region.size >= least
                    && (region.seeded || roofed.get(index) != Some(&true))
                    && reached.is_none_or(|reached| reached.get(index) == Some(&true))
            })
            .collect();
        // A small region that joins two larger ones (a stair between
        // floors, a gap in a wall) is no patch to leave out: it keeps them
        // one net.
        let mut touching: Vec<Vec<usize>> = vec![Vec::new(); self.regions.len()];
        for floor in &self.all {
            let Some(own) = self.region_of_floor(floor) else {
                continue;
            };
            if large.get(own) == Some(&true) {
                continue;
            }
            for beyond in floor.links.iter().flatten() {
                if let Some(other) = self.region_of(*beyond)
                    && other != own
                    && large.get(other) == Some(&true)
                    && let Some(list) = touching.get_mut(own)
                    && !list.contains(&other)
                {
                    list.push(other);
                }
            }
        }
        let keep: Vec<bool> = self
            .regions
            .iter()
            .enumerate()
            .map(|(index, region)| {
                large.get(index) == Some(&true)
                    || region.seeded
                    || (roofed.get(index) != Some(&true)
                        && reached.is_none_or(|reached| reached.get(index) == Some(&true))
                        && touching.get(index).is_some_and(|list| list.len() >= 2))
            })
            .collect();
        for floor in &mut self.all {
            let kept = usize::try_from(floor.region)
                .ok()
                .and_then(|region| region.checked_sub(1))
                .and_then(|region| keep.get(region))
                .copied()
                .unwrap_or(false);
            if !kept {
                floor.region = 0;
                floor.alive = false;
            }
        }
        self.link(self.agent, self.climb);
    }

    /// Which regions lie under a roof: at least `share` of their floors have
    /// something solid within `height` units above. The hollow inside a
    /// closed building is such a region, a floor of its own that nobody
    /// reaches and the game's paths leave out. None where `roof` is `None`.
    fn roofed(&self, roof: Option<(i32, f64)>) -> Vec<bool> {
        let Some((height, share)) = roof else {
            return vec![false; self.regions.len()];
        };
        let mut counts: Vec<(usize, usize)> = vec![(0, 0); self.regions.len()];
        for floor in &self.all {
            if let Some(own) = self.region_of_floor(floor)
                && let Some(slot) = counts.get_mut(own)
            {
                slot.0 += 1;
                if floor.ceiling.saturating_sub(floor.floor) < height {
                    slot.1 += 1;
                }
            }
        }
        counts
            .into_iter()
            .map(|(all, under)| {
                all > 0
                    && to_f64(i64::try_from(under).unwrap_or(0))
                        >= share * to_f64(i64::try_from(all).unwrap_or(0))
            })
            .collect()
    }

    /// The region of a floor, counting from 0, if it has one.
    pub(crate) fn region_of(&self, floor: u32) -> Option<usize> {
        let region = self.get(floor)?.region;
        usize::try_from(region).ok()?.checked_sub(1)
    }
}

/// How far apart two heights lie, in height units, saturating.
pub(crate) fn apart(a: i32, b: i32) -> i32 {
    i32::try_from(a.abs_diff(b)).unwrap_or(i32::MAX)
}

/// A float rounded up to a whole number, not below 0.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn whole_up(value: f64) -> i32 {
    value.ceil().clamp(0.0, f64::from(i32::MAX / 4)) as i32
}

#[allow(clippy::cast_precision_loss)]
fn to_f64(value: i64) -> f64 {
    value as f64
}

impl Floors {
    /// The region of `floor`, counting from 0, if it has one.
    pub(crate) fn region_of_floor(&self, floor: &Floor) -> Option<usize> {
        let region = usize::try_from(floor.region).ok()?.checked_sub(1)?;
        (region < self.regions.len()).then_some(region)
    }
}

impl Floors {
    /// Which regions count as part of the paths: the groups of regions
    /// linked to each other (across cell borders, or up a stair) that are
    /// large (a tenth of the largest group) or have a seed (a door, a marker)
    /// on them. Ground that is walled in, roofs and ledges that nobody
    /// climbs are small groups without a seed and are not among them.
    pub(crate) fn reached(&self) -> Vec<bool> {
        let count = self.regions.len();
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
        for floor in &self.all {
            let Some(own) = self.region_of_floor(floor) else {
                continue;
            };
            for beyond in floor.links.iter().flatten() {
                let Some(other) = self.region_of(*beyond) else {
                    continue;
                };
                if other != own
                    && let Some(list) = next.get_mut(own)
                {
                    list.push(other);
                }
            }
        }
        let mut group_of = vec![usize::MAX; count];
        let mut groups: Vec<(usize, bool, Vec<usize>)> = Vec::new();
        for start in 0..count {
            if group_of.get(start).copied() != Some(usize::MAX) {
                continue;
            }
            let number = groups.len();
            let (mut weight, mut seeded) = (0usize, false);
            let mut members = Vec::new();
            let mut stack = vec![start];
            while let Some(region) = stack.pop() {
                match group_of.get_mut(region) {
                    Some(slot) if *slot == usize::MAX => *slot = number,
                    _ => continue,
                }
                members.push(region);
                if let Some(known) = self.regions.get(region) {
                    weight += known.size;
                    seeded |= known.seeded;
                }
                stack.extend(next.get(region).into_iter().flatten().copied());
            }
            groups.push((weight, seeded, members));
        }
        let largest = groups
            .iter()
            .map(|(weight, _, _)| *weight)
            .max()
            .unwrap_or(0);
        let mut reached = vec![false; count];
        for (weight, seeded, members) in &groups {
            if *seeded || weight.saturating_mul(10) >= largest {
                for region in members {
                    if let Some(slot) = reached.get_mut(*region) {
                        *slot = true;
                    }
                }
            }
        }
        reached
    }
}

/// The number of the outside cell a coordinate counted in cells lies in.
#[allow(clippy::cast_possible_truncation)]
fn cell_number(value: f64) -> i32 {
    // Worlds lie within a few hundred cells of their origin.
    value.floor().clamp(-32_768.0, 32_767.0) as i32
}
