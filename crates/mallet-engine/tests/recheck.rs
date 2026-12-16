//! Reading parts of the last report again instead of scanning (ADR 0120).
//! Made up: a game with one plugin, and a patch that appears in its data
//! directory afterwards.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use mallet_core::{ObjectRef, Patch, PatchPart, Progress, RecheckPart};
use mallet_engine::{EngineError, ScanOptions, recheck};
use mallet_formats_bethesda::fixture::{self, RecordSpec};

/// What the engine keeps of the last scan is one per program: the tests
/// take turns.
static TURNS: Mutex<()> = Mutex::new(());

fn setup(root: &Path) -> ScanOptions {
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    let data = game_dir.join("Data");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(0, 0));
    let base = RecordSpec::new(*b"STAT", 0x900)
        .with(*b"EDID", fixture::zstring("Rock"))
        .with(*b"OBND", vec![0; 12])
        .with(*b"MODL", fixture::zstring("test\\rock.nif"));
    let object = fixture::reference(0x800, 0x900, [100.0, 100.0, 0.0], [0.0; 3], None);
    fs::write(
        data.join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[
                fixture::group(*b"STAT", 0, &fixture::record(&base)),
                fixture::worldspace(&world, &[(cell, vec![object])]),
            ],
        ),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "").unwrap();
    // A state of Vortex that does not belong to the machine running the test.
    fs::write(root.join("state.json"), "{}").unwrap();
    ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        manager_state: Some(root.join("state.json")),
        ..ScanOptions::default()
    }
}

fn patch_hiding_the_rock() -> Patch {
    Patch {
        name: "Mallet".to_owned(),
        parts: vec![PatchPart {
            plugin: "Skyrim.esm".to_owned(),
            against: None,
            objects: vec![ObjectRef {
                plugin: "Skyrim.esm".to_owned(),
                local_id: 0x800,
            }],
        }],
        ..Patch::default()
    }
}

#[test]
fn without_an_earlier_scan_there_is_nothing_to_read_again() {
    let _turn = TURNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let other = tempfile::tempdir().unwrap();
    mallet_engine::scan(&setup(other.path())).unwrap();
    let error = recheck(&options, None, &[RecheckPart::Manager], &Progress::none()).unwrap_err();
    assert!(matches!(error, EngineError::NothingToRecheck));
}

#[test]
fn reading_what_the_manager_says_again_finds_what_a_scan_finds() {
    let _turn = TURNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let scanned = mallet_engine::scan(&options).unwrap();
    let again = recheck(&options, None, &[RecheckPart::Manager], &Progress::none()).unwrap();
    assert_eq!(again.findings, scanned.findings);
    assert_eq!(again.plugins_checked, scanned.plugins_checked);
    assert_eq!(again.load_order, scanned.load_order);
    assert_eq!(again.duels, scanned.duels);
    // And it can be done again: what was kept is kept.
    recheck(&options, None, &[RecheckPart::Manager], &Progress::none()).unwrap();
}

#[test]
fn a_patch_that_appeared_is_seen_without_a_scan() {
    let _turn = TURNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let root = tempfile::tempdir().unwrap();
    let options = setup(root.path());
    let scanned = mallet_engine::scan(&options).unwrap();
    assert!(scanned.installed_patch.is_none());

    // What installing the patch does to the data directory.
    let patch = patch_hiding_the_rock();
    let data = options.game_dir.clone().unwrap().join("Data");
    for (name, part) in mallet_game_bethesda::swap::part_file_names(&patch)
        .into_iter()
        .zip(&patch.parts)
    {
        fs::write(
            data.join(name),
            mallet_game_bethesda::swap::part_ini(&patch, part),
        )
        .unwrap();
    }
    let again = recheck(&options, None, &[RecheckPart::Patches], &Progress::none()).unwrap();
    let installed = again.installed_patch.expect("the patch is installed");
    assert_eq!(installed.patches.len(), 1);
    assert_eq!(installed.patches[0].patch.name, "Mallet");
    assert_eq!(installed.objects.len(), 1);
    // The rest of the report is the last scan's.
    assert_eq!(again.plugins_checked, scanned.plugins_checked);
    assert_eq!(again.archives_checked, scanned.archives_checked);

    // Taking the patch away again.
    for entry in fs::read_dir(&data).unwrap().flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .to_lowercase()
            .ends_with("_swap.ini")
        {
            fs::remove_file(entry.path()).unwrap();
        }
    }
    let gone = recheck(&options, None, &[RecheckPart::Patches], &Progress::none()).unwrap();
    assert!(gone.installed_patch.is_none());
}
