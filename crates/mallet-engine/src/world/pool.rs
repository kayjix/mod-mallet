//! The workers: how many, how they are started and how they are stopped
//! (ADR 0124).
//!
//! There is no pool that lives on: [`run_indexed`] starts its threads when a
//! batch of work starts and joins them when it ends; nothing waits in the
//! background, and nothing starts by itself.

use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

/// How many cores a run may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Cores {
    /// Two: for a machine that is also used for something else.
    Few,
    /// Half of the logical cores. The default.
    #[default]
    Half,
    /// Every core. Only when the user asks for it.
    All,
    /// A number the user chose, at least one and at most all.
    Exact(u32),
}

/// What one worker needs beside the shared read, in megabytes: the
/// measured 70 to 110 for a tile of 4x4 cells, rounded up.
pub const MEGABYTES_PER_WORKER: u64 = 110;

impl Cores {
    /// How many threads this means on a machine with `logical` cores.
    #[must_use]
    pub fn threads(self, logical: usize) -> usize {
        let logical = logical.max(1);
        match self {
            Self::Few => 2.min(logical),
            Self::Half => (logical / 2).max(1),
            Self::All => logical,
            Self::Exact(number) => usize::try_from(number).unwrap_or(1).clamp(1, logical),
        }
    }
}

/// The number of workers for a run: the cores asked for, held back by the
/// memory there is for them.
///
/// `budget_megabytes` is what the run may use at all (`None`: no limit),
/// `read_megabytes` what the one shared read already holds, and `work` how
/// many items there are to do, since more workers than items are idle.
#[must_use]
pub fn worker_count(
    cores: Cores,
    logical: usize,
    budget_megabytes: Option<u64>,
    read_megabytes: u64,
    work: usize,
) -> usize {
    let mut workers = cores.threads(logical);
    if let Some(budget) = budget_megabytes {
        let room = budget.saturating_sub(read_megabytes) / MEGABYTES_PER_WORKER;
        workers = workers.min(usize::try_from(room).unwrap_or(usize::MAX));
    }
    workers.min(work).max(1)
}

/// The logical cores of this machine.
#[must_use]
pub fn logical_cores() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// The switches the user's buttons turn: stop, pause, go on.
#[derive(Debug, Default)]
pub struct Control {
    cancelled: AtomicBool,
    paused: Mutex<bool>,
    wake: Condvar,
}

impl Control {
    /// A control that is neither stopped nor paused.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the run to stop after the items being worked on. What was
    /// finished stays finished.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        // Taking the lock first: a worker between its check and its wait
        // holds it, so the wake-up cannot fall into that gap.
        drop(self.paused.lock());
        self.wake.notify_all();
    }

    /// Asks the workers to wait before starting their next item.
    pub fn pause(&self) {
        if let Ok(mut paused) = self.paused.lock() {
            *paused = true;
        }
    }

    /// Lets the workers go on.
    pub fn resume(&self) {
        if let Ok(mut paused) = self.paused.lock() {
            *paused = false;
        }
        self.wake.notify_all();
    }

    /// Whether the run was asked to stop.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Whether the workers are asked to wait.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused.lock().is_ok_and(|paused| *paused)
    }

    /// Where a worker stops between two items: waits while paused and says
    /// whether to go on (`false` once the run is cancelled).
    pub fn checkpoint(&self) -> bool {
        let Ok(mut paused) = self.paused.lock() else {
            return !self.is_cancelled();
        };
        while *paused && !self.is_cancelled() {
            paused = match self.wake.wait(paused) {
                Ok(paused) => paused,
                Err(_) => return !self.is_cancelled(),
            };
        }
        !self.is_cancelled()
    }
}

/// Runs `work(index)` for the indexes `0..count`, on `workers` threads,
/// each taking the next index in order. Returns the results by index: `None`
/// for an item that was not started (the run was cancelled) or whose work
/// failed. With `low_priority` the threads it starts ask the system for the
/// lowest priority, so that the game and the window stay smooth; with one
/// worker the work runs on the caller's thread, whose priority is left as
/// the caller set it.
pub fn run_indexed<R: Send>(
    count: usize,
    workers: usize,
    low_priority: bool,
    control: &Control,
    work: &(dyn Fn(usize) -> R + Sync),
) -> Vec<Option<R>> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..count).map(|_| None).collect());
    // `own_thread`: the worker runs on a thread started here, so lowering its
    // priority touches nothing else. On the caller's thread the caller's own
    // priority stays (the caller decides it for itself).
    let worker = |own_thread: bool| {
        if low_priority && own_thread {
            // Where the system does not allow it the thread simply keeps its
            // priority.
            let _ =
                thread_priority::set_current_thread_priority(thread_priority::ThreadPriority::Min);
        }
        loop {
            if !control.checkpoint() {
                break;
            }
            let index = next.fetch_add(1, Ordering::SeqCst);
            if index >= count {
                break;
            }
            // A detector that fails must not take the run down with it: the
            // item is left without a result.
            let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| work(index)));
            if let Ok(done) = outcome
                && let Ok(mut results) = results.lock()
                && let Some(slot) = results.get_mut(index)
            {
                *slot = Some(done);
            }
        }
    };
    if workers <= 1 || count <= 1 {
        worker(false);
    } else {
        std::thread::scope(|scope| {
            for _ in 0..workers.min(count) {
                scope.spawn(|| worker(true));
            }
        });
    }
    results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cores_mean_what_the_settings_say() {
        assert_eq!(Cores::Half.threads(24), 12);
        assert_eq!(Cores::Half.threads(1), 1);
        assert_eq!(Cores::Few.threads(24), 2);
        assert_eq!(Cores::Few.threads(1), 1);
        assert_eq!(Cores::All.threads(24), 24);
        assert_eq!(Cores::Exact(100).threads(24), 24);
        assert_eq!(Cores::Exact(0).threads(24), 1);
        assert_eq!(Cores::default(), Cores::Half);
    }

    #[test]
    fn memory_holds_workers_back() {
        // 1.5 GB read, 2.0 GB budget: room for 4 workers of 110 MB.
        assert_eq!(worker_count(Cores::All, 24, Some(2000), 1500, 100), 4);
        assert_eq!(worker_count(Cores::All, 24, Some(100), 1500, 100), 1);
        assert_eq!(worker_count(Cores::Half, 24, None, 1500, 100), 12);
        assert_eq!(worker_count(Cores::Half, 24, None, 0, 3), 3);
    }

    #[test]
    fn every_index_runs_once_and_results_are_by_index() {
        let control = Control::new();
        let results = run_indexed(100, 8, false, &control, &|index| index * 2);
        let expected: Vec<Option<usize>> = (0..100).map(|index| Some(index * 2)).collect();
        assert_eq!(results, expected);
    }

    #[test]
    fn a_failing_item_leaves_a_hole_and_the_rest_runs() {
        let control = Control::new();
        let results = run_indexed(10, 4, false, &control, &|index| {
            assert!(index != 3, "synthetic failure");
            index
        });
        assert_eq!(results.iter().filter(|r| r.is_none()).count(), 1);
        assert!(results.get(3).is_some_and(Option::is_none));
    }

    #[test]
    fn cancel_stops_taking_items() {
        let control = Control::new();
        control.cancel();
        let results = run_indexed(10, 4, false, &control, &|index| index);
        assert!(results.iter().all(Option::is_none));
    }

    #[test]
    fn cancel_during_the_run_keeps_what_was_done() {
        let control = Control::new();
        let results = run_indexed(50, 1, false, &control, &|index| {
            if index == 4 {
                control.cancel();
            }
            index
        });
        assert_eq!(results.iter().filter(|r| r.is_some()).count(), 5);
        assert!(results.iter().take(5).all(Option::is_some));
    }

    #[test]
    fn pause_waits_until_resumed() {
        let control = Control::new();
        control.pause();
        assert!(control.is_paused());
        let done = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                run_indexed(5, 2, false, &control, &|_| {
                    done.fetch_add(1, Ordering::SeqCst);
                });
            });
            std::thread::sleep(std::time::Duration::from_millis(100));
            assert_eq!(done.load(Ordering::SeqCst), 0);
            control.resume();
        });
        assert_eq!(done.load(Ordering::SeqCst), 5);
    }

    #[test]
    fn a_paused_run_can_still_be_cancelled() {
        let control = Control::new();
        control.pause();
        std::thread::scope(|scope| {
            let handle = scope.spawn(|| run_indexed(5, 2, false, &control, &|index| index));
            std::thread::sleep(std::time::Duration::from_millis(50));
            control.cancel();
            let results = handle.join().unwrap_or_default();
            assert!(results.iter().all(Option::is_none));
        });
    }

    #[test]
    fn cancelling_a_pausing_worker_never_loses_the_wake_up() {
        for _ in 0..200 {
            let control = Control::new();
            control.pause();
            std::thread::scope(|scope| {
                let handle = scope.spawn(|| control.checkpoint());
                control.cancel();
                assert_eq!(handle.join().ok(), Some(false));
            });
        }
    }
}
