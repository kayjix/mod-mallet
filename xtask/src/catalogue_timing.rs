//! `cargo xtask catalogue-timing`: how long the Assets catalogue takes on
//! this machine's real setup, read from the game and the mod manager's
//! files and from Mod Mallet's own cache (ADR 0122).
//!
//! Only reads the setup. The catalogue is kept in a cache file of its own
//! under `mod-mallet\dev` in the local application data, not in the app's
//! cache, so that a running Mod Mallet is not disturbed. The numbers are
//! those the books quote (`docs/src/features/assets-and-catalogue.md`);
//! build with `--release` for numbers that mean anything.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use mallet_engine::ScanOptions;

/// Times the catalogue. With `fresh`, the cache file of this command is
/// deleted first, so that the first read is the real one; without, a
/// catalogue kept by an earlier run is read as the app reads it after a
/// restart.
pub(crate) fn run(fresh: bool, cache: Option<PathBuf>, write_json: Option<PathBuf>) -> Result<()> {
    let options = match mallet_engine::default_settings_path() {
        Some(path) => mallet_engine::load_settings(&path)
            .with_context(|| format!("the settings at {} could not be read", path.display()))?
            .scan_options(),
        None => ScanOptions::default(),
    };
    let folder = crate::reference_places::dev_folder()?.join("catalogue-timing");
    std::fs::create_dir_all(&folder)
        .with_context(|| format!("{} could not be created", folder.display()))?;
    let cache: PathBuf = cache.unwrap_or_else(|| folder.join("cache.sqlite"));
    if fresh {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut name = cache.clone().into_os_string();
            name.push(suffix);
            let _ = std::fs::remove_file(PathBuf::from(name));
        }
    }
    let language = "en";

    let (fingerprint, took) = timed(|| mallet_engine::setup_fingerprint(&options));
    println!(
        "setup fingerprint        {:>8} ms  ({fingerprint})",
        ms(took)
    );

    let (first, took) = timed(|| mallet_engine::catalogue_cached(&options, Some(&cache), language));
    let catalogue = first.context("the setup cannot be read: no game was found")?;
    println!(
        "catalogue read           {:>8} ms  ({} things, {} outfits, {} plugins){}",
        ms(took),
        catalogue.items.len(),
        catalogue.outfits.len(),
        catalogue.sources.len(),
        if fresh {
            "  [first read, nothing kept]"
        } else {
            "  [after a restart: from the cache file if one was kept]"
        }
    );

    if let Some(path) = write_json {
        let text = serde_json::to_string_pretty(&*catalogue)?;
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        println!("catalogue written to {}", path.display());
    }

    let (again, took) = timed(|| mallet_engine::catalogue_cached(&options, Some(&cache), language));
    println!(
        "same process, again      {:>8} ms  (kept in memory: {})",
        ms(took),
        again.is_some()
    );

    // What the window's command does with the catalogue besides reading
    // it: copies it and turns it into the text it sends to the page.
    let (copy, took) = timed(|| (*catalogue).clone());
    println!("copy for the window      {:>8} ms", ms(took));
    let (text, took) = timed(|| serde_json::to_string(&copy));
    let size = text.as_ref().map_or(0, String::len);
    println!(
        "text for the window      {:>8} ms  ({} MiB)",
        ms(took),
        mebibytes(u64::try_from(size).unwrap_or(0))
    );
    let (parsed, took) = timed(|| {
        serde_json::from_str::<mallet_core::catalogue::Catalogue>(&text.unwrap_or_default())
    });
    println!(
        "text read back           {:>8} ms  (as the cache does; read: {})",
        ms(took),
        parsed.is_ok()
    );
    if let Ok(metadata) = std::fs::metadata(&cache) {
        println!(
            "cache file               {:>8} MiB",
            mebibytes(metadata.len())
        );
    }
    Ok(())
}

fn timed<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let started = Instant::now();
    let value = work();
    (value, started.elapsed())
}

fn ms(duration: Duration) -> u128 {
    duration.as_millis()
}

/// A size in MiB with one decimal, as text.
fn mebibytes(bytes: u64) -> String {
    let tenths = bytes.saturating_mul(10) / 1_048_576;
    format!("{}.{}", tenths / 10, tenths % 10)
}
