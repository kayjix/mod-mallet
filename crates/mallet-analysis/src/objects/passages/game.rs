//! The objects of the game in or under a passage that either side changed
//! (ADR 0117).
//!
//! A mod that swaps the game's stone bridge for a wooden one, or switches
//! off the game's bridge to build its own, changes an object of the game.
//! Another mod that knows nothing of it may stand its towers on the game's
//! bridge. Keeping that other mod's version of the passage then means
//! keeping what its towers stand on: the bridge as the game would have it
//! without the first mod. So for each such object the passage names the
//! version each choice takes back: keeping one side's version takes back
//! the version the game would use without the other side, keeping the
//! game's takes back the version without either.

use std::collections::HashMap;

use mallet_core::facts::RecordId;
use mallet_core::facts::objects::{
    BaseObject, ObjectFacts, ObjectVersion, Place, PlacedObject, Placement,
};
use mallet_core::{ObjectRef, PassageGameObject, TakenBack};

use super::super::{Owners, Solid, Vector};
use super::{ATTACH_MARGIN, EMBEDDED, TOUCHING};

/// An object of the game none of whose versions stands this close to a
/// passage's box, in game units (four cells), is not looked at further:
/// larger than any bridge or wall.
const FAR: f64 = 16_384.0;

/// An object of the game that mods change, with every version of it.
pub(in crate::objects) struct Changed<'a> {
    /// The object as it stands now, or, where it is switched off, as the
    /// game has it: the record and what is copied into every version.
    template: &'a PlacedObject,
    /// Whether it stands now.
    standing: bool,
    /// Its versions in load order (see [`ObjectVersion`]).
    versions: &'a [ObjectVersion],
}

/// The objects of the game that mods change, with their versions.
pub(in crate::objects) fn changed_objects(objects: &ObjectFacts) -> Vec<Changed<'_>> {
    let standing = objects.placed.iter().filter_map(|object| {
        let moved = object.moved.as_ref()?;
        (!moved.versions.is_empty()).then_some(Changed {
            template: object,
            standing: true,
            versions: &moved.versions,
        })
    });
    let removed = objects
        .removed_game_objects
        .iter()
        .filter(|removed| !removed.versions.is_empty())
        .map(|removed| Changed {
            template: &removed.game,
            standing: false,
            versions: &removed.versions,
        });
    standing.chain(removed).collect()
}

/// What telling a passage's objects of the game needs besides the passage.
pub(in crate::objects) struct Around<'a, 'b> {
    pub(in crate::objects) changed: &'b [Changed<'a>],
    pub(in crate::objects) bases: &'b HashMap<&'a RecordId, &'a BaseObject>,
    pub(in crate::objects) owners: &'b Owners<'a>,
}

/// The objects of the game in or under a passage of the plugins `sides`
/// (lower case) in `place`, whose box is `low` to `high` and whose parts
/// are `parts` (each side's solids): those either side changed and that
/// are parts of it, that either side's parts stand on as the game would
/// have it without the other side, or that the game has inside the
/// passage's box.
#[allow(clippy::too_many_lines)]
pub(super) fn in_passage(
    around: &Around<'_, '_>,
    sides: [&str; 2],
    place: &Place,
    (low, high): (Vector, Vector),
    parts: [&[&Solid<'_>]; 2],
    ground: f64,
) -> Vec<PassageGameObject> {
    let of_side = |side: usize, plugin: &str| -> bool {
        sides.get(side).is_some_and(|owner| {
            plugin == *owner
                || around
                    .owners
                    .masters
                    .get(plugin)
                    .is_some_and(|masters| masters.contains(*owner))
        })
    };
    let part_ids: Vec<&RecordId> = parts
        .iter()
        .flat_map(|side| side.iter().map(|solid| &solid.object.id))
        .collect();
    let mut found = Vec::new();
    for changed in around.changed {
        if &changed.template.place != place {
            continue;
        }
        // Far from the passage in every version: nothing to tell. A cheap
        // look at the positions before any version is placed as a solid.
        let far = |position: [i32; 3]| {
            let [x, y, _] = position.map(f64::from);
            x < low.x - FAR || x > high.x + FAR || y < low.y - FAR || y > high.y + FAR
        };
        if far(changed.template.position)
            && changed.versions.iter().all(|version| {
                version
                    .placed
                    .as_ref()
                    .is_none_or(|placed| far(placed.pose.position))
            })
        {
            continue;
        }
        let versions = changed.versions;
        let lowered = |version: &ObjectVersion| version.plugin.to_lowercase();
        let by_side = [0, 1].map(|side| {
            versions
                .iter()
                .skip(1)
                .any(|version| of_side(side, &lowered(version)))
        });
        if !by_side.iter().any(|by| *by) {
            continue;
        }
        let without = |gone: &[usize]| {
            ObjectVersion::without(versions, &|plugin| {
                gone.iter().any(|side| of_side(*side, plugin))
            })
        };
        let versions_for = [without(&[1]), without(&[0])];
        let game = without(&[0, 1]);
        // Each version as a solid, where it stands and is solid.
        let placed: Vec<(Option<&ObjectVersion>, Option<PlacedObject>)> = versions_for
            .iter()
            .chain(std::iter::once(&game))
            .map(|version| {
                let object = version
                    .and_then(|version| version.placed.as_ref())
                    .map(|placement| placed_as(changed.template, placement));
                (*version, object)
            })
            .collect();
        let near = placed
            .iter()
            .filter_map(|(_, object)| solid_of(around.bases, object.as_ref()))
            .any(|solid| meets(&solid, low, high, ATTACH_MARGIN));
        let is_part = part_ids.contains(&&changed.template.id);
        if !near && !is_part {
            continue;
        }
        let relied_on = [0, 1].map(|side| {
            let Some((_, object)) = placed.get(side) else {
                return false;
            };
            let Some(holder) = solid_of(around.bases, object.as_ref()) else {
                return false;
            };
            parts.get(side).is_some_and(|parts| {
                parts.iter().any(|part| {
                    part.object.id != changed.template.id && part.held_by(&holder, ground).is_some()
                })
            })
        });
        // As it stands now, inside a side's parts or they inside it.
        let now = changed
            .standing
            .then(|| solid_of(around.bases, Some(changed.template)))
            .flatten();
        let in_the_way = [0, 1].map(|side| {
            now.as_ref().is_some_and(|now| {
                parts.get(side).is_some_and(|parts| {
                    parts.iter().any(|part| {
                        part.object.id != changed.template.id
                            && (part.share_in(now, TOUCHING) >= EMBEDDED
                                || now.share_in(part, TOUCHING) >= EMBEDDED)
                    })
                })
            })
        });
        let inside = placed
            .get(2)
            .and_then(|(_, object)| solid_of(around.bases, object.as_ref()))
            .is_some_and(|solid| contains(low, high, solid.centre()));
        let any = |flags: [bool; 2]| flags.iter().any(|flag| *flag);
        if !is_part && !any(relied_on) && !any(in_the_way) && !inside {
            continue;
        }
        let winner = versions.last();
        let taken_back = |version: Option<&ObjectVersion>| -> Option<TakenBack> {
            let version = version?;
            if winner.is_some_and(|winner| same_placement(winner, version)) {
                return None;
            }
            Some(taken_back_of(around, changed, version))
        };
        let keep = [
            taken_back(placed.first().and_then(|(version, _)| *version)),
            taken_back(placed.get(1).and_then(|(version, _)| *version)),
        ];
        let original = taken_back(game);
        if keep.iter().all(Option::is_none) && original.is_none() {
            continue;
        }
        let name_of = |base: &RecordId| {
            around.bases.get(base).map_or_else(
                || base.to_string(),
                |base| {
                    base.editor_id
                        .clone()
                        .unwrap_or_else(|| base.id.to_string())
                },
            )
        };
        found.push(PassageGameObject {
            object: ObjectRef {
                plugin: around.owners.file_name(&changed.template.id.plugin),
                local_id: changed.template.id.local_id,
            },
            name: name_of(&changed.template.base),
            winner: winner.map_or_else(String::new, |winner| winner.plugin.clone()),
            now: changed.standing.then_some(changed.template.position),
            changed: by_side,
            relied_on,
            in_the_way,
            keep,
            original,
        });
    }
    found.sort_by(|a, b| {
        (a.object.plugin.to_lowercase(), a.object.local_id)
            .cmp(&(b.object.plugin.to_lowercase(), b.object.local_id))
    });
    found
}

/// `object` as a solid, where it stands and its base is solid.
fn solid_of<'s>(
    bases: &HashMap<&RecordId, &'s BaseObject>,
    object: Option<&'s PlacedObject>,
) -> Option<Solid<'s>> {
    let object = object?;
    let base = bases.get(&object.base).copied()?;
    if base.solid {
        Solid::new(object, base)
    } else {
        None
    }
}

/// `template` as `placement` places it.
fn placed_as(template: &PlacedObject, placement: &Placement) -> PlacedObject {
    PlacedObject {
        base: placement.base.clone(),
        place: placement.place.clone(),
        position: placement.pose.position,
        rotation: placement.pose.rotation,
        scale: placement.pose.scale,
        moved: None,
        ..template.clone()
    }
}

/// Whether two versions place the object alike: both switched off, or the
/// same base at the same place and pose.
fn same_placement(a: &ObjectVersion, b: &ObjectVersion) -> bool {
    a.placed == b.placed
}

/// The version `version` of `changed` as a decision takes it back.
fn taken_back_of(
    around: &Around<'_, '_>,
    changed: &Changed<'_>,
    version: &ObjectVersion,
) -> TakenBack {
    // A version that switches the object off keeps the pose of the last
    // one that placed it, so that the plugin can find it where it was.
    let placement = version.placed.as_ref().or_else(|| {
        changed
            .versions
            .iter()
            .rev()
            .find_map(|version| version.placed.as_ref())
    });
    let base = placement.and_then(|placement| around.bases.get(&placement.base).copied());
    let (position, rotation, scale) = placement.map_or(
        (
            changed.template.position,
            changed.template.rotation,
            changed.template.scale,
        ),
        |placement| {
            (
                placement.pose.position,
                placement.pose.rotation,
                placement.pose.scale,
            )
        },
    );
    TakenBack {
        plugin: version.plugin.clone(),
        name: base.map_or_else(String::new, |base| {
            base.editor_id
                .clone()
                .unwrap_or_else(|| base.id.to_string())
        }),
        model: base.and_then(|base| base.model.clone()),
        off: version.placed.is_none(),
        position,
        rotation,
        scale,
    }
}

/// Whether the box of `solid` comes within `margin` of the box `low` to
/// `high`.
fn meets(solid: &Solid<'_>, low: Vector, high: Vector, margin: f64) -> bool {
    let grown = |corner: Vector, by: f64| corner.map(|value| value + by);
    grown(low, -margin).at_most(solid.world_max) && solid.world_min.at_most(grown(high, margin))
}

/// Whether `point` lies in the box `low` to `high`.
fn contains(low: Vector, high: Vector, point: Vector) -> bool {
    point.at_least(low) && high.at_least(point)
}
