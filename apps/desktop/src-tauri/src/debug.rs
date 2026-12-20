//! The commands of the debug page: what the logs say, and the few things
//! it may do. Reading the logs, the versions and the link only reads; the
//! commands that write or delete something touch Mod Mallet's own cache
//! only (it is read afresh, or emptied).

use mallet_engine::{Diagnostics, ManagerLink};

use super::{manager_options, settings};

/// The tails of the logs, the last problems, the versions and the size of
/// the cache.
#[tauri::command(async)]
pub(crate) fn diagnostics() -> Diagnostics {
    mallet_engine::diagnostics(&manager_options())
}

/// Deletes Mod Mallet's own cache and returns the bytes freed. Never
/// touches a game, a mod or the mod manager. Only ever called because the
/// user confirmed it.
#[tauri::command(async)]
pub(crate) fn clear_cache() -> Result<u64, String> {
    mallet_engine::clear_cache().map_err(|error| error.to_string())
}

/// Reads the catalogue afresh and returns how many things it holds.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn reread_catalogue(lang: String) -> Result<Option<usize>, String> {
    Ok(mallet_engine::reread_catalogue(
        &settings()?.scan_options(),
        mallet_engine::default_cache_path().as_deref(),
        &lang,
    ))
}

/// Whether the link to the mod manager is installed and answers.
#[tauri::command(async)]
pub(crate) fn test_link() -> ManagerLink {
    mallet_engine::manager_link(&manager_options())
}

/// Shows the folder of the Vortex extension's log in the file explorer.
#[tauri::command]
pub(crate) fn open_link_folder() -> Result<(), String> {
    let folder = mallet_engine::extension_log_dir(&manager_options())
        .ok_or_else(|| "the folder of the link is not known".to_string())?;
    // Mod Mallet does not own this folder: it is opened only where it is.
    if !folder.is_dir() {
        return Err("the folder of the link does not exist".to_string());
    }
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(&folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}
