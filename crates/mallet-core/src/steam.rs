//! What the player's Steam achievements of a game are, as far as Steam's own
//! local files say (ADR 0123).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Whether the achievements could be read, and why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SteamAchievementsStatus {
    /// The numbers below are read from Steam's files.
    Read,
    /// Steam was not found on this machine, or the game has no Steam entry.
    NoSteam,
    /// Steam is there, but holds no readable record of this game's
    /// achievements for any account.
    NoStats,
}

/// How many of a game's Steam achievements the player has, for one friendly
/// line. Read from the local files only; nothing is sent and nothing is
/// written to Steam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SteamAchievements {
    /// Whether the other fields mean anything.
    pub status: SteamAchievementsStatus,
    /// How many achievements the game has.
    pub total: u32,
    /// How many of them the player has.
    pub earned: u32,
    /// The names of those still missing, in the game's English, in Steam's
    /// order; empty if Steam's file names none.
    pub missing: Vec<String>,
}

impl SteamAchievements {
    /// The answer when nothing could be read.
    #[must_use]
    pub const fn unavailable(status: SteamAchievementsStatus) -> Self {
        Self {
            status,
            total: 0,
            earned: 0,
            missing: Vec::new(),
        }
    }
}
