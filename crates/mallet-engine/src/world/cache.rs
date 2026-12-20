//! The two kinds of file the tile engine writes (ADR 0124): the result of
//! each tile, and the fingerprints of each place. Both are caches: deleting
//! them only makes the next run do the work again.
//!
//! They live in the app's own data folder beside the other caches
//! (`%LOCALAPPDATA%\mod-mallet\world\<game>\`), never in a game, mod or mod
//! manager folder. A file is written whole under another name and then
//! moved into place, so a run that is stopped or crashes never leaves half a
//! file; a file that cannot be read is treated as missing.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::detect::CellDetection;
use super::fingerprint::CellFingerprint;
use super::hash::Hash128;
use super::snapshot::{Cell, PlaceKey};
use super::tiles::TileId;

/// Bumped when what the files hold, or how, changes; a file of another
/// format is not read.
const FORMAT: &str = "w1";

/// The result of one cell kept in a tile's file.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KeptCell {
    /// The hash of the inputs the result was computed from
    /// ([`super::fingerprint::Fingerprints::effective`]).
    pub effective: Hash128,
    /// The result.
    pub detection: CellDetection,
    /// What the game alone had around the cell when the result was judged
    /// ([`super::fingerprint::official_side`]), for a result that holds
    /// damage (only then is the game's side looked at); zero otherwise.
    #[serde(default)]
    pub official: Hash128,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct TileFile {
    format: String,
    detector: String,
    cells: BTreeMap<String, KeptCell>,
}

/// What the fingerprint store keeps of one cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StoredCell {
    /// The cell's own inputs.
    pub fingerprint: CellFingerprint,
    /// The hash its result was kept under.
    pub effective: Hash128,
    /// The game's side of the cell as of that judging, for a result that
    /// holds damage; zero otherwise (see [`KeptCell::official`]).
    #[serde(default)]
    pub official: Hash128,
}

/// The fingerprints of one place: what each cell looked like when it was
/// last judged.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlaceStore {
    /// The format of the file.
    pub format: String,
    /// The place the cells are in.
    pub place: PlaceKey,
    /// The detector that judged.
    pub detector: String,
    /// The stamp of the plugins the cells were read under
    /// ([`super::snapshot::WorldSnapshot::stamp`]), as of the last run.
    pub stamp: String,
    /// Whether the last run judged every cell of the place that has a mesh,
    /// so that the stamp says something about all of them. A store from
    /// before this was kept, or from a run that did not judge everything,
    /// is not: a check that finds no difference does not renew its stamp.
    #[serde(default)]
    pub complete: bool,
    /// By cell, as `column,row`.
    pub cells: BTreeMap<String, StoredCell>,
}

impl PlaceStore {
    /// A store with nothing in it, for `place` and `detector`.
    #[must_use]
    pub fn empty(place: &PlaceKey, detector: &str) -> Self {
        Self {
            format: FORMAT.to_owned(),
            place: place.clone(),
            detector: detector.to_owned(),
            stamp: String::new(),
            complete: false,
            cells: BTreeMap::new(),
        }
    }

    /// What is kept of `cell`.
    #[must_use]
    pub fn get(&self, cell: Cell) -> Option<&StoredCell> {
        self.cells.get(&cell_key(cell))
    }

    /// Keeps `stored` for `cell`.
    pub fn set(&mut self, cell: Cell, stored: StoredCell) {
        self.cells.insert(cell_key(cell), stored);
    }
}

/// A cell as it is written in a file.
#[must_use]
pub fn cell_key(cell: Cell) -> String {
    format!("{},{}", cell.0, cell.1)
}

/// A cell read back from [`cell_key`].
#[must_use]
pub fn parse_cell_key(key: &str) -> Option<Cell> {
    let (x, y) = key.split_once(',')?;
    Some((x.parse().ok()?, y.parse().ok()?))
}

/// The folder of the files of one game.
#[derive(Debug, Clone)]
pub struct WorldCache {
    dir: PathBuf,
}

impl WorldCache {
    /// The cache of the game `game_id` below `root`.
    #[must_use]
    pub fn new(root: &Path, game_id: &str) -> Self {
        Self {
            dir: root.join(game_id),
        }
    }

    /// The folder all worlds' caches live in: `world` next to the app's other
    /// caches.
    #[must_use]
    pub fn default_root() -> Option<PathBuf> {
        Some(dirs::data_local_dir()?.join("mod-mallet").join("world"))
    }

    /// The folder of this game's files.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn place_dir(&self, place: &PlaceKey) -> PathBuf {
        self.dir.join(place.file_stem())
    }

    fn tile_path(&self, tile: &TileId, size: u32) -> PathBuf {
        self.place_dir(&tile.place)
            .join(format!("tile-{size}-{}_{}.json", tile.x, tile.y))
    }

    fn store_path(&self, place: &PlaceKey) -> PathBuf {
        self.place_dir(place).join("fingerprints.json")
    }

    /// The results kept for the cells of a tile, if its file is there and
    /// was written by `detector`.
    #[must_use]
    pub fn load_tile(&self, tile: &TileId, size: u32, detector: &str) -> BTreeMap<Cell, KeptCell> {
        let Some(file) = read_json::<TileFile>(&self.tile_path(tile, size)) else {
            return BTreeMap::new();
        };
        if file.format != FORMAT || file.detector != detector {
            return BTreeMap::new();
        }
        file.cells
            .into_iter()
            .filter_map(|(key, kept)| Some((parse_cell_key(&key)?, kept)))
            .collect()
    }

    /// Keeps the results of the cells of a tile.
    pub fn save_tile(
        &self,
        tile: &TileId,
        size: u32,
        detector: &str,
        cells: &BTreeMap<Cell, KeptCell>,
    ) -> io::Result<()> {
        let file = TileFile {
            format: FORMAT.to_owned(),
            detector: detector.to_owned(),
            cells: cells
                .iter()
                .map(|(cell, kept)| (cell_key(*cell), kept.clone()))
                .collect(),
        };
        write_json(&self.tile_path(tile, size), &file)
    }

    /// The fingerprints kept for a place, if there are any in this format.
    /// A store written by another detector is still returned: it says what
    /// the cells looked like, and the caller sees the detector differs.
    #[must_use]
    pub fn load_store(&self, place: &PlaceKey) -> Option<PlaceStore> {
        let store: PlaceStore = read_json(&self.store_path(place))?;
        (store.format == FORMAT).then_some(store)
    }

    /// The fingerprints of every place that has any, in a fixed order.
    #[must_use]
    pub fn stored_places(&self) -> Vec<PlaceStore> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut stores: Vec<PlaceStore> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let store: PlaceStore = read_json(&entry.path().join("fingerprints.json"))?;
                (store.format == FORMAT).then_some(store)
            })
            .collect();
        stores.sort_by(|a, b| a.place.cmp(&b.place));
        stores
    }

    /// Keeps the fingerprints of a place.
    pub fn save_store(&self, place: &PlaceKey, store: &PlaceStore) -> io::Result<()> {
        write_json(&self.store_path(place), store)
    }

    /// Deletes every file of this game's cache.
    pub fn clear(&self) -> io::Result<()> {
        match std::fs::remove_dir_all(&self.dir) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Numbers the temporary files of this process, so that two writers of one
/// place never use the same one.
static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut partial = path.as_os_str().to_owned();
    partial.push(format!(".{}.{unique}.part", std::process::id()));
    let partial = PathBuf::from(partial);
    std::fs::write(&partial, bytes)?;
    let renamed = std::fs::rename(&partial, path);
    if renamed.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile() -> TileId {
        TileId {
            place: PlaceKey::World("Tamriel".to_owned()),
            x: -2,
            y: 5,
        }
    }

    #[test]
    fn a_tile_is_kept_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let cache = WorldCache::new(dir.path(), "skyrimse");
        let mut cells = BTreeMap::new();
        cells.insert(
            (-8, 20),
            KeptCell {
                effective: Hash128(7),
                detection: CellDetection {
                    judged: 12,
                    ..CellDetection::default()
                },
                official: Hash128(5),
            },
        );
        cache.save_tile(&tile(), 4, "d1", &cells).unwrap();
        assert_eq!(cache.load_tile(&tile(), 4, "d1"), cells);
        // Another detector, another size, another tile: nothing.
        assert!(cache.load_tile(&tile(), 4, "d2").is_empty());
        assert!(cache.load_tile(&tile(), 6, "d1").is_empty());
        let other = TileId { x: 0, ..tile() };
        assert!(cache.load_tile(&other, 4, "d1").is_empty());
    }

    #[test]
    fn a_damaged_file_is_a_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = WorldCache::new(dir.path(), "skyrimse");
        let path = cache.tile_path(&tile(), 4);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"{ not json").unwrap();
        assert!(cache.load_tile(&tile(), 4, "d1").is_empty());
        let place = PlaceKey::World("Tamriel".to_owned());
        std::fs::write(cache.store_path(&place), b"\xff\xfe").unwrap();
        assert!(cache.load_store(&place).is_none());
    }

    #[test]
    fn the_store_is_kept_per_place_and_cleared_with_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = WorldCache::new(dir.path(), "skyrimse");
        let place = PlaceKey::World("Tamriel".to_owned());
        let mut store = PlaceStore::empty(&place, "d1");
        store.stamp = "s".to_owned();
        store.set(
            (3, -4),
            StoredCell {
                fingerprint: CellFingerprint::default(),
                effective: Hash128(9),
                official: Hash128(0),
            },
        );
        cache.save_store(&place, &store).unwrap();
        assert_eq!(cache.load_store(&place), Some(store));
        assert!(
            cache
                .load_store(&PlaceKey::World("Solstheim".to_owned()))
                .is_none()
        );
        cache.clear().unwrap();
        assert!(cache.load_store(&place).is_none());
        // Clearing what is not there is fine.
        cache.clear().unwrap();
    }

    #[test]
    fn file_names_of_places_never_collide_or_escape() {
        let a = PlaceKey::World("A/B".to_owned()).file_stem();
        let b = PlaceKey::World("A_B".to_owned()).file_stem();
        let c = PlaceKey::Interior("A_B".to_owned()).file_stem();
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert!(!a.contains('/') && !a.contains('\\') && !a.contains(".."));
        assert_eq!(parse_cell_key(&cell_key((-3, 7))), Some((-3, 7)));
    }
}
