//! Moving placed objects a little, instead of hiding them (ADR 0060).
//!
//! Where two mods build into each other, both structures can often stay if
//! one of them stands a little to one side. A move names an object, how far
//! it goes along each axis and how far it turns about the upright axis. A
//! plugin of overrides that Mod Mallet writes carries the moves into the
//! game; removing it puts every object back.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;

/// The name of the plugin that carries the moves, without its extension.
/// The mod the mod manager installs is named the same.
pub const MOVES_NAME: &str = "Mod Mallet - Moves";

/// One placed object moved: by how much, and where it was found.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ObjectMove {
    /// The object.
    pub object: ObjectRef,
    /// The interior cell it stands in, by its editor ID; `None` outside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell: Option<String>,
    /// Where it stood when it was moved, in whole game units. Only a hint
    /// for finding it: the plugin starts from where the game has it.
    pub from: [i32; 3],
    /// How far it goes east, north and up, in game units (about 1.4 cm
    /// each).
    pub offset: [i32; 3],
    /// How far it turns about the upright axis through its own origin, in
    /// degrees, the way the game counts (clockwise seen from above).
    pub turn: i32,
    /// For a door: where its teleport is to lead instead, when stacked
    /// doors are merged into one (ADR 0067).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teleport: Option<DoorTarget>,
    /// The plugin whose version of the object's placement is taken back
    /// (ADR 0117): its base object, where it stands, its size, whether it
    /// is switched off, and what switches it on. The offset and the turn
    /// then apply to that version. `None` keeps the version the game uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<String>,
}

/// Where a door is to lead: the door on the other side, and where the
/// player arrives there (ADR 0067).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DoorTarget {
    /// The door on the other side.
    pub door: ObjectRef,
    /// Where the player arrives, in whole game units; `None` keeps the
    /// point the door has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival: Option<[i32; 3]>,
    /// Which way the player faces there, in thousandths of a radian;
    /// `None` keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<[i32; 3]>,
}

impl ObjectMove {
    /// Whether it changes nothing.
    pub fn is_still(&self) -> bool {
        self.offset == [0, 0, 0]
            && self.turn % 360 == 0
            && self.teleport.is_none()
            && self.restore.is_none()
    }
}

/// The moves to carry into the game, as one plugin.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Moves {
    /// The moves, one per object.
    pub moves: Vec<ObjectMove>,
}

/// Why an object could not be moved by the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum MoveRefusal {
    /// No active plugin places it where it was said to be.
    NotFound,
    /// The version the game uses deletes it or switches it off.
    Gone,
    /// The object, its cell or its worldspace has a field Mod Mallet does
    /// not know how to copy; copying it blindly could break what it
    /// refers to.
    UnknownField {
        /// The record type and the field, such as `REFR XCVL`.
        field: String,
    },
    /// A name the game keeps in a string table could not be found there.
    NameNotFound,
    /// The door the moved door was to lead to cannot be named by the
    /// plugin: it is not one of the plugins the move copies from, or the
    /// door has no teleport that could be changed.
    DoorNotNamed,
    /// The game is not one whose plugins Mod Mallet can write.
    UnsupportedGame,
}

/// An object that was not moved, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RefusedMove {
    /// The object.
    pub object: ObjectRef,
    /// Why.
    pub reason: MoveRefusal,
}

/// What moving objects does to the paths characters walk on (ADR 0096):
/// the paths on them are carried along, those where they now stand are
/// taken out, and new ones are laid where they stood. For the move panel,
/// before the move is recorded; the plugin of paths does the same when
/// the patch is written.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovedPaths {
    /// The worldspace or interior cell asked about.
    pub place: String,
    /// How many of the moved objects carry paths.
    pub carrying: u32,
    /// How many triangles of the paths go along with them.
    pub carried: u32,
    /// How many edges where those paths met the paths around still meet
    /// them, or meet them again where the objects now stand.
    pub joined: u32,
    /// How many such edges lead nowhere any more.
    pub open: u32,
    /// How many triangles of the paths around are taken out because a
    /// moved object now stands on them.
    pub blocked: u32,
    /// How many new triangles are laid where the objects stood and between
    /// the edges the move opened.
    pub laid: u32,
    /// How many door triangles follow their moved door.
    pub doors_followed: u32,
    /// Moved doors whose triangles stay where they were, by plugin and
    /// number.
    pub doors_left: Vec<String>,
    /// Doors characters could no longer step through, by plugin and
    /// number.
    pub lost_doors: Vec<String>,
    /// Each navigation mesh that changes: what is taken out, laid and
    /// carried along, to draw.
    pub navmeshes: Vec<crate::walkway_repair::RepairedPaths>,
    /// Where characters still go, compared with the paths before the move.
    pub reach: crate::reach::WalkwayReach,
    /// How many objects that stay near the moved ones were left out of what
    /// the new paths must not run into, because more than the most that is
    /// read stand there. Not zero: the paths laid may run into them.
    #[serde(default)]
    pub standing_left_out: u32,
    /// Moved objects whose place or model could not be found, so that their
    /// paths are not carried along.
    #[serde(default)]
    pub moves_not_found: u32,
}

impl MovedPaths {
    /// Whether the move changes the paths at all.
    pub fn changes(&self) -> bool {
        self.carried > 0 || self.blocked > 0 || self.laid > 0 || self.doors_followed > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_serializes_in_camel_case_and_a_full_turn_is_still() {
        let still = ObjectMove {
            object: ObjectRef {
                plugin: "Town.esp".to_owned(),
                local_id: 0x812,
            },
            cell: None,
            from: [1, 2, 3],
            offset: [0, 0, 0],
            turn: 360,
            teleport: None,
            restore: None,
        };
        assert!(still.is_still());
        let json = serde_json::to_value(&still).unwrap();
        assert_eq!(json["object"]["localId"], 0x812);
        assert!(json.get("cell").is_none());
        let refusal = serde_json::to_value(MoveRefusal::UnknownField {
            field: "REFR XCVL".to_owned(),
        })
        .unwrap();
        assert_eq!(refusal["type"], "unknown-field");
    }
}
