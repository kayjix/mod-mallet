//! Which places changed since they were last judged (ADR 0124).
//!
//! This is the check after a scan. It never judges anything: it reads the
//! inputs of the places the fingerprint store knows, hashes them and compares.
//! When the plugins are the same files in the same order as at the last run
//! it does not even read.

use std::collections::{BTreeMap, BTreeSet};

use super::cache::WorldCache;
use super::fingerprint::{Fingerprints, InputKind, official_side};
use super::hash::Hash128;
use super::snapshot::{Cell, PlaceKey};
use super::source::{CellChoice, WorldReader, WorldScope};

/// One place whose inputs differ from those it was judged under.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChangedPlace {
    /// Where.
    pub place: PlaceKey,
    /// The cell (`(0, 0)` inside).
    pub cell: Cell,
    /// What changed; never empty.
    pub what: Vec<InputKind>,
}

/// The answer of [`changed_since`].
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Changes {
    /// How many places were judged before.
    pub known: u32,
    /// The places that changed, in the order of place and cell.
    pub changed: Vec<ChangedPlace>,
    /// Whether the answer was given without reading, because the plugins
    /// are the same files in the same order.
    pub without_reading: bool,
}

/// Which of the places judged in earlier runs changed since. Costs a few
/// seconds at most for the whole world, nothing when the plugins did not
/// change. Places never judged are not reported: nothing was decided for
/// them.
pub fn changed_since(reader: &mut dyn WorldReader, detector: &str, cache: &WorldCache) -> Changes {
    let stores = cache.stored_places();
    let known: u32 = stores
        .iter()
        .map(|store| u32::try_from(store.cells.len()).unwrap_or(u32::MAX))
        .sum();
    let mut changes = Changes {
        known,
        ..Changes::default()
    };
    if stores.is_empty() {
        changes.without_reading = true;
        return changes;
    }
    let stamp = reader.stamp();
    if stores
        .iter()
        .all(|store| store.stamp == stamp && store.detector == detector)
    {
        changes.without_reading = true;
        return changes;
    }

    let mut scope = WorldScope::default();
    for store in &stores {
        let cells: BTreeSet<Cell> = store
            .cells
            .keys()
            .filter_map(|key| super::cache::parse_cell_key(key))
            .collect();
        scope
            .places
            .insert(store.place.clone(), CellChoice::Cells(cells));
    }
    let mut snapshot = reader.read(&scope);
    let fingerprints = Fingerprints::of(&snapshot);
    // A cell that was judged with damage in it also depends on what the game
    // alone has around it: read that for these cells and look.
    let rechecked = rechecked_cells(&stores, &fingerprints, detector);
    if !rechecked.is_empty() {
        reader.read_official(&mut snapshot, &rechecked);
    }
    let mut differing: BTreeMap<(PlaceKey, Cell), Vec<InputKind>> = BTreeMap::new();
    for store in &stores {
        for (key, kept) in &store.cells {
            let Some(cell) = super::cache::parse_cell_key(key) else {
                continue;
            };
            let kinds = if store.detector == detector {
                match fingerprints.cell(&store.place, cell) {
                    None => vec![InputKind::Navmesh],
                    Some(now) => {
                        if fingerprints.effective(&store.place, cell, detector) == kept.effective {
                            if kept.official == Hash128::default()
                                || kept.official == official_side(&snapshot, &store.place, cell)
                            {
                                continue;
                            }
                            differing
                                .insert((store.place.clone(), cell), vec![InputKind::Official]);
                            continue;
                        }
                        let mut kinds = now.differences(&kept.fingerprint);
                        if kinds.is_empty() {
                            kinds.push(InputKind::Neighbours);
                        }
                        kinds
                    }
                }
            } else {
                vec![InputKind::Detector]
            };
            differing.insert((store.place.clone(), cell), kinds);
        }
    }
    // Plugins that changed without changing a place (a reordering that kept
    // every winner, a plugin that touches nothing here): remember the new
    // stamp, so that the next check can stop before reading. Only a store
    // that a run judged whole can say so: one left partial by a stopped run
    // or a failed cell keeps its doubt, since only its stored cells were
    // compared here.
    if differing.is_empty() {
        for store in stores
            .iter()
            .filter(|store| store.detector == detector && store.complete)
        {
            let mut store = store.clone();
            store.stamp.clone_from(&snapshot.stamp);
            if let Err(error) = cache.save_store(&store.place.clone(), &store) {
                tracing::warn!(%error, "a stamp could not be kept");
            }
        }
    }
    changes.changed = differing
        .into_iter()
        .map(|((place, cell), what)| ChangedPlace { place, cell, what })
        .collect();
    changes
}

/// The cells, with their neighbours, whose result holds damage and whose own
/// side is as it was: only the game's side can have changed there.
fn rechecked_cells(
    stores: &[super::cache::PlaceStore],
    fingerprints: &Fingerprints,
    detector: &str,
) -> BTreeMap<PlaceKey, BTreeSet<Cell>> {
    let mut rechecked: BTreeMap<PlaceKey, BTreeSet<Cell>> = BTreeMap::new();
    for store in stores.iter().filter(|store| store.detector == detector) {
        for (key, kept) in &store.cells {
            let Some(cell) = super::cache::parse_cell_key(key) else {
                continue;
            };
            if kept.official != Hash128::default()
                && fingerprints.effective(&store.place, cell, detector) == kept.effective
            {
                let wanted = rechecked.entry(store.place.clone()).or_default();
                let reach = i32::from(!store.place.is_interior());
                for dx in -reach..=reach {
                    for dy in -reach..=reach {
                        wanted.insert((cell.0.saturating_add(dx), cell.1.saturating_add(dy)));
                    }
                }
            }
        }
    }
    rechecked
}
