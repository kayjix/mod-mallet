//! The tile engine on the real setup, read only (ADR 0124). Ignored: it
//! reads the plugins of this machine's game. It writes its caches into a
//! temporary folder, never into the app's own, and nothing into the game.
//!
//! ```text
//! cargo test -p mallet-engine --release --test world_real -- --ignored --nocapture
//! ```
//!
//! `WORLD_THREADS` sets the cores (a number), `WORLD_TOUCHED=1` also runs
//! every cell of Tamriel a mod touches.

#![allow(clippy::unwrap_used, clippy::print_stdout, missing_docs)]

use std::sync::Arc;

use mallet_engine::world::cache::WorldCache;
use mallet_engine::world::changed::changed_since;
use mallet_engine::world::pool::{Control, Cores};
use mallet_engine::world::provisional::ProvisionalDetector;
use mallet_engine::world::run::{WorldRequest, WorldServices, run_world};
use mallet_engine::world::setup::SetupReader;
use mallet_engine::world::snapshot::PlaceKey;
use mallet_engine::world::source::{CellChoice, WorldScope};

fn options() -> mallet_engine::ScanOptions {
    mallet_engine::default_settings_path()
        .and_then(|path| mallet_engine::load_settings(&path).ok())
        .map_or_else(Default::default, |settings| settings.scan_options())
}

fn services(cache: &std::path::Path) -> WorldServices {
    let (reader, models) = SetupReader::for_options(&options()).unwrap();
    WorldServices {
        reader: Box::new(reader),
        models,
        detector: Arc::new(ProvisionalDetector),
        cache: Some(WorldCache::new(cache, "skyrimse")),
    }
}

fn threads() -> Cores {
    std::env::var("WORLD_THREADS")
        .ok()
        .and_then(|value| value.parse().ok())
        .map_or(Cores::Half, Cores::Exact)
}

#[test]
#[ignore = "reads the real setup"]
fn riften_and_a_region_around_it() {
    let cache = tempfile::tempdir().unwrap();
    // Riften Stables is Tamriel 42,-23; a block of 12 x 12 cells around it.
    let cells = (36..48).flat_map(|x| (-29..-17).map(move |y| (x, y)));
    let mut request = WorldRequest::new(WorldScope::cells("Tamriel", cells));
    request.cores = threads();
    for round in 1..=2 {
        let outcome = run_world(
            services(cache.path()),
            &request,
            &Arc::new(Control::new()),
            None,
        );
        let flagged = outcome
            .results
            .values()
            .filter(|detection| detection.flagged())
            .count();
        println!(
            "round {round}: {:?}; {flagged} cells flagged",
            outcome.summary
        );
        let stables = outcome
            .results
            .get(&(PlaceKey::World("Tamriel".to_owned()), (42, -23)));
        println!("  Riften Stables: {stables:?}");
    }
    let mut reader = SetupReader::new(&options()).unwrap();
    let started = std::time::Instant::now();
    let found = changed_since(
        &mut reader,
        "provisional-1",
        &WorldCache::new(cache.path(), "skyrimse"),
    );
    println!(
        "changed since: {} known, {} changed, without reading: {}, {:?}",
        found.known,
        found.changed.len(),
        found.without_reading,
        started.elapsed()
    );
}

#[test]
#[ignore = "reads the real setup"]
fn every_cell_of_tamriel_a_mod_touches() {
    if std::env::var("WORLD_TOUCHED").is_err() {
        return;
    }
    let cache = tempfile::tempdir().unwrap();
    let mut scope = WorldScope::default();
    scope.places.insert(
        PlaceKey::World("Tamriel".to_owned()),
        CellChoice::TouchedByMods,
    );
    let mut request = WorldRequest::new(scope);
    request.cores = threads();
    for round in 1..=2 {
        let started = std::time::Instant::now();
        let outcome = run_world(
            services(cache.path()),
            &request,
            &Arc::new(Control::new()),
            None,
        );
        println!(
            "round {round}: {:?} in {:?}",
            outcome.summary,
            started.elapsed()
        );
    }
    let mut reader = SetupReader::new(&options()).unwrap();
    let started = std::time::Instant::now();
    let found = changed_since(
        &mut reader,
        "provisional-1",
        &WorldCache::new(cache.path(), "skyrimse"),
    );
    println!(
        "changed since: {} known, {} changed, without reading: {}, {:?}",
        found.known,
        found.changed.len(),
        found.without_reading,
        started.elapsed()
    );
}
