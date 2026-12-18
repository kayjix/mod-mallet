//! Tiles: how the cells of a place are cut up for the workers, and in
//! which order tiles are repaired (ADR 0124).
//!
//! A tile owns `size` x `size` cells and reads one more ring of cells
//! around them (the halo). Detecting only reads, so every tile may run at
//! once. Repairing writes, so tiles are given a colour in a 2x2 checkerboard:
//! tiles of one colour never touch each other and run together, the colours
//! one after the other, each tile in a fixed order. Equal input then gives
//! equal bytes, whatever the number of threads.

use super::pool::{Control, run_indexed};
use super::snapshot::{Cell, PlaceKey};

/// The edge of a tile in cells when nothing else is asked. Measured as the
/// cheapest per cell that still holds a repair (seams of 48 to 160 units,
/// building boxes of one or two cells).
pub const DEFAULT_TILE_SIZE: u32 = 4;

/// The smallest and the largest edge a tile may have. Two is what the
/// checkerboard needs for same-coloured tiles never to share a halo.
pub const TILE_SIZES: std::ops::RangeInclusive<u32> = 2..=16;

/// The rings of cells a tile reads around the cells it owns.
pub const HALO: i32 = 1;

/// A tile: which place, and its column and row among the tiles.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct TileId {
    /// Where the tile lies.
    pub place: PlaceKey,
    /// Its column.
    pub x: i32,
    /// Its row.
    pub y: i32,
}

/// An edge length held to what is allowed.
#[must_use]
pub fn clamp_size(size: u32) -> u32 {
    size.clamp(*TILE_SIZES.start(), *TILE_SIZES.end())
}

/// The tile of `place` that owns `cell`. An interior cell is a tile of its
/// own.
#[must_use]
pub fn tile_of(place: &PlaceKey, cell: Cell, size: u32) -> TileId {
    if place.is_interior() {
        return TileId {
            place: place.clone(),
            x: 0,
            y: 0,
        };
    }
    let size = i32::try_from(clamp_size(size)).unwrap_or(4);
    TileId {
        place: place.clone(),
        x: cell.0.div_euclid(size),
        y: cell.1.div_euclid(size),
    }
}

/// The colour of a tile in the 2x2 checkerboard, `0` to `3`.
#[must_use]
pub fn colour(tile: &TileId) -> u8 {
    let column = u8::from(tile.x.rem_euclid(2) == 1);
    let row = u8::from(tile.y.rem_euclid(2) == 1);
    column + 2 * row
}

/// The work of repairing one tile, given what is finished so far.
pub type RepairWork<'a, T, R> = dyn Fn(&RepairJob<T>, &[(TileId, R)]) -> R + Sync + 'a;

/// One tile to repair.
#[derive(Debug, Clone)]
pub struct RepairJob<T> {
    /// The tile.
    pub tile: TileId,
    /// Lower goes first among tiles of one colour.
    pub priority: i32,
    /// What the repair needs to know.
    pub payload: T,
}

/// The order tiles are repaired in: by colour, then priority, then place,
/// column and row. The same jobs always give the same order.
#[must_use]
pub fn repair_order<T>(jobs: &[RepairJob<T>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by(|&a, &b| {
        let key = |index: usize| {
            jobs.get(index)
                .map(|job| (colour(&job.tile), job.priority, job.tile.clone()))
        };
        key(a).cmp(&key(b))
    });
    order
}

/// Repairs `jobs` colour by colour. Within a colour the tiles run on up to
/// `workers` threads; the next colour starts when the last tile of the
/// colour before has finished, and `work` is shown everything finished so
/// far (in the fixed order), so a finished tile is a fixed edge for the
/// next. Returns the results in the fixed order, `None` for a tile that did
/// not run (the run was cancelled) or whose work failed.
pub fn run_repairs<T: Sync, R: Send + Sync + Clone>(
    jobs: &[RepairJob<T>],
    workers: usize,
    low_priority: bool,
    control: &Control,
    work: &RepairWork<'_, T, R>,
) -> Vec<(TileId, Option<R>)> {
    let order = repair_order(jobs);
    let mut out: Vec<(TileId, Option<R>)> = Vec::with_capacity(order.len());
    let mut done: Vec<(TileId, R)> = Vec::new();
    let mut start = 0;
    while start < order.len() {
        let first = order
            .get(start)
            .and_then(|&index| jobs.get(index))
            .map(|job| colour(&job.tile));
        let mut end = start;
        while end < order.len()
            && order
                .get(end)
                .and_then(|&index| jobs.get(index))
                .map(|job| colour(&job.tile))
                == first
        {
            end += 1;
        }
        let round: Vec<&RepairJob<T>> = order
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .filter_map(|&index| jobs.get(index))
            .collect();
        let before: &[(TileId, R)] = &done;
        let results = run_indexed(round.len(), workers, low_priority, control, &|index| {
            round.get(index).map(|job| work(job, before))
        });
        for (job, result) in round.iter().zip(results) {
            let result = result.flatten();
            if let Some(result) = &result {
                done.push((job.tile.clone(), result.clone()));
            }
            out.push((job.tile.clone(), result));
        }
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> PlaceKey {
        PlaceKey::World("Tamriel".to_owned())
    }

    fn job(x: i32, y: i32, priority: i32) -> RepairJob<()> {
        RepairJob {
            tile: TileId {
                place: world(),
                x,
                y,
            },
            priority,
            payload: (),
        }
    }

    #[test]
    fn cells_belong_to_the_tile_that_owns_them() {
        let tile = |cell| tile_of(&world(), cell, 4);
        assert_eq!((tile((0, 0)).x, tile((0, 0)).y), (0, 0));
        assert_eq!((tile((3, 3)).x, tile((3, 3)).y), (0, 0));
        assert_eq!((tile((4, 0)).x, tile((4, 0)).y), (1, 0));
        assert_eq!((tile((-1, -1)).x, tile((-1, -1)).y), (-1, -1));
        assert_eq!((tile((-4, -5)).x, tile((-4, -5)).y), (-1, -2));
        let inside = tile_of(&PlaceKey::Interior("x".to_owned()), (7, 9), 4);
        assert_eq!((inside.x, inside.y), (0, 0));
    }

    #[test]
    fn sizes_are_held_to_what_is_allowed() {
        assert_eq!(clamp_size(0), 2);
        assert_eq!(clamp_size(1000), 16);
        assert_eq!(clamp_size(4), 4);
    }

    #[test]
    fn tiles_of_one_colour_never_touch() {
        for size in [2u32, 4, 6] {
            let cells_of = |tile: &TileId| {
                let size = i32::try_from(size).unwrap_or(2);
                (
                    tile.x * size - HALO,
                    tile.y * size - HALO,
                    tile.x * size + size - 1 + HALO,
                    tile.y * size + size - 1 + HALO,
                )
            };
            let tiles: Vec<TileId> = (-3..3)
                .flat_map(|x| {
                    (-3..3).map(move |y| TileId {
                        place: world(),
                        x,
                        y,
                    })
                })
                .collect();
            for a in &tiles {
                for b in &tiles {
                    if a == b || colour(a) != colour(b) {
                        continue;
                    }
                    let (a, b) = (cells_of(a), cells_of(b));
                    // The reads, halo included, share no cell.
                    let apart = a.2 < b.0 || b.2 < a.0 || a.3 < b.1 || b.3 < a.1;
                    assert!(apart, "size {size}: {a:?} and {b:?} overlap");
                }
            }
        }
    }

    #[test]
    fn the_order_is_colour_priority_column_row_whatever_the_input() {
        let jobs = vec![
            job(1, 1, 0),
            job(0, 0, 5),
            job(2, 0, 0),
            job(4, 0, 0),
            job(1, 0, 0),
            job(0, 2, -1),
        ];
        let mut shuffled = jobs.clone();
        shuffled.reverse();
        let names = |jobs: &[RepairJob<()>]| -> Vec<(i32, i32)> {
            repair_order(jobs)
                .into_iter()
                .filter_map(|i| jobs.get(i))
                .map(|j| (j.tile.x, j.tile.y))
                .collect()
        };
        assert_eq!(names(&jobs), names(&shuffled));
        // Colour 0 first (even column, even row), by priority: (0,2) at -1
        // before the others at 0 and 5.
        assert_eq!(
            names(&jobs),
            vec![(0, 2), (2, 0), (4, 0), (0, 0), (1, 0), (1, 1)]
        );
    }

    #[test]
    fn repairs_give_the_same_bytes_on_one_and_many_threads() {
        let jobs: Vec<RepairJob<u32>> = (0..6)
            .flat_map(|x| (0..6).map(move |y| (x, y)))
            .map(|(x, y)| RepairJob {
                tile: TileId {
                    place: world(),
                    x,
                    y,
                },
                priority: (x * 7 + y * 3) % 4,
                payload: u32::try_from(x * 10 + y).unwrap_or(0),
            })
            .collect();
        // Each tile's result depends on what was finished before it.
        let work = |job: &RepairJob<u32>, done: &[(TileId, u64)]| -> u64 {
            done.iter().map(|(_, value)| *value).sum::<u64>() % 1_000_003 + u64::from(job.payload)
        };
        let control = Control::new();
        let serial = run_repairs(&jobs, 1, false, &control, &work);
        let parallel = run_repairs(&jobs, 8, false, &control, &work);
        assert_eq!(serial, parallel);
        assert_eq!(serial.len(), 36);
        assert!(serial.iter().all(|(_, result)| result.is_some()));
    }

    #[test]
    fn a_cancelled_repair_leaves_the_rest_unrun() {
        let jobs: Vec<RepairJob<()>> = (0..4).map(|x| job(x, 0, 0)).collect();
        let control = Control::new();
        control.cancel();
        let out = run_repairs(&jobs, 2, false, &control, &|_, _| 1u8);
        assert_eq!(out.len(), 4);
        assert!(out.iter().all(|(_, r)| r.is_none()));
    }
}
