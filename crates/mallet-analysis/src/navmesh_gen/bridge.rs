//! Floors where the world has a walkable surface that the columns lost.
//!
//! The columns of the heightfield are a few units wide, and what lies between
//! two floors can be too narrow to hold a floor of its own: the riser of a
//! stair is one column of a face too steep to walk, the crack between two
//! pieces of collision is a column with nothing in it, a threshold is a
//! stretch of two or three columns a character steps over. Such a gap leaves
//! the floors on both sides unlinked, and erosion and the paths made from
//! them fall apart there. A gap of up to [`MOST_COLUMNS`] columns between two
//! floors no more than a step apart in height is bridged where a character
//! fits through it: nothing in the way stands higher than a step within the
//! body's height, and the head has room. The surface that is there is made a
//! floor (a face too steep to walk, if its top is a step from both sides), or
//! one is made where there is none.

use super::raster::{Heightfield, Span, insert};

/// The most columns a gap may be that is bridged.
const MOST_COLUMNS: i64 = 3;

/// The most columns a gap may be where there is no surface at all within a
/// step of the way across: a crack, not a trench.
const MOST_COLUMNS_NO_GROUND: i64 = 2;

/// How far, in height units, the top of what is made a floor may lie beyond
/// the heights of the floors on both sides: a riser or a threshold lies
/// between them, a fence or a rock does not.
const SLACK: i32 = 2;

/// The fewest floors the smaller of two parts has that are bridged: a floor of a
/// few columns on a rock or a post is no way to anywhere.
const LEAST_PART: usize = 8;

/// The sky: the ceiling of the highest span.
const SKY: i32 = i32::MAX / 4;

/// What a bridge does to one column.
#[derive(Debug, Clone, Copy)]
enum Fill {
    /// The span at this place of the column is made walkable.
    Walk(usize),
    /// A floor is made at this height.
    Make(i32),
}

/// How many columns were changed, by what was done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Bridged {
    /// Spans made walkable.
    pub(crate) walked: usize,
    /// Floors made where the column had nothing at that height.
    pub(crate) made: usize,
}

impl Heightfield {
    /// Bridges the gaps of up to [`MOST_COLUMNS`] columns between floors,
    /// within a step of height `climb`, where a character of height `agent`
    /// fits (all in height units).
    pub(crate) fn bridge_gaps(&mut self, agent: i32, climb: i32) -> Bridged {
        let mut changes: Vec<(usize, Fill)> = Vec::new();
        let parts = self.parts(agent, climb);
        for y in 0..self.depth {
            for x in 0..self.width {
                for (dx, dy) in [(1i64, 0i64), (0, 1)] {
                    self.gaps_from(x, y, dx, dy, agent, climb, &parts, &mut changes);
                }
            }
        }
        changes.sort_by_key(|(column, fill)| {
            (
                *column,
                match fill {
                    Fill::Make(height) => (0, i64::from(*height)),
                    Fill::Walk(at) => (1, i64::try_from(*at).unwrap_or(0)),
                },
            )
        });
        changes.dedup_by_key(|(column, fill)| {
            (
                *column,
                match fill {
                    Fill::Make(height) => (0, i64::from(*height)),
                    Fill::Walk(at) => (1, i64::try_from(*at).unwrap_or(0)),
                },
            )
        });
        let mut done = Bridged::default();
        // Applied from the last to the first span of a column so that the
        // places of the spans of earlier changes stay what they were.
        for (column, fill) in changes.into_iter().rev() {
            let Some(spans) = self.columns.get_mut(column) else {
                continue;
            };
            match fill {
                Fill::Walk(at) => {
                    if let Some(span) = spans.get_mut(at)
                        && !span.walk
                    {
                        span.walk = true;
                        done.walked += 1;
                    }
                }
                Fill::Make(height) => {
                    insert(
                        spans,
                        Span {
                            min: height.saturating_sub(1),
                            max: height,
                            walk: true,
                            land: false,
                        },
                    );
                    done.made += 1;
                }
            }
        }
        done
    }

    /// The gaps that start at the floors of column `x`, `y` and run in the
    /// direction `dx`, `dy`.
    #[allow(clippy::too_many_arguments)]
    fn gaps_from(
        &self,
        x: i64,
        y: i64,
        dx: i64,
        dy: i64,
        agent: i32,
        climb: i32,
        parts: &Parts,
        changes: &mut Vec<(usize, Fill)>,
    ) {
        let near = self.spans(x, y);
        for (index, span) in near.iter().enumerate() {
            if !span.walk || ceiling_of(near, index) - span.max < agent {
                continue;
            }
            for gap in 1..=MOST_COLUMNS {
                let (bx, by) = (x + dx * (gap + 1), y + dy * (gap + 1));
                let far = self.spans(bx, by);
                for (other, beyond) in far.iter().enumerate() {
                    if !beyond.walk
                        || ceiling_of(far, other) - beyond.max < agent
                        || (beyond.max - span.max).abs() > climb
                    {
                        continue;
                    }
                    // Only what keeps two parts of the floors apart is bridged: a
                    // low thing in the middle of open ground is walked round.
                    if parts.of(self, x, y, index) == parts.of(self, bx, by, other) {
                        continue;
                    }
                    let (one, other_part) =
                        (parts.of(self, x, y, index), parts.of(self, bx, by, other));
                    if parts.size_of(one).min(parts.size_of(other_part)) < LEAST_PART {
                        continue;
                    }
                    if let Some(fills) =
                        self.cross(x, y, dx, dy, gap, (span.max, beyond.max), agent, climb)
                    {
                        for (column, fill) in fills {
                            changes.push((column, fill));
                        }
                    }
                }
            }
        }
    }

    /// What the `gap` columns between two floors (their heights `ends`) need
    /// to be crossed, or `None` where a character does not fit through. An
    /// empty list: they are crossed as they are.
    #[allow(clippy::too_many_arguments)]
    fn cross(
        &self,
        x: i64,
        y: i64,
        dx: i64,
        dy: i64,
        gap: i64,
        ends: (i32, i32),
        agent: i32,
        climb: i32,
    ) -> Option<Vec<(usize, Fill)>> {
        let mut fills = Vec::new();
        let mut before = ends.0;
        let mut needed = false;
        for step in 1..=gap {
            let (cx, cy) = (x + dx * step, y + dy * step);
            let spans = self.spans(cx, cy);
            let column = usize::try_from(cx + cy * self.width).ok()?;
            let share =
                f64::from(i32::try_from(step).ok()?) / f64::from(i32::try_from(gap + 1).ok()?);
            let along = f64::from(ends.0) + f64::from(ends.1 - ends.0) * share;
            let target = along_to_units(along);
            // The surface nearest to the way across within a step.
            let mut best: Option<(i32, usize)> = None;
            for (at, span) in spans.iter().enumerate() {
                let off = (span.max - target).abs();
                let between = span.max >= ends.0.min(ends.1) - SLACK
                    && span.max <= ends.0.max(ends.1) + SLACK;
                if off <= climb
                    && between
                    && (span.walk || !span.land)
                    && best.is_none_or(|(known, _)| off < known)
                {
                    best = Some((off, at));
                }
            }
            let (height, fill) = if let Some((_, at)) = best {
                let span = spans.get(at)?;
                (span.max, (!span.walk).then_some(Fill::Walk(at)))
            } else if gap > MOST_COLUMNS_NO_GROUND {
                return None;
            } else {
                (target, Some(Fill::Make(target)))
            };
            if (height - before).abs() > climb || (height - ends.1).abs() > climb * 2 {
                return None;
            }
            // Room for the body: nothing above the surface within the
            // character's height.
            let blocked = spans
                .iter()
                .any(|span| span.max > height && span.min < height + agent);
            if blocked {
                return None;
            }
            if let Some(fill) = fill {
                needed = true;
                fills.push((column, fill));
            }
            before = height;
        }
        ((before - ends.1).abs() <= climb && needed).then_some(fills)
    }
}

/// The ceiling of the span `index` of a column: the next span's lowest point.
fn ceiling_of(spans: &[Span], index: usize) -> i32 {
    spans.get(index + 1).map_or(SKY, |next| next.min)
}

/// A height as a whole unit.
#[allow(clippy::cast_possible_truncation)]
fn along_to_units(value: f64) -> i32 {
    value
        .round()
        .clamp(f64::from(i32::MIN / 2), f64::from(i32::MAX / 2)) as i32
}

/// The parts the floors of a heightfield fall into: floors in neighbouring
/// columns a step apart with room for a character are one part.
struct Parts {
    /// The number of the first span of each column.
    first: Vec<usize>,
    /// The part of every span.
    part: Vec<usize>,
    /// How many floors each part has, by the number of its root.
    size: std::collections::HashMap<usize, usize>,
}

impl Parts {
    /// The part of span `index` of column `x`, `y`.
    fn of(&self, field: &Heightfield, x: i64, y: i64, index: usize) -> usize {
        usize::try_from(x + y * field.width)
            .ok()
            .and_then(|column| self.first.get(column))
            .and_then(|first| self.part.get(first + index))
            .copied()
            .unwrap_or(usize::MAX)
    }
}

impl Heightfield {
    /// The parts of the floors (see [`Parts`]).
    fn parts(&self, agent: i32, climb: i32) -> Parts {
        let mut first = Vec::with_capacity(self.columns.len());
        let mut total = 0usize;
        for spans in &self.columns {
            first.push(total);
            total += spans.len();
        }
        let mut parent: Vec<usize> = (0..total).collect();
        let is_floor = |spans: &[Span], index: usize| {
            spans
                .get(index)
                .is_some_and(|span| span.walk && ceiling_of(spans, index) - span.max >= agent)
        };
        for y in 0..self.depth {
            for x in 0..self.width {
                let near = self.spans(x, y);
                let Some(&base) = usize::try_from(x + y * self.width)
                    .ok()
                    .and_then(|column| first.get(column))
                else {
                    continue;
                };
                for (dx, dy) in [(1i64, 0i64), (0, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= self.width || ny >= self.depth {
                        continue;
                    }
                    let far = self.spans(nx, ny);
                    let Some(&other_base) = usize::try_from(nx + ny * self.width)
                        .ok()
                        .and_then(|column| first.get(column))
                    else {
                        continue;
                    };
                    for (i, span) in near.iter().enumerate() {
                        if !is_floor(near, i) {
                            continue;
                        }
                        for (j, beyond) in far.iter().enumerate() {
                            if !is_floor(far, j) || (beyond.max - span.max).abs() > climb {
                                continue;
                            }
                            let room = ceiling_of(near, i).min(ceiling_of(far, j))
                                - span.max.max(beyond.max);
                            if room >= agent {
                                let (a, b) = (
                                    find(&mut parent, base + i),
                                    find(&mut parent, other_base + j),
                                );
                                if let Some(slot) = parent.get_mut(a) {
                                    *slot = b;
                                }
                            }
                        }
                    }
                }
            }
        }
        let part: Vec<usize> = (0..total).map(|number| find(&mut parent, number)).collect();
        let mut size: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for root in &part {
            *size.entry(*root).or_insert(0) += 1;
        }
        Parts { first, part, size }
    }
}

/// The part `at` belongs to, in a forest kept as parents.
fn find(parent: &mut [usize], mut at: usize) -> usize {
    while let Some(&up) = parent.get(at) {
        if up == at {
            break;
        }
        let grand = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(at) {
            *slot = grand;
        }
        at = grand;
    }
    at
}

impl Parts {
    /// How many floors the part `root` has.
    fn size_of(&self, root: usize) -> usize {
        self.size.get(&root).copied().unwrap_or(0)
    }
}
