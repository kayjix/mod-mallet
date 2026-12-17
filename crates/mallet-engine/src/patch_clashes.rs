//! Where a patch decides something differently from another patch of the
//! user, read without writing anything. The window asks for it to show the
//! clashes of the patch being edited before it is written.

use std::path::Path;

use mallet_core::Patch;
use mallet_core::patch_clash::PatchClash;

use crate::actions::{ManagerOptions, patch_file_named};

/// The places where `patch` clashes with the other patches written next to
/// it, in a fixed order. Empty when the patch has no manifest, when no mod
/// manager is known, or when no other patch has been written. Only reads.
#[must_use]
pub fn patch_clashes(patch: &Patch, options: &ManagerOptions) -> Vec<PatchClash> {
    patch_file_named(&patch.name, options)
        .map_or_else(Vec::new, |archive| clashes_beside(patch, &archive))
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
    use mallet_core::PatchManifest;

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
}
