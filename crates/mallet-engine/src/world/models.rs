//! The model surfaces, read once per run and shared (ADR 0124).
//!
//! The collision of a model is the same wherever the model stands, so it is
//! read the first time any worker asks for it and kept for the run. A
//! worker that asks for a model another is just reading waits for that
//! read; nobody reads a model twice.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use mallet_core::facts::models::ModelMesh;

/// Where model surfaces come from.
pub trait ModelSource: Send + Sync {
    /// The surface of the model at `path` (as a base object names it), or
    /// `None` if the game has no such model or it cannot be read.
    fn read(&self, path: &str) -> Option<Arc<ModelMesh>>;
}

type Slot = Arc<OnceLock<Option<Arc<ModelMesh>>>>;

/// The surfaces read so far in a run.
pub struct ModelCache {
    source: Arc<dyn ModelSource>,
    slots: RwLock<HashMap<String, Slot>>,
    reads: AtomicUsize,
    asks: AtomicUsize,
}

impl ModelCache {
    /// An empty cache over `source`.
    #[must_use]
    pub fn new(source: Arc<dyn ModelSource>) -> Self {
        Self {
            source,
            slots: RwLock::new(HashMap::new()),
            reads: AtomicUsize::new(0),
            asks: AtomicUsize::new(0),
        }
    }

    /// The surface of the model at `path`, read at most once per run.
    pub fn get(&self, path: &str) -> Option<Arc<ModelMesh>> {
        self.asks.fetch_add(1, Ordering::Relaxed);
        let key = path.to_lowercase();
        let known = self
            .slots
            .read()
            .ok()
            .and_then(|slots| slots.get(&key).cloned());
        let slot = if let Some(slot) = known {
            slot
        } else {
            let Ok(mut slots) = self.slots.write() else {
                return self.source.read(path);
            };
            Arc::clone(slots.entry(key).or_default())
        };
        slot.get_or_init(|| {
            self.reads.fetch_add(1, Ordering::Relaxed);
            self.source.read(path)
        })
        .clone()
    }

    /// How many models were read from the source, and how many times the
    /// cache was asked.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (
            self.reads.load(Ordering::Relaxed),
            self.asks.load(Ordering::Relaxed),
        )
    }
}
