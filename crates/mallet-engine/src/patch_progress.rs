//! Tells the shell how far the writing and installing of a patch has come.
//!
//! Writing a patch and waiting for the mod manager can take minutes. The
//! shell hands in one sink at start-up; the engine reports the phase it is
//! in and, where it counts, how many items are done. Nobody listening costs
//! nothing, and a report never changes what is written.

use std::sync::{Arc, RwLock};

use mallet_core::{PatchPhase, PatchProgress};

/// What a shell hands in to hear the progress.
pub type PatchSink = Arc<dyn Fn(PatchProgress) + Send + Sync>;

static SINK: RwLock<Option<PatchSink>> = RwLock::new(None);

/// Sets, or with `None` removes, the one place the progress of writing and
/// installing patches is reported to.
pub fn set_patch_progress_sink(sink: Option<PatchSink>) {
    if let Ok(mut held) = SINK.write() {
        *held = sink;
    }
}

/// `done` of `of` items of `phase` are done; `of` is 0 where they are not counted.
pub(crate) fn report(phase: PatchPhase, done: usize, of: usize) {
    let Ok(held) = SINK.read() else {
        return;
    };
    if let Some(sink) = held.as_ref() {
        sink(PatchProgress {
            phase,
            done: u32::try_from(done).unwrap_or(u32::MAX),
            of: u32::try_from(of).unwrap_or(u32::MAX),
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn a_report_reaches_the_sink_with_its_counts_and_nobody_listening_costs_nothing() {
        // Nobody listening: nothing happens.
        report(PatchPhase::Archive, 0, 0);
        let seen: Arc<Mutex<Vec<PatchProgress>>> = Arc::default();
        let held = Arc::clone(&seen);
        set_patch_progress_sink(Some(Arc::new(move |progress| {
            if let Ok(mut all) = held.lock() {
                all.push(progress);
            }
        })));
        report(PatchPhase::ReadBack, 12, 43);
        set_patch_progress_sink(None);
        let all = seen.lock().unwrap();
        // Other tests may write patches meanwhile; this report is among them.
        assert!(all.contains(&PatchProgress {
            phase: PatchPhase::ReadBack,
            done: 12,
            of: 43
        }));
    }
}
