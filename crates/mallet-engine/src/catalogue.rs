//! The things of the setup one can look at, for the *Assets* page
//! (ADR 0054, ADR 0122). Only reads.

use std::path::Path;
use std::sync::{Arc, Mutex};

use mallet_core::GamePath;
use mallet_core::catalogue::Catalogue;
use mallet_game_bethesda::catalogue::read_catalogue;

use crate::ScanOptions;

/// The catalogue last read, by game, folder, language and the state of the
/// setup. Reading it takes a moment, so it is kept while the setup stays
/// the same.
static KEPT: Mutex<Option<(String, Arc<Catalogue>)>> = Mutex::new(None);

/// The namespace the catalogue is kept under in the cache (ADR 0122).
const CACHE_NAMESPACE: &str = "catalogue";

/// Bumped when what a catalogue holds, or how it is read, changes, so that
/// a catalogue kept by an older version is not taken for a current one.
const CACHE_FORMAT: &str = "c1";

/// Every thing of the setup worth looking at, with names in the language
/// `lang` (`en`, `de`) where the game has them, and the mod that brings
/// each plugin. `None` if the setup cannot be read. Kept in memory only.
pub fn catalogue(options: &ScanOptions, lang: &str) -> Option<Arc<Catalogue>> {
    catalogue_cached(options, None, lang)
}

/// [`catalogue`], also kept in the cache at `cache_path` between runs
/// (ADR 0122): after the first reading of a setup the page opens from the
/// cache. An entry is only used while the setup's fingerprint is the one it
/// was read under; a missing, damaged or out-of-date entry is read afresh.
pub fn catalogue_cached(
    options: &ScanOptions,
    cache_path: Option<&Path>,
    lang: &str,
) -> Option<Arc<Catalogue>> {
    load(options, cache_path, lang, true)
}

/// Forgets the catalogue kept in memory.
pub(crate) fn forget() {
    if let Ok(mut kept) = KEPT.lock() {
        *kept = None;
    }
}

/// Reads the catalogue again from the game's and the mods' files, ignoring
/// what is kept in memory and in the cache, and keeps the result. Returns
/// how many things it holds.
pub fn reread_catalogue(
    options: &ScanOptions,
    cache_path: Option<&Path>,
    lang: &str,
) -> Option<usize> {
    forget();
    load(options, cache_path, lang, false).map(|catalogue| catalogue.items.len())
}

fn load(
    options: &ScanOptions,
    cache_path: Option<&Path>,
    lang: &str,
    use_kept: bool,
) -> Option<Arc<Catalogue>> {
    let (game, game_dir) = options.known_game()?;
    let place = format!("{}|{}|{lang}", game.id(), game_dir.display());
    let fingerprint = format!("{CACHE_FORMAT}|{}", crate::setup_fingerprint(options));
    let key = format!("{place}|{fingerprint}");
    if use_kept
        && let Ok(kept) = KEPT.lock()
        && let Some((known, catalogue)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(catalogue));
    }
    let started = std::time::Instant::now();
    if use_kept && let Some(catalogue) = kept_on_disk(cache_path, &place, &fingerprint) {
        tracing::info!(
            items = catalogue.items.len(),
            elapsed_ms = started.elapsed().as_millis(),
            "the catalogue from the cache"
        );
        let catalogue = Arc::new(catalogue);
        remember(key, &catalogue);
        return Some(catalogue);
    }
    let mut catalogue = read_catalogue(
        game,
        &game_dir,
        options.local_dir.as_deref(),
        game_language(lang),
    );
    let mods = crate::preview::deployment(options, &game_dir);
    for source in &mut catalogue.sources {
        source.mod_ref = mods.provider_of(&GamePath::new(&format!("data/{}", source.plugin)));
    }
    tracing::info!(
        items = catalogue.items.len(),
        outfits = catalogue.outfits.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read the catalogue"
    );
    keep_on_disk(cache_path, &place, &fingerprint, &catalogue);
    let catalogue = Arc::new(catalogue);
    remember(key, &catalogue);
    Some(catalogue)
}

/// Keeps `catalogue` in memory under `key`.
fn remember(key: String, catalogue: &Arc<Catalogue>) {
    if let Ok(mut kept) = KEPT.lock() {
        *kept = Some((key, Arc::clone(catalogue)));
    }
}

/// The catalogue kept in the cache for `place` with this `fingerprint`, if
/// there is one that can be read.
fn kept_on_disk(cache_path: Option<&Path>, place: &str, fingerprint: &str) -> Option<Catalogue> {
    let text = crate::thumbnail::with_cache(cache_path, |store| {
        store
            .cached_text(CACHE_NAMESPACE, place, fingerprint)
            .ok()
            .flatten()
    })
    .flatten()?;
    match serde_json::from_str(&text) {
        Ok(catalogue) => Some(catalogue),
        Err(error) => {
            tracing::warn!(%error, "the kept catalogue cannot be read, reading it afresh");
            None
        }
    }
}

/// Keeps `catalogue` in the cache. One is kept per game, directory and
/// language: a setup read again replaces its old entry.
fn keep_on_disk(cache_path: Option<&Path>, place: &str, fingerprint: &str, catalogue: &Catalogue) {
    let Ok(text) = serde_json::to_string(catalogue) else {
        return;
    };
    crate::thumbnail::with_cache(cache_path, |store| {
        if let Err(error) = store.cache_text(CACHE_NAMESPACE, place, fingerprint, &text) {
            tracing::warn!(%error, "the catalogue could not be kept in the cache");
        }
    });
}

/// The name the game gives the language `lang` in its string tables.
fn game_language(lang: &str) -> &'static str {
    match lang {
        "de" => "german",
        "fr" => "french",
        "es" => "spanish",
        "it" => "italian",
        "pl" => "polish",
        "ru" => "russian",
        "ja" => "japanese",
        _ => "english",
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_catalogue_comes_back_only_under_its_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache.sqlite");
        let catalogue = Catalogue::default();
        keep_on_disk(Some(&cache), "skyrim-se|C:/Game|en", "c1|aa", &catalogue);
        assert_eq!(
            kept_on_disk(Some(&cache), "skyrim-se|C:/Game|en", "c1|aa"),
            Some(catalogue)
        );
        assert_eq!(
            kept_on_disk(Some(&cache), "skyrim-se|C:/Game|en", "c1|bb"),
            None
        );
        assert_eq!(kept_on_disk(None, "skyrim-se|C:/Game|en", "c1|aa"), None);
    }

    /// The size of the reference setup's catalogue (397 plugins): about
    /// 22,800 things and 1,260 outfits, made up.
    fn catalogue_of_realistic_size() -> Catalogue {
        use mallet_core::catalogue::{CatalogueItem, CatalogueOutfit, CatalogueSource};
        use mallet_core::{ModRef, WorldOrigin};
        let items = (0..22_800_u32)
            .map(|number| CatalogueItem {
                id: format!("mod{}.esp/{number:08x}", number % 397),
                category: mallet_core::catalogue::ItemCategory::Sword,
                name: Some(format!("Made-up thing number {number}")),
                editor_id: Some(format!("MadeUpThing{number}")),
                material: Some("Steel".to_owned()),
                plugin: format!("mod{}.esp", number % 397),
                changed_by: vec![format!("patch{}.esp", number % 7)],
                models: vec![
                    format!("meshes/made up/thing{number}.nif"),
                    format!("meshes/made up/thing{number}_gnd.nif"),
                ],
                variants: number % 3,
                race: None,
                outfit: None,
            })
            .collect();
        let outfits = (0..1_260_u32)
            .map(|number| CatalogueOutfit {
                id: format!("mod{}.esp/{number:08x}", number % 397),
                editor_id: Some(format!("MadeUpOutfit{number}")),
                plugin: format!("mod{}.esp", number % 397),
                worn: (0..4)
                    .map(|part| format!("mod{}.esp/{:08x}", number % 397, number * 4 + part))
                    .collect(),
                weapons: vec![format!("mod{}.esp/{number:08x}", number % 397)],
                characters: number % 40,
            })
            .collect();
        let sources = (0..397_u32)
            .map(|number| CatalogueSource {
                plugin: format!("mod{number}.esp"),
                origin: WorldOrigin::Mod,
                mod_ref: Some(ModRef {
                    source: "vortex".to_owned(),
                    id: format!("made-up-{number}"),
                    name: format!("Made-up mod {number}"),
                }),
            })
            .collect();
        Catalogue {
            items,
            outfits,
            sources,
        }
    }

    /// The Assets page opens from the kept catalogue in under two seconds
    /// (ADR 0122), for a catalogue as large as the reference setup's.
    #[test]
    fn a_kept_catalogue_of_realistic_size_is_read_back_within_two_seconds() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache.sqlite");
        let catalogue = catalogue_of_realistic_size();
        keep_on_disk(Some(&cache), "skyrim-se|C:/Game|en", "c1|aa", &catalogue);
        let started = std::time::Instant::now();
        let back = kept_on_disk(Some(&cache), "skyrim-se|C:/Game|en", "c1|aa");
        let took = started.elapsed();
        println!("a kept catalogue of 22,800 things was read back in {took:?}");
        assert_eq!(back.as_ref(), Some(&catalogue));
        assert!(
            took < std::time::Duration::from_secs(2),
            "reading the kept catalogue took {took:?}"
        );
    }
}
