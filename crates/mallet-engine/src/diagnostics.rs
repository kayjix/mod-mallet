//! What the debug page shows: the tails of the logs, the last problems in
//! them, the versions and the size of the cache; and the one thing it may
//! delete, Mod Mallet's own cache.
//!
//! Everything here only reads, except [`clear_cache`], which removes the
//! files of Mod Mallet's own cache and nothing else.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::{ManagerOptions, default_cache_path, default_log_dir};

/// How many lines of a log the page shows.
const TAIL_LINES: usize = 200;

/// How many of the last problems the page lists.
const PROBLEM_LINES: usize = 30;

/// How much of the end of a log is read. Enough for [`TAIL_LINES`] lines
/// and for finding the last problems.
const TAIL_BYTES: u64 = 256 * 1024;

/// The names of the files that make up the cache, next to each other.
const CACHE_SUFFIXES: [&str; 4] = ["", "-wal", "-shm", "-journal"];

/// One warning or error from a log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggedProblem {
    /// Where it was written: `app` or `extension`.
    pub source: String,
    /// `warn` or `error`.
    pub level: String,
    /// When, as the log wrote it (UTC).
    pub time: String,
    /// The line after the time and the level.
    pub text: String,
}

/// What the debug page shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    /// The version of this Mod Mallet.
    pub app_version: String,
    /// The operating system and its architecture.
    pub os: String,
    /// The last lines of the app's log, oldest first.
    pub app_log: Vec<String>,
    /// The last lines of the Vortex extension's log, if there is one.
    pub extension_log: Option<Vec<String>>,
    /// The last warnings and errors of both logs, newest last.
    pub problems: Vec<LoggedProblem>,
    /// The version of the extension in Vortex's folder, if one is there.
    pub extension_installed: Option<String>,
    /// The version of the extension Vortex runs right now, if it answers.
    pub extension_running: Option<String>,
    /// The size of the cache in bytes, if there is one.
    pub cache_bytes: Option<u64>,
    /// How long ago the cache was last written, in seconds.
    pub cache_age_secs: Option<u64>,
}

/// Reads what the debug page shows. A log or file that cannot be read is
/// left out.
pub fn diagnostics(options: &ManagerOptions) -> Diagnostics {
    let app_log = default_log_dir().map(|dir| tail_of(&dir.join(crate::LOG_FILE)));
    let extension_log = options
        .link_dir()
        .map(|dir| tail_of(&dir.join("extension.log")))
        .filter(|lines| !lines.is_empty());
    let mut problems = Vec::new();
    for (source, lines) in [
        ("app", app_log.as_deref()),
        ("extension", extension_log.as_deref()),
    ] {
        problems.extend(
            lines
                .unwrap_or_default()
                .iter()
                .filter_map(|line| problem_of(source, line)),
        );
    }
    problems.sort_by(|a, b| a.time.cmp(&b.time));
    let skip = problems.len().saturating_sub(PROBLEM_LINES);
    problems.drain(..skip);
    let installed = options
        .vortex_data_dir()
        .and_then(|dir| mallet_source_vortex::link::installed_extension(&dir).version);
    let running = options
        .link_dir()
        .and_then(|dir| mallet_source_vortex::link::Link::new(dir).running())
        .map(|running| running.version);
    let cache = default_cache_path().and_then(|path| cache_facts(&path));
    Diagnostics {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        app_log: app_log.unwrap_or_default(),
        extension_log,
        problems,
        extension_installed: installed,
        extension_running: running,
        cache_bytes: cache.map(|(bytes, _)| bytes),
        cache_age_secs: cache.and_then(|(_, age)| age),
    }
}

/// The folder the Vortex extension writes its log into.
pub fn extension_log_dir(options: &ManagerOptions) -> Option<PathBuf> {
    options.link_dir()
}

/// The last [`TAIL_LINES`] lines of the file at `path`; none if it cannot
/// be read.
fn tail_of(path: &Path) -> Vec<String> {
    read_tail(path).unwrap_or_default()
}

fn read_tail(path: &Path) -> std::io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let start = length.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if start > 0 && !lines.is_empty() {
        // The first line is probably cut in two.
        lines.remove(0);
    }
    let skip = lines.len().saturating_sub(TAIL_LINES);
    lines.drain(..skip);
    Ok(lines)
}

/// The warning or error a log line is, if it is one. Both logs start a
/// line with a UTC time and then the level, in capitals in the app's log
/// and in small letters in the extension's.
fn problem_of(source: &str, line: &str) -> Option<LoggedProblem> {
    let mut parts = line.split_whitespace();
    let time = parts.next()?;
    let level = parts.next()?.to_ascii_lowercase();
    if level != "warn" && level != "error" {
        return None;
    }
    if !time.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let text = line
        .trim_start()
        .strip_prefix(time)?
        .trim_start()
        .get(level.len()..)?
        .trim()
        .to_string();
    Some(LoggedProblem {
        source: source.to_string(),
        level,
        time: time.to_string(),
        text,
    })
}

/// The size of the cache files at `path`, and how long ago the newest of
/// them was written.
fn cache_facts(path: &Path) -> Option<(u64, Option<u64>)> {
    let mut bytes = 0;
    let mut newest: Option<SystemTime> = None;
    let mut found = false;
    for file in cache_files(path) {
        let Ok(metadata) = std::fs::metadata(&file) else {
            continue;
        };
        found = true;
        bytes += metadata.len();
        if let Ok(modified) = metadata.modified() {
            newest = Some(newest.map_or(modified, |known| known.max(modified)));
        }
    }
    let age = newest
        .and_then(|time| SystemTime::now().duration_since(time).ok())
        .map(|age| age.as_secs());
    found.then_some((bytes, age))
}

/// The files that make up the caches next to `path`: the file itself and
/// the one of every other game (`cache-fallout4.sqlite`), each with its
/// side files.
fn cache_files(path: &Path) -> Vec<PathBuf> {
    let mut mains: Vec<PathBuf> = mallet_game_bethesda::Game::ALL
        .into_iter()
        .map(|game| crate::game_cache_path(path, game))
        .collect();
    mains.dedup();
    mains
        .iter()
        .flat_map(|main| {
            CACHE_SUFFIXES.iter().map(move |suffix| {
                let mut name = main.as_os_str().to_os_string();
                name.push(suffix);
                PathBuf::from(name)
            })
        })
        .collect()
}

/// Deletes Mod Mallet's own caches, the files of every game in their
/// standard place and the side files that belong to them, and forgets what was kept in memory. The next
/// scan reads everything afresh. Nothing of a game, a mod or a mod manager
/// is touched. Returns how many bytes were freed.
///
/// # Errors
///
/// If a file of the cache cannot be removed, for example because it is
/// still in use.
pub fn clear_cache() -> std::io::Result<u64> {
    crate::catalogue::forget();
    let Some(path) = default_cache_path() else {
        return Ok(0);
    };
    clear_cache_at(&path)
}

fn clear_cache_at(path: &Path) -> std::io::Result<u64> {
    let mut freed = 0;
    for file in cache_files(path) {
        let Ok(metadata) = std::fs::metadata(&file) else {
            continue;
        };
        std::fs::remove_file(&file)?;
        freed += metadata.len();
    }
    tracing::info!(freed, "the cache was cleared");
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_line_of_the_app_log_is_a_problem() {
        let line = "2026-11-15T20:22:55.123Z  WARN the catalogue could not be kept";
        let problem = problem_of("app", line);
        assert_eq!(
            problem,
            Some(LoggedProblem {
                source: "app".into(),
                level: "warn".into(),
                time: "2026-11-15T20:22:55.123Z".into(),
                text: "the catalogue could not be kept".into(),
            })
        );
    }

    #[test]
    fn the_extensions_small_letter_levels_count_too() {
        let line = "2026-11-15T20:22:55.456Z error deployment failed {\"x\":1}";
        let problem = problem_of("extension", line).unwrap();
        assert_eq!(problem.level, "error");
        assert_eq!(problem.text, "deployment failed {\"x\":1}");
    }

    #[test]
    fn information_and_noise_are_not_problems() {
        assert_eq!(
            problem_of("app", "2026-11-15T20:22:55Z  INFO all well"),
            None
        );
        assert_eq!(problem_of("app", ""), None);
        assert_eq!(problem_of("app", "WARN without a time"), None);
        assert_eq!(problem_of("app", "2026"), None);
    }

    #[test]
    fn the_tail_keeps_the_last_lines_only() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("log");
        let text = (0..500).fold(String::new(), |text, n| text + &format!("line {n}\n"));
        std::fs::write(&file, text).unwrap();
        let lines = read_tail(&file).unwrap();
        assert_eq!(lines.len(), TAIL_LINES);
        assert_eq!(lines.last().map(String::as_str), Some("line 499"));
        assert_eq!(read_tail(&dir.path().join("none")).ok(), None);
    }

    #[test]
    fn clearing_removes_the_cache_files_and_nothing_next_to_them() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache.sqlite");
        std::fs::write(&cache, [0_u8; 10]).unwrap();
        std::fs::write(dir.path().join("cache.sqlite-wal"), [0_u8; 5]).unwrap();
        std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
        assert_eq!(cache_facts(&cache).map(|(bytes, _)| bytes), Some(15));
        assert_eq!(clear_cache_at(&cache).unwrap(), 15);
        assert!(!cache.exists());
        assert!(dir.path().join("settings.json").exists());
        assert_eq!(cache_facts(&cache), None);
        assert_eq!(clear_cache_at(&cache).unwrap(), 0);
    }

    #[test]
    fn the_caches_of_other_games_are_measured_and_cleared_too() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache.sqlite");
        std::fs::write(&cache, [0_u8; 10]).unwrap();
        std::fs::write(dir.path().join("cache-fallout4.sqlite"), [0_u8; 20]).unwrap();
        std::fs::write(dir.path().join("cache-fallout4.sqlite-wal"), [0_u8; 3]).unwrap();
        std::fs::write(dir.path().join("cache-notes.sqlite"), [0_u8; 7]).unwrap();
        assert_eq!(cache_facts(&cache).map(|(bytes, _)| bytes), Some(33));
        assert_eq!(clear_cache_at(&cache).unwrap(), 33);
        assert!(!dir.path().join("cache-fallout4.sqlite").exists());
        assert!(dir.path().join("cache-notes.sqlite").exists());
    }

    proptest::proptest! {
        #[test]
        fn a_log_line_of_any_text_is_read_or_declined(
            source in ".{0,12}",
            line in ".{0,200}",
        ) {
            let _ = problem_of(&source, &line);
        }

        #[test]
        fn a_line_shaped_like_the_logs_but_with_odd_text_is_read_or_declined(
            time in "[0-9TZ:.-]{0,30}",
            level in "[a-zA-Zä]{0,8}",
            rest in ".{0,80}",
        ) {
            let _ = problem_of("app", &format!("{time}  {level} {rest}"));
        }
    }
}
