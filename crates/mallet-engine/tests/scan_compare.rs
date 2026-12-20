//! Compares two scans of the real setup, read only: writes the report of a
//! scan of the real setup (on a copy of the cache) as JSON, with the time of
//! the scan left out, so that the output of two builds can be compared byte
//! for byte. Used to show that a change of speed changed no result.
//!
//! ```text
//! PROBE_CACHE=<copy of cache.sqlite> PROBE_OUT=<report.json> \
//!   cargo test -p mallet-engine --release --test scan_compare -- --ignored --nocapture
//! ```
//!
//! Run it on both builds and compare the two files (`cmp`, or a JSON diff
//! to see which field differs). The cache copy is changed by the scan, so
//! give each run its own copy of the same file. Nothing is written into the
//! game, a mod or a mod manager; the app's own cache is never touched.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    missing_docs,
    clippy::pedantic
)]

use std::path::PathBuf;
use std::time::Instant;

#[test]
#[ignore = "reads the real setup; works on a copy of the cache"]
fn scan_report_as_json() {
    let cache =
        PathBuf::from(std::env::var("PROBE_CACHE").expect("PROBE_CACHE: a copy of cache.sqlite"));
    let out = PathBuf::from(std::env::var("PROBE_OUT").expect("PROBE_OUT: where the JSON goes"));
    let settings_path = mallet_engine::default_settings_path().expect("no settings path");
    let mut options = mallet_engine::load_settings(&settings_path)
        .unwrap_or_else(|error| panic!("the settings could not be read: {error}"))
        .scan_options();
    let game = mallet_game_bethesda::game::Game::default();
    options.game_dir = Some(
        options
            .game_dir
            .clone()
            .unwrap_or_else(|| mallet_game_bethesda::locate::game_dir(game).unwrap().0),
    );
    let steps: std::sync::Mutex<Vec<(Instant, mallet_core::ScanStep)>> =
        std::sync::Mutex::new(Vec::new());
    let sink = |progress: mallet_core::ScanProgress| {
        let mut steps = steps.lock().unwrap();
        if steps.last().map(|(_, step)| *step) != Some(progress.step) {
            steps.push((Instant::now(), progress.step));
        }
    };
    let started = Instant::now();
    let mut report = mallet_engine::scan_and_store_with_progress(
        &options,
        &cache,
        &mallet_core::Progress::to(&sink),
    )
    .expect("scan");
    let total = started.elapsed();
    println!("SCAN total {:.1} s", total.as_secs_f64());
    let steps = steps.lock().unwrap();
    for (position, (at, step)) in steps.iter().enumerate() {
        let end = steps
            .get(position + 1)
            .map_or(started + total, |next| next.0);
        println!(
            "  step {step:?}: {:.1} s",
            end.duration_since(*at).as_secs_f64()
        );
    }
    report.scanned_at = 0;
    std::fs::write(&out, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!(
        "{} findings, {} bytes",
        report.findings.len(),
        std::fs::metadata(&out).unwrap().len()
    );
}
