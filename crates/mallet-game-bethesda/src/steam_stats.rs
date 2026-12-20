//! Reads how many of a game's Steam achievements the player has, from the
//! files Steam keeps on this machine (ADR 0123).
//!
//! Steam writes two binary key-value files per game below
//! `appcache/stats`: `UserGameStatsSchema_<app>.bin` names the game's
//! achievements, and `UserGameStats_<account>_<app>.bin` holds, per stat, a
//! number whose bits say which achievements the account has. Both are
//! Valve's binary key-value format. Nothing is sent anywhere and nothing is
//! written to Steam.
//!
//! A file is untrusted input like any other (ADR 0013): [`parse`] accepts
//! any bytes, keeps what it could read and never panics.

use std::path::Path;
use std::time::SystemTime;

use mallet_core::{SteamAchievements, SteamAchievementsStatus};

use crate::game::Game;
use crate::locate;

/// How deep sections may nest before the rest of a file is not read.
const MAX_DEPTH: usize = 12;
/// The largest stats file that is read, in bytes.
const MAX_FILE: u64 = 8 * 1024 * 1024;

/// What a node of a binary key-value file holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A section of named children.
    Section(Vec<Node>),
    /// A text.
    Text(String),
    /// A whole number.
    Int(i64),
    /// Something this reader has no use for (a decimal, a colour).
    Other,
}

/// A named value of a binary key-value file.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The key.
    pub name: String,
    /// What it holds.
    pub value: Value,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Self> {
        match &self.value {
            Value::Section(children) => children.iter().find(|child| child.name == name),
            _ => None,
        }
    }

    fn children(&self) -> &[Self] {
        match &self.value {
            Value::Section(children) => children,
            _ => &[],
        }
    }

    fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    fn int(&self) -> Option<i64> {
        match self.value {
            Value::Int(number) => Some(number),
            _ => None,
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    /// A zero-terminated text; the end of the data ends it too.
    fn text(&mut self) -> Option<String> {
        let rest = self.bytes.get(self.at..)?;
        let length = rest.iter().position(|byte| *byte == 0);
        let text = String::from_utf8_lossy(rest.get(..length.unwrap_or(rest.len()))?).into_owned();
        self.at += length.map_or(rest.len(), |length| length + 1);
        Some(text)
    }

    /// A zero-terminated text of 16-bit characters.
    fn wide_text(&mut self) -> Option<String> {
        let mut units = Vec::new();
        loop {
            let pair = self.take(2)?;
            let unit = u16::from_le_bytes([*pair.first()?, *pair.get(1)?]);
            if unit == 0 {
                break;
            }
            units.push(unit);
        }
        Some(String::from_utf16_lossy(&units))
    }

    fn int32(&mut self) -> Option<i64> {
        let raw = self.take(4)?;
        let array: [u8; 4] = raw.try_into().ok()?;
        Some(i64::from(i32::from_le_bytes(array)))
    }

    fn int64(&mut self) -> Option<i64> {
        let raw = self.take(8)?;
        let array: [u8; 8] = raw.try_into().ok()?;
        Some(i64::from_le_bytes(array))
    }

    /// The nodes of one section, up to its end mark. The second
    /// field is `false` where the data ended or was not understood before the mark.
    fn section(&mut self, depth: usize) -> (Vec<Node>, bool) {
        let mut nodes = Vec::new();
        loop {
            let Some(kind) = self.byte() else {
                return (nodes, false);
            };
            if kind == 8 {
                return (nodes, true);
            }
            let Some(name) = self.text() else {
                return (nodes, false);
            };
            let value = match kind {
                0 => {
                    if depth >= MAX_DEPTH {
                        return (nodes, false);
                    }
                    let (children, whole) = self.section(depth + 1);
                    nodes.push(Node {
                        name,
                        value: Value::Section(children),
                    });
                    if !whole {
                        return (nodes, false);
                    }
                    continue;
                }
                1 => self.text().map(Value::Text),
                2 => self.int32().map(Value::Int),
                3 | 4 | 6 => self.take(4).map(|_| Value::Other),
                5 => self.wide_text().map(Value::Text),
                7 | 10 => self.int64().map(Value::Int),
                _ => None,
            };
            let Some(value) = value else {
                return (nodes, false);
            };
            nodes.push(Node { name, value });
        }
    }
}

/// The top-level nodes of the bytes of a binary key-value file. What cannot
/// be read is left out together with everything after it.
#[must_use]
pub fn parse(bytes: &[u8]) -> Vec<Node> {
    let mut reader = Reader { bytes, at: 0 };
    let mut roots = Vec::new();
    loop {
        let (nodes, whole) = reader.section(0);
        roots.extend(nodes);
        // A stray end mark at the top level: carry on after it.
        if !whole || reader.at >= bytes.len() {
            break;
        }
    }
    roots
}

/// One achievement of a game's schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaAchievement {
    /// The stat whose bits hold it.
    pub stat: String,
    /// Its bit in that stat.
    pub bit: u32,
    /// Its English name, if the schema has one.
    pub name: Option<String>,
}

/// The achievements a schema file names, in the order of the file.
#[must_use]
pub fn schema_achievements(roots: &[Node]) -> Vec<SchemaAchievement> {
    let mut found = Vec::new();
    for root in roots {
        let Some(stats) = root.child("stats") else {
            continue;
        };
        for stat in stats.children() {
            let Some(bits) = stat.child("bits") else {
                continue;
            };
            for bit in bits.children() {
                let Ok(index) = bit.name.parse::<u32>() else {
                    continue;
                };
                let name = bit
                    .child("display")
                    .and_then(|display| display.child("name"))
                    .and_then(|name| name.child("english"))
                    .and_then(Node::text)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned);
                found.push(SchemaAchievement {
                    stat: stat.name.clone(),
                    bit: index,
                    name,
                });
            }
        }
    }
    found
}

/// What a per-account stats file holds of one stat: the number whose bits
/// are the achievements, by stat.
fn stat_bits(roots: &[Node], stat: &str) -> Option<u32> {
    roots.iter().find_map(|root| {
        let number = root.child(stat)?.child("data")?.int()?;
        // Only the lowest 32 bits are achievements; the number is read as unsigned.
        Some(u32::try_from(number & 0xFFFF_FFFF).unwrap_or(0))
    })
}

/// How many of the schema's achievements the stats have, and the English
/// names of those missing. A schema without achievements is `None`.
#[must_use]
pub fn count(schema: &[Node], stats: &[Node]) -> Option<SteamAchievements> {
    let all = schema_achievements(schema);
    if all.is_empty() {
        return None;
    }
    let mut earned = 0_u32;
    let mut missing = Vec::new();
    for achievement in &all {
        let has = stat_bits(stats, &achievement.stat)
            .and_then(|bits| bits.checked_shr(achievement.bit))
            .is_some_and(|bits| bits & 1 == 1);
        if has {
            earned = earned.saturating_add(1);
        } else if let Some(name) = &achievement.name {
            missing.push(name.clone());
        }
    }
    Some(SteamAchievements {
        status: SteamAchievementsStatus::Read,
        total: u32::try_from(all.len()).unwrap_or(u32::MAX),
        earned,
        missing,
    })
}

/// The Steam application number of a game.
#[must_use]
pub const fn app_id(game: Game) -> u32 {
    match game {
        Game::SkyrimSe => 489_830,
        Game::SkyrimVr => 611_670,
        Game::Skyrim => 72_850,
        Game::Fallout4 => 377_160,
        Game::Fallout4Vr => 611_660,
        Game::FalloutNv => 22_380,
        Game::Fallout3 => 22_370,
        Game::Oblivion => 22_330,
        Game::OblivionRemastered => 2_623_190,
        Game::EnderalSe => 933_480,
    }
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > MAX_FILE {
        return None;
    }
    std::fs::read(path).ok()
}

/// How many of the achievements of Steam application `app` the account
/// that played it last has, from the `appcache/stats` folder of the Steam
/// folder `steam`.
#[must_use]
pub fn read_in(steam: &Path, app: u32) -> SteamAchievements {
    let folder = steam.join("appcache").join("stats");
    let schema = read_limited(&folder.join(format!("UserGameStatsSchema_{app}.bin")));
    let Some(schema) = schema else {
        return SteamAchievements::unavailable(SteamAchievementsStatus::NoStats);
    };
    let suffix = format!("_{app}.bin");
    // The account that played last first; one whose file cannot be read or
    // does not match the schema is skipped for the next.
    let mut files: Vec<(SystemTime, std::path::PathBuf)> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("UserGameStats_") && name.ends_with(&suffix)
        })
        .map(|entry| {
            let at = entry
                .metadata()
                .and_then(|data| data.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (at, entry.path())
        })
        .collect();
    files.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let parsed_schema = parse(&schema);
    files
        .iter()
        .find_map(|(_, path)| {
            let roots = parse(&read_limited(path)?);
            if roots.is_empty() {
                return None;
            }
            count(&parsed_schema, &roots)
        })
        .unwrap_or_else(|| SteamAchievements::unavailable(SteamAchievementsStatus::NoStats))
}

/// How many of `game`'s Steam achievements the player has, from the Steam
/// folder of this machine.
#[must_use]
pub fn read(game: Game) -> SteamAchievements {
    match locate::steam_libraries().first() {
        Some(steam) => read_in(steam, app_id(game)),
        None => SteamAchievements::unavailable(SteamAchievementsStatus::NoSteam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds binary key-value bytes for the tests.
    #[derive(Default)]
    struct Kv(Vec<u8>);

    impl Kv {
        fn open(mut self, name: &str) -> Self {
            self.0.push(0);
            self.0.extend(name.as_bytes());
            self.0.push(0);
            self
        }
        fn close(mut self) -> Self {
            self.0.push(8);
            self
        }
        fn text(mut self, name: &str, value: &str) -> Self {
            self.0.push(1);
            self.0.extend(name.as_bytes());
            self.0.push(0);
            self.0.extend(value.as_bytes());
            self.0.push(0);
            self
        }
        fn int(mut self, name: &str, value: i32) -> Self {
            self.0.push(2);
            self.0.extend(name.as_bytes());
            self.0.push(0);
            self.0.extend(value.to_le_bytes());
            self
        }
    }

    fn schema() -> Vec<u8> {
        let mut kv = Kv::default().open("1").open("stats").open("1").open("bits");
        for (bit, id, name) in [(0, "A", "First"), (1, "B", "Second"), (3, "C", "Fourth")] {
            kv = kv
                .open(&bit.to_string())
                .text("name", id)
                .open("display")
                .open("name")
                .text("english", name)
                .close()
                .close()
                .close();
        }
        kv.close().close().close().close().close().0
    }

    fn stats(data: i32) -> Vec<u8> {
        Kv::default()
            .open("cache")
            .int("crc", 7)
            .open("1")
            .int("data", data)
            .close()
            .close()
            .0
    }

    #[test]
    fn counts_the_bits_of_the_stat() {
        let found = count(&parse(&schema()), &parse(&stats(0b1001))).expect("achievements");
        assert_eq!(found.total, 3);
        assert_eq!(found.earned, 2);
        assert_eq!(found.missing, ["Second"]);
        assert_eq!(found.status, SteamAchievementsStatus::Read);
    }

    #[test]
    fn a_full_set_misses_nothing() {
        let found = count(&parse(&schema()), &parse(&stats(-1))).expect("achievements");
        assert_eq!((found.total, found.earned), (3, 3));
        assert_eq!(found.missing.len(), 0);
    }

    #[test]
    fn a_stat_without_data_counts_nothing() {
        let none = Kv::default().open("cache").int("crc", 7).close().0;
        let found = count(&parse(&schema()), &parse(&none)).expect("achievements");
        assert_eq!((found.total, found.earned), (3, 0));
    }

    #[test]
    fn a_schema_without_achievements_says_nothing() {
        assert_eq!(count(&parse(b""), &parse(&stats(1))), None);
        let bare = Kv::default().open("1").open("stats").close().close().0;
        assert_eq!(count(&parse(&bare), &parse(&stats(1))), None);
    }

    #[test]
    fn a_cut_file_keeps_what_was_read() {
        let bytes = schema();
        for end in 0..bytes.len() {
            let _ = parse(bytes.get(..end).unwrap_or_default());
        }
        let cut = bytes.get(..bytes.len() - 6).unwrap_or_default();
        assert!(schema_achievements(&parse(cut)).len() > 1);
    }

    #[test]
    fn deep_nesting_is_not_followed() {
        let mut bytes = Vec::new();
        for _ in 0..200 {
            bytes.extend([0, b'a', 0]);
        }
        let _ = parse(&bytes);
    }

    #[test]
    fn wide_texts_and_long_numbers_are_read() {
        let mut bytes = vec![5, b'w', 0];
        bytes.extend([b'h', 0, b'i', 0, 0, 0]);
        bytes.extend([10, b'n', 0]);
        bytes.extend(5_i64.to_le_bytes());
        bytes.push(8);
        let nodes = parse(&bytes);
        assert_eq!(nodes.first().and_then(Node::text), Some("hi"));
        assert_eq!(nodes.get(1).and_then(Node::int), Some(5));
    }

    #[test]
    fn reads_the_newest_account_of_a_steam_folder() {
        let dir = tempfile::tempdir().expect("temp dir");
        let folder = dir.path().join("appcache").join("stats");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(folder.join("UserGameStatsSchema_42.bin"), schema()).expect("schema");
        std::fs::write(folder.join("UserGameStats_1_42.bin"), stats(0b1)).expect("stats");
        let found = read_in(dir.path(), 42);
        assert_eq!((found.total, found.earned), (3, 1));
        let nothing = read_in(dir.path(), 43);
        assert_eq!(nothing.status, SteamAchievementsStatus::NoStats);
    }

    #[test]
    fn several_accounts_read_the_one_that_played_last() {
        let dir = tempfile::tempdir().expect("temp dir");
        let folder = dir.path().join("appcache").join("stats");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(folder.join("UserGameStatsSchema_42.bin"), schema()).expect("schema");
        let old = folder.join("UserGameStats_1_42.bin");
        let new = folder.join("UserGameStats_2_42.bin");
        std::fs::write(&old, stats(-1)).expect("old");
        std::fs::write(&new, stats(0b1)).expect("new");
        let base = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let later = base + std::time::Duration::from_secs(500);
        std::fs::File::options()
            .write(true)
            .open(&old)
            .expect("open")
            .set_modified(base)
            .expect("time");
        std::fs::File::options()
            .write(true)
            .open(&new)
            .expect("open")
            .set_modified(later)
            .expect("time");
        assert_eq!(read_in(dir.path(), 42).earned, 1);
        // The newest file is broken: the next account is read.
        std::fs::write(&new, [0xFF, 0xFF]).expect("break");
        std::fs::File::options()
            .write(true)
            .open(&new)
            .expect("open")
            .set_modified(later)
            .expect("time");
        assert_eq!(read_in(dir.path(), 42).earned, 3);
    }

    #[test]
    fn every_game_has_its_own_application() {
        let mut ids: Vec<u32> = Game::ALL.into_iter().map(app_id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Game::ALL.len());
        assert_eq!(app_id(Game::SkyrimSe), 489_830);
    }

    proptest::proptest! {
        #[test]
        fn never_panics(bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..400)) {
            let nodes = parse(&bytes);
            let _ = schema_achievements(&nodes);
            let _ = count(&nodes, &nodes);
        }

        #[test]
        fn never_panics_on_mostly_structure(
            bytes in proptest::collection::vec(
                proptest::prop_oneof![0u8..=11, proptest::prelude::any::<u8>()],
                0..400,
            ),
        ) {
            let nodes = parse(&bytes);
            let _ = count(&nodes, &nodes);
        }
    }
}
