//! The floors and regions as they were made before they were made faster,
//! kept as the reference the quick versions are compared with: the same
//! input must give the same links, regions and floors taken away.

use super::connect::Joining;
use super::{DIRECTIONS, Floor, Floors, Region, SKY, cell_number, to_f64, whole_up, wooded};
use crate::forest::root as find;
use crate::navmesh_gen::Settings;
use crate::navmesh_gen::raster::Heightfield;

impl Floors {
    pub(super) fn reference_of(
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
                    if ceiling - span.max < agent {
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
        floors.reference_link(agent, climb);
        let wooded = if bridges {
            wooded::obstacle_share(&floors, settings)
        } else {
            Vec::new()
        };
        let before: Vec<[Option<u32>; 4]> = floors.all.iter().map(|floor| floor.links).collect();
        let radius = whole_up(settings.agent_radius / settings.cell);
        let clearance = floors.erode(radius);
        floors.reference_put_back_bridges(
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
            floors.reference_connect_groups(
                field,
                settings,
                &Joining {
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
        floors.reference_link(agent, climb);
        floors.reference_cut_regions(field, settings, cell_side);
        floors
    }

    pub(super) fn reference_link(&mut self, agent: i32, climb: i32) {
        let mut links: Vec<[Option<u32>; 4]> = Vec::with_capacity(self.all.len());
        for floor in &self.all {
            let mut found = [None; 4];
            if floor.alive {
                for (slot, (dx, dy)) in found.iter_mut().zip(DIRECTIONS) {
                    let Some((first, count)) = self.first_of(floor.x + dx, floor.y + dy) else {
                        continue;
                    };
                    let mut best: Option<(i32, u32)> = None;
                    for number in first..first.saturating_add(count) {
                        let Some(other) = self.get(number) else {
                            continue;
                        };
                        let room = floor.ceiling.min(other.ceiling) - floor.floor.max(other.floor);
                        let off = (other.floor - floor.floor).abs();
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
            }
            links.push(found);
        }
        for (floor, found) in self.all.iter_mut().zip(links) {
            floor.links = found;
        }
    }

    pub(super) fn reference_put_back_bridges(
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
        self.reference_link(self.agent, self.climb);
        self.reference_cut_regions(field, settings, cell_side);
        let mut group: Vec<usize> = (0..self.regions.len()).collect();
        for floor in &self.all {
            let Some(own) = self.region_of_floor(floor) else {
                continue;
            };
            for beyond in floor.links.iter().flatten() {
                if let Some(other) = self.region_of(*beyond) {
                    let (a, b) = (find(&mut group, own), find(&mut group, other));
                    if let Some(slot) = group.get_mut(a) {
                        *slot = b;
                    }
                }
            }
        }
        // For every floor, up to two groups within the steps taken so far.
        let mut label: Vec<[Option<usize>; 2]> = Vec::with_capacity(self.all.len());
        for floor in &self.all {
            let own = self
                .region_of_floor(floor)
                .filter(|_| floor.alive)
                .map(|region| find(&mut group, region));
            label.push([own, None]);
        }
        for _ in 0..reach {
            let seen = label.clone();
            for (number, floor) in self.all.iter().enumerate() {
                if floor.alive {
                    continue;
                }
                let Some(mine) = label.get_mut(number) else {
                    continue;
                };
                for beyond in before.get(number).into_iter().flatten().flatten() {
                    let Some(theirs) = usize::try_from(*beyond)
                        .ok()
                        .and_then(|beyond| seen.get(beyond))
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

    pub(super) fn reference_cut_regions(
        &mut self,
        field: &Heightfield,
        settings: &Settings,
        cell_side: Option<f64>,
    ) {
        let cell_of = |floor: &Floor| -> (i32, i32) {
            let Some(side) = cell_side else {
                return (0, 0);
            };
            let x = field.origin[0] + (to_f64(floor.x) + 0.5) * settings.cell;
            let y = field.origin[1] + (to_f64(floor.y) + 0.5) * settings.cell;
            (cell_number(x / side), cell_number(y / side))
        };
        let cells: Vec<(i32, i32)> = self.all.iter().map(cell_of).collect();
        // How many floors lie below each floor in its column.
        let mut layers: Vec<u8> = Vec::with_capacity(self.all.len());
        let mut below = 0u8;
        let mut column = (i64::MIN, i64::MIN);
        for floor in &self.all {
            if (floor.x, floor.y) != column {
                column = (floor.x, floor.y);
                below = 0;
            }
            layers.push(below);
            below = below.saturating_add(1);
        }
        let layer_of = |number: usize| layers.get(number).copied().unwrap_or(u8::MAX);
        let mut order: Vec<usize> = (0..self.all.len()).collect();
        order.sort_by_key(|number| (layer_of(*number), *number));
        let width = self.width;
        let column_of = |floor: &Floor| usize::try_from(floor.x + floor.y * width).unwrap_or(0);
        // The region that last took a floor of each column: a region has
        // only one floor in a column, so that regions do not lie over each
        // other seen from above.
        let mut owner: Vec<u32> = vec![0; usize::try_from(self.width * self.depth).unwrap_or(0)];
        let mut next = 1u32;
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
            let mut heap = std::collections::BinaryHeap::new();
            let mut sequence = 0u32;
            let mut size = 0usize;
            if let Some(floor) = self.all.get_mut(start) {
                floor.region = next;
                if let Some(slot) = owner.get_mut(column_of(floor)) {
                    *slot = next;
                }
            }
            heap.push(std::cmp::Reverse((layer_of(start), sequence, start)));
            while let Some(std::cmp::Reverse((_, _, number))) = heap.pop() {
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
                        sequence += 1;
                        heap.push(std::cmp::Reverse((
                            layer_of(neighbour),
                            sequence,
                            neighbour,
                        )));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navmesh_gen::{MARGIN, MOST_COLUMNS, Tri, units};

    /// A small deterministic generator of numbers, so that the scenes are the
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

        fn between(&mut self, low: u32, high: u32) -> f64 {
            f64::from(low + self.next(high - low + 1))
        }
    }

    fn quad(min: [f64; 2], max: [f64; 2], z: f64) -> Vec<Tri> {
        let (a, b, c, d) = (
            [min[0], min[1], z],
            [max[0], min[1], z],
            [max[0], max[1], z],
            [min[0], max[1], z],
        );
        vec![Tri { corners: [a, b, c] }, Tri { corners: [a, c, d] }]
    }

    fn block(min: [f64; 3], max: [f64; 3]) -> Vec<Tri> {
        let p = |x: usize, y: usize, z: usize| {
            [
                if x == 0 { min[0] } else { max[0] },
                if y == 0 { min[1] } else { max[1] },
                if z == 0 { min[2] } else { max[2] },
            ]
        };
        let face = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| {
            vec![Tri { corners: [a, b, c] }, Tri { corners: [a, c, d] }]
        };
        let mut all = Vec::new();
        all.extend(face(p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)));
        all.extend(face(p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)));
        all.extend(face(p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)));
        all.extend(face(p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)));
        all.extend(face(p(1, 1, 0), p(0, 1, 0), p(0, 1, 1), p(1, 1, 1)));
        all.extend(face(p(0, 1, 0), p(0, 0, 0), p(0, 0, 1), p(0, 1, 1)));
        all
    }

    /// A made-up place: ground, buildings with doorways in their walls, decks,
    /// stairs, a few boulders and, now and then, a wood of thin trunks.
    fn scene(dice: &mut Dice, west: f64) -> Vec<Tri> {
        let mut solids = quad([west, 0.0], [west + 1280.0, 1280.0], 0.0);
        for _ in 0..dice.next(7) {
            let (x, y) = (west + dice.between(40, 1000), dice.between(40, 1000));
            let (w, d, h) = (
                dice.between(40, 240),
                dice.between(40, 240),
                dice.between(30, 300),
            );
            solids.extend(block([x, y, 0.0], [x + w, y + d, h]));
        }
        for _ in 0..dice.next(4) {
            // A room: four walls, one with a doorway of some width.
            let (x, y) = (west + dice.between(100, 800), dice.between(100, 800));
            let (w, d) = (dice.between(160, 360), dice.between(160, 360));
            let gap = dice.between(24, 120);
            let half = (w - gap) / 2.0;
            solids.extend(block([x, y, 0.0], [x + half, y + 12.0, 200.0]));
            solids.extend(block([x + half + gap, y, 0.0], [x + w, y + 12.0, 200.0]));
            solids.extend(block([x, y + d, 0.0], [x + w, y + d + 12.0, 200.0]));
            solids.extend(block([x, y, 0.0], [x + 12.0, y + d, 200.0]));
            solids.extend(block([x + w, y, 0.0], [x + w + 12.0, y + d, 200.0]));
            if dice.next(2) == 0 {
                solids.extend(block([x, y, 190.0], [x + w + 12.0, y + d + 12.0, 200.0]));
            }
        }
        for _ in 0..dice.next(3) {
            // A deck with steps up to it.
            let (x, y) = (west + dice.between(60, 800), dice.between(60, 800));
            solids.extend(block([x, y, 156.0], [x + 200.0, y + 200.0, 160.0]));
            for step in 0..4u32 {
                let rise = f64::from(step + 1) * 40.0;
                let run = f64::from(step) * 30.0;
                solids.extend(block(
                    [x - 120.0 + run, y, 0.0],
                    [x - 90.0 + run, y + 80.0, rise],
                ));
            }
        }
        if dice.next(3) == 0 {
            for _ in 0..30 + dice.next(61) {
                let (x, y) = (west + dice.between(600, 1200), dice.between(600, 1200));
                solids.extend(block([x, y, 0.0], [x + 10.0, y + 10.0, 260.0]));
            }
        }
        solids
    }

    /// What `generate` does before it makes the floors.
    fn field_of(solids: &[Tri], min: [f64; 2], max: [f64; 2], rooted: bool) -> Option<Heightfield> {
        let settings = Settings::skyrim(16.0);
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for tri in solids {
            for corner in &tri.corners {
                low = low.min(corner[2]);
                high = high.max(corner[2]);
            }
        }
        let mut field = Heightfield::new(
            &settings,
            [min[0] - MARGIN, min[1] - MARGIN],
            [max[0] + MARGIN, max[1] + MARGIN],
            low - settings.height,
            high + settings.agent_height,
            MOST_COLUMNS,
        )?;
        field.add_all(&settings, solids);
        field.step_over_low_obstacles(units(settings.climb / settings.height));
        if rooted {
            field.bridge_gaps(
                units(settings.agent_height / settings.height),
                units(settings.climb / settings.height),
            );
        }
        Some(field)
    }

    /// Whether the quick floors are the old ones, for one place and way.
    fn same(
        solids: &[Tri],
        west: f64,
        cell_side: Option<f64>,
        rooted: bool,
        covered: bool,
        seeds: &[[f64; 3]],
        label: &str,
    ) -> bool {
        let settings = Settings::skyrim(16.0);
        let (min, max) = ([west, 0.0], [west + 1280.0, 1280.0]);
        let Some(field) = field_of(solids, min, max, rooted) else {
            return false;
        };
        let near_west = |at: [f64; 3]| at[0] < west + 300.0;
        let covering: Option<&dyn Fn([f64; 3]) -> bool> = covered.then_some(&near_west);
        let quick = Floors::of(&field, &settings, cell_side, covering, rooted, seeds);
        let old = Floors::reference_of(&field, &settings, cell_side, covering, rooted, seeds);
        assert_eq!(quick.all.len(), old.all.len(), "{label}: the floors");
        for (number, (new, was)) in quick.all.iter().zip(&old.all).enumerate() {
            assert_eq!(new, was, "{label}: floor {number}");
        }
        assert_eq!(quick.regions, old.regions, "{label}: the regions");
        !old.all.is_empty()
    }

    #[test]
    fn quick_floors_are_the_old_floors() {
        let mut dice = Dice(0x0BAD_CAFE);
        let mut with_floors = 0;
        let mut regions = 0;
        for case in 0..40 {
            // Half of the places straddle the border of two outside cells.
            let west = if case % 2 == 0 { 0.0 } else { 3584.0 };
            let solids = scene(&mut dice, west);
            let seeds: Vec<[f64; 3]> = (0..dice.next(4))
                .map(|_| [west + dice.between(20, 1200), dice.between(20, 1200), 0.0])
                .collect();
            for (cell_side, rooted, covered) in [
                (None, false, false),
                (Some(4096.0), false, false),
                (Some(4096.0), true, false),
                (None, true, false),
                (Some(4096.0), true, true),
                (None, false, true),
            ] {
                let label =
                    format!("case {case}, cells {cell_side:?}, rooted {rooted}, covered {covered}");
                if same(&solids, west, cell_side, rooted, covered, &seeds, &label) {
                    with_floors += 1;
                }
                regions += 1;
            }
        }
        assert!(
            with_floors * 10 >= regions * 9,
            "{with_floors} of {regions}"
        );
    }

    /// The time of the quick floors against the old ones on the same fields,
    /// alternating, the median of the runs of each. Run with `cargo test -p
    /// mallet-analysis --release --lib quick_floors_take_less_time --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn quick_floors_take_less_time() {
        use std::time::Instant;
        let settings = Settings::skyrim(16.0);
        let mut dice = Dice(0x0BAD_CAFE);
        let fields: Vec<Heightfield> = (0..6)
            .filter_map(|case| {
                let west = if case % 2 == 0 { 0.0 } else { 3584.0 };
                let solids = scene(&mut dice, west);
                field_of(&solids, [west, 0.0], [west + 1280.0, 1280.0], true)
            })
            .collect();
        let median = |mut times: Vec<u128>| {
            times.sort_unstable();
            times.get(times.len() / 2).copied().unwrap_or(0)
        };
        let (mut quick, mut old) = (Vec::new(), Vec::new());
        for _ in 0..9 {
            let started = Instant::now();
            for field in &fields {
                let _ = Floors::of(field, &settings, Some(4096.0), None, true, &[]);
            }
            quick.push(started.elapsed().as_micros());
            let started = Instant::now();
            for field in &fields {
                let _ = Floors::reference_of(field, &settings, Some(4096.0), None, true, &[]);
            }
            old.push(started.elapsed().as_micros());
        }
        println!(
            "{} fields, median of 9 alternating runs: quick {} us, old {} us",
            fields.len(),
            median(quick),
            median(old)
        );
    }
}
