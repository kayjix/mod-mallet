//! Finding objects and files by name, and the places where models are used
//! (package 6): what the search over everything and the asset pages ask,
//! answered from an index of the whole setup that is read once and kept
//! until the setup changes. Only reads.

use std::sync::{Arc, Mutex};

use mallet_core::GamePath;
use mallet_core::placed::{FileHit, ModelPlaces, ObjectHit};
use mallet_game_bethesda::area::PlacedIndex;

use crate::ScanOptions;
use crate::area::{reader, setup_key};

/// Most objects or files one search returns.
const MAX_HITS: usize = 40;

/// Most places one list of the places of a model holds.
const MAX_PLACES: usize = 60;

/// The placed objects of the setup last asked about.
static PLACED: Mutex<Option<(String, Arc<PlacedIndex>)>> = Mutex::new(None);

/// Every file of the setup that can be searched by name.
#[derive(Debug, Default)]
struct FileIndex {
    /// Path (lower case, below the data directory), the lower-case folder
    /// of the mod that brought it if known.
    files: Vec<(String, Option<String>)>,
}

/// The files of the setup last asked about.
static FILES: Mutex<Option<(String, Arc<FileIndex>)>> = Mutex::new(None);

/// Forgets what was read, so that it is read anew from the setup as it is.
pub(crate) fn forget() {
    if let Ok(mut kept) = PLACED.lock() {
        *kept = None;
    }
    if let Ok(mut kept) = FILES.lock() {
        *kept = None;
    }
}

/// Every object placed in the setup, read at the first ask. Others asking
/// meanwhile wait for the same reading.
fn placed(options: &ScanOptions) -> Option<Arc<PlacedIndex>> {
    let key = setup_key(options)?;
    let mut kept = PLACED.lock().ok()?;
    if let Some((known, index)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(index));
    }
    let plugins = reader(options)?.lock().ok()?.plugin_files();
    let started = std::time::Instant::now();
    let index = Arc::new(PlacedIndex::read(&plugins));
    tracing::info!(
        objects = index.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "every placed object counted"
    );
    *kept = Some((key, Arc::clone(&index)));
    Some(index)
}

/// The placed objects whose editor ID or name holds every word of `query`,
/// best first. `None` if the setup cannot be read.
pub fn search_objects(options: &ScanOptions, query: &str) -> Option<Vec<ObjectHit>> {
    Some(placed(options)?.search(query, MAX_HITS))
}

/// The cells where objects use any of `models` (paths below the data
/// directory). `None` if the setup cannot be read.
pub fn model_places(options: &ScanOptions, models: &[String]) -> Option<ModelPlaces> {
    Some(placed(options)?.places_of_models(models, MAX_PLACES))
}

/// The files of the setup whose path holds every word of `query`, with the
/// mod that brought each where the mod manager says: the files Vortex
/// deployed, and the meshes and textures of the game's and the mods'
/// archives. `None` if the setup cannot be read.
pub fn search_files(options: &ScanOptions, query: &str) -> Option<Vec<FileHit>> {
    Some(rank_files(&files(options)?.files, query))
}

/// The files whose path holds every word of `query` (case and the kind of
/// slash do not matter): those whose own name matches first, then the
/// shorter paths. At most [`MAX_HITS`]; nothing for under two letters.
fn rank_files(files: &[(String, Option<String>)], query: &str) -> Vec<FileHit> {
    let words: Vec<String> = query
        .to_lowercase()
        .replace('\\', "/")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if words.iter().map(String::len).sum::<usize>() < 2 {
        return Vec::new();
    }
    let has_all = |text: &str| words.iter().all(|word| text.contains(word.as_str()));
    let mut found: Vec<(bool, &(String, Option<String>))> = files
        .iter()
        .filter(|(path, _)| has_all(path))
        .map(|entry| {
            let name = entry.0.rsplit('/').next().unwrap_or(&entry.0);
            (!has_all(name), entry)
        })
        .collect();
    found.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.0.len().cmp(&b.1.0.len()))
            .then_with(|| a.1.0.cmp(&b.1.0))
    });
    found
        .into_iter()
        .take(MAX_HITS)
        .map(|(_, (path, folder))| FileHit {
            path: path.clone(),
            mod_id: folder.clone(),
        })
        .collect()
}

fn files(options: &ScanOptions) -> Option<Arc<FileIndex>> {
    let key = setup_key(options)?;
    let mut kept = FILES.lock().ok()?;
    if let Some((known, index)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(index));
    }
    let (_, game_dir) = options.known_game()?;
    let started = std::time::Instant::now();
    let mut found: std::collections::HashMap<String, Option<String>> =
        std::collections::HashMap::new();
    // What Vortex deployed, with the mod of each file.
    let manifest = options
        .deployment_manifest
        .clone()
        .unwrap_or_else(|| mallet_source_vortex::data_manifest_path(&game_dir));
    if let Some(deployment) = std::fs::read_to_string(manifest).ok().and_then(|text| {
        mallet_source_vortex::VortexDeployment::parse(&text, &game_dir.to_string_lossy()).ok()
    }) {
        let data = GamePath::new("data");
        for (path, folder) in deployment.deployed_files() {
            if let Some(inside) = path.strip_base(&data) {
                found.insert(inside.as_str().to_owned(), Some(folder.to_owned()));
            }
        }
    }
    // The meshes and textures, also those inside archives.
    if let Some(library) = crate::area::library(options) {
        for path in library.paths() {
            found.entry(path.to_owned()).or_insert(None);
        }
    }
    let mut files: Vec<(String, Option<String>)> = found.into_iter().collect();
    files.sort();
    tracing::info!(
        files = files.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "the files of the setup listed"
    );
    let index = Arc::new(FileIndex { files });
    *kept = Some((key, Arc::clone(&index)));
    Some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, folder: Option<&str>) -> (String, Option<String>) {
        (path.to_owned(), folder.map(str::to_owned))
    }

    #[test]
    fn files_are_found_by_every_word_with_a_matching_name_first() {
        let files = [
            file("meshes/rocks/rock03.nif", Some("Rocks Mod")),
            file("textures/rock03/dirt.dds", None),
            file("meshes/clutter/bucket.nif", None),
        ];
        let found = rank_files(&files, "Rock03");
        let paths: Vec<&str> = found.iter().map(|hit| hit.path.as_str()).collect();
        assert_eq!(
            paths,
            ["meshes/rocks/rock03.nif", "textures/rock03/dirt.dds"]
        );
        assert_eq!(
            found.first().and_then(|hit| hit.mod_id.as_deref()),
            Some("Rocks Mod")
        );
        assert_eq!(rank_files(&files, "ROCKS\\ROCK03").len(), 1);
        assert_eq!(rank_files(&files, "r").len(), 0);
        assert_eq!(rank_files(&files, "nothing").len(), 0);
    }

    #[test]
    fn a_search_never_returns_more_than_the_limit() {
        let files: Vec<_> = (0..200)
            .map(|at| file(&format!("meshes/a{at}.nif"), None))
            .collect();
        assert_eq!(rank_files(&files, "meshes").len(), MAX_HITS);
    }
}
