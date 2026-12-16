//! Where objects stand, found without opening a place first (package 6):
//! what the search over objects and the "where is this used" lists of an
//! asset are made of. Everything here is read from the plugins and only
//! counted; nothing is written.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::report::SpotLocation;

/// A place and how many objects of one kind stand there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlaceCount {
    /// The cell.
    pub place: SpotLocation,
    /// How many objects stand there.
    pub count: u32,
}

/// A base object of the setup that is placed somewhere, found by its
/// editor ID or its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ObjectHit {
    /// Its internal name.
    pub editor_id: String,
    /// The name players see, where the plugin spells it out.
    pub name: Option<String>,
    /// Its model, below the data directory.
    pub model: String,
    /// The plugin whose version of the object the game uses.
    pub plugin: String,
    /// How many times it is placed in all.
    pub count: u32,
    /// In how many cells.
    pub place_count: u32,
    /// The cells with the most of it, most first.
    pub places: Vec<PlaceCount>,
}

/// The cells where objects use any of some models.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModelPlaces {
    /// In how many cells in all.
    pub place_count: u32,
    /// The cells with the most of them, most first; at most a few dozen.
    pub places: Vec<PlaceCount>,
}

/// A file of the setup found by its path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FileHit {
    /// The file below the data directory, lower case, with slashes.
    pub path: String,
    /// The folder of the mod that brought it, as the mod manager names it, where it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_id: Option<String>,
}
