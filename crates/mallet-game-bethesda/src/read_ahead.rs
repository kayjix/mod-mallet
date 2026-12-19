//! Reading the plugins of a setup on several threads, handing what was read
//! over in load order.
//!
//! What a plugin says depends on the plugins before it, so what was read is
//! *used* one plugin after the other; but reading one (opening it, skipping
//! the groups that are not asked for, unpacking the rest) does not depend on
//! the others. The reads run ahead on a few threads, a handful of plugins at
//! most, and the caller takes each result in order.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

/// The most reading threads: past a few, the disk and the allocator are the
/// limit, not the processors.
const MOST_THREADS: usize = 8;

/// How many reads may be done before the first of them is used: bounds what
/// is held in memory at once.
const WINDOW: usize = 24;

/// The stack of a reading thread, as for the other worker threads.
const STACK: usize = 16 * 1024 * 1024;

/// One item's place among the reads that are done.
enum Slot<R> {
    /// Not read yet.
    Waiting,
    /// Read: what it gave, or `None` where the read stopped abnormally.
    Done(Option<R>),
}

/// What the reads that are done wait in.
struct Ready<R> {
    /// The result of item `first + n` at place `n`.
    done: VecDeque<Slot<R>>,
    /// The number of the first item whose result has not been taken.
    first: usize,
}

/// Lets the readers go on if the consumer stops early (it panicked): none
/// waits for room that never comes.
struct Release<'a, R> {
    ready: &'a Mutex<Ready<R>>,
    room: &'a Condvar,
}
impl<R> Drop for Release<'_, R> {
    fn drop(&mut self) {
        self.ready
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first = usize::MAX / 2;
        self.room.notify_all();
    }
}

/// Calls `read` for every item, on several threads, and `consume` with each
/// result in the order of `items`, on the calling thread.
///
/// `consume` gets `None` where `read` stopped abnormally, so that one bad
/// plugin cannot take the others down with it; the callers skip what they
/// cannot read anyway.
pub(crate) fn read_ahead<T, R>(
    items: &[T],
    read: impl Fn(&T) -> R + Sync,
    mut consume: impl FnMut(&T, Option<R>),
) where
    T: Sync,
    R: Send,
{
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(MOST_THREADS)
        .min(items.len());
    if threads < 2 {
        for item in items {
            consume(item, catch_unwind(AssertUnwindSafe(|| read(item))).ok());
        }
        return;
    }
    let next = AtomicUsize::new(0);
    let ready = Mutex::new(Ready {
        done: VecDeque::new(),
        first: 0,
    });
    // Signalled when a result is put in / when the first one is taken.
    let arrived = Condvar::new();
    let room = Condvar::new();
    let work = || {
        loop {
            let number = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(number) else {
                return;
            };
            {
                // Not too far ahead of what is used.
                let mut state = ready.lock().unwrap_or_else(PoisonError::into_inner);
                while number >= state.first.saturating_add(WINDOW) {
                    state = room.wait(state).unwrap_or_else(PoisonError::into_inner);
                }
            }
            let read = catch_unwind(AssertUnwindSafe(|| read(item))).ok();
            let mut state = ready.lock().unwrap_or_else(PoisonError::into_inner);
            let at = number.saturating_sub(state.first);
            while state.done.len() <= at {
                state.done.push_back(Slot::Waiting);
            }
            if let Some(slot) = state.done.get_mut(at) {
                *slot = Slot::Done(read);
            }
            arrived.notify_all();
        }
    };
    std::thread::scope(|scope| {
        let mut started = 0usize;
        for _ in 0..threads {
            // A thread that cannot be started leaves its share to the others.
            if std::thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, work)
                .is_ok()
            {
                started += 1;
            }
        }
        if started == 0 {
            // Nobody to read ahead: read here, one after the other.
            next.store(items.len(), Ordering::Relaxed);
            for item in items {
                consume(item, catch_unwind(AssertUnwindSafe(|| read(item))).ok());
            }
            return;
        }
        let _release = Release {
            ready: &ready,
            room: &room,
        };
        for item in items {
            let result = {
                let mut state = ready.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    if let Some(Slot::Done(_)) = state.done.front()
                        && let Some(Slot::Done(result)) = state.done.pop_front()
                    {
                        state.first = state.first.saturating_add(1);
                        room.notify_all();
                        break result;
                    }
                    // Nothing for this item yet.
                    state = arrived.wait(state).unwrap_or_else(PoisonError::into_inner);
                }
            };
            consume(item, result);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_come_in_the_order_of_the_items() {
        let items: Vec<usize> = (0..200).collect();
        let mut seen = Vec::new();
        read_ahead(
            &items,
            |number| {
                // Later items finish first now and then.
                if number % 7 == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                number * 2
            },
            |item, result| seen.push((*item, result)),
        );
        let expected: Vec<(usize, Option<usize>)> = items
            .iter()
            .map(|number| (*number, Some(number * 2)))
            .collect();
        assert_eq!(seen, expected);
    }

    #[test]
    fn a_read_that_fails_is_none_and_the_others_go_on() {
        let items: Vec<usize> = (0..50).collect();
        let mut seen = Vec::new();
        read_ahead(
            &items,
            |number| {
                assert!(*number != 13, "a plugin that cannot be read");
                *number
            },
            |item, result| seen.push((*item, result)),
        );
        assert_eq!(seen.len(), 50);
        assert_eq!(seen.get(13), Some(&(13, None)));
        assert_eq!(seen.get(14), Some(&(14, Some(14))));
    }

    #[test]
    fn nothing_to_read_is_nothing() {
        let items: Vec<usize> = Vec::new();
        read_ahead(&items, |number| *number, |_, _: Option<usize>| {});
    }
}
