//! Ground the game's paths leave out because it is broken up by many small
//! things standing on it: a wood, a field of boulders.
//!
//! A column with no floor at all is *blocked*. Blocked columns that touch
//! each other make a *thing*; a small one (a tree, a rock) is an obstacle, a
//! large one (a house, a cliff, the edge of the world) is not. A floor with
//! obstacles on more than a share of the ground around it lies in a wood.

use super::Settings;
use super::field::Floors;

/// For every floor of `floors`, which share of the columns within
/// [`Settings::wood_radius`] of it are obstacles: blocked columns that,
/// together with the blocked columns they touch, take up at most
/// [`Settings::wood_thing`] and do not reach the border of the heightfield.
/// Nothing (an empty list) where woods are not left out.
pub(crate) fn obstacle_share(floors: &Floors, settings: &Settings) -> Vec<f64> {
    if settings.wood_share <= 0.0 {
        return Vec::new();
    }
    let radius = usize::try_from(whole_up(settings.wood_radius / settings.cell)).unwrap_or(0);
    let most = usize::try_from(whole_up(
        settings.wood_thing / (settings.cell * settings.cell),
    ))
    .unwrap_or(0);
    let (Ok(w), Ok(d)) = (usize::try_from(floors.width), usize::try_from(floors.depth)) else {
        return vec![0.0; floors.all.len()];
    };
    let obstacle = obstacles(floors, w, d, most);
    // Counts of obstacles in every rectangle from the origin: an integral
    // image.
    let stride = w + 1;
    let mut sums = vec![0u32; stride * (d + 1)];
    for y in 0..d {
        for x in 0..w {
            let value = u32::from(obstacle.get(x + y * w).copied().unwrap_or(false));
            let sum = value
                + sums.get(y * stride + x + 1).copied().unwrap_or(0)
                + sums.get((y + 1) * stride + x).copied().unwrap_or(0)
                - sums.get(y * stride + x).copied().unwrap_or(0);
            if let Some(slot) = sums.get_mut((y + 1) * stride + x + 1) {
                *slot = sum;
            }
        }
    }
    let sum_at = |x: usize, y: usize| sums.get(y * stride + x).copied().unwrap_or(0);
    floors
        .all
        .iter()
        .map(|floor| {
            let (Ok(x), Ok(y)) = (usize::try_from(floor.x), usize::try_from(floor.y)) else {
                return 0.0;
            };
            let (x0, y0) = (x.saturating_sub(radius), y.saturating_sub(radius));
            let (x1, y1) = ((x + radius + 1).min(w), (y + radius + 1).min(d));
            let area = (x1 - x0) * (y1 - y0);
            let count = sum_at(x1, y1) + sum_at(x0, y0) - sum_at(x0, y1) - sum_at(x1, y0);
            if area == 0 {
                0.0
            } else {
                f64::from(count) / f64::from(u32::try_from(area).unwrap_or(u32::MAX))
            }
        })
        .collect()
}

/// Which columns of the `w` by `d` field are obstacles: blocked, and part of a
/// thing of at most `most` columns that does not reach the border.
fn obstacles(floors: &Floors, w: usize, d: usize, most: usize) -> Vec<bool> {
    let blocked: Vec<bool> = (0..w * d)
        .map(|index| {
            let (x, y) = (index % w, index / w);
            floors
                .column(i64::try_from(x).unwrap_or(0), i64::try_from(y).unwrap_or(0))
                .is_empty()
        })
        .collect();
    let mut obstacle = vec![false; w * d];
    let mut seen = vec![false; w * d];
    for start in 0..w * d {
        if !blocked.get(start).copied().unwrap_or(false) || seen.get(start).copied().unwrap_or(true)
        {
            continue;
        }
        let mut members = vec![start];
        let mut at_border = false;
        let mut next = 0;
        if let Some(slot) = seen.get_mut(start) {
            *slot = true;
        }
        while let Some(&index) = members.get(next) {
            next += 1;
            let (x, y) = (index % w, index / w);
            if x == 0 || y == 0 || x + 1 == w || y + 1 == d {
                at_border = true;
            }
            let mut near = Vec::with_capacity(4);
            if x > 0 {
                near.push(index - 1);
            }
            if y > 0 {
                near.push(index - w);
            }
            if x + 1 < w {
                near.push(index + 1);
            }
            if y + 1 < d {
                near.push(index + w);
            }
            for other in near {
                if blocked.get(other).copied().unwrap_or(false)
                    && !seen.get(other).copied().unwrap_or(true)
                {
                    if let Some(slot) = seen.get_mut(other) {
                        *slot = true;
                    }
                    members.push(other);
                }
            }
        }
        if !at_border && members.len() <= most {
            for index in members {
                if let Some(slot) = obstacle.get_mut(index) {
                    *slot = true;
                }
            }
        }
    }
    obstacle
}

/// A float rounded up to a whole number, not below 0.
#[allow(clippy::cast_possible_truncation)]
fn whole_up(value: f64) -> i32 {
    value.ceil().clamp(0.0, f64::from(i32::MAX / 4)) as i32
}
