//! The games Mod Mallet knows by name, in one table.
//!
//! The mod managers name a game in their own words: Mod Organizer writes
//! `Skyrim Special Edition` into `ModOrganizer.ini` and `SkyrimSE` into a
//! mod's `meta.ini`; Vortex says `skyrimse`. This table says which of those
//! is which game and where its mods live on Nexus Mods, so that the readers
//! of the managers do not each keep a list that can drift from the others.

/// The kind of game LOOT knows a game as. Several games can share one: LOOT
/// reads Enderal Special Edition as Skyrim Special Edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootKind {
    /// Skyrim Special Edition.
    SkyrimSe,
    /// Skyrim VR.
    SkyrimVr,
    /// The original Skyrim.
    Skyrim,
    /// Fallout 4.
    Fallout4,
    /// Fallout 4 VR.
    Fallout4Vr,
    /// Fallout: New Vegas.
    FalloutNv,
    /// Fallout 3.
    Fallout3,
    /// Oblivion.
    Oblivion,
    /// Oblivion Remastered.
    OblivionRemastered,
}

/// How LOOT knows a game: its kind, and the name of the folder LOOT keeps
/// the game's data in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LootGame {
    /// LOOT's kind of game.
    pub kind: LootKind,
    /// The folder below LOOT's data folder.
    pub folder: &'static str,
}

/// One game and the names the mod managers know it by.
struct KnownGame {
    /// Mod Mallet's identifier of the game, which is Vortex's; `None` for a
    /// game whose mods have a Nexus Mods page but which Mod Mallet does not
    /// support (the first Enderal runs on Skyrim, but is a game of its own).
    id: Option<&'static str>,
    /// The names Mod Organizer writes into `ModOrganizer.ini`, in lower
    /// case.
    instance_names: &'static [&'static str],
    /// The names a mod's `meta.ini` or Vortex's state gives the game, in
    /// lower case.
    short_names: &'static [&'static str],
    /// The domain of the game's mods on Nexus Mods.
    nexus_domain: &'static str,
    /// Whether the game's `plugins.txt` lists every plugin and marks the
    /// active ones with `*` (the games since Skyrim Special Edition), or
    /// lists only the active ones (the older games).
    plugins_starred: bool,
    /// How LOOT knows the game.
    loot: Option<LootGame>,
}

const fn loot(kind: LootKind, folder: &'static str) -> LootGame {
    LootGame { kind, folder }
}

const GAMES: &[KnownGame] = &[
    KnownGame {
        id: Some("skyrimse"),
        instance_names: &["skyrim special edition"],
        short_names: &["skyrimse", "skyrimspecialedition"],
        nexus_domain: "skyrimspecialedition",
        plugins_starred: true,
        loot: Some(loot(LootKind::SkyrimSe, "Skyrim Special Edition")),
    },
    KnownGame {
        // Skyrim VR plays the mods made for the Special Edition.
        id: Some("skyrimvr"),
        instance_names: &["skyrim vr"],
        short_names: &["skyrimvr"],
        nexus_domain: "skyrimspecialedition",
        plugins_starred: true,
        loot: Some(loot(LootKind::SkyrimVr, "Skyrim VR")),
    },
    KnownGame {
        id: Some("skyrim"),
        instance_names: &["skyrim"],
        short_names: &["skyrim"],
        nexus_domain: "skyrim",
        plugins_starred: false,
        loot: Some(loot(LootKind::Skyrim, "Skyrim")),
    },
    KnownGame {
        id: Some("fallout4"),
        instance_names: &["fallout 4"],
        short_names: &["fallout4"],
        nexus_domain: "fallout4",
        plugins_starred: true,
        loot: Some(loot(LootKind::Fallout4, "Fallout4")),
    },
    KnownGame {
        id: Some("fallout4vr"),
        instance_names: &["fallout 4 vr"],
        short_names: &["fallout4vr"],
        nexus_domain: "fallout4",
        plugins_starred: true,
        loot: Some(loot(LootKind::Fallout4Vr, "Fallout4VR")),
    },
    KnownGame {
        // Tale of Two Wastelands is played in New Vegas.
        id: Some("falloutnv"),
        instance_names: &["new vegas", "fallout nv", "ttw"],
        short_names: &["falloutnv", "newvegas"],
        nexus_domain: "newvegas",
        plugins_starred: false,
        loot: Some(loot(LootKind::FalloutNv, "FalloutNV")),
    },
    KnownGame {
        id: Some("fallout3"),
        instance_names: &["fallout 3"],
        short_names: &["fallout3"],
        nexus_domain: "fallout3",
        plugins_starred: false,
        loot: Some(loot(LootKind::Fallout3, "Fallout3")),
    },
    KnownGame {
        id: Some("oblivion"),
        instance_names: &["oblivion"],
        short_names: &["oblivion"],
        nexus_domain: "oblivion",
        plugins_starred: false,
        loot: Some(loot(LootKind::Oblivion, "Oblivion")),
    },
    KnownGame {
        id: Some("oblivionremastered"),
        instance_names: &["oblivion remastered"],
        short_names: &["oblivionremastered"],
        nexus_domain: "oblivionremastered",
        plugins_starred: true,
        loot: Some(loot(LootKind::OblivionRemastered, "Oblivion Remastered")),
    },
    KnownGame {
        id: Some("enderalspecialedition"),
        instance_names: &["enderal special edition"],
        short_names: &["enderalse", "enderalspecialedition"],
        nexus_domain: "enderalspecialedition",
        plugins_starred: true,
        loot: Some(loot(LootKind::SkyrimSe, "Enderal Special Edition")),
    },
    KnownGame {
        id: None,
        instance_names: &[],
        short_names: &["enderal"],
        nexus_domain: "enderal",
        plugins_starred: false,
        loot: None,
    },
];

/// Mod Mallet's identifier of a game, given the name Mod Organizer writes
/// into `ModOrganizer.ini` (`Skyrim Special Edition`; case and surrounding
/// blanks do not matter). `None` for games Mod Mallet does not know, such
/// as the first Enderal.
pub fn id_of_instance_name(name: &str) -> Option<&'static str> {
    let wanted = name.trim().to_lowercase();
    GAMES
        .iter()
        .find(|game| game.instance_names.contains(&wanted.as_str()))
        .and_then(|game| game.id)
}

/// The domain of a game's mods on Nexus Mods, given the short name a mod's
/// `meta.ini` or Vortex's state gives it (`SkyrimSE`, `skyrimse`).
pub fn nexus_domain_of_short_name(name: &str) -> Option<&'static str> {
    let wanted = name.trim().to_lowercase();
    GAMES
        .iter()
        .find(|game| game.short_names.contains(&wanted.as_str()))
        .map(|game| game.nexus_domain)
}

/// The domain of a game's mods on Nexus Mods, given Mod Mallet's
/// identifier of the game.
pub fn nexus_domain_of_id(id: &str) -> Option<&'static str> {
    GAMES
        .iter()
        .find(|game| game.id == Some(id))
        .map(|game| game.nexus_domain)
}

/// Whether the `plugins.txt` of the game with the identifier `id` marks the
/// active plugins with `*` among all of them (`Some(true)`), or lists only
/// the active ones (`Some(false)`). `None` for a game that is not in the
/// table: the file's format is not known.
pub fn plugins_txt_is_starred(id: &str) -> Option<bool> {
    GAMES
        .iter()
        .find(|game| game.id == Some(id))
        .map(|game| game.plugins_starred)
}

/// How LOOT knows the game with Mod Mallet's identifier `id`. `None` for a
/// game LOOT does not know.
pub fn loot_game_of_id(id: &str) -> Option<LootGame> {
    GAMES
        .iter()
        .find(|game| game.id == Some(id))
        .and_then(|game| game.loot)
}

/// The identifiers of the games in the table.
pub fn known_ids() -> impl Iterator<Item = &'static str> {
    GAMES.iter().filter_map(|game| game.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_in_any_case() {
        assert_eq!(
            id_of_instance_name("  Skyrim Special Edition "),
            Some("skyrimse")
        );
        assert_eq!(id_of_instance_name("TTW"), Some("falloutnv"));
        assert_eq!(
            id_of_instance_name("Oblivion Remastered"),
            Some("oblivionremastered")
        );
        assert_eq!(id_of_instance_name("Enderal"), None);
        assert_eq!(id_of_instance_name(""), None);
        assert_eq!(
            nexus_domain_of_short_name("SkyrimSE"),
            Some("skyrimspecialedition")
        );
        assert_eq!(nexus_domain_of_short_name("newvegas"), Some("newvegas"));
        assert_eq!(nexus_domain_of_short_name("enderal"), Some("enderal"));
        assert_eq!(nexus_domain_of_short_name("starfield"), None);
        assert_eq!(nexus_domain_of_id("skyrimvr"), Some("skyrimspecialedition"));
        assert_eq!(nexus_domain_of_id("enderal"), None);
        assert_eq!(plugins_txt_is_starred("skyrimse"), Some(true));
        assert_eq!(plugins_txt_is_starred("fallout3"), Some(false));
        assert_eq!(plugins_txt_is_starred("starfield"), None);
    }

    #[test]
    fn every_identifier_is_unique_and_has_a_domain() {
        let ids: Vec<_> = known_ids().collect();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(ids.len(), unique.len());
        for id in ids {
            assert!(nexus_domain_of_id(id).is_some(), "{id}");
            // The identifier is also a short name, as Vortex says it.
            assert!(nexus_domain_of_short_name(id).is_some(), "{id}");
        }
    }

    #[test]
    fn no_name_belongs_to_two_games() {
        let mut seen = std::collections::HashSet::new();
        for game in GAMES {
            for name in game.instance_names {
                assert!(seen.insert(("instance", *name)), "{name}");
            }
            for name in game.short_names {
                assert!(seen.insert(("short", *name)), "{name}");
            }
        }
    }
}
