//! Where two patches decide the same thing in different ways.
//!
//! A patch's manifest lists its decisions by key. Two patches that are both
//! in the game clash where they decide the same key with another value, or
//! the same thing through two keys that cannot both hold: an object one
//! hides and the other moves, a move and a version taken back, a navigation
//! mesh repaired through two different decisions. The game applies both
//! (the plugin that loads later wins what it sets), so the user is told.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::PatchManifest;

/// How two patches clash over one record.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ClashKind {
    /// The same decision with another value.
    SameKey,
    /// One patch hides an object that the other moves.
    HiddenAndMoved,
    /// One patch moves an object whose game version the other takes back.
    MovedAndTakenBack,
    /// Both write paths over the same navigation mesh, through different
    /// decisions.
    PathsRepairedTwice,
}

/// One place where the patch just written clashes with another patch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchClash {
    /// The other patch, by name.
    pub patch: String,
    /// How they clash.
    pub kind: ClashKind,
    /// The thing they both decide: the decision's key, or for different
    /// decisions the part of the key that names the record.
    pub record: String,
}

/// What the decisions of a key name and what kind of decision it is.
fn split(key: &str) -> Option<(&str, &str)> {
    let (prefix, record) = key.split_once(':')?;
    Some((prefix, record))
}

/// Whether a decision writes something over a navigation mesh.
fn repairs_paths(prefix: &str, value: Option<&str>) -> bool {
    match prefix {
        "repair" | "pathedit" => true,
        "pathfix" => value.is_some_and(|value| value != "leave"),
        _ => false,
    }
}

/// The places where `mine` clashes with each of `others`, in a fixed order.
/// A manifest of the same name as `mine` is left out: it is the older
/// version of the same patch. Pins and the same decision with the same
/// value are no clash.
pub fn clashes(mine: &PatchManifest, others: &[PatchManifest]) -> Vec<PatchClash> {
    let mut found = Vec::new();
    for other in others.iter().filter(|other| other.name != mine.name) {
        let mut push = |kind: ClashKind, record: &str| {
            found.push(PatchClash {
                patch: other.name.clone(),
                kind,
                record: record.to_owned(),
            });
        };
        // The records the other patch decides, by what it decides there.
        let mut theirs: BTreeMap<(&str, String), (&str, Option<&str>)> = BTreeMap::new();
        for (key, value) in &other.decisions {
            if let Some((prefix, record)) = split(key) {
                theirs.insert((prefix, record.to_lowercase()), (key, value.as_deref()));
            }
        }
        let theirs_at = |prefix: &str, record: &str| {
            theirs
                .iter()
                .find(|((known, at), _)| *known == prefix && at == record)
                .map(|(_, value)| *value)
        };
        for (key, value) in &mine.decisions {
            let Some((prefix, record)) = split(key) else {
                continue;
            };
            if prefix == "pin" {
                continue;
            }
            let lower = record.to_lowercase();
            let value = value.as_deref();
            if let Some((_, other_value)) = theirs_at(prefix, &lower)
                && other_value != value
            {
                push(ClashKind::SameKey, key);
            }
            match prefix {
                "object" if value.is_some() && theirs_at("move", &lower).is_some() => {
                    push(ClashKind::HiddenAndMoved, record);
                }
                "move" => {
                    if theirs_at("object", &lower).is_some_and(|(_, hidden)| hidden.is_some()) {
                        push(ClashKind::HiddenAndMoved, record);
                    }
                    if theirs_at("restore", &lower).is_some() {
                        push(ClashKind::MovedAndTakenBack, record);
                    }
                }
                "restore" if theirs_at("move", &lower).is_some() => {
                    push(ClashKind::MovedAndTakenBack, record);
                }
                _ if repairs_paths(prefix, value) => {
                    let across = ["repair", "pathfix", "pathedit"]
                        .into_iter()
                        .filter(|each| *each != prefix)
                        .any(|each| {
                            theirs_at(each, &lower)
                                .is_some_and(|(_, theirs)| repairs_paths(each, theirs))
                        });
                    if across {
                        push(ClashKind::PathsRepairedTwice, record);
                    }
                }
                _ => {}
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(name: &str, decisions: &[(&str, Option<&str>)]) -> PatchManifest {
        PatchManifest {
            format: 1,
            name: name.to_owned(),
            decisions: decisions
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.map(str::to_owned)))
                .collect(),
            ..PatchManifest::default()
        }
    }

    #[test]
    fn the_same_key_with_another_value_clashes_and_with_the_same_value_agrees() {
        let mine = manifest(
            "Mine",
            &[("move:a.esp|1", Some("x")), ("duel:d", Some("0"))],
        );
        let other = manifest(
            "Other",
            &[("move:a.esp|1", Some("y")), ("duel:d", Some("0"))],
        );
        assert_eq!(
            clashes(&mine, &[other]),
            [PatchClash {
                patch: "Other".to_owned(),
                kind: ClashKind::SameKey,
                record: "move:a.esp|1".to_owned()
            }]
        );
    }

    #[test]
    fn an_object_one_hides_and_the_other_moves_clashes_either_way() {
        let hides = manifest("Hides", &[("object:a.esp|1", Some("a.esp"))]);
        let moves = manifest("Moves", &[("move:A.esp|1", Some("{}"))]);
        let from_hides = clashes(&hides, std::slice::from_ref(&moves));
        let from_moves = clashes(&moves, std::slice::from_ref(&hides));
        assert_eq!(from_hides.len(), 1);
        assert_eq!(from_hides[0].kind, ClashKind::HiddenAndMoved);
        assert_eq!(from_moves.len(), 1);
        assert_eq!(from_moves[0].kind, ClashKind::HiddenAndMoved);
        // An object shown again is not hidden.
        let shown = manifest("Shows", &[("object:a.esp|1", None)]);
        assert_eq!(clashes(&shown, &[moves]), Vec::new());
    }

    #[test]
    fn a_move_and_a_version_taken_back_clash() {
        let moves = manifest("Moves", &[("move:a.esp|1", Some("{}"))]);
        let back = manifest("Back", &[("restore:a.esp|1", Some("{}"))]);
        assert_eq!(
            clashes(&moves, &[back])[0].kind,
            ClashKind::MovedAndTakenBack
        );
    }

    #[test]
    fn paths_repaired_through_two_decisions_clash_unless_one_leaves_them() {
        let fix = manifest("Fix", &[("pathfix:nav1", Some("{}"))]);
        let repair = manifest("Repair", &[("repair:nav1", Some("{}"))]);
        let leave = manifest("Leave", &[("pathfix:nav1", Some("leave"))]);
        assert_eq!(
            clashes(&fix, &[repair])[0].kind,
            ClashKind::PathsRepairedTwice
        );
        assert_eq!(clashes(&fix, std::slice::from_ref(&leave)).len(), 1);
        assert_eq!(clashes(&fix, &[leave])[0].kind, ClashKind::SameKey);
    }

    #[test]
    fn the_older_version_of_the_same_patch_and_pins_are_no_clash() {
        let mine = manifest("Mine", &[("pin:x", Some("1")), ("move:a|1", Some("1"))]);
        let before = manifest("Mine", &[("move:a|1", Some("2"))]);
        let other = manifest("Other", &[("pin:x", Some("2"))]);
        assert_eq!(clashes(&mine, &[before, other]), Vec::new());
    }

    #[test]
    fn a_decision_taken_back_against_one_made_is_a_clash() {
        let mine = manifest("Mine", &[("object:a.esp|1", None)]);
        let other = manifest("Other", &[("object:a.esp|1", Some("a.esp"))]);
        let found = clashes(&mine, &[other]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, ClashKind::SameKey);
    }
}
