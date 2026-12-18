//! What reading a written plugin of paths back shows for the repairs other
//! than those between mods (ADR 0093 has their own proof): paths built (ADR
//! 0118), edits by hand (ADR 0098), the paths over hidden objects and
//! those carried along with moved objects (ADR 0096).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which kind of repair a proof is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RepairKind {
    /// The paths over objects the patch hides, cut out and laid anew.
    OverHidden,
    /// Paths built where a mod placed objects without any.
    Build,
    /// The paths of a conflict region laid anew after the patch.
    Relay,
    /// An edit of the paths by hand.
    Edit,
    /// The paths that went along with objects the patch moves.
    Carried,
    /// What the user chose for one place in "Mallet your world": buried
    /// triangles dissolved, an earlier mod's paths grafted back.
    World,
}

/// What reading the plugin of paths back shows for one repair: whether
/// every mesh it writes is in the plugin as planned, and which places
/// characters reached before no longer lead anywhere with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RepairProof {
    /// Which kind of repair it is.
    pub kind: RepairKind,
    /// What names it: the place for paths over hidden objects and carried
    /// paths, the place and mod for paths built, the identity of an edit.
    pub key: String,
    /// How many meshes it writes.
    pub meshes: u32,
    /// How many of them the plugin carries.
    pub written: u32,
    /// Whether every mesh written reads back as planned: the same
    /// corners, triangles, edges, links and doors.
    pub as_planned: bool,
    /// Whether the places characters walk to could be looked at: the
    /// setup around the repair was read.
    pub reach_checked: bool,
    /// The places characters reach without the plugin and not with it,
    /// named. Where the repair hides or moves what such a place stands
    /// on, that is what it is for.
    pub lost: Vec<String>,
}

impl RepairProof {
    /// Whether the read-back proves the repair is in the plugin as planned:
    /// it writes something, all of it is there, and it reads back as
    /// planned.
    pub fn proven(&self) -> bool {
        self.meshes > 0 && self.written == self.meshes && self.as_planned
    }

    /// Whether, besides, every place characters reached before is reached
    /// with the plugin too.
    pub fn reach_kept(&self) -> bool {
        self.proven() && self.reach_checked && self.lost.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proof() -> RepairProof {
        RepairProof {
            kind: RepairKind::Build,
            key: "mod.esp|tamriel 1,2".to_owned(),
            meshes: 2,
            written: 2,
            as_planned: true,
            reach_checked: true,
            lost: Vec::new(),
        }
    }

    #[test]
    fn a_repair_is_proven_when_all_it_writes_reads_back_as_planned() {
        assert!(proof().proven());
        assert!(proof().reach_kept());
        let mut missing = proof();
        missing.written = 1;
        assert!(!missing.proven());
        let mut changed = proof();
        changed.as_planned = false;
        assert!(!changed.proven());
        assert!(
            !RepairProof {
                meshes: 0,
                written: 0,
                ..proof()
            }
            .proven()
        );
    }

    #[test]
    fn reach_is_kept_only_when_checked_and_nothing_is_lost() {
        let mut lost = proof();
        lost.lost.push("Door".to_owned());
        assert!(lost.proven());
        assert!(!lost.reach_kept());
        let mut unchecked = proof();
        unchecked.reach_checked = false;
        assert!(!unchecked.reach_kept());
    }
}
