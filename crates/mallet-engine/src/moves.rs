//! The plugin that moves placed objects a little (ADR 0060), written into
//! a patch's archive as its plugin of moves (ADR 0070). Nothing is written
//! into the game or the mod manager's data.

use std::cell::RefCell;
use std::collections::HashMap;

use mallet_core::moves::Moves;
use mallet_game_bethesda::catalogue::string_table;
use mallet_game_bethesda::lod_library::LodLibrary;

use crate::{EngineError, ScanOptions};

/// The language whose string tables names are taken from, where a
/// localized plugin keeps them there; a name only another language has is
/// not found.
const NAMES_LANGUAGE: &str = "english";

/// Builds the plugin that applies `moves` to the setup `scan` describes,
/// leaving out Mod Mallet's own plugins, which it replaces or which copy from it. The
/// plugin's bytes are `None` if no object can be moved.
///
/// # Errors
///
/// If the setup cannot be found or the plugin cannot be made.
pub(crate) fn moves_plugin(
    scan: &ScanOptions,
    moves: &Moves,
) -> Result<mallet_game_bethesda::moves::MovesPlugin, EngineError> {
    let game = scan.game()?;
    let (game_dir, _) = scan.located_game_dir().ok_or(EngineError::GameNotFound)?;
    // Under Mod Organizer the plugins lie in the mods' folders (ADR 0064).
    let view = crate::managers::GameView::of(scan);
    let local_dir = view.local_dir(scan);
    let plugins = mallet_game_bethesda::moves::active_plugins_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
    );
    let tables = LodLibrary::with_prefixes_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
        &["strings/".to_owned()],
    );
    let read: RefCell<HashMap<String, HashMap<u32, String>>> = RefCell::new(HashMap::new());
    let names = |plugin: &str, id: u32| -> Option<String> {
        let key = plugin.to_ascii_lowercase();
        let mut read = read.borrow_mut();
        read.entry(key)
            .or_insert_with(|| string_table(&tables, plugin, NAMES_LANGUAGE))
            .get(&id)
            .cloned()
    };
    mallet_game_bethesda::moves::build(game, &plugins, &moves.moves, &names)
        .map_err(|error| EngineError::MovesNotWritten(error.to_string()))
}
