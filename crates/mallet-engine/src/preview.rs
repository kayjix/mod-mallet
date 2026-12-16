//! Pictures of the files a finding is about, for the window: every version
//! of a texture that the setup has, small enough to show side by side.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mallet_core::{FilePreview, GamePath, ModRef, ModSource, NoModSource, PreviewVersion};
use mallet_game_bethesda::files::{self, Origin};
use mallet_source_vortex::VortexDeployment;

use crate::ScanOptions;
use crate::managers::GameView;

/// The largest width or height of a picture.
const MAX_SIDE: u32 = 256;

/// How long a preview is kept. The window asks again for the same file each
/// time a duel is looked at; the archives would be opened every time.
const KEEP_FOR: Duration = Duration::from_secs(30);

/// How many previews are kept at most.
const KEEP_AT_MOST: usize = 64;

/// What a preview was made for: the game directory, the folders a mod
/// manager lays over it, and the file.
type PreviewKey = (PathBuf, Vec<PathBuf>, String);

/// The previews made lately, so that looking at a duel again does not read
/// its archives again.
struct Kept {
    entries: Vec<(Instant, PreviewKey, FilePreview)>,
}

impl Kept {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// The preview kept for `key` at `now`, if it is still fresh.
    fn get(&self, now: Instant, key: &PreviewKey) -> Option<FilePreview> {
        self.entries
            .iter()
            .find(|(made, kept, _)| kept == key && now.saturating_duration_since(*made) < KEEP_FOR)
            .map(|(_, _, preview)| preview.clone())
    }

    /// Keeps `preview` for `key`, forgetting stale and the oldest ones.
    fn put(&mut self, now: Instant, key: PreviewKey, preview: FilePreview) {
        self.entries.retain(|(made, kept, _)| {
            kept != &key && now.saturating_duration_since(*made) < KEEP_FOR
        });
        if self.entries.len() >= KEEP_AT_MOST {
            self.entries.remove(0);
        }
        self.entries.push((now, key, preview));
    }
}

static KEPT: Mutex<Kept> = Mutex::new(Kept::new());

/// Every version of the file at `path` (below the data directory) that the
/// setup has, as pictures where the file is a texture that can be shown;
/// the version the game uses comes last. Only reads.
pub fn file_preview(options: &ScanOptions, path: &str) -> Option<FilePreview> {
    let (game, game_dir) = options.known_game()?;
    // Under Mod Organizer the copies lie in the mods' folders (ADR 0064).
    let view = GameView::of(options);
    let key = (
        game_dir.clone(),
        view.virtual_data.folders.clone(),
        path.to_owned(),
    );
    if let Some(preview) = KEPT
        .lock()
        .ok()
        .and_then(|kept| kept.get(Instant::now(), &key))
    {
        return Some(preview);
    }
    // Where the game's folder is all there is (no Mod Organizer), the index
    // kept for the setup tells which archives hold the file; reading every
    // archive's table of contents again for each file took half a second.
    let sources = (view.layout.is_none() && crate::versions::Sources::covers(path))
        .then(|| crate::versions::sources(options))
        .flatten();
    let indexed = sources.as_ref().map(|sources| sources.file_versions(path));
    let found = indexed.unwrap_or_else(|| {
        let local_dir = view.local_dir(options);
        files::versions_in(
            game,
            &game_dir,
            local_dir.as_deref(),
            &view.virtual_data,
            path,
        )
    });
    // The index holds Vortex's manifest already; parsing it again for
    // each file is slow.
    let own_deployment;
    let mods: &dyn ModSource = if let Some(sources) = &sources {
        sources.as_ref()
    } else {
        own_deployment = deployment(options, &game_dir);
        own_deployment.as_ref()
    };
    let inside = |name: &str| GamePath::new(&format!("data/{name}"));
    let versions = found
        .into_iter()
        .map(|version| {
            let (archive, provided_by) = match version.origin {
                Origin::Loose => (None, inside(path.trim_start_matches("data/"))),
                Origin::Archive(name) => {
                    let provided_by = inside(&name);
                    (Some(name), provided_by)
                }
            };
            let provider =
                provider_of_version(&view, mods, version.folder.as_deref(), &provided_by);
            PreviewVersion {
                original: provider.is_none()
                    && archive
                        .as_deref()
                        .is_some_and(|name| game.ships_archive(name)),
                archive,
                provider,
                image: picture(&version.bytes),
            }
        })
        .collect();
    let preview = FilePreview {
        path: path.to_owned(),
        versions,
    };
    if let Ok(mut kept) = KEPT.lock() {
        kept.put(Instant::now(), key, preview.clone());
    }
    Some(preview)
}

/// The mod a version of a file comes from: under Mod Organizer the mod
/// whose folder holds the copy or its archive (`folder`), and nobody's for
/// a copy in the data directory itself; else the mod Vortex deployed
/// `provided_by` from.
pub(crate) fn provider_of_version(
    view: &GameView,
    mods: &dyn ModSource,
    folder: Option<&Path>,
    provided_by: &GamePath,
) -> Option<ModRef> {
    match folder {
        Some(folder) => view.mod_in(folder),
        None if view.layout.is_some() => None,
        None => mods.provider_of(provided_by),
    }
}

/// Which mod deployed which file, if Vortex says so; otherwise nothing.
pub(crate) fn deployment(options: &ScanOptions, game_dir: &Path) -> Box<dyn ModSource> {
    let manifest_path = options
        .deployment_manifest
        .clone()
        .unwrap_or_else(|| mallet_source_vortex::data_manifest_path(game_dir));
    std::fs::read_to_string(manifest_path)
        .ok()
        .and_then(|text| VortexDeployment::parse(&text, &game_dir.to_string_lossy()).ok())
        .map_or_else(
            || Box::new(NoModSource) as Box<dyn ModSource>,
            |deployment| Box::new(deployment),
        )
}

/// A texture as a small PNG, from the largest mipmap level that fits.
fn picture(bytes: &[u8]) -> Option<String> {
    let image = files::thumbnail(bytes, MAX_SIDE)?;
    let png = crate::png::encode_rgb(image.width, image.height, &image.pixels).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        mallet_core::encoding::base64(&png)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(path: &str) -> PreviewKey {
        (PathBuf::from("game"), Vec::new(), path.to_owned())
    }

    fn preview(path: &str) -> FilePreview {
        FilePreview {
            path: path.to_owned(),
            versions: Vec::new(),
        }
    }

    #[test]
    fn a_preview_is_kept_for_a_while_and_then_forgotten() {
        let mut kept = Kept::new();
        let start = Instant::now();
        kept.put(start, key("a.dds"), preview("a.dds"));
        assert!(kept.get(start, &key("a.dds")).is_some());
        assert!(kept.get(start, &key("b.dds")).is_none());
        assert!(kept.get(start + KEEP_FOR, &key("a.dds")).is_none());
    }

    #[test]
    fn the_cache_never_holds_more_than_its_limit() {
        let mut kept = Kept::new();
        let start = Instant::now();
        for index in 0..KEEP_AT_MOST + 10 {
            let path = format!("{index}.dds");
            kept.put(start, key(&path), preview(&path));
        }
        assert_eq!(kept.entries.len(), KEEP_AT_MOST);
        assert!(kept.get(start, &key("0.dds")).is_none());
        assert!(kept.get(start, &key("73.dds")).is_some());
    }
}
