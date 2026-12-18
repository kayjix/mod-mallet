//! Where a patch decides something differently from another patch of the
//! user, read without writing anything. The window asks for it to show the
//! clashes of the patch being edited before it is written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use mallet_core::patch_clash::PatchClash;
use mallet_core::{Patch, PatchManifest};

use crate::actions::{ManagerOptions, patch_file_named};

/// The places where `patch` clashes with the other patches written next to
/// it, in a fixed order. Empty when the patch has no manifest, when no mod
/// manager is known, or when no other patch has been written. Only reads.
#[must_use]
pub fn patch_clashes(patch: &Patch, options: &ManagerOptions) -> Vec<PatchClash> {
    patch_file_named(&patch.name, options).map_or_else(Vec::new, |archive| {
        patch.manifest.as_ref().map_or_else(Vec::new, |manifest| {
            mallet_core::patch_clash::clashes(manifest, &MANIFESTS.beside(&archive))
        })
    })
}

/// The manifests of the other written patches, kept between asks.
static MANIFESTS: ManifestCache = ManifestCache::new();

/// What is known of one written patch file: how it looked when it was read
/// (its size and the time it was last changed) and the manifest in it.
type Entry = (u64, Option<SystemTime>, Option<PatchManifest>);

/// The manifests of the written patches by file, kept as long as the file
/// keeps its size and its time of change, so that an ask again (the page asks
/// after every change) does not read an unchanged patch again. Lives in
/// memory only.
struct ManifestCache {
    kept: Mutex<BTreeMap<PathBuf, Entry>>,
    /// How many files were read, for the tests.
    #[cfg(test)]
    reads: std::sync::atomic::AtomicUsize,
}

impl ManifestCache {
    const fn new() -> Self {
        Self {
            kept: Mutex::new(BTreeMap::new()),
            #[cfg(test)]
            reads: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    /// The manifests of the patches written beside `archive`, as
    /// [`crate::patch_archive::written_manifests`] tells them, with the files
    /// that are the same as at the last ask not read again. Files gone are
    /// forgotten.
    fn beside(&self, archive: &Path) -> Vec<PatchManifest> {
        let files = crate::patch_archive::written_archives(archive);
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|path, _| files.contains(path));
        let mut found = Vec::new();
        for path in &files {
            let Ok(meta) = std::fs::metadata(path) else {
                kept.remove(path);
                continue;
            };
            let (size, changed) = (meta.len(), meta.modified().ok());
            let same = kept.get(path).is_some_and(|(was_size, was_changed, _)| {
                *was_size == size && *was_changed == changed && changed.is_some()
            });
            if !same {
                #[cfg(test)]
                self.reads
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let manifest = crate::patch_archive::manifest_in_file(path);
                kept.insert(path.clone(), (size, changed, manifest));
            }
            if let Some((_, _, Some(manifest))) = kept.get(path) {
                found.push(manifest.clone());
            }
        }
        found
    }
}

/// The clashes of `patch` with the patches written in the folder of
/// `archive`, the archive of `patch` itself left out.
pub(crate) fn clashes_beside(patch: &Patch, archive: &Path) -> Vec<PatchClash> {
    patch.manifest.as_ref().map_or_else(Vec::new, |manifest| {
        mallet_core::patch_clash::clashes(
            manifest,
            &crate::patch_archive::written_manifests(archive),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(name: &str, decisions: &[(&str, Option<&str>)]) -> Patch {
        Patch {
            name: name.to_owned(),
            manifest: Some(PatchManifest {
                name: name.to_owned(),
                decisions: decisions
                    .iter()
                    .map(|(key, value)| ((*key).to_owned(), value.map(str::to_owned)))
                    .collect(),
                ..PatchManifest::default()
            }),
            ..Patch::default()
        }
    }

    fn write(folder: &Path, file: &str, patch: &Patch) {
        crate::patch::write_zip(
            &folder.join(file),
            &crate::patch::patch_files(patch, &[("P.esp".to_owned(), b"TES4".to_vec())]),
        )
        .unwrap();
    }

    #[test]
    fn a_decision_made_differently_in_another_written_patch_is_a_clash() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "other.zip",
            &patch("Other", &[("move:a.esp|1", Some("y"))]),
        );
        let mine = patch("Mine", &[("move:a.esp|1", Some("x"))]);
        let found = clashes_beside(&mine, &folder.path().join("mine.zip"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].patch, "Other");
        assert_eq!(found[0].record, "move:a.esp|1");
    }

    #[test]
    fn the_older_version_of_the_same_patch_and_agreeing_patches_are_no_clash() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "mine.zip",
            &patch("Mine", &[("move:a.esp|1", Some("y"))]),
        );
        write(
            folder.path(),
            "other.zip",
            &patch("Other", &[("move:a.esp|1", Some("x"))]),
        );
        let mine = patch("Mine", &[("move:a.esp|1", Some("x"))]);
        assert_eq!(
            clashes_beside(&mine, &folder.path().join("mine.zip")).len(),
            0
        );
    }

    #[test]
    fn a_patch_without_a_manifest_clashes_with_nothing() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "other.zip",
            &patch("Other", &[("a:b", None)]),
        );
        let bare = Patch::default();
        assert_eq!(clashes_beside(&bare, &folder.path().join("x.zip")).len(), 0);
    }

    fn reads(cache: &ManifestCache) -> usize {
        cache.reads.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[test]
    fn an_unchanged_patch_is_not_read_again_and_a_changed_one_is() {
        let folder = tempfile::tempdir().unwrap();
        let other = folder.path().join("other.zip");
        write(
            folder.path(),
            "other.zip",
            &patch("Other", &[("a:b", Some("x"))]),
        );
        write(
            folder.path(),
            "third.zip",
            &patch("Third", &[("a:b", Some("y"))]),
        );
        let mine = folder.path().join("mine.zip");
        let cache = ManifestCache::new();

        let first = cache.beside(&mine);
        assert_eq!(first.len(), 2);
        assert_eq!(reads(&cache), 2);
        // Asked again with nothing changed: the same answer, nothing read.
        assert_eq!(cache.beside(&mine), first);
        assert_eq!(reads(&cache), 2);

        // One file changes (another size): only that one is read again.
        write(
            folder.path(),
            "other.zip",
            &patch("Other", &[("a:b", Some("x")), ("c:d", Some("z"))]),
        );
        let changed = cache.beside(&mine);
        assert_eq!(reads(&cache), 3);
        assert_eq!(changed.len(), 2);
        assert_eq!(changed.first().map(|m| m.decisions.len()), Some(2));
        assert_eq!(changed.first().map(|m| m.name.as_str()), Some("Other"));

        // A file that goes is forgotten; the rest is not read again.
        std::fs::remove_file(&other).unwrap();
        assert_eq!(cache.beside(&mine).len(), 1);
        assert_eq!(reads(&cache), 3);
    }

    #[test]
    fn the_cache_tells_what_reading_every_time_tells() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "other.zip",
            &patch("Other", &[("a:b", Some("x"))]),
        );
        std::fs::write(folder.path().join("broken.zip"), b"not a zip").unwrap();
        let mine = folder.path().join("mine.zip");
        let cache = ManifestCache::new();
        assert_eq!(
            cache.beside(&mine),
            crate::patch_archive::written_manifests(&mine)
        );
        assert_eq!(cache.beside(&mine).len(), 1);
    }
}
