//! A scan makes the 3D views read the setup anew: what the engine kept for
//! them (the plugins, the files, the level of detail) is forgotten, so a
//! plugin switched on since is seen without starting the app again. Made
//! up: a thing of the game and a hut a mod adds in Tamriel 0,0.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::Path;

use mallet_formats_bethesda::fixture::{self, RecordSpec};

/// A plugin placing the object `form_id` of the static `base` at `x`, 100
/// in Tamriel 0,0.
fn placing(masters: &[&str], form_id: u32, base: u32, x: f32, flags: u32) -> Vec<u8> {
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(0, 0));
    let static_base = RecordSpec::new(*b"STAT", base)
        .with(*b"EDID", fixture::zstring("TestThing"))
        .with(*b"OBND", vec![0; 12])
        .with(*b"MODL", fixture::zstring("test\\thing.nif"));
    let object = fixture::reference(form_id, base, [x, 100.0, 0.0], [0.0; 3], None);
    fixture::plugin_with_raw_groups(
        masters,
        flags,
        &[
            fixture::group(*b"STAT", 0, &fixture::record(&static_base)),
            fixture::worldspace(&world, &[(cell, vec![object])]),
        ],
    )
}

fn setup(root: &Path) -> mallet_engine::ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    fs::write(
        data.join("Skyrim.esm"),
        placing(&[], 0x800, 0x900, 100.0, 1),
    )
    .unwrap();
    // The mod's hut: a new object of its own.
    fs::write(
        data.join("Huts.esp"),
        placing(&["Skyrim.esm"], 0x0100_0800, 0x0100_0900, 600.0, 0),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "").unwrap();
    mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        ..mallet_engine::ScanOptions::default()
    }
}

fn objects_near(options: &mallet_engine::ScanOptions) -> usize {
    mallet_engine::area_objects(options, "Tamriel", [400.0, 100.0], 1024.0)
        .unwrap()
        .objects
        .len()
}

#[test]
fn a_plugin_switched_on_shows_in_3d_after_the_next_scan() {
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    assert_eq!(objects_near(&options), 1);

    // The user switches the mod on in the mod manager.
    fs::write(
        options.local_dir.as_ref().unwrap().join("plugins.txt"),
        "*Huts.esp\n",
    )
    .unwrap();
    mallet_engine::scan(&options).unwrap();
    assert_eq!(objects_near(&options), 2);
}
