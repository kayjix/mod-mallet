//! Finds the games and their files on this machine.
//!
//! A game is looked for where its launchers say they put it: the entry
//! Bethesda's launcher writes into the registry, Steam's game libraries,
//! and the entry GOG Galaxy writes. A directory counts only if the game's
//! program is in it, so an entry left behind by an uninstalled game is not
//! taken for the game.
//!
//! Every function here returns `None` when it cannot tell. Callers then ask
//! the user instead of guessing.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use mallet_core::LocationOrigin;

use crate::game::{Game, LogPlace};

/// The directory `game` is installed in, and how it was found.
pub fn game_dir(game: Game) -> Option<(PathBuf, LocationOrigin)> {
    let is_game = |dir: &Path| is_installed_in(game, dir);
    if let Some(dir) = registry::bethesda(game).filter(|dir| is_game(dir)) {
        return Some((dir, LocationOrigin::Registry));
    }
    if let Some(dir) = steam_libraries()
        .into_iter()
        .flat_map(|library| {
            game.steam_folders()
                .iter()
                .map(move |folder| library.join("steamapps").join("common").join(folder))
        })
        .find(|dir| is_game(dir))
    {
        return Some((dir, LocationOrigin::Steam));
    }
    game.gog_ids()
        .iter()
        .filter_map(|id| registry::gog(id))
        .find(|dir| is_game(dir))
        .map(|dir| (dir, LocationOrigin::Gog))
}

/// Whether `dir` holds `game`: its program is there, and, where another
/// game runs on the same program, the file that tells them apart is there
/// for this game and not for the other (Enderal's launcher beside Skyrim
/// Special Edition's program, ADR 0078).
pub fn is_installed_in(game: Game, dir: &Path) -> bool {
    let has = |file: &str| dir.join(file).is_file();
    has(game.executable())
        && game.launcher().is_none_or(has)
        && Game::ALL
            .into_iter()
            .filter(|other| *other != game && other.executable() == game.executable())
            .filter_map(Game::launcher)
            .all(|launcher| !has(launcher))
}

/// The games that are installed on this machine, with their directories
/// and how each was found.
pub fn installed_games() -> Vec<(Game, PathBuf, LocationOrigin)> {
    Game::ALL
        .into_iter()
        .filter_map(|game| game_dir(game).map(|(dir, origin)| (game, dir, origin)))
        .collect()
}

/// The log the script extender of `game`, installed in `game_dir`, wrote
/// the last time the game started.
///
/// The file is not guaranteed to exist: the extender may not be installed,
/// or the game may never have been started through it.
pub fn extender_log(game: Game, game_dir: Option<&Path>) -> Option<PathBuf> {
    match game.script_extender().log? {
        LogPlace::MyGames { folder, file } => Some(
            folder
                .split('/')
                .fold(
                    dirs::document_dir()?
                        .join("My Games")
                        .join(game.my_games_folder()),
                    |path, part| path.join(part),
                )
                .join(file),
        ),
        LogPlace::GameDir { file } => game_dir.map(|dir| dir.join(file)),
    }
}

/// The folder whose `Data` folder holds the plugins and archives of `game`
/// installed in `dir`: `dir` itself for every game but Oblivion
/// Remastered, whose old game data lies four folders further down
/// (ADR 0065). A `dir` that already is that folder, or that does not have
/// it, is taken as it is, so that the user may name either.
///
/// Every check of plugins, archives and loose files reads below this
/// folder, so the paths the game sees start with `data/` in every game.
pub fn data_root(game: Game, dir: &Path) -> PathBuf {
    let below = game.data_root();
    if below.is_empty() {
        return dir.to_path_buf();
    }
    let root = below
        .iter()
        .fold(dir.to_path_buf(), |path, folder| path.join(folder));
    if root.is_dir() {
        root
    } else {
        dir.to_path_buf()
    }
}

/// The directory `game` is installed in, from the folder [`data_root`]
/// gives: `root` itself for every game but Oblivion Remastered, where it
/// lies four folders above. A `root` that does not end in those folders is
/// taken as the installation itself. Only compares names.
pub fn install_dir(game: Game, root: &Path) -> PathBuf {
    let below = game.data_root();
    let mut install = root;
    for folder in below.iter().rev() {
        let matches = install
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(folder));
        match install.parent() {
            Some(parent) if matches => install = parent,
            _ => return root.to_path_buf(),
        }
    }
    install.to_path_buf()
}

/// The plugins that come with `game`, in lower case: its own, and the
/// Creation Club content the game lists in its `.ccc` file. The game's
/// updates replace them, so whatever is changed in them does not last.
///
/// Only reads; a missing or unreadable list counts as empty.
pub fn shipped_plugins(game: Game, game_dir: &Path) -> Vec<String> {
    let mut plugins: Vec<String> = game
        .official_plugins()
        .iter()
        .map(|plugin| (*plugin).to_owned())
        .collect();
    if let Some(list) = game.creation_club_list()
        && let Ok(bytes) = std::fs::read(game_dir.join(list))
    {
        plugins.extend(
            String::from_utf8_lossy(&bytes)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_lowercase),
        );
    }
    plugins
}

/// The folders of Steam's game libraries on this machine: Steam's own
/// folder and those listed in its `libraryfolders.vdf`.
pub fn steam_libraries() -> Vec<PathBuf> {
    let Some(steam) = registry::steam() else {
        return Vec::new();
    };
    let mut libraries = vec![steam.clone()];
    if let Ok(bytes) = std::fs::read(steam.join("steamapps").join("libraryfolders.vdf")) {
        for path in library_paths(&String::from_utf8_lossy(&bytes)) {
            if !libraries.contains(&path) {
                libraries.push(path);
            }
        }
    }
    libraries
}

/// The library folders named in the text of a `libraryfolders.vdf`.
///
/// The file is Valve's key-value format; each library is a block with a
/// line `"path"  "D:\\SteamLibrary"`. Only those lines are read. Anything
/// else in the file is skipped, whatever it is.
pub fn library_paths(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("\"path\"")?.trim();
            let value = rest.strip_prefix('"')?.strip_suffix('"')?;
            let value = value.replace("\\\\", "\\");
            (!value.is_empty()).then(|| PathBuf::from(value))
        })
        .collect()
}

/// Reading the entries launchers write into the Windows registry.
#[cfg(windows)]
mod registry {
    use std::path::PathBuf;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};

    use crate::game::Game;

    /// A text value of a key, as a path; `None` if it is missing or empty.
    fn value(root: winreg::HKEY, key: &str, name: &str) -> Option<PathBuf> {
        let key = RegKey::predef(root)
            .open_subkey_with_flags(key, KEY_READ | KEY_WOW64_32KEY)
            .ok()?;
        let path: String = key.get_value(name).ok()?;
        let path = path.trim();
        (!path.is_empty()).then(|| PathBuf::from(path))
    }

    /// Where Bethesda's launcher, or Steam on its behalf, says the game is.
    pub(super) fn bethesda(game: Game) -> Option<PathBuf> {
        value(
            HKEY_LOCAL_MACHINE,
            &format!(r"SOFTWARE\Bethesda Softworks\{}", game.registry_key()?),
            "installed path",
        )
    }

    /// Where GOG Galaxy installed the game with GOG's identifier `id`.
    pub(super) fn gog(id: &str) -> Option<PathBuf> {
        value(
            HKEY_LOCAL_MACHINE,
            &format!(r"SOFTWARE\GOG.com\Games\{id}"),
            "path",
        )
    }

    /// Steam's own folder.
    pub(super) fn steam() -> Option<PathBuf> {
        value(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
            .or_else(|| value(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"))
    }
}

/// Other systems have no registry; nothing is found there.
#[cfg(not(windows))]
mod registry {
    use std::path::PathBuf;

    use crate::game::Game;

    pub(super) fn bethesda(_game: Game) -> Option<PathBuf> {
        None
    }

    pub(super) fn gog(_id: &str) -> Option<PathBuf> {
        None
    }

    pub(super) fn steam() -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_plugins_and_its_creation_club_list_are_shipped() {
        let game = tempfile::tempdir().unwrap();
        std::fs::write(
            game.path().join("Skyrim.ccc"),
            "ccBGSSSE001-Fish.esm\r\n\r\nccQDRSSE001-SurvivalMode.esl\r\n",
        )
        .unwrap();

        let plugins = shipped_plugins(Game::SkyrimSe, game.path());

        assert!(plugins.contains(&"dawnguard.esm".to_owned()));
        assert!(plugins.contains(&"ccbgssse001-fish.esm".to_owned()));
        assert!(plugins.contains(&"ccqdrsse001-survivalmode.esl".to_owned()));
        assert_eq!(plugins.len(), Game::SkyrimSe.official_plugins().len() + 2);
    }

    #[test]
    fn without_a_creation_club_list_only_the_games_own_plugins_are_shipped() {
        let game = tempfile::tempdir().unwrap();
        assert_eq!(
            shipped_plugins(Game::SkyrimSe, game.path()).len(),
            Game::SkyrimSe.official_plugins().len()
        );
    }

    #[test]
    fn games_without_creation_club_ignore_a_stray_list() {
        let game = tempfile::tempdir().unwrap();
        std::fs::write(game.path().join("Skyrim.ccc"), "ccBGSSSE001-Fish.esm\r\n").unwrap();
        assert_eq!(
            shipped_plugins(Game::FalloutNv, game.path()),
            Game::FalloutNv.official_plugins()
        );
    }

    #[test]
    fn extenders_of_the_older_games_log_into_the_game_directory() {
        let dir = Path::new("game");
        assert_eq!(
            extender_log(Game::FalloutNv, Some(dir)),
            Some(dir.join("nvse.log"))
        );
        assert_eq!(extender_log(Game::Oblivion, None), None);
    }

    #[test]
    fn oblivion_remastered_keeps_its_data_four_folders_down() {
        let install = tempfile::tempdir().unwrap();
        let root = install
            .path()
            .join("OblivionRemastered/Content/Dev/ObvData");
        // Before the folder exists, the directory is taken as it is.
        assert_eq!(
            data_root(Game::OblivionRemastered, install.path()),
            install.path()
        );
        std::fs::create_dir_all(root.join("Data")).unwrap();

        assert_eq!(data_root(Game::OblivionRemastered, install.path()), root);
        // Naming the folder itself works as well.
        assert_eq!(data_root(Game::OblivionRemastered, &root), root);
        assert_eq!(install_dir(Game::OblivionRemastered, &root), install.path());
        let lower = install
            .path()
            .join("oblivionremastered/content/dev/obvdata");
        assert_eq!(
            install_dir(Game::OblivionRemastered, &lower),
            install.path()
        );
        assert_eq!(
            install_dir(Game::OblivionRemastered, install.path()),
            install.path()
        );
        // The other games read below their installation.
        assert_eq!(data_root(Game::Oblivion, install.path()), install.path());
        assert_eq!(install_dir(Game::Oblivion, &root), root);
        // OBSE64 logs into `My Games`, wherever the game lies.
        if dirs::document_dir().is_some() {
            assert!(
                extender_log(Game::OblivionRemastered, Some(&root))
                    .is_some_and(|log| log.ends_with("Oblivion Remastered/OBSE/Logs/obse64.txt"))
            );
        }
    }

    #[test]
    fn library_paths_are_read_from_the_library_list() {
        let text = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"489830"		"14773925436"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
	"2"
	{
		"path"		""
	}
}
"#;
        assert_eq!(
            library_paths(text),
            [
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
    }

    #[test]
    fn a_game_directory_without_the_games_program_is_not_the_game() {
        // Nothing on a test machine is installed under these names; the
        // check only must not mistake an empty answer for a game.
        for game in Game::ALL {
            if let Some((dir, _)) = game_dir(game) {
                assert!(dir.join(game.executable()).is_file());
            }
        }
    }

    #[test]
    fn enderal_and_skyrim_special_edition_are_told_apart_by_the_launcher() {
        let skyrim = tempfile::tempdir().unwrap();
        std::fs::write(skyrim.path().join("SkyrimSE.exe"), b"").unwrap();
        assert!(is_installed_in(Game::SkyrimSe, skyrim.path()));
        assert!(!is_installed_in(Game::EnderalSe, skyrim.path()));

        let enderal = tempfile::tempdir().unwrap();
        std::fs::write(enderal.path().join("SkyrimSE.exe"), b"").unwrap();
        std::fs::write(enderal.path().join("Enderal Launcher.exe"), b"").unwrap();
        assert!(is_installed_in(Game::EnderalSe, enderal.path()));
        assert!(!is_installed_in(Game::SkyrimSe, enderal.path()));
        assert!(!is_installed_in(Game::Fallout4, enderal.path()));
    }

    proptest::proptest! {
        #[test]
        fn library_lists_never_panic(text in ".*") {
            let _ = library_paths(&text);
        }
    }
}

/// The folders the script extender's plugins of `game` are looked for in,
/// as the game sees them: below each of `folders` that a mod manager lays
/// over the data directory (ADR 0064), the one that wins first, then in
/// the installation `install`. Where a folder is there in more than one
/// spelling, which only a system that minds case allows, each of them is
/// listed, the one [`on_disk`] picks first. Only reads directory listings.
pub fn extender_plugin_dirs(game: Game, install: &Path, folders: &[PathBuf]) -> Vec<PathBuf> {
    extender_plugin_dirs_with(game, install, folders, &listing)
}

/// [`extender_plugin_dirs`], with `list` giving the names in a folder.
fn extender_plugin_dirs_with(
    game: Game,
    install: &Path,
    folders: &[PathBuf],
    list: &dyn Fn(&Path) -> Vec<OsString>,
) -> Vec<PathBuf> {
    let plugin_dir = game.script_extender().plugin_dir;
    let below_data = mallet_core::GamePath::new(plugin_dir)
        .strip_base(&mallet_core::GamePath::new("data"))
        .map(|below| below.as_str().to_owned());
    let mut dirs: Vec<PathBuf> = below_data.map_or_else(Vec::new, |below| {
        folders
            .iter()
            .flat_map(|folder| every_spelling_with(folder, &below, list))
            .collect()
    });
    dirs.extend(every_spelling_with(install, plugin_dir, list));
    dirs
}

/// The game's data folder below `game_dir`, as it is spelt on disk:
/// `Data` as the games' installers write it, else whatever spelling is
/// there. Only reads a directory listing.
pub fn data_dir(game_dir: &Path) -> PathBuf {
    on_disk(game_dir, DATA_FOLDER)
}

/// How the games' installers spell the data folder.
const DATA_FOLDER: &str = "Data";

/// `relative` (folders separated by `/`) below `base`, as it is spelt on
/// disk. Windows does not care how a folder's name is spelt; Linux does,
/// and games keep `Data`, `SKSE` and `Plugins` in whatever case their
/// installers chose. Each folder is matched as written first, then without
/// regard to case (see [`spelling`]); where none matches, the rest is
/// joined as written, so the result names the place even if it does not
/// exist. Only reads directory listings.
pub fn on_disk(base: &Path, relative: &str) -> PathBuf {
    on_disk_with(base, relative, &listing)
}

/// Every spelling of `relative` below `base` that is there, the one
/// [`on_disk`] gives first, then the others in a fixed order. A system
/// that ignores case has at most one; Linux can have `SKSE/Plugins` and
/// `skse/plugins` side by side. Where none is there, the one [`on_disk`]
/// names. Only reads directory listings.
pub fn every_spelling(base: &Path, relative: &str) -> Vec<PathBuf> {
    every_spelling_with(base, relative, &listing)
}

/// The names directly in `folder`; none where it cannot be listed.
fn listing(folder: &Path) -> Vec<OsString> {
    std::fs::read_dir(folder).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name())
                .collect()
        },
    )
}

/// [`on_disk`], with `list` giving the names in a folder.
fn on_disk_with(base: &Path, relative: &str, list: &dyn Fn(&Path) -> Vec<OsString>) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        let names = list(&path);
        path = match spelling(part, &names) {
            Some(name) => path.join(name),
            None => path.join(part),
        };
    }
    path
}

/// [`every_spelling`], with `list` giving the names in a folder.
fn every_spelling_with(
    base: &Path,
    relative: &str,
    list: &dyn Fn(&Path) -> Vec<OsString>,
) -> Vec<PathBuf> {
    let found = spelt_with(base, relative, list);
    if found.is_empty() {
        vec![on_disk_with(base, relative, list)]
    } else {
        found
    }
}

/// Every spelling of `relative` below `base` that `list` shows is there,
/// in the order of [`every_spelling`]; none where it is not there at all.
fn spelt_with(base: &Path, relative: &str, list: &dyn Fn(&Path) -> Vec<OsString>) -> Vec<PathBuf> {
    let mut paths = vec![base.to_path_buf()];
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        paths = paths
            .iter()
            .flat_map(|path| {
                let names = list(path);
                spellings(part, &names)
                    .into_iter()
                    .map(|name| path.join(name))
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    paths
}

/// The plugin file of Base Object Swapper as the game sees it: in the
/// first of `folders` laid over the data directory (ADR 0064) that has it,
/// else in the data directory below `game_dir`; `None` where it is in
/// none of them. Whatever the case of its folders' names. Only reads
/// directory listings.
pub fn object_swapper(game_dir: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    object_swapper_with(game_dir, folders, &listing)
        .into_iter()
        .find(|path| path.is_file())
}

/// Where [`object_swapper`] looks, in order, as `list` shows it is there.
fn object_swapper_with(
    game_dir: &Path,
    folders: &[PathBuf],
    list: &dyn Fn(&Path) -> Vec<OsString>,
) -> Vec<PathBuf> {
    let plugin = crate::swap::SWAPPER_PLUGIN;
    folders
        .iter()
        .flat_map(|folder| spelt_with(folder, plugin, list))
        .chain(spelt_with(
            game_dir,
            &format!("{DATA_FOLDER}/{plugin}"),
            list,
        ))
        .collect()
}

/// Which of `names`, the names in one folder, stands for `part`: the one
/// spelt exactly so, else the first in byte order of those that differ
/// from it only in case. The order makes the choice the same on every run,
/// whatever order the folder lists its names in.
pub fn spelling<'a>(part: &str, names: &'a [OsString]) -> Option<&'a OsString> {
    spellings(part, names).into_iter().next()
}

/// Every one of `names` that stands for `part`: the one spelt exactly so
/// first, then those that differ from it only in case, in byte order.
fn spellings<'a>(part: &str, names: &'a [OsString]) -> Vec<&'a OsString> {
    let mut found: Vec<&OsString> = names
        .iter()
        .filter(|name| name.to_string_lossy().eq_ignore_ascii_case(part))
        .collect();
    found.sort_by(|a, b| {
        let inexact = |name: &OsString| name.to_str() != Some(part);
        inexact(a).cmp(&inexact(b)).then_with(|| a.cmp(b))
    });
    found.dedup();
    found
}

#[cfg(test)]
mod on_disk_tests {
    use std::collections::BTreeMap;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use super::{
        Game, extender_plugin_dirs_with, object_swapper_with, on_disk, on_disk_with, spelling,
        spelt_with,
    };

    /// The listing of a file system that minds case, as Linux does, holding
    /// `paths` below `root`. `reversed` lists each folder backwards, so a
    /// test can show the result does not depend on the order of a listing.
    fn tree(paths: &[&str], reversed: bool) -> impl Fn(&Path) -> Vec<OsString> {
        let mut children: BTreeMap<PathBuf, Vec<OsString>> = BTreeMap::new();
        for path in paths {
            let mut at = PathBuf::from("root");
            for part in path.split('/') {
                let names = children.entry(at.clone()).or_default();
                if !names.iter().any(|name| name == part) {
                    names.push(part.into());
                }
                at.push(part);
            }
        }
        move |folder| {
            let mut names = children.get(folder).cloned().unwrap_or_default();
            if reversed {
                names.reverse();
            }
            names
        }
    }

    fn root(relative: &str) -> PathBuf {
        relative
            .split('/')
            .filter(|part| !part.is_empty())
            .fold(PathBuf::from("root"), |path, part| path.join(part))
    }

    fn names(names: &[&str]) -> Vec<OsString> {
        names.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_exact_spelling_wins_whatever_the_order_of_the_listing() {
        for listed in [names(&["skse", "SKSE"]), names(&["SKSE", "skse"])] {
            assert_eq!(spelling("SKSE", &listed).unwrap(), "SKSE");
            assert_eq!(spelling("skse", &listed).unwrap(), "skse");
            // Neither is exact: the same one every time.
            assert_eq!(spelling("Skse", &listed).unwrap(), "SKSE");
        }
        assert_eq!(spelling("skse", &names(&["textures"])), None);
    }

    #[test]
    fn two_spellings_of_a_folder_give_the_same_path_on_every_run() {
        let paths = ["Data/SKSE/Plugins/a.dll", "Data/skse/plugins/b.dll"];
        for reversed in [false, true] {
            let list = tree(&paths, reversed);
            assert_eq!(
                on_disk_with(&root(""), "Data/SKSE/Plugins", &list),
                root("Data/SKSE/Plugins")
            );
            assert_eq!(
                on_disk_with(&root(""), "data/skse/plugins", &list),
                root("Data/skse/plugins")
            );
            assert_eq!(
                spelt_with(&root(""), "data/skse/plugins", &list),
                [root("Data/skse/plugins"), root("Data/SKSE/Plugins")]
            );
        }
    }

    #[test]
    fn extender_plugins_are_looked_for_in_every_spelling_of_their_folder() {
        // A Mod Organizer mod with `SKSE/Plugins`, another with
        // `skse/plugins`, and the game with both.
        let paths = [
            "mods/One/SKSE/Plugins/one.dll",
            "mods/Two/skse/plugins/two.dll",
            "game/Data/SKSE/Plugins/extender.dll",
            "game/Data/skse/plugins/loose.dll",
        ];
        let list = tree(&paths, true);
        let folders = [root("mods/One"), root("mods/Two")];
        assert_eq!(
            extender_plugin_dirs_with(Game::SkyrimSe, &root("game"), &folders, &list),
            [
                root("mods/One/SKSE/Plugins"),
                root("mods/Two/skse/plugins"),
                root("game/Data/skse/plugins"),
                root("game/Data/SKSE/Plugins"),
            ]
        );
    }

    #[test]
    fn the_object_swapper_is_found_whatever_the_case_of_its_folders() {
        let list = tree(&["game/data/skse/plugins/po3_baseobjectswapper.dll"], false);
        assert_eq!(
            object_swapper_with(&root("game"), &[], &list),
            [root("game/data/skse/plugins/po3_baseobjectswapper.dll")]
        );
        let list = tree(
            &["mods/Swapper/skse/plugins/po3_BaseObjectSwapper.dll"],
            false,
        );
        assert_eq!(
            object_swapper_with(&root("game"), &[root("mods/Swapper")], &list),
            [root("mods/Swapper/skse/plugins/po3_BaseObjectSwapper.dll")]
        );
        let nothing: [PathBuf; 0] = [];
        assert_eq!(
            object_swapper_with(&root("game"), &[], &tree(&["game/Data"], false)),
            nothing
        );
    }

    #[test]
    fn the_data_folder_is_found_in_lower_case() {
        let list = tree(&["game/data/Skyrim.esm"], false);
        assert_eq!(
            on_disk_with(&root("game"), "Data", &list),
            root("game/data")
        );
        let list = tree(&["game/data/a.esp", "game/Data/b.esp"], true);
        assert_eq!(
            on_disk_with(&root("game"), "Data", &list),
            root("game/Data")
        );
    }

    proptest::proptest! {
        #[test]
        fn choosing_a_spelling_never_panics(
            part in ".*",
            listed in proptest::collection::vec(".*", 0..4),
            relative in ".*",
        ) {
            let listed: Vec<OsString> = listed.iter().map(OsString::from).collect();
            let _ = spelling(&part, &listed);
            let list = |_: &Path| listed.clone();
            let _ = on_disk_with(&root(""), &relative, &list);
            let _ = spelt_with(&root(""), &relative.chars().take(40).collect::<String>(), &list);
        }
    }

    #[test]
    fn folders_are_found_however_they_are_spelt() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("Data").join("SKSE").join("Plugins")).unwrap();
        let found = on_disk(root.path(), "data/skse/plugins");
        assert_eq!(found, root.path().join("Data").join("SKSE").join("Plugins"));
        assert!(found.is_dir());
    }

    #[test]
    fn a_missing_folder_is_joined_as_written() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("Data")).unwrap();
        assert_eq!(
            on_disk(root.path(), "data/skse/plugins"),
            root.path().join("Data").join("skse").join("plugins")
        );
    }
}
