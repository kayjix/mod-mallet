//! Why the game relies on placed objects, and whether they can be hidden
//! all the same (ADR 0046). Only reads.

use std::sync::{Arc, Mutex};

use mallet_core::ObjectRef;
use mallet_core::anchors::{
    AnchorVerdict, AnchorsAnswer, AnchorsUnknown, AnchorsUnknownWhy, ObjectAnchors,
};
use mallet_core::facts::RecordId;
use mallet_game_bethesda::anchors::AnchorReader;

use crate::ScanOptions;

/// The pointers between the records of the setup last asked about, by
/// game and folder. Reading them takes a few seconds, so they are kept.
static READER: Mutex<Option<(String, Arc<Mutex<AnchorReader>>)>> = Mutex::new(None);

/// Forgets the pointers read, so that they are read anew.
pub(crate) fn forget() {
    if let Ok(mut kept) = READER.lock() {
        *kept = None;
    }
}

pub(crate) fn reader(options: &ScanOptions) -> Option<Arc<Mutex<AnchorReader>>> {
    let (game, game_dir) = options.known_game()?;
    let key = format!(
        "{}|{}|{}",
        game.id(),
        game_dir.display(),
        options
            .local_dir
            .as_deref()
            .map_or_else(String::new, |dir| dir.display().to_string())
    );
    let mut kept = READER.lock().ok()?;
    if let Some((known, reader)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(reader));
    }
    let view = crate::managers::GameView::of(options);
    let local_dir = view.local_dir(options);
    let reader = Arc::new(Mutex::new(AnchorReader::open_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
    )));
    *kept = Some((key, Arc::clone(&reader)));
    Some(reader)
}

/// What ties each of `objects` to the game, and whether it can be hidden,
/// in the same order. `world_or_cell` is the worldspace the objects are
/// in, by internal name such as `Tamriel`, or the interior cell. The first
/// call for a setup reads every plugin, which takes a few seconds; asking
/// with no objects does only that. `None` if the setup cannot be read.
pub fn object_anchors(
    options: &ScanOptions,
    world_or_cell: &str,
    objects: &[ObjectRef],
) -> Option<Vec<ObjectAnchors>> {
    object_anchors_answer(options, world_or_cell, objects).anchors
}

/// As [`object_anchors`], and says why when the ties are not known: which
/// plugins could not be read, or that the answers did not match.
pub fn object_anchors_answer(
    options: &ScanOptions,
    world_or_cell: &str,
    objects: &[ObjectRef],
) -> AnchorsAnswer {
    match found_anchors(options, world_or_cell, objects) {
        Ok(anchors) => AnchorsAnswer {
            anchors: Some(anchors),
            unknown: None,
        },
        Err(unknown) => AnchorsAnswer {
            anchors: None,
            unknown: Some(unknown),
        },
    }
}

fn found_anchors(
    options: &ScanOptions,
    world_or_cell: &str,
    objects: &[ObjectRef],
) -> Result<Vec<ObjectAnchors>, AnchorsUnknown> {
    let started = std::time::Instant::now();
    let unknown = |why, plugins: Vec<String>| AnchorsUnknown { why, plugins };
    let reader =
        reader(options).ok_or_else(|| unknown(AnchorsUnknownWhy::SetupUnknown, Vec::new()))?;
    let mut reader = reader
        .lock()
        .map_err(|_| unknown(AnchorsUnknownWhy::SetupUnknown, Vec::new()))?;
    let ids: Vec<RecordId> = objects
        .iter()
        .map(|object| RecordId {
            plugin: object.plugin.clone(),
            local_id: object.local_id,
        })
        .collect();
    let Some(found) = reader.anchors(world_or_cell, &ids) else {
        // Nothing is said about any object while a plugin cannot be read.
        tracing::warn!(
            plugins = ?reader.unreadable(),
            "what ties objects to the game is unknown: plugins not read whole"
        );
        return Err(unknown(
            AnchorsUnknownWhy::PluginsUnreadable,
            reader.unreadable().to_vec(),
        ));
    };
    // One answer per object, in order: a short list is no answer, and an
    // object without one must not read as free.
    if found.len() != objects.len() {
        tracing::warn!(
            asked = objects.len(),
            answered = found.len(),
            "what ties objects to the game is unknown: the answers do not match the objects"
        );
        return Err(unknown(AnchorsUnknownWhy::NotMatched, Vec::new()));
    }
    let answers: Vec<ObjectAnchors> = objects
        .iter()
        .zip(found)
        .map(|(object, reasons)| ObjectAnchors {
            object: object.clone(),
            verdict: AnchorVerdict::of(&reasons),
            reasons,
        })
        .collect();
    tracing::info!(
        world_or_cell,
        objects = answers.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "found what ties objects to the game"
    );
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Options for a game that does not exist, so that no setup is found
    /// whatever is installed on the machine.
    fn nowhere() -> ScanOptions {
        ScanOptions {
            game: Some("no-such-game".to_owned()),
            ..ScanOptions::default()
        }
    }

    #[test]
    fn an_unknown_setup_is_said_not_read_as_free() {
        let answer = object_anchors_answer(&nowhere(), "Tamriel", &[]);
        assert_eq!(answer.anchors, None);
        assert_eq!(
            answer.unknown,
            Some(AnchorsUnknown {
                why: AnchorsUnknownWhy::SetupUnknown,
                plugins: Vec::new(),
            })
        );
        assert_eq!(object_anchors(&nowhere(), "Tamriel", &[]), None);
    }
}
