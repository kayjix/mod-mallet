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

/// The reader of the setup without the game alone: what the engine gave the
/// detector before the second scene.
struct WithoutTheGameAlone(SetupReader);

impl mallet_engine::world::source::WorldReader for WithoutTheGameAlone {
    fn read(&mut self, scope: &WorldScope) -> mallet_engine::world::snapshot::WorldSnapshot {
        let mut snapshot = self.0.read(scope);
        for place in snapshot.places.values_mut() {
            for cell in place.cells.values_mut() {
                cell.official = None;
            }
        }
        snapshot
    }

    fn stamp(&self) -> String {
        self.0.stamp()
    }
}

/// Every cell of Tamriel a mod touches, judged by the audit with and
/// without the second scene (the game alone): how many cells the game's own
/// damage makes flagged, and how many are left for mods.
#[test]
#[ignore = "reads the real setup"]
fn the_audit_with_and_without_the_game_alone() {
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::detect::TriangleClass;
    let mut scope = WorldScope::default();
    scope.places.insert(
        PlaceKey::World("Tamriel".to_owned()),
        CellChoice::TouchedByMods,
    );
    let mut request = WorldRequest::new(scope);
    request.cores = threads();
    let mut flagged_cells = Vec::new();
    for with_official in [false, true] {
        let (reader, models) = SetupReader::for_options(&options()).unwrap();
        let reader: Box<dyn mallet_engine::world::source::WorldReader> = if with_official {
            Box::new(reader)
        } else {
            Box::new(WithoutTheGameAlone(reader))
        };
        let started = std::time::Instant::now();
        let outcome = run_world(
            WorldServices {
                reader,
                models,
                detector: Arc::new(AuditDetector::new()),
                cache: None,
            },
            &request,
            &Arc::new(Control::new()),
            None,
        );
        let flagged: Vec<_> = outcome
            .results
            .iter()
            .filter(|(_, detection)| detection.flagged())
            .map(|((_, cell), detection)| {
                (
                    *cell,
                    detection.count(TriangleClass::Buried),
                    detection.count(TriangleClass::InObject),
                )
            })
            .collect();
        let inherited: u32 = outcome.results.values().map(|d| d.inherited).sum();
        let slits: u32 = outcome.results.values().map(|d| d.slits).sum();
        let slit_cells = outcome.results.values().filter(|d| d.slits > 0).count();
        println!("  slits over roads a repair closes: {slits} in {slit_cells} cells");
        println!(
            "{}: {:?} in {:?}; {} of {} cells flagged ({} buried, {} inside triangles), {inherited} triangles inherited from the game",
            if with_official {
                "WITH the game alone"
            } else {
                "WITHOUT it"
            },
            outcome.summary.state,
            started.elapsed(),
            flagged.len(),
            outcome.summary.cells_total,
            flagged.iter().map(|f| u64::from(f.1)).sum::<u64>(),
            flagged.iter().map(|f| u64::from(f.2)).sum::<u64>(),
        );
        println!(
            "  read {} ms, detect {} ms",
            outcome.summary.read_ms, outcome.summary.detect_ms
        );
        // The cell the feature exists for: a mod's land over the game's meshes.
        let key = (PlaceKey::World("Tamriel".to_owned()), (44, -14));
        println!(
            "  Tamriel 44,-14: {}",
            outcome.results.get(&key).map_or_else(
                || "not judged (not in the scope)".to_owned(),
                |d| format!(
                    "judged {}, buried {}, inside {}, inherited {}",
                    d.judged,
                    d.count(TriangleClass::Buried),
                    d.count(TriangleClass::InObject),
                    d.inherited
                )
            )
        );
        flagged_cells.push(flagged);
    }
    for (cell, buried, inside) in flagged_cells.last().unwrap().iter().take(40) {
        println!(
            "  still flagged: Tamriel {},{}: buried {buried}, inside {inside}",
            cell.0, cell.1
        );
    }
}

/// A cell a mod only changes the land of (Tamriel 44,-14 on the reference
/// setup), judged by the audit with its ring: what the engine finds there.
#[test]
#[ignore = "reads the real setup"]
fn a_cell_where_a_mod_changes_the_land() {
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::detect::TriangleClass;
    let mut request = WorldRequest::new(WorldScope::cells("Tamriel", [(44, -14)]));
    request.cores = threads();
    let (reader, models) = SetupReader::for_options(&options()).unwrap();
    let outcome = run_world(
        WorldServices {
            reader: Box::new(reader),
            models,
            detector: Arc::new(AuditDetector::new()),
            cache: None,
        },
        &request,
        &Arc::new(Control::new()),
        None,
    );
    let key = (PlaceKey::World("Tamriel".to_owned()), (44, -14));
    let found = outcome.results.get(&key).unwrap();
    assert!(
        found.count(TriangleClass::Buried) > 0,
        "a mod's land over the game's meshes is damage"
    );
    for ((_, cell), detection) in &outcome.results {
        println!(
            "Tamriel {},{}: judged {}, buried {}, inside {}, inherited {}",
            cell.0,
            cell.1,
            detection.judged,
            detection.count(TriangleClass::Buried),
            detection.count(TriangleClass::InObject),
            detection.inherited
        );
    }
}
