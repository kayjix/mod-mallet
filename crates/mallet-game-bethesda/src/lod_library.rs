//! The level-of-detail files of a worldspace, in the versions the game
//! uses: the terrain meshes and textures it shows from a distance, and the
//! reduced objects standing on them (ADR 0037).
//!
//! The files are found once, in the archives in load order and then the
//! loose files, and then read on demand. Nothing is written.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use crate::archive::{self, Directory};
use crate::game::Game;
use crate::ingest::VirtualData;
use crate::{archives, files, ingest};

/// The levels of detail the game uses, coarsest first: how many cells a
/// block covers in each direction.
pub const LEVELS: [u32; 4] = [32, 16, 8, 4];

/// Loose files larger than this are not read.
const MAX_LOOSE: u64 = 64 * 1024 * 1024;

/// Where a file is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// A loose file below the folder with this number in the library's
    /// folders.
    Loose(usize),
    Archive {
        archive: usize,
        index: usize,
    },
}

/// One block of level of detail, as the files name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Block {
    /// Cells per side: one of [`LEVELS`].
    pub level: u32,
    /// The cell column at the south-west corner.
    pub x: i32,
    /// The cell row at the south-west corner.
    pub y: i32,
}

/// The level-of-detail files of one worldspace.
#[derive(Debug, Default)]
pub struct LodLibrary {
    /// Every folder loose files are read from, lowest precedence first: the
    /// data directory, then the folders of a mod manager.
    folders: Vec<PathBuf>,
    world: String,
    /// What could not be read: the load order, or archives. The files in
    /// them are missing from the library.
    unreadable: Vec<String>,
    archives: Vec<(PathBuf, Directory)>,
    /// Every place each file is found, lowest precedence first.
    files: HashMap<String, Vec<Source>>,
}

impl LodLibrary {
    /// Finds the level-of-detail files of `world` (its internal name, such
    /// as `Tamriel`) in the setup of `game` in `game_dir`. `local_dir`
    /// holds `plugins.txt`, as for [`ingest::read_setup`].
    pub fn open(game: Game, game_dir: &Path, local_dir: Option<&Path>, world: &str) -> Self {
        Self::open_in(game, game_dir, local_dir, &VirtualData::default(), world)
    }

    /// [`Self::open`] for a setup whose data directory a mod manager extends
    /// with the folders of `virtual_data` (ADR 0064).
    pub fn open_in(
        game: Game,
        game_dir: &Path,
        local_dir: Option<&Path>,
        virtual_data: &VirtualData,
        world: &str,
    ) -> Self {
        let world = world.to_ascii_lowercase();
        let prefixes = [
            format!("meshes/terrain/{world}/"),
            format!("textures/terrain/{world}/"),
        ];
        let mut library =
            Self::with_prefixes_in(game, game_dir, local_dir, virtual_data, &prefixes);
        library.world = world;
        library
    }

    /// Finds every file below the folders `prefixes` (normalized, each
    /// ending in `/`, such as `meshes/`), for reading with [`Self::read`].
    pub fn with_prefixes(
        game: Game,
        game_dir: &Path,
        local_dir: Option<&Path>,
        prefixes: &[String],
    ) -> Self {
        Self::with_prefixes_in(game, game_dir, local_dir, &VirtualData::default(), prefixes)
    }

    /// [`Self::with_prefixes`] through the folders of `virtual_data`, as
    /// [`files::versions_in`] reads them.
    pub fn with_prefixes_in(
        game: Game,
        game_dir: &Path,
        local_dir: Option<&Path>,
        virtual_data: &VirtualData,
        prefixes: &[String],
    ) -> Self {
        let data_dir = crate::locate::data_dir(game_dir);
        let wanted = |path: &str| prefixes.iter().any(|prefix| path.starts_with(prefix));
        let mut library = Self {
            folders: std::iter::once(data_dir.clone())
                .chain(virtual_data.folders.iter().rev().cloned())
                .collect(),
            ..Self::default()
        };

        let active = ingest::active_plugin_files_in(game, game_dir, local_dir, virtual_data)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        if active.is_empty() {
            // No load order, or none that could be read: the archives are
            // then taken in the order their names give.
            library.unreadable.push("plugins.txt".to_owned());
        }
        let on_disk = virtual_data
            .archive_names(game, &data_dir)
            .unwrap_or_else(|_| {
                library.unreadable.push("data".to_owned());
                Vec::new()
            });
        for name in archives::load_order(game, &on_disk, &active) {
            let path = virtual_data.resolve(&data_dir, &name);
            let Ok(directory) = archive::read_directory(&path) else {
                library.unreadable.push(name);
                continue;
            };
            let archive = library.archives.len();
            let mut used = false;
            for (index, entry) in directory.paths().into_iter().enumerate() {
                let normalized = files::normalize(entry);
                if wanted(&normalized) {
                    library
                        .files
                        .entry(normalized)
                        .or_default()
                        .push(Source::Archive { archive, index });
                    used = true;
                }
            }
            if used {
                library.archives.push((path, directory));
            }
        }
        for (layer, folder) in library.folders.clone().iter().enumerate() {
            for prefix in prefixes {
                for file in loose_files(folder, prefix) {
                    library
                        .files
                        .entry(file)
                        .or_default()
                        .push(Source::Loose(layer));
                }
            }
        }
        library
    }

    /// The colour textures of the land of the coarsest blocks
    /// (`textures/terrain/<world>/<world>.32.<x>.<y>.dds`), by the cell at
    /// their south-west corner, with their paths.
    pub fn land_pictures(&self) -> Vec<(i32, i32, String)> {
        let prefix = format!("textures/terrain/{0}/{0}.32.", self.world);
        let mut found: Vec<(i32, i32, String)> = self
            .files
            .keys()
            .filter_map(|path| {
                // Normal maps (`_n.dds`) do not parse as a cell.
                let rest = path.strip_prefix(&prefix)?.strip_suffix(".dds")?;
                let (x, y) = rest.split_once('.')?;
                Some((x.parse().ok()?, y.parse().ok()?, path.clone()))
            })
            .collect();
        found.sort_unstable();
        found
    }

    /// The blocks that have land, and those that have objects.
    pub fn blocks(&self) -> (Vec<Block>, Vec<Block>) {
        let terrain = format!("meshes/terrain/{0}/{0}.", self.world);
        let objects = format!("meshes/terrain/{0}/objects/{0}.", self.world);
        let mut land = Vec::new();
        let mut things = Vec::new();
        for path in self.files.keys() {
            if let Some(rest) = path.strip_prefix(&objects) {
                things.extend(block_of(rest, ".bto"));
            } else if let Some(rest) = path.strip_prefix(&terrain) {
                land.extend(block_of(rest, ".btr"));
            }
        }
        land.sort_unstable();
        things.sort_unstable();
        (land, things)
    }

    /// The land of `block`, as the game's mesh file.
    pub fn terrain(&self, block: Block) -> Option<Vec<u8>> {
        self.read(&format!(
            "meshes/terrain/{0}/{0}.{1}.{2}.{3}.btr",
            self.world, block.level, block.x, block.y
        ))
    }

    /// The objects of `block`, as the game's mesh file.
    pub fn objects(&self, block: Block) -> Option<Vec<u8>> {
        self.read(&format!(
            "meshes/terrain/{0}/objects/{0}.{1}.{2}.{3}.bto",
            self.world, block.level, block.x, block.y
        ))
    }

    /// The path of every file this library has, normalized, in no
    /// particular order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// The file names of the archives that hold `path`, lowest precedence
    /// first.
    pub fn archives_with(&self, path: &str) -> Vec<String> {
        self.files
            .get(&files::normalize(path))
            .into_iter()
            .flatten()
            .filter_map(|source| match source {
                Source::Archive { archive, .. } => self
                    .archives
                    .get(*archive)
                    .and_then(|(file, _)| file.file_name())
                    .map(|name| name.to_string_lossy().into_owned()),
                Source::Loose(_) => None,
            })
            .collect()
    }

    /// What could not be read while the files were found: the load order
    /// (`plugins.txt`), the data directory, or archives by file name. Their
    /// files are not in the library, so what is not found may be there.
    pub fn unreadable(&self) -> &[String] {
        &self.unreadable
    }

    /// Whether `path` lies as a loose file in the data directory.
    pub fn has_loose(&self, path: &str) -> bool {
        self.files
            .get(&files::normalize(path))
            .is_some_and(|sources| {
                sources
                    .iter()
                    .any(|source| matches!(source, Source::Loose(_)))
            })
    }

    /// The file at `path` from the archive named `archive`, if it has it.
    pub fn read_from_archive(&self, path: &str, archive: &str) -> Option<Vec<u8>> {
        let path = files::normalize(path);
        self.files
            .get(&path)?
            .iter()
            .find_map(|source| match source {
                Source::Archive { archive: at, .. }
                    if self
                        .archives
                        .get(*at)
                        .and_then(|(file, _)| file.file_name())
                        .is_some_and(|name| name.eq_ignore_ascii_case(archive)) =>
                {
                    self.read_from(&path, *source)
                }
                _ => None,
            })
    }

    /// The loose file at `path` in the data directory, if there is one.
    pub fn read_loose(&self, path: &str) -> Option<Vec<u8>> {
        let path = files::normalize(path);
        self.files
            .get(&path)?
            .iter()
            .rev()
            .find_map(|source| match source {
                Source::Loose(_) => self.read_from(&path, *source),
                Source::Archive { .. } => None,
            })
    }

    /// The file at `path` below the data directory, if this library has
    /// it: a file below its folders.
    /// The version the game uses comes first; where it cannot be read, the
    /// one it would use without it.
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let path = files::normalize(path);
        self.files
            .get(&path)?
            .iter()
            .rev()
            .find_map(|source| self.read_from(&path, *source))
    }

    /// The loose file at `path` below the folder number `layer`.
    fn loose_file(&self, layer: usize, path: &str) -> Option<PathBuf> {
        let folder = self.folders.get(layer)?;
        // Paths are kept in lower case; a file system that tells case apart
        // is asked for the file as it is spelt.
        let exact = folder.join(path);
        Some(if exact.is_file() {
            exact
        } else {
            crate::locate::on_disk(folder, path)
        })
    }

    /// A text that changes when the file [`Self::read`] would read at
    /// `path` is another one or was changed: where it lies, its size and
    /// its time. `None` if no version of it can be found. Reads no file.
    pub fn identity(&self, path: &str) -> Option<String> {
        let path = files::normalize(path);
        let describe = |file: &Path| {
            let meta = std::fs::metadata(file).ok()?;
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_nanos());
            Some(format!("{}|{}|{modified}", meta.len(), file.display()))
        };
        self.files
            .get(&path)?
            .iter()
            .rev()
            .find_map(|source| match *source {
                Source::Loose(layer) => describe(&self.loose_file(layer, &path)?),
                Source::Archive { archive, index } => {
                    let (file, _) = self.archives.get(archive)?;
                    Some(format!("{}|{index}", describe(file)?))
                }
            })
    }

    fn read_from(&self, path: &str, source: Source) -> Option<Vec<u8>> {
        match source {
            Source::Loose(layer) => {
                let file = self.loose_file(layer, path)?;
                let small = std::fs::metadata(&file).is_ok_and(|meta| meta.len() <= MAX_LOOSE);
                small.then(|| std::fs::read(&file).ok()).flatten()
            }
            Source::Archive { archive, index } => {
                let (archive, directory) = self.archives.get(archive)?;
                let mut file = File::open(archive).ok()?;
                directory.read(&mut file, index)
            }
        }
    }
}

/// The block a file name such as `16.-32.0.btr` stands for.
fn block_of(rest: &str, extension: &str) -> Option<Block> {
    let name = rest.strip_suffix(extension)?;
    let mut parts = name.split('.');
    let level = parts.next()?.parse().ok()?;
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    (parts.next().is_none() && LEVELS.contains(&level)).then_some(Block { level, x, y })
}

/// The loose files below `prefix` (normalized, ending in `/`) in
/// `data_dir`, normalized. Folder names are matched without regard to case.
fn loose_files(data_dir: &Path, prefix: &str) -> Vec<String> {
    let mut folder = data_dir.to_path_buf();
    for part in prefix.split('/').filter(|part| !part.is_empty()) {
        let found = std::fs::read_dir(&folder).ok().and_then(|entries| {
            entries.filter_map(Result::ok).find_map(|entry| {
                (entry.file_name().to_string_lossy().to_ascii_lowercase() == part)
                    .then(|| entry.path())
            })
        });
        let Some(found) = found else {
            return Vec::new();
        };
        folder = found;
    }
    let mut found = Vec::new();
    let mut pending = vec![(folder, prefix.to_owned())];
    while let Some((folder, name)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let child = format!(
                "{name}{}",
                entry.file_name().to_string_lossy().to_ascii_lowercase()
            );
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push((entry.path(), format!("{child}/"))),
                Ok(kind) if kind.is_file() => found.push(child),
                _ => {}
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_names_are_read_and_others_are_not() {
        assert_eq!(
            block_of("16.-32.0.btr", ".btr"),
            Some(Block {
                level: 16,
                x: -32,
                y: 0
            })
        );
        assert_eq!(block_of("3.0.0.btr", ".btr"), None);
        assert_eq!(block_of("4.0.0.btr", ".bto"), None);
        assert_eq!(block_of("4.0.0.1.btr", ".btr"), None);
    }

    #[test]
    fn the_folders_of_a_mod_manager_are_read_and_win_over_the_data_directory() {
        let game = tempfile::tempdir().unwrap();
        let mods = tempfile::tempdir().unwrap();
        let data = game.path().join("Data/Meshes/Terrain/Tamriel");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("Tamriel.4.0.0.btr"), b"game").unwrap();
        let folder = mods.path().join("Meshes/Terrain/Tamriel");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Tamriel.4.0.0.btr"), b"mod").unwrap();
        std::fs::write(folder.join("Tamriel.4.4.0.btr"), b"only in the mod").unwrap();
        let virtual_data = VirtualData {
            folders: vec![mods.path().to_path_buf()],
        };
        let library =
            LodLibrary::open_in(Game::SkyrimSe, game.path(), None, &virtual_data, "Tamriel");
        let (land, _) = library.blocks();
        assert_eq!(land.len(), 2);
        assert_eq!(
            library
                .read("meshes/terrain/tamriel/tamriel.4.0.0.btr")
                .unwrap(),
            b"mod"
        );
        assert!(
            library
                .read("meshes/terrain/tamriel/tamriel.4.4.0.btr")
                .is_some()
        );
        // Without the folders, the mod's file is not seen.
        let plain = LodLibrary::open(Game::SkyrimSe, game.path(), None, "Tamriel");
        assert_eq!(plain.blocks().0.len(), 1);
    }

    #[test]
    fn a_file_changed_in_place_has_another_identity() {
        let game = tempfile::tempdir().unwrap();
        let folder = game.path().join("Data/Meshes/Clutter");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("box.nif");
        std::fs::write(&file, b"one").unwrap();
        let prefixes = ["meshes/".to_owned()];
        let library = LodLibrary::with_prefixes(Game::SkyrimSe, game.path(), None, &prefixes);
        let before = library.identity("meshes/clutter/box.nif").unwrap();
        assert_eq!(library.identity("meshes/clutter/box.nif").unwrap(), before);
        // A bigger file is another one even where the time is the same.
        std::fs::write(&file, b"another one").unwrap();
        let after = library.identity("meshes/clutter/box.nif").unwrap();
        assert_ne!(before, after);
        assert_eq!(library.identity("meshes/clutter/none.nif"), None);
    }

    #[test]
    fn loose_files_are_found_and_win_over_nothing() {
        let game = tempfile::tempdir().unwrap();
        let folder = game.path().join("Data/Meshes/Terrain/Tamriel/Objects");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Tamriel.4.0.0.bto"), b"objects").unwrap();
        std::fs::write(
            game.path()
                .join("Data/Meshes/Terrain/Tamriel/Tamriel.8.-8.0.btr"),
            b"land",
        )
        .unwrap();
        let library = LodLibrary::open(Game::SkyrimSe, game.path(), None, "Tamriel");
        let (land, things) = library.blocks();
        assert_eq!(
            land,
            [Block {
                level: 8,
                x: -8,
                y: 0
            }]
        );
        assert_eq!(
            things,
            [Block {
                level: 4,
                x: 0,
                y: 0
            }]
        );
        assert_eq!(library.objects(things[0]).unwrap(), b"objects");
        assert_eq!(library.read("textures/terrain/tamriel/none.dds"), None);
        // Files of other places are not this library's to read.
        assert_eq!(library.read("../secret.txt"), None);
    }
}
