//! The first step of the generator: the solid world as a heightfield.
//!
//! The world is cut into columns [`Settings::cell`] wide, and each column
//! holds the stretches of height that are solid there (its *spans*), as
//! Recast does. A triangle is clipped to every column it covers and adds
//! the span between the lowest and highest point left of it. A span whose
//! top is a face that points up no steeper than characters walk is
//! *walkable*: one can stand on it.

use super::{Settings, Tri};

/// Spans whose tops lie within this many height units are one surface when
/// they overlap: the walkable flag of either is kept.
const MERGE: i32 = 1;

/// A solid stretch of one column, in units of [`Settings::height`] above
/// the heightfield's floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    /// The lowest solid height.
    pub(crate) min: i32,
    /// The highest solid height: the floor one stands on.
    pub(crate) max: i32,
    /// Whether one can stand on the top.
    pub(crate) walk: bool,
    /// Whether the top is a piece of the game's land, not of a model.
    pub(crate) land: bool,
}

/// The solid world in columns.
pub(crate) struct Heightfield {
    /// How many columns west to east.
    pub(crate) width: i64,
    /// How many columns south to north.
    pub(crate) depth: i64,
    /// The west and south edge, in game units.
    pub(crate) origin: [f64; 2],
    /// The height of height unit 0, in game units.
    pub(crate) floor: f64,
    /// The spans of each column, lowest first; column `x + y * width`.
    pub(crate) columns: Vec<Vec<Span>>,
    cell: f64,
    height: f64,
    /// The height beyond which a span counts as sky and is cut off.
    top: i32,
}

impl Heightfield {
    /// An empty heightfield over the box from `min` to `max` (east and
    /// north), with `floor` and `ceiling` the heights of the lowest and
    /// highest thing to be stored. `None` where it would hold more than
    /// `most` columns or has no size.
    pub(crate) fn new(
        settings: &Settings,
        min: [f64; 2],
        max: [f64; 2],
        floor: f64,
        ceiling: f64,
        most: usize,
    ) -> Option<Self> {
        let cell = settings.cell;
        let first = [(min[0] / cell).floor(), (min[1] / cell).floor()];
        let last = [(max[0] / cell).ceil(), (max[1] / cell).ceil()];
        let width = whole(last[0] - first[0]);
        let depth = whole(last[1] - first[1]);
        if width < 1 || depth < 1 {
            return None;
        }
        let count = usize::try_from(width.checked_mul(depth)?).ok()?;
        if count > most {
            return None;
        }
        Some(Self {
            width,
            depth,
            origin: [first[0] * cell, first[1] * cell],
            floor,
            columns: vec![Vec::new(); count],
            cell,
            height: settings.height,
            top: narrow(
                whole((ceiling - floor) / settings.height).clamp(1, i64::from(i32::MAX / 2)),
            ),
        })
    }

    /// The height unit that `z` falls in.
    pub(crate) fn unit(&self, z: f64) -> i32 {
        narrow(whole(((z - self.floor) / self.height).floor()).clamp(0, i64::from(self.top)))
    }

    /// The height in game units of the top of height unit `unit`.
    pub(crate) fn z_of(&self, unit: i32) -> f64 {
        self.floor + f64::from(unit) * self.height
    }

    /// The column that contains the point `x`, `y`, if it lies in the
    /// heightfield.
    pub(crate) fn column_at(&self, x: f64, y: f64) -> Option<(i64, i64)> {
        let column = whole(((x - self.origin[0]) / self.cell).floor());
        let row = whole(((y - self.origin[1]) / self.cell).floor());
        (column >= 0 && column < self.width && row >= 0 && row < self.depth)
            .then_some((column, row))
    }

    /// The column numbers of the west and south edge, counted from the
    /// world's origin: columns of two heightfields line up where these do.
    pub(crate) fn column_origin(&self) -> [i64; 2] {
        [
            whole((self.origin[0] / self.cell).round()),
            whole((self.origin[1] / self.cell).round()),
        ]
    }

    /// The spans of the column `x`, `y`.
    pub(crate) fn spans(&self, x: i64, y: i64) -> &[Span] {
        if x < 0 || y < 0 || x >= self.width || y >= self.depth {
            return &[];
        }
        usize::try_from(x + y * self.width)
            .ok()
            .and_then(|index| self.columns.get(index))
            .map_or(&[], Vec::as_slice)
    }

    /// Adds `tri` to the heightfield: its span in every column it covers.
    pub(crate) fn add(&mut self, settings: &Settings, tri: &Tri) {
        let corners = tri.corners;
        let land = is_land(&corners, settings.land_grid);
        let walk = walkable(
            &corners,
            if land {
                settings.land_slope
            } else {
                settings.slope
            },
            settings.both_ways,
        );
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for corner in &corners {
            low = [low[0].min(corner[0]), low[1].min(corner[1])];
            high = [high[0].max(corner[0]), high[1].max(corner[1])];
        }
        let from = [
            whole(((low[0] - self.origin[0]) / self.cell).floor()).max(0),
            whole(((low[1] - self.origin[1]) / self.cell).floor()).max(0),
        ];
        let to = [
            whole(((high[0] - self.origin[0]) / self.cell).floor()).min(self.width - 1),
            whole(((high[1] - self.origin[1]) / self.cell).floor()).min(self.depth - 1),
        ];
        if from[0] > to[0] || from[1] > to[1] {
            return;
        }
        for row in from[1]..=to[1] {
            let south = self.origin[1] + to_f64(row) * self.cell;
            let strip = clip(&clip(&corners, 1, south, true), 1, south + self.cell, false);
            if strip.len() < 3 {
                continue;
            }
            for column in from[0]..=to[0] {
                let west = self.origin[0] + to_f64(column) * self.cell;
                let piece = clip(&clip(&strip, 0, west, true), 0, west + self.cell, false);
                if piece.len() < 3 {
                    continue;
                }
                let (mut lowest, mut highest) = (f64::MAX, f64::MIN);
                for point in &piece {
                    lowest = lowest.min(point[2]);
                    highest = highest.max(point[2]);
                }
                let min = self.unit(lowest);
                let max = self.unit(highest).max(min.saturating_add(1)).min(self.top);
                if max <= min {
                    continue;
                }
                if let Some(spans) = usize::try_from(column + row * self.width)
                    .ok()
                    .and_then(|index| self.columns.get_mut(index))
                {
                    insert(
                        spans,
                        Span {
                            min,
                            max,
                            walk,
                            land,
                        },
                    );
                }
            }
        }
    }

    /// Marks a span that a character could step onto from the walkable
    /// one below as walkable too: a low obstacle (a kerb, a threshold) is
    /// no wall.
    pub(crate) fn step_over_low_obstacles(&mut self, climb: i32) {
        for spans in &mut self.columns {
            let mut below: Option<(bool, i32)> = None;
            for span in spans.iter_mut() {
                if let Some((walk, top)) = below
                    && !span.walk
                    && walk
                    && span.max - top <= climb
                {
                    span.walk = true;
                }
                below = Some((span.walk, span.max));
            }
        }
    }
}

/// Whether a triangle is a piece of the game's land: half of a square of
/// `grid` units on a side, axis-aligned, with its corners on the grid (the
/// height grid is the only thing in the game laid out so). A model whose
/// corners happen to lie on the grid is a different shape and stays a model.
pub(crate) fn is_land(corners: &[[f64; 3]; 3], grid: f64) -> bool {
    if grid <= 0.0 {
        return false;
    }
    let on_grid = |value: f64| (value / grid).fract() == 0.0;
    if !corners
        .iter()
        .all(|corner| on_grid(corner[0]) && on_grid(corner[1]))
    {
        return false;
    }
    let [a, b, c] = *corners;
    let (low, high) = corners
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(low, high), corner| {
            (
                [low[0].min(corner[0]), low[1].min(corner[1])],
                [high[0].max(corner[0]), high[1].max(corner[1])],
            )
        });
    let twice = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs();
    (high[0] - low[0] - grid).abs() < 1e-6
        && (high[1] - low[1] - grid).abs() < 1e-6
        && (twice - grid * grid).abs() < 1e-6
}

/// Whether a face with these corners is a floor: it points up (or either
/// way, where the settings say models are drawn both ways) no steeper than
/// the walkable slope.
#[allow(clippy::many_single_char_names)]
fn walkable(corners: &[[f64; 3]; 3], slope: f64, both_ways: bool) -> bool {
    let [a, b, c] = *corners;
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if length < 1e-9 {
        return false;
    }
    let up = normal[2] / length;
    let up = if both_ways { up.abs() } else { up };
    up >= slope.to_radians().cos()
}

/// Adds `new` to the spans of a column, which stay sorted and apart.
pub(crate) fn insert(spans: &mut Vec<Span>, mut new: Span) {
    let mut at = 0;
    while let Some(span) = spans.get(at).copied() {
        if span.max < new.min {
            at += 1;
            continue;
        }
        if span.min > new.max {
            break;
        }
        // They overlap or touch: one span, of the higher top's kind.
        let (walk, land) = if (span.max - new.max).abs() <= MERGE {
            (span.walk || new.walk, span.land && new.land)
        } else if span.max > new.max {
            (span.walk, span.land)
        } else {
            (new.walk, new.land)
        };
        new = Span {
            min: new.min.min(span.min),
            max: new.max.max(span.max),
            walk,
            land,
        };
        spans.remove(at);
    }
    spans.insert(at, new);
}

/// The polygon `points` cut at `value` along `axis`: what lies at or above
/// it with `keep_above`, else what lies at or below.
pub(crate) fn clip(
    points: &[[f64; 3]],
    axis: usize,
    value: f64,
    keep_above: bool,
) -> Vec<[f64; 3]> {
    let inside = |point: &[f64; 3]| {
        let at = point.get(axis).copied().unwrap_or(0.0);
        if keep_above { at >= value } else { at <= value }
    };
    let mut out = Vec::with_capacity(points.len() + 2);
    for (index, current) in points.iter().enumerate() {
        let Some(next) = points.get((index + 1) % points.len()) else {
            continue;
        };
        let (here, there) = (inside(current), inside(next));
        if here {
            out.push(*current);
        }
        if here != there {
            let from = current.get(axis).copied().unwrap_or(0.0);
            let to = next.get(axis).copied().unwrap_or(0.0);
            let share = if (to - from).abs() < 1e-12 {
                0.0
            } else {
                (value - from) / (to - from)
            };
            out.push([
                current[0] + (next[0] - current[0]) * share,
                current[1] + (next[1] - current[1]) * share,
                current[2] + (next[2] - current[2]) * share,
            ]);
        }
    }
    out
}

/// A float as a whole number, saturating.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i64 {
    if value.is_nan() {
        0
    } else {
        value.clamp(-9.0e15, 9.0e15) as i64
    }
}

/// A whole number that was clamped to the range of an `i32`.
fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

#[allow(clippy::cast_precision_loss)]
fn to_f64(value: i64) -> f64 {
    // Column numbers are far below 2^52.
    value as f64
}
