//! Doors that mods stack on top of each other (ADR 0067).
//!
//! Many mods add doors. Another mod adds one of its own at the same spot,
//! a few centimetres in front of or behind the first because its wall is
//! thicker or its frame moved, or a mod puts its door where the game has
//! one. The game shows both: one flickers through the other, the player
//! opens whichever is in front, and characters may walk through the one
//! that leads somewhere else. A real second door right behind the first,
//! a porch with an inner door, is rare.
//!
//! Doors of the same place stack when they stand almost on the same spot,
//! turned alike, their openings largely over each other, or when they
//! stand close and lead to the same place. For each group the analysis
//! tells where each door leads, whether the door there leads back, and
//! whether characters walk through it, suggests the door to keep, and
//! says for each door what keeping it takes: which doors to hide, which
//! teleports and door triangles of navigation meshes have to name the
//! kept door instead, and which places can then no longer be entered.
//!
//! Doors of the game that no mod touches are compared as well, since a
//! mod's door on top of one of the game's is the usual case; a group made
//! of the game's doors alone is not reported.

use std::collections::{BTreeMap, HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::doors::PlacedDoor;
use mallet_core::facts::objects::Place;
use mallet_core::grid::cell_of_unit;
use mallet_core::{
    DoorDestination, DoorGroup, DoorMerge, DoorRefusal, Finding, MapSpot, ObjectRef, RecordChange,
    RefusedDoorMerge, SpotKind, SpotLocation, SpotPart, StackedDoor, kinds,
};

use crate::objects::{Owners, console};
use crate::{Analysis, Context, examples};

/// How many examples a finding names.
const EXAMPLE_LIMIT: usize = 5;

/// Doors farther apart than this (in game units, about 1.4 m) never stack.
const NEAR: f64 = 96.0;

/// Doors turned alike, whose openings lie over each other, stack when one
/// stands at most this far in front of the other (about 70 cm) ...
const STACK_DEPTH: f64 = 48.0;

/// ... and at most this far above or below it (about 45 cm).
const STACK_HEIGHT: f64 = 32.0;

/// Doors count as turned alike, or as turned round, within this many
/// thousandths of a radian (about 15 degrees).
const SAME_TURN: i64 = 262;

/// Where the box of a door is not known, its openings count as over each
/// other when they are this close sideways (about 45 cm).
const SIDEWAYS_UNKNOWN: f64 = 32.0;

/// Two doors this close in depth stand in the same plane and flicker.
const SAME_PLANE: f64 = 2.0;

/// Two doors of the same plugin stack only as copies: the same door this
/// close (about 11 cm).
const COPY: f64 = 8.0;

/// Outside, two destinations this close (in game units, about 7 m) are the
/// same place.
const SAME_DESTINATION: f64 = 512.0;

/// A kept door this far from a hidden one moves where the player arrives.
const MOVE_ARRIVAL: f64 = 4.0;

/// Side of the squares doors are sorted into to find neighbours. Doors
/// farther apart than this are never compared.
const BUCKET: f64 = 256.0;

/// Doors the user puts together by hand stand at most this far apart
/// (about 15 m): farther, they are no longer one doorway.
const BY_HAND_NEAR: f64 = 1024.0;

/// A full turn and half a turn, in thousandths of a radian.
const FULL_TURN: i64 = 6283;
const HALF_TURN: i64 = 3142;

/// Reports doors that stand on top of each other.
pub struct StackedDoors;

impl Analysis for StackedDoors {
    fn id(&self) -> &'static str {
        "stacked-doors"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        context.doors().findings.clone()
    }
}

/// What the comparison of doors found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DoorGroups {
    /// One finding for each pair of plugins whose doors stack.
    pub findings: Vec<Finding>,
    /// One spot for each group, with its doors and plans.
    pub spots: Vec<MapSpot>,
    /// Which group each door that is in one belongs to, by the index of
    /// its spot.
    pub members: HashMap<RecordId, usize>,
    /// The pairs the user merged by hand that can no longer be merged,
    /// each with its finding, one per pair of plugins.
    pub refused: Vec<RefusedDoorMerge>,
}

/// What is known about the doors of a setup, to answer questions about
/// one group.
struct Doors<'a> {
    by_id: HashMap<&'a RecordId, &'a PlacedDoor>,
    /// The doors that lead to each door.
    leading_here: HashMap<&'a RecordId, Vec<&'a PlacedDoor>>,
    /// The door triangles naming each door.
    links: HashMap<&'a RecordId, Vec<&'a mallet_core::facts::doors::DoorLink>>,
    names: HashMap<&'a RecordId, &'a str>,
}

impl<'a> Doors<'a> {
    fn new(facts: &'a mallet_core::Facts) -> Self {
        let doors = &facts.doors;
        let by_id = doors.doors.iter().map(|door| (&door.id, door)).collect();
        let mut leading_here: HashMap<&RecordId, Vec<&PlacedDoor>> = HashMap::new();
        for door in &doors.doors {
            if let Some(teleport) = &door.teleport {
                leading_here.entry(&teleport.door).or_default().push(door);
            }
        }
        let mut links: HashMap<&RecordId, Vec<_>> = HashMap::new();
        for link in &doors.links {
            links.entry(&link.door).or_default().push(link);
        }
        let names = doors
            .place_names
            .iter()
            .chain(&facts.objects.place_names)
            .map(|name| (&name.id, name.editor_id.as_str()))
            .collect();
        Self {
            by_id,
            leading_here,
            links,
            names,
        }
    }

    fn name_of(&self, id: &RecordId) -> String {
        self.names
            .get(id)
            .map_or_else(|| id.to_string(), |name| (*name).to_owned())
    }

    /// Where a door at `position` in `place` is, as a spot is.
    fn location(&self, place: &Place, position: [i32; 3]) -> SpotLocation {
        match place {
            Place::Interior { cell } => SpotLocation::Interior {
                cell: self.name_of(cell),
            },
            Place::Exterior { worldspace } => SpotLocation::Exterior {
                world: self.name_of(worldspace),
                x: cell_of_unit(position[0]),
                y: cell_of_unit(position[1]),
            },
        }
    }

    /// The door on the other side of `door`, if it leads somewhere that is
    /// there.
    fn other_side(&self, door: &PlacedDoor) -> Option<&'a PlacedDoor> {
        self.by_id.get(&door.teleport.as_ref()?.door).copied()
    }

    /// The editor ID of the interior cell of `place`; `None` outside.
    fn cell_name(&self, place: &Place) -> Option<String> {
        match place {
            Place::Interior { cell } => Some(self.name_of(cell)),
            Place::Exterior { .. } => None,
        }
    }

    fn walkable(&self, door: &RecordId) -> bool {
        self.links.get(door).is_some_and(|links| !links.is_empty())
    }
}

/// What is said about one group: its spot, an example for its finding,
/// and the two plugins of the finding.
type Said = (MapSpot, String, String, String);

/// A group as a spot, with an example for its finding and its doors.
type Described = (MapSpot, String, Vec<RecordId>);

/// Compares the doors. Called once per scan through [`Context::doors`].
pub(crate) fn compute(context: &Context<'_>) -> DoorGroups {
    let facts = context.facts;
    if facts.doors.doors.is_empty() {
        return DoorGroups::default();
    }
    let doors = Doors::new(facts);
    let groups = groups_of(&facts.doors.doors, &facts.doors.by_hand, &doors);
    let owners = Owners::new(context);
    let mut pairs: BTreeMap<(String, String), Vec<Described>> = BTreeMap::new();
    for (group, described) in described(&groups, &doors, &owners) {
        let Some((spot, example, first, second)) = described else {
            continue;
        };
        let ids = group.doors.iter().map(|door| door.id.clone()).collect();
        pairs
            .entry((first, second))
            .or_default()
            .push((spot, example, ids));
    }
    // Spots are numbered in the order of the findings.
    let mut result = DoorGroups::default();
    for ((first, second), found) in pairs {
        let finding = Finding::new(&kinds::DOORS_STACKED, owners.pair(&first, &second))
            .with_arg("first", owners.display(&first))
            .with_arg("second", owners.display(&second))
            .with_arg("count", i64::try_from(found.len()).unwrap_or(i64::MAX))
            .with_arg(
                "examples",
                examples(
                    found.iter().map(|(_, example, _)| example.as_str()),
                    EXAMPLE_LIMIT,
                ),
            );
        for (mut spot, _, ids) in found {
            spot.finding = finding.id.clone();
            let index = result.spots.len();
            for id in ids {
                result.members.insert(id, index);
            }
            result.spots.push(spot);
        }
        result.findings.push(finding);
    }
    refuse_by_hand(&facts.doors.by_hand, &doors, &owners, &mut result);
    result
}

/// The pairs of `by_hand` that can no longer be merged, said in `result`:
/// a finding per pair of plugins, and each pair with its reason. Left out
/// silently, a merge so refused would leave its hidden door hidden and
/// nothing led to the other one.
fn refuse_by_hand(
    by_hand: &[[RecordId; 2]],
    doors: &Doors<'_>,
    owners: &Owners<'_>,
    result: &mut DoorGroups,
) {
    let object = |id: &RecordId| ObjectRef {
        plugin: owners.file_name(&id.plugin),
        local_id: id.local_id,
    };
    let mut pairs: BTreeMap<(String, String), Vec<(RefusedDoorMerge, String)>> = BTreeMap::new();
    for [a, b] in by_hand {
        let (first, second) = (doors.by_id.get(a), doors.by_id.get(b));
        let reason = match (first, second) {
            (Some(first), Some(second)) => refusal(first, second, doors),
            _ => Some(DoorRefusal::Missing),
        };
        let Some(reason) = reason else {
            continue;
        };
        let there = first.or(second);
        let location = there.map(|door| doors.location(&door.place, door.position));
        let name = |door: Option<&&PlacedDoor>, id: &RecordId| {
            door.and_then(|door| door.base_name.clone())
                .unwrap_or_else(|| id.to_string())
        };
        let place = match &location {
            Some(SpotLocation::Interior { cell }) => cell.clone(),
            Some(SpotLocation::Exterior { world, x, y }) => format!("{world} {x}, {y}"),
            None => String::new(),
        };
        let example = if place.is_empty() {
            format!("{} / {}", name(first, a), name(second, b))
        } else {
            format!("{} / {} ({place})", name(first, a), name(second, b))
        };
        let mut plugins = [a.plugin.clone(), b.plugin.clone()];
        plugins.sort_unstable();
        let [one, two] = plugins;
        pairs.entry((one, two)).or_default().push((
            RefusedDoorMerge {
                doors: [object(a), object(b)],
                reason,
                location,
                finding: String::new(),
            },
            example,
        ));
    }
    for ((first, second), found) in pairs {
        let reason = found
            .first()
            .map_or("missing", |(refused, _)| refusal_id(refused.reason));
        let finding = Finding::new(&kinds::DOORS_MERGE_REFUSED, owners.pair(&first, &second))
            .with_arg("first", owners.display(&first))
            .with_arg("second", owners.display(&second))
            .with_arg("count", i64::try_from(found.len()).unwrap_or(i64::MAX))
            .with_arg(
                "examples",
                examples(
                    found.iter().map(|(_, example)| example.as_str()),
                    EXAMPLE_LIMIT,
                ),
            )
            .with_arg("reason", reason);
        for (mut refused, _) in found {
            refused.finding = finding.id.to_string();
            result.refused.push(refused);
        }
        result.findings.push(finding);
    }
}

/// A reason as the finding names it, as the window and the texts spell it.
fn refusal_id(reason: DoorRefusal) -> &'static str {
    match reason {
        DoorRefusal::Missing => "missing",
        DoorRefusal::Same => "same",
        DoorRefusal::Unseen => "unseen",
        DoorRefusal::OtherPlace => "other-place",
        DoorRefusal::FarApart => "far-apart",
        DoorRefusal::LeadApart => "lead-apart",
        DoorRefusal::OneWay => "one-way",
    }
}

/// The pairs of doors the user merged by hand that the scan no longer
/// merges, for the window to take apart (see [`RefusedDoorMerge`]).
pub fn refused_merges(context: &Context<'_>) -> Vec<RefusedDoorMerge> {
    context.doors().refused.clone()
}

/// What merging the doors `a` and `b` into one by hand would mean: the
/// group they make with the doors stacked with them and those already put
/// together by hand, as the next scan will find it, or why they cannot be
/// merged.
///
/// # Errors
///
/// The reason, if the two doors may not be merged.
pub fn by_hand(context: &Context<'_>, a: &RecordId, b: &RecordId) -> Result<MapSpot, DoorRefusal> {
    let facts = context.facts;
    let doors = Doors::new(facts);
    let (Some(first), Some(second)) = (doors.by_id.get(a), doors.by_id.get(b)) else {
        return Err(DoorRefusal::Missing);
    };
    if let Some(refused) = refusal(first, second, &doors) {
        return Err(refused);
    }
    let mut pairs = facts.doors.by_hand.clone();
    pairs.push([a.clone(), b.clone()]);
    let groups = groups_of(&facts.doors.doors, &pairs, &doors);
    let owners = Owners::new(context);
    described(&groups, &doors, &owners)
        .into_iter()
        .find(|(group, _)| group.doors.iter().any(|door| door.id == *a))
        .and_then(|(_, described)| described)
        .map(|(spot, ..)| spot)
        .ok_or(DoorRefusal::Missing)
}

/// Each group with what is said about it, each plan naming the door on
/// the other side where that door is in another group.
fn described<'g, 'a>(
    groups: &'g [Group<'a>],
    doors: &Doors<'a>,
    owners: &Owners<'_>,
) -> Vec<(&'g Group<'a>, Option<Said>)> {
    // Which group each door is in, to find the group on a door's other side.
    let group_of: HashMap<&RecordId, usize> = groups
        .iter()
        .enumerate()
        .flat_map(|(index, group)| group.doors.iter().map(move |door| (&door.id, index)))
        .collect();
    groups
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let across = |door: &PlacedDoor| {
                let other = doors.other_side(door)?;
                (group_of.get(&other.id).is_some_and(|there| *there != index))
                    .then(|| other.id.clone())
            };
            (group, describe(group, doors, owners, &across))
        })
        .collect()
}

/// Doors that stack, or that the user put together by hand.
struct Group<'a> {
    /// The doors, sorted by identity.
    doors: Vec<&'a PlacedDoor>,
    /// Whether a pair the user put together by hand joined it.
    by_hand: bool,
}

/// The groups of doors that stack, with the pairs of `by_hand` that may be
/// merged joined in.
fn groups_of<'a>(
    all: &'a [PlacedDoor],
    by_hand: &[[RecordId; 2]],
    doors: &Doors<'a>,
) -> Vec<Group<'a>> {
    let mut buckets: HashMap<(&Place, i64, i64), Vec<usize>> = HashMap::new();
    for (index, door) in all.iter().enumerate() {
        let (x, y) = bucket(door.position);
        buckets.entry((&door.place, x, y)).or_default().push(index);
    }
    let mut parent: Vec<usize> = (0..all.len()).collect();
    for (index, door) in all.iter().enumerate() {
        let (x, y) = bucket(door.position);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let Some(others) = buckets.get(&(&door.place, x + dx, y + dy)) else {
                    continue;
                };
                for &other in others.iter().filter(|other| **other > index) {
                    if let Some(other_door) = all.get(other)
                        && stack(door, other_door, doors)
                    {
                        let (a, b) = (root(&mut parent, index), root(&mut parent, other));
                        if let Some(slot) = parent.get_mut(a.max(b)) {
                            *slot = a.min(b);
                        }
                    }
                }
            }
        }
    }
    // The pairs the user put together, where that is safe.
    let index_of: HashMap<&RecordId, usize> = all
        .iter()
        .enumerate()
        .map(|(index, door)| (&door.id, index))
        .collect();
    let mut joined_by_hand: HashSet<usize> = HashSet::new();
    for [a, b] in by_hand {
        let (Some(&first), Some(&second)) = (index_of.get(a), index_of.get(b)) else {
            continue;
        };
        let (Some(a), Some(b)) = (all.get(first), all.get(second)) else {
            continue;
        };
        if refusal(a, b, doors).is_some() {
            continue;
        }
        let (a, b) = (root(&mut parent, first), root(&mut parent, second));
        if let Some(slot) = parent.get_mut(a.max(b)) {
            *slot = a.min(b);
        }
        joined_by_hand.insert(first);
    }
    let mut groups: BTreeMap<usize, Group<'_>> = BTreeMap::new();
    for index in 0..all.len() {
        let group = root(&mut parent, index);
        if let Some(door) = all.get(index) {
            let entry = groups.entry(group).or_insert_with(|| Group {
                doors: Vec::new(),
                by_hand: false,
            });
            entry.doors.push(door);
            entry.by_hand |= joined_by_hand.contains(&index);
        }
    }
    groups
        .into_values()
        .filter(|group| group.doors.len() > 1)
        // The game's own doors alone are the game's business, unless the
        // user put them together.
        .filter(|group| group.by_hand || group.doors.iter().any(|door| !door.official))
        .collect()
}

/// Why two doors may not be merged into one by hand, if they may not.
fn refusal(a: &PlacedDoor, b: &PlacedDoor, doors: &Doors<'_>) -> Option<DoorRefusal> {
    if a.id == b.id {
        return Some(DoorRefusal::Same);
    }
    if !a.visible || !b.visible {
        return Some(DoorRefusal::Unseen);
    }
    if a.place != b.place {
        return Some(DoorRefusal::OtherPlace);
    }
    if distance(a.position, b.position) > BY_HAND_NEAR {
        return Some(DoorRefusal::FarApart);
    }
    let leads = |door: &PlacedDoor| doors.other_side(door).is_some();
    if leads(a) && leads(b) && !same_destination(a, b, doors) {
        return Some(DoorRefusal::LeadApart);
    }
    // A door that leads to the other, or the doors of one way both ends.
    if doors.other_side(a).is_some_and(|other| other.id == b.id)
        || doors.other_side(b).is_some_and(|other| other.id == a.id)
    {
        return Some(DoorRefusal::OneWay);
    }
    None
}

fn root(parent: &mut [usize], index: usize) -> usize {
    let mut at = index;
    while let Some(&next) = parent.get(at) {
        if next == at {
            break;
        }
        at = next;
    }
    // Shorten the way for the next time.
    if let Some(slot) = parent.get_mut(index) {
        *slot = at;
    }
    at
}

#[allow(clippy::cast_possible_truncation)]
fn bucket([x, y, _]: [i32; 3]) -> (i64, i64) {
    (
        (f64::from(x) / BUCKET).floor() as i64,
        (f64::from(y) / BUCKET).floor() as i64,
    )
}

/// Whether two doors of the same place stand on top of each other.
fn stack(a: &PlacedDoor, b: &PlacedDoor, doors: &Doors<'_>) -> bool {
    let delta = [
        f64::from(b.position[0]) - f64::from(a.position[0]),
        f64::from(b.position[1]) - f64::from(a.position[1]),
        f64::from(b.position[2]) - f64::from(a.position[2]),
    ];
    let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
    // A door without a model is not seen; mods put such a door where they
    // take the game's door away and keep its record for quests.
    if distance > NEAR.max(within_width(a, b)) || !a.visible || !b.visible {
        return false;
    }
    // The same door placed twice in the same place, turned the same way: a
    // true copy, the kind that flickers.
    let copy = a.base == b.base && distance <= COPY && turned_the_same(a, b);
    // A mod is taken to be coherent within itself: its doors side by side
    // or turned apart are one thing, such as the leaves of a cabinet, a
    // gate of two wings or a door behind a door. Only its copies count,
    // and not two that each lead somewhere and back, a ladder up and one
    // down.
    if a.id.plugin == b.id.plugin && a.plugin == b.plugin {
        return copy && !(leads_back(a, doors) && leads_back(b, doors));
    }
    // Doors that only open, a wardrobe's or a cellar's, stack only as
    // copies too: two of them in the same place are rarely two mods' doors.
    if a.teleport.is_none() && b.teleport.is_none() {
        return copy;
    }
    // Two mods' doors to the same place, standing within each other's
    // width, are one doorway, however each is turned: a gate several
    // metres wide, set a little further out and turned to fit a wall.
    if same_destination(a, b, doors) {
        return true;
    }
    if distance > NEAR {
        return false;
    }
    let turned_alike = {
        let difference =
            (i64::from(a.rotation[2]) - i64::from(b.rotation[2])).rem_euclid(FULL_TURN);
        let difference = difference.min(FULL_TURN - difference);
        difference <= SAME_TURN || (difference - HALF_TURN).abs() <= SAME_TURN
    };
    if !turned_alike || delta[2].abs() > STACK_HEIGHT {
        return false;
    }
    // In the frame of the first door: sideways along its width, and in
    // depth through its opening.
    let (sideways, depth) = across_and_through(a, delta);
    let sideways_limit = match (half_width(a), half_width(b)) {
        (Some(first), Some(second)) => first.min(second),
        _ => SIDEWAYS_UNKNOWN,
    };
    sideways <= sideways_limit && depth <= STACK_DEPTH
}

/// Half of a door's width: the longer side of its box seen from above. A
/// gate's model is often wider along its y axis than along its x axis.
fn half_width(door: &PlacedDoor) -> Option<f64> {
    door.bounds
        .map(|[min, max]| f64::from((max[0] - min[0]).max(max[1] - min[1])) / 2.0)
        .filter(|half| *half > 0.0)
}

/// Whether a door's model is wider along its y axis than along its x axis.
fn wide_along_y(door: &PlacedDoor) -> bool {
    door.bounds
        .is_some_and(|[min, max]| max[1] - min[1] > max[0] - min[0])
}

/// How far two doors may stand apart and still be one doorway when they
/// lead to the same place: within the narrower one's half width, but not
/// beyond the squares neighbours are looked for in.
fn within_width(a: &PlacedDoor, b: &PlacedDoor) -> f64 {
    if a.teleport.is_none() || b.teleport.is_none() {
        return NEAR;
    }
    match (half_width(a), half_width(b)) {
        (Some(first), Some(second)) => first.min(second).min(BUCKET),
        _ => NEAR,
    }
}

/// `delta`, from `door` to another, in the door's own frame: how far
/// sideways along its width and how far in depth through its opening.
fn across_and_through(door: &PlacedDoor, delta: [f64; 3]) -> (f64, f64) {
    let turn = f64::from(door.rotation[2]) / 1000.0;
    let (sin, cos) = turn.sin_cos();
    let along_x = (delta[0] * cos - delta[1] * sin).abs();
    let along_y = (delta[0] * sin + delta[1] * cos).abs();
    if wide_along_y(door) {
        (along_y, along_x)
    } else {
        (along_x, along_y)
    }
}

/// Whether two doors are turned the same way about every axis.
fn turned_the_same(a: &PlacedDoor, b: &PlacedDoor) -> bool {
    a.rotation.iter().zip(b.rotation).all(|(first, second)| {
        let difference = (i64::from(*first) - i64::from(second)).rem_euclid(FULL_TURN);
        difference.min(FULL_TURN - difference) <= SAME_TURN
    })
}

/// Whether the door on the other side of `door` leads back to it.
fn leads_back(door: &PlacedDoor, doors: &Doors<'_>) -> bool {
    doors
        .other_side(door)
        .and_then(|other| other.teleport.as_ref())
        .is_some_and(|back| back.door == door.id)
}

/// Whether two doors lead to the same place: the same door, the same
/// room, or, outside, places close to each other.
fn same_destination(a: &PlacedDoor, b: &PlacedDoor, doors: &Doors<'_>) -> bool {
    let (Some(first), Some(second)) = (&a.teleport, &b.teleport) else {
        return false;
    };
    if first.door == second.door {
        return true;
    }
    let (Some(first_door), Some(second_door)) = (doors.other_side(a), doors.other_side(b)) else {
        return false;
    };
    match (&first_door.place, &second_door.place) {
        (Place::Interior { cell: first }, Place::Interior { cell: second }) => first == second,
        (Place::Exterior { worldspace: first }, Place::Exterior { worldspace: second }) => {
            first == second
                && distance(first_door.position, second_door.position) <= SAME_DESTINATION
        }
        _ => false,
    }
}

fn distance(a: [i32; 3], b: [i32; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (f64::from(*a) - f64::from(b)).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// What is said about one group: its spot, an example for its finding,
/// and the two plugins of the finding. `None` for a group without doors.
fn describe(
    found: &Group<'_>,
    doors: &Doors<'_>,
    owners: &Owners<'_>,
    across: &dyn Fn(&PlacedDoor) -> Option<RecordId>,
) -> Option<Said> {
    let group = found.doors.as_slice();
    let first = group.first()?;
    let object = |id: &RecordId| ObjectRef {
        plugin: owners.file_name(&id.plugin),
        local_id: id.local_id,
    };
    let fronts = fronts(group, doors);
    let flicker = fronts.flicker;
    let mut stacked: Vec<StackedDoor> = group
        .iter()
        .enumerate()
        .map(|(index, door)| {
            let other_side = doors.other_side(door);
            StackedDoor {
                object: object(&door.id),
                plugin: owners.file_name(&door.plugin),
                name: door
                    .base_name
                    .clone()
                    .unwrap_or_else(|| door.base.to_string()),
                leads_to: destination(door, doors, &object),
                broken: door.teleport.is_some() && other_side.is_none(),
                leads_back: other_side
                    .and_then(|other| other.teleport.as_ref())
                    .is_some_and(|back| back.door == door.id),
                walkable: doors.walkable(&door.id),
                other_side_walkable: other_side.is_some_and(|other| doors.walkable(&other.id)),
                references: references(door, doors),
                front: fronts.front == Some(index),
                position: door.position,
                offset: whole(distance(door.position, first.position)),
                suggested: false,
            }
        })
        .collect();
    // Doors that lead to places apart are not merged: the game cannot
    // take the player to both.
    let leads = |door: &&PlacedDoor| doors.other_side(door).is_some();
    let apart = group.iter().enumerate().any(|(index, a)| {
        leads(a)
            && group
                .iter()
                .skip(index + 1)
                .any(|b| leads(b) && !same_destination(a, b, doors))
    });
    let mut plans = plans(group, apart, doors, owners, across, &object);
    suggest(&mut stacked, &mut plans, group, &object);

    let location = doors.location(&first.place, first.position);
    let place = match &location {
        SpotLocation::Interior { cell } => cell.clone(),
        SpotLocation::Exterior { world, x, y } => format!("{world} {x}, {y}"),
    };
    let mut names: Vec<&str> = stacked.iter().map(|door| door.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let objects = names.join(" / ");
    let parts = stacked
        .iter()
        .map(|door| SpotPart {
            object: door.object.clone(),
            plugin: door.object.plugin.clone(),
            name: door.name.clone(),
            // A teleport is taken care of by the merge; what else needs
            // the door, the 3D view tells (ADR 0046).
            hideable: true,
            suggested: !door.suggested,
        })
        .collect();
    let mut plugins: Vec<String> = group.iter().map(|door| door.id.plugin.clone()).collect();
    plugins.sort_unstable();
    plugins.dedup();
    let first_plugin = plugins.first()?.clone();
    let second_plugin = plugins
        .get(1)
        .cloned()
        .unwrap_or_else(|| first_plugin.clone());
    let centre = centre(group);
    let spot = MapSpot {
        finding: mallet_core::FindingId::derive("", &mallet_core::Subject::Setup),
        console: console(&location),
        location,
        objects: objects.clone(),
        parts,
        position: Some(centre),
        kind: SpotKind::Door,
        depth: None,
        doors: Some(DoorGroup {
            doors: stacked,
            plans,
            flicker,
            apart,
            by_hand: found.by_hand,
        }),
    };
    Some((
        spot,
        format!("{objects} ({place})"),
        first_plugin,
        second_plugin,
    ))
}

/// For each door of `group`, what keeping it means, with the door on the
/// other side it belongs to.
fn plans(
    group: &[&PlacedDoor],
    apart: bool,
    doors: &Doors<'_>,
    owners: &Owners<'_>,
    across: &dyn Fn(&PlacedDoor) -> Option<RecordId>,
    object: &dyn Fn(&RecordId) -> ObjectRef,
) -> Vec<DoorMerge> {
    group
        .iter()
        .map(|keep| {
            let mut plan = plan(keep, group, apart, doors, owners, object);
            plan.across = across(keep).map(|id| object(&id));
            plan
        })
        .collect()
}

/// Where a door leads, if the door on the other side is there.
fn destination(
    door: &PlacedDoor,
    doors: &Doors<'_>,
    object: &dyn Fn(&RecordId) -> ObjectRef,
) -> Option<DoorDestination> {
    let other = doors.other_side(door)?;
    Some(DoorDestination {
        location: doors.location(&other.place, other.position),
        door: Some(object(&other.id)),
    })
}

/// How many doors lead to a door, how many door triangles name it, and
/// how many plugins change it.
fn references(door: &PlacedDoor, doors: &Doors<'_>) -> u32 {
    let count = doors.leading_here.get(&door.id).map_or(0, Vec::len)
        + doors.links.get(&door.id).map_or(0, Vec::len)
        + door.changed_by.len();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Which door of a group the player sees in front, by its index, and
/// whether two stand in the same plane.
struct Fronts {
    front: Option<usize>,
    flicker: bool,
}

/// The front is the side where the player arrives through one of the
/// doors: the doors are measured along the way from the group to that
/// point.
fn fronts(group: &[&PlacedDoor], doors: &Doors<'_>) -> Fronts {
    let centre = centre(group);
    let arrival = group
        .iter()
        .flat_map(|door| doors.leading_here.get(&door.id).into_iter().flatten())
        .filter_map(|other| other.teleport.as_ref())
        .map(|teleport| teleport.position)
        .min();
    let direction = arrival.and_then(|arrival| {
        let x = f64::from(arrival[0]) - f64::from(centre[0]);
        let y = f64::from(arrival[1]) - f64::from(centre[1]);
        let length = x.hypot(y);
        (length >= 1.0).then(|| (x / length, y / length))
    });
    let Some((x, y)) = direction else {
        let flicker = group.iter().enumerate().any(|(index, a)| {
            group
                .iter()
                .skip(index + 1)
                .any(|b| distance(a.position, b.position) <= SAME_PLANE)
        });
        return Fronts {
            front: None,
            flicker,
        };
    };
    let depths: Vec<f64> = group
        .iter()
        .map(|door| {
            (f64::from(door.position[0]) - f64::from(centre[0])) * x
                + (f64::from(door.position[1]) - f64::from(centre[1])) * y
        })
        .collect();
    let mut sorted = depths.clone();
    sorted.sort_by(f64::total_cmp);
    let flicker = sorted
        .windows(2)
        .any(|pair| matches!(pair, [a, b] if b - a <= SAME_PLANE));
    let front = match sorted.as_slice() {
        [.., second, first] if first - second > SAME_PLANE => depths
            .iter()
            .position(|depth| depth.total_cmp(first).is_eq()),
        _ => None,
    };
    Fronts { front, flicker }
}

/// The point in the middle of a group.
fn centre(group: &[&PlacedDoor]) -> [i32; 3] {
    let count = i64::try_from(group.len()).unwrap_or(1).max(1);
    let mut sum = [0i64; 3];
    for door in group {
        for (total, value) in sum.iter_mut().zip(door.position) {
            *total += i64::from(value);
        }
    }
    sum.map(|total| i32::try_from(total / count).unwrap_or_default())
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(length: f64) -> u32 {
    length.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// What keeping `keep` of `group` means.
fn plan(
    keep: &PlacedDoor,
    group: &[&PlacedDoor],
    apart: bool,
    doors: &Doors<'_>,
    owners: &Owners<'_>,
    object: &dyn Fn(&RecordId) -> ObjectRef,
) -> DoorMerge {
    let in_group: HashSet<&RecordId> = group.iter().map(|door| &door.id).collect();
    let hidden: Vec<&PlacedDoor> = group
        .iter()
        .filter(|door| door.id != keep.id)
        .copied()
        .collect();
    let kept_destination = destination(keep, doors, object).map(|place| place.location);
    let mut changes: Vec<RecordChange> = Vec::new();
    let mut lost: Vec<DoorDestination> = Vec::new();
    // A door whose teleport leads to a door that is not there leads
    // nowhere, as one without a teleport.
    let mut takes_teleport = kept_destination.is_none();
    for door in &hidden {
        if apart {
            // The doors lead to places apart: the kept one keeps its own,
            // the others' are no longer entered here. Nothing is merged.
            if let Some(place) = destination(door, doors, object)
                && kept_destination.as_ref() != Some(&place.location)
                && !lost.iter().any(|known| known.location == place.location)
            {
                lost.push(place);
            }
            continue;
        }
        // The doors on the other side that led to the hidden door lead to
        // the kept one, the player arriving as far moved as the doors are.
        let shift = [
            keep.position[0] - door.position[0],
            keep.position[1] - door.position[1],
            keep.position[2] - door.position[2],
        ];
        let moves = distance(keep.position, door.position) >= MOVE_ARRIVAL;
        for other in doors
            .leading_here
            .get(&door.id)
            .into_iter()
            .flatten()
            .filter(|other| !in_group.contains(&other.id))
        {
            let Some(teleport) = &other.teleport else {
                continue;
            };
            changes.push(RecordChange::Teleport {
                door: object(&other.id),
                at: other.position,
                cell: doors.cell_name(&other.place),
                plugin: owners.file_name(&other.plugin),
                from: Some(object(&door.id)),
                to: object(&keep.id),
                arrival: moves.then(|| {
                    [
                        teleport.position[0].saturating_add(shift[0]),
                        teleport.position[1].saturating_add(shift[1]),
                        teleport.position[2].saturating_add(shift[2]),
                    ]
                }),
                facing: None,
            });
        }
        // A kept door that led nowhere takes over where the hidden one led.
        if takes_teleport
            && destination(door, doors, object).is_some()
            && let Some(teleport) = &door.teleport
        {
            takes_teleport = false;
            changes.push(RecordChange::Teleport {
                door: object(&keep.id),
                at: keep.position,
                cell: doors.cell_name(&keep.place),
                plugin: owners.file_name(&keep.plugin),
                from: None,
                to: object(&teleport.door),
                arrival: Some(teleport.position),
                facing: Some(teleport.rotation),
            });
        }
        // Characters step through the kept door where they stepped through
        // the hidden one.
        for link in doors.links.get(&door.id).into_iter().flatten() {
            changes.push(RecordChange::NavmeshDoor {
                navmesh: object(&link.navmesh),
                plugin: owners.file_name(&link.plugin),
                triangle: link.triangle,
                from: object(&door.id),
                to: object(&keep.id),
            });
        }
    }
    DoorMerge {
        keep: object(&keep.id),
        hide: hidden.iter().map(|door| object(&door.id)).collect(),
        changes,
        lost,
        across: None,
    }
}

/// Puts the door suggested to keep first, with its plan, and measures the
/// others from it. The door to keep: not one that the plugin of another
/// door of the group changed, which put it aside; its other side leads
/// back and characters walk through both, many things lead to it; then the plan
/// that changes the least, then the door the player sees.
fn suggest(
    stacked: &mut Vec<StackedDoor>,
    plans: &mut Vec<DoorMerge>,
    group: &[&PlacedDoor],
    object: &dyn Fn(&RecordId) -> ObjectRef,
) {
    let score = |door: &StackedDoor| {
        u32::from(door.leads_back) * 4
            + u32::from(door.walkable) * 2
            + u32::from(door.other_side_walkable) * 2
            + door.references.min(5)
    };
    // A door changed by the plugin that placed another door of the group
    // was put aside by it: that plugin meant its own door to be used.
    let put_aside = |door: &StackedDoor| {
        !door.plugin.eq_ignore_ascii_case(&door.object.plugin)
            && stacked
                .iter()
                .any(|other| other.object.plugin.eq_ignore_ascii_case(&door.plugin))
    };
    let best = stacked
        .iter()
        .zip(plans.iter())
        .enumerate()
        .max_by_key(|(index, (door, plan))| {
            (
                !put_aside(door),
                score(door),
                std::cmp::Reverse(plan.changes.len() + plan.lost.len()),
                door.front,
                std::cmp::Reverse(*index),
            )
        })
        .map_or(0, |(index, _)| index);
    if best < stacked.len() && best < plans.len() {
        let kept = stacked.remove(best);
        stacked.insert(0, kept);
        let plan = plans.remove(best);
        plans.insert(0, plan);
    }
    let Some(kept) = stacked.first_mut() else {
        return;
    };
    kept.suggested = true;
    let kept_object = kept.object.clone();
    let Some(kept_at) = group
        .iter()
        .find(|door| object(&door.id) == kept_object)
        .map(|door| door.position)
    else {
        return;
    };
    for door in stacked.iter_mut() {
        if let Some(placed) = group
            .iter()
            .find(|placed| object(&placed.id) == door.object)
        {
            door.offset = whole(distance(placed.position, kept_at));
        }
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::doors::{DoorFacts, DoorLink, Teleport};
    use mallet_core::facts::objects::PlaceName;
    use mallet_core::{Facts, NoModSource};

    use super::*;

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId {
            plugin: plugin.to_owned(),
            local_id,
        }
    }

    fn outside() -> Place {
        Place::Exterior {
            worldspace: id("skyrim.esm", 0x3C),
        }
    }

    fn room(local_id: u32) -> Place {
        Place::Interior {
            cell: id("skyrim.esm", local_id),
        }
    }

    fn door(
        plugin: &str,
        local_id: u32,
        place: Place,
        position: [i32; 3],
        leads_to: Option<(&str, u32, [i32; 3])>,
    ) -> PlacedDoor {
        PlacedDoor {
            id: id(plugin, local_id),
            plugin: plugin.to_owned(),
            official: plugin == "skyrim.esm",
            changed_by: Vec::new(),
            base: id("skyrim.esm", 0xD00),
            base_name: Some("HouseDoor".to_owned()),
            visible: true,
            bounds: Some([[-60, -10, 0], [60, 10, 200]]),
            place,
            position,
            rotation: [0, 0, 0],
            persistent: true,
            enable_parent: None,
            teleport: leads_to.map(|(plugin, local_id, position)| Teleport {
                door: id(plugin, local_id),
                position,
                rotation: [0, 0, 0],
                flags: 0,
            }),
        }
    }

    fn link(plugin: &str, navmesh: u32, triangle: u32, door: RecordId) -> DoorLink {
        DoorLink {
            navmesh: id(plugin, navmesh),
            plugin: plugin.to_owned(),
            triangle,
            door,
        }
    }

    /// The game's house: a door outside and one inside, leading to each
    /// other, both on the paths. A mod puts its own door 6 units in front
    /// of the game's, leading into the same room but not back.
    fn house() -> Facts {
        Facts {
            doors: DoorFacts {
                doors: vec![
                    door(
                        "skyrim.esm",
                        0xA01,
                        room(0xE00),
                        [0, 0, 0],
                        Some(("skyrim.esm", 0xA02, [1000, -100, 0])),
                    ),
                    door(
                        "skyrim.esm",
                        0xA02,
                        outside(),
                        [1000, 0, 0],
                        Some(("skyrim.esm", 0xA01, [0, 100, 0])),
                    ),
                    door(
                        "town.esp",
                        0x800,
                        outside(),
                        [1000, -6, 0],
                        Some(("skyrim.esm", 0xA01, [0, 100, 0])),
                    ),
                    // A door far away, not part of anything.
                    door("town.esp", 0x801, outside(), [5000, 0, 0], None),
                ],
                links: vec![
                    link("skyrim.esm", 0xB00, 3, id("skyrim.esm", 0xA01)),
                    link("skyrim.esm", 0xB01, 7, id("skyrim.esm", 0xA02)),
                ],
                place_names: vec![
                    PlaceName {
                        id: id("skyrim.esm", 0xE00),
                        editor_id: "HouseInterior".to_owned(),
                    },
                    PlaceName {
                        id: id("skyrim.esm", 0x3C),
                        editor_id: "Tamriel".to_owned(),
                    },
                ],
                by_hand: Vec::new(),
            },
            ..Facts::default()
        }
    }

    fn groups(facts: &Facts) -> DoorGroups {
        let context = Context::new(facts, &NoModSource);
        compute(&context)
    }

    fn object(plugin: &str, local_id: u32) -> ObjectRef {
        ObjectRef {
            plugin: plugin.to_owned(),
            local_id,
        }
    }

    #[test]
    fn a_mods_door_in_front_of_the_games_is_found() {
        let found = groups(&house());
        assert_eq!(found.findings.len(), 1);
        let finding = found.findings.first().unwrap();
        assert_eq!(finding.kind, "doors.stacked");
        assert_eq!(found.spots.len(), 1);
        let spot = found.spots.first().unwrap();
        assert_eq!(spot.kind, SpotKind::Door);
        assert_eq!(spot.finding, finding.id);
        assert_eq!(found.members.len(), 2);
        let group = spot.doors.as_ref().unwrap();
        assert_eq!(group.doors.len(), 2);
        // The game's door leads back and is on the paths: it is kept.
        let kept = group.doors.first().unwrap();
        assert!(kept.suggested);
        assert_eq!(kept.object, object("skyrim.esm", 0xA02));
        assert!(kept.leads_back && kept.walkable && kept.other_side_walkable);
        let other = group.doors.get(1).unwrap();
        assert!(!other.leads_back && !other.walkable);
        assert_eq!(other.offset, 6);
        // Both lead into the house.
        assert_eq!(
            other.leads_to.as_ref().unwrap().location,
            SpotLocation::Interior {
                cell: "HouseInterior".to_owned()
            }
        );
        // The room's door sends the player to y = -100, in front of the
        // mod's door at y = -6.
        assert!(other.front);
        assert!(!group.flicker);
    }

    #[test]
    fn keeping_the_suggested_door_needs_no_change() {
        let found = groups(&house());
        let group = found.spots.first().unwrap().doors.as_ref().unwrap();
        let plan = group.plans.first().unwrap();
        assert_eq!(plan.keep, object("skyrim.esm", 0xA02));
        assert_eq!(plan.hide, vec![object("town.esp", 0x800)]);
        assert_eq!(plan.changes.len(), 0);
        assert_eq!(plan.lost.len(), 0);
    }

    #[test]
    fn keeping_the_other_door_names_every_change() {
        let found = groups(&house());
        let group = found.spots.first().unwrap().doors.as_ref().unwrap();
        let plan = group.plans.get(1).unwrap();
        assert_eq!(plan.keep, object("town.esp", 0x800));
        assert_eq!(
            plan.changes,
            vec![
                RecordChange::Teleport {
                    door: object("skyrim.esm", 0xA01),
                    at: [0, 0, 0],
                    cell: Some("HouseInterior".to_owned()),
                    plugin: "skyrim.esm".to_owned(),
                    from: Some(object("skyrim.esm", 0xA02)),
                    to: object("town.esp", 0x800),
                    arrival: Some([1000, -106, 0]),
                    facing: None,
                },
                RecordChange::NavmeshDoor {
                    navmesh: object("skyrim.esm", 0xB01),
                    plugin: "skyrim.esm".to_owned(),
                    triangle: 7,
                    from: object("skyrim.esm", 0xA02),
                    to: object("town.esp", 0x800),
                },
            ]
        );
        assert_eq!(plan.lost.len(), 0);
    }

    #[test]
    fn doors_leading_to_places_apart_are_not_merged() {
        let mut facts = house();
        facts.doors.doors.push(door(
            "town.esp",
            0x900,
            room(0xE01),
            [0, 0, 0],
            Some(("town.esp", 0x800, [1000, -120, 0])),
        ));
        if let Some(own) = facts.doors.doors.get_mut(2) {
            own.teleport = Some(Teleport {
                door: id("town.esp", 0x900),
                position: [0, 100, 0],
                rotation: [0, 0, 0],
                flags: 0,
            });
        }
        let found = groups(&facts);
        let group = found.spots.first().unwrap().doors.as_ref().unwrap();
        assert!(group.apart);
        let keep_game = group
            .plans
            .iter()
            .find(|plan| plan.keep == object("skyrim.esm", 0xA02))
            .unwrap();
        assert_eq!(
            keep_game.lost.first().map(|place| &place.location),
            Some(&SpotLocation::Interior {
                cell: "skyrim.esm:000E01".to_owned()
            })
        );
        // Each keeps its own way: nothing is led elsewhere.
        assert_eq!(keep_game.changes, []);
    }

    #[test]
    fn a_kept_door_whose_way_is_broken_takes_over_the_hidden_ones() {
        // The mod's door leads to a door that is not there; keeping it
        // still keeps the way into the house, both ways.
        let mut facts = house();
        if let Some(own) = facts.doors.doors.get_mut(2) {
            own.teleport = Some(Teleport {
                door: id("town.esp", 0x999),
                position: [0, 0, 0],
                rotation: [0, 0, 0],
                flags: 0,
            });
        }
        let found = groups(&facts);
        let group = found.spots.first().unwrap().doors.as_ref().unwrap();
        assert!(!group.apart);
        let keep_mod = group
            .plans
            .iter()
            .find(|plan| plan.keep == object("town.esp", 0x800))
            .unwrap();
        assert_eq!(keep_mod.lost, []);
        let led = |from: ObjectRef, to: ObjectRef| {
            keep_mod.changes.iter().any(|change| matches!(
                change,
                RecordChange::Teleport { door, to: target, .. } if *door == from && *target == to
            ))
        };
        // It leads into the house, and the house's door leads back to it.
        assert!(led(object("town.esp", 0x800), object("skyrim.esm", 0xA01)));
        assert!(led(object("skyrim.esm", 0xA01), object("town.esp", 0x800)));
    }

    #[test]
    fn doors_turned_across_or_far_apart_do_not_stack() {
        let mut facts = house();
        if let Some(own) = facts.doors.doors.get_mut(2) {
            own.rotation = [0, 0, 1571];
            own.teleport = None;
        }
        assert_eq!(groups(&facts).spots.len(), 0);
        let mut facts = house();
        if let Some(own) = facts.doors.doors.get_mut(2) {
            own.position = [1000, -80, 0];
            own.teleport = None;
        }
        assert_eq!(groups(&facts).spots.len(), 0);
    }

    #[test]
    fn the_games_doors_alone_are_not_reported() {
        let mut facts = house();
        if let Some(own) = facts.doors.doors.get_mut(2) {
            own.id = id("skyrim.esm", 0x800);
            own.plugin = "skyrim.esm".to_owned();
            own.official = true;
        }
        assert_eq!(groups(&facts).spots.len(), 0);
    }

    #[test]
    fn two_doors_of_one_plugin_stack_only_as_copies() {
        let mut facts = Facts::default();
        facts.doors.doors = vec![
            door("town.esp", 0x800, outside(), [0, 0, 0], None),
            door("town.esp", 0x801, outside(), [0, 30, 0], None),
        ];
        assert_eq!(groups(&facts).spots.len(), 0);
        facts.doors.doors = vec![
            door("town.esp", 0x800, outside(), [0, 0, 0], None),
            door("town.esp", 0x801, outside(), [0, 1, 0], None),
        ];
        let found = groups(&facts);
        let group = found.spots.first().unwrap().doors.as_ref().unwrap();
        assert!(group.flicker);
    }

    #[test]
    fn the_leaves_of_one_mods_cabinet_are_no_group() {
        // Four leaves of one cabinet: the same door, at its middle, turned
        // a quarter further each.
        let leaf = |local_id: u32, position: [i32; 3], turn: i32| {
            let mut leaf = door("college.esp", local_id, room(0xE05), position, None);
            leaf.rotation = [0, 0, turn];
            leaf
        };
        let facts = Facts {
            doors: DoorFacts {
                doors: vec![
                    leaf(0x5F4, [0, 0, 0], 0),
                    leaf(0x5F5, [2, 0, 0], 1571),
                    leaf(0x5F6, [0, 3, 0], 3142),
                    leaf(0x5F7, [1, 1, 0], 4712),
                ],
                ..DoorFacts::default()
            },
            ..Facts::default()
        };
        assert_eq!(groups(&facts).spots.len(), 0);
    }

    #[test]
    fn two_mods_load_doors_seven_centimetres_apart_are_a_group() {
        let facts = Facts {
            doors: DoorFacts {
                doors: vec![
                    door(
                        "town.esp",
                        0x800,
                        outside(),
                        [0, 0, 0],
                        Some(("town.esp", 0x900, [0, 100, 0])),
                    ),
                    door(
                        "inn.esp",
                        0x800,
                        outside(),
                        [0, 5, 0],
                        Some(("inn.esp", 0x900, [0, 100, 0])),
                    ),
                    door(
                        "town.esp",
                        0x900,
                        room(0xE00),
                        [0, 0, 0],
                        Some(("town.esp", 0x800, [0, -100, 0])),
                    ),
                    door(
                        "inn.esp",
                        0x900,
                        room(0xE01),
                        [0, 0, 0],
                        Some(("inn.esp", 0x800, [0, -100, 0])),
                    ),
                ],
                ..DoorFacts::default()
            },
            ..Facts::default()
        };
        let found = groups(&facts);
        assert_eq!(found.spots.len(), 1);
        assert_eq!(found.members.len(), 2);
    }

    #[test]
    fn a_door_the_other_mod_put_aside_is_not_suggested() {
        let mut games = door("skyrim.esm", 0xA02, outside(), [0, 0, 0], None);
        games.plugin = "town.esp".to_owned();
        games.changed_by = vec!["skyrim.esm".to_owned()];
        let facts = Facts {
            doors: DoorFacts {
                doors: vec![games, door("town.esp", 0x800, outside(), [0, -7, 0], None)],
                ..DoorFacts::default()
            },
            ..Facts::default()
        };
        let found = groups(&facts);
        let group = found.spots.first().unwrap().doors.as_ref().unwrap();
        assert_eq!(
            group.doors.first().unwrap().object,
            object("town.esp", 0x800)
        );
    }

    /// A city's worldspace, apart from the land outside its walls.
    fn city() -> Place {
        Place::Exterior {
            worldspace: id("skyrim.esm", 0x3D),
        }
    }

    /// A gate seven metres wide, wider along its y axis than along x.
    fn gate(
        plugin: &str,
        local_id: u32,
        place: Place,
        position: [i32; 3],
        turn: i32,
        leads_to: (&str, u32),
    ) -> PlacedDoor {
        let mut gate = door(
            plugin,
            local_id,
            place,
            position,
            Some((leads_to.0, leads_to.1, [0, 0, 0])),
        );
        gate.base_name = Some("CityGate".to_owned());
        gate.bounds = Some([[-16, -365, -9], [44, 165, 228]]);
        gate.rotation = [0, 0, turn];
        gate
    }

    /// Two mods each put a gate into a city wall, from the land and from
    /// the city, each pair leading to each other. The second mod's gate
    /// outside stands 1.3 m further out and is turned by 14 degrees.
    fn gates() -> Facts {
        Facts {
            doors: DoorFacts {
                doors: vec![
                    gate(
                        "first.esp",
                        0x100,
                        outside(),
                        [0, 0, 0],
                        4712,
                        ("first.esp", 0x101),
                    ),
                    gate(
                        "second.esp",
                        0x200,
                        outside(),
                        [30, -89, 21],
                        4462,
                        ("second.esp", 0x201),
                    ),
                    gate(
                        "first.esp",
                        0x101,
                        city(),
                        [-9, 162, 0],
                        1574,
                        ("first.esp", 0x100),
                    ),
                    gate(
                        "second.esp",
                        0x201,
                        city(),
                        [0, 176, 27],
                        1471,
                        ("second.esp", 0x200),
                    ),
                ],
                ..DoorFacts::default()
            },
            ..Facts::default()
        }
    }

    fn group_with<'a>(found: &'a DoorGroups, door: &ObjectRef) -> &'a DoorGroup {
        found
            .spots
            .iter()
            .filter_map(|spot| spot.doors.as_ref())
            .find(|group| group.doors.iter().any(|each| each.object == *door))
            .unwrap()
    }

    fn teleport_to(door: RecordId) -> Teleport {
        Teleport {
            door,
            position: [0; 3],
            rotation: [0; 3],
            flags: 0,
        }
    }

    #[test]
    fn a_wide_gate_turned_and_set_further_out_stacks_with_the_other() {
        let found = groups(&gates());
        // One group outside, one in the city.
        assert_eq!(found.spots.len(), 2);
        assert_eq!(found.members.len(), 4);
        let outside = group_with(&found, &object("first.esp", 0x100));
        assert!(!outside.apart && !outside.by_hand);
        assert_eq!(outside.doors.len(), 2);
    }

    #[test]
    fn narrow_doors_to_the_same_place_still_stack_only_close_by() {
        // Ordinary doors, a metre and a half apart: not one doorway.
        let mut facts = gates();
        for door in &mut facts.doors.doors {
            door.bounds = Some([[-60, -10, 0], [60, 10, 200]]);
        }
        if let Some(second) = facts.doors.doors.get_mut(1) {
            second.position = [30, -100, 0];
        }
        let found = groups(&facts);
        assert_eq!(found.spots.len(), 1);
        assert!(!found.members.contains_key(&id("second.esp", 0x200)));
    }

    #[test]
    fn each_plan_names_the_kept_doors_other_side() {
        let found = groups(&gates());
        let outside = group_with(&found, &object("first.esp", 0x100));
        for plan in &outside.plans {
            let across = plan.across.clone().unwrap();
            assert_eq!(across.plugin, plan.keep.plugin);
            assert_eq!(across.local_id, plan.keep.local_id + 1);
        }
        let inside = group_with(&found, &object("first.esp", 0x101));
        let keep_first = inside
            .plans
            .iter()
            .find(|plan| plan.keep == object("first.esp", 0x101))
            .unwrap();
        assert_eq!(keep_first.across, Some(object("first.esp", 0x100)));
    }

    #[test]
    fn where_only_one_side_stacks_no_door_leads_to_a_hidden_one() {
        // The second mod's gate in the city stands four metres along the
        // wall, its way still into the same part of the land: only the
        // gates outside are a group.
        let mut facts = gates();
        if let Some(inner) = facts.doors.doors.get_mut(3) {
            inner.position = [300, 300, 0];
        }
        let found = groups(&facts);
        assert_eq!(found.spots.len(), 1);
        let outside = group_with(&found, &object("first.esp", 0x100));
        let same = |a: &ObjectRef, b: &RecordId| a.plugin == b.plugin && a.local_id == b.local_id;
        for plan in &outside.plans {
            assert_eq!(plan.across, None);
            // Every door that led to a door now hidden leads to the kept one.
            for hidden in &plan.hide {
                for door in &facts.doors.doors {
                    let leads_there = door
                        .teleport
                        .as_ref()
                        .is_some_and(|teleport| same(hidden, &teleport.door));
                    if !leads_there || plan.hide.iter().any(|gone| same(gone, &door.id)) {
                        continue;
                    }
                    assert!(plan.changes.iter().any(|change| matches!(
                        change,
                        RecordChange::Teleport { door: changed, to, .. }
                            if same(changed, &door.id) && *to == plan.keep
                    )));
                }
            }
        }
    }

    #[test]
    fn doors_put_together_by_hand_are_a_group() {
        // The second gate stands 6 m away: no rule finds it.
        let mut facts = gates();
        if let Some(second) = facts.doors.doors.get_mut(1) {
            second.position = [0, -400, 0];
        }
        assert_eq!(groups(&facts).spots.len(), 1);
        let context = Context::new(&facts, &NoModSource);
        let preview = by_hand(&context, &id("first.esp", 0x100), &id("second.esp", 0x200)).unwrap();
        let group = preview.doors.unwrap();
        assert!(group.by_hand);
        assert_eq!(group.doors.len(), 2);
        assert_eq!(group.plans.len(), 2);
        // The scan finds them once the user put them together.
        facts.doors.by_hand = vec![[id("first.esp", 0x100), id("second.esp", 0x200)]];
        let found = groups(&facts);
        assert_eq!(found.spots.len(), 2);
        assert!(group_with(&found, &object("first.esp", 0x100)).by_hand);
    }

    #[test]
    fn doors_that_cannot_be_merged_by_hand_say_why() {
        let facts = gates();
        let context = Context::new(&facts, &NoModSource);
        let refused = |a: RecordId, b: RecordId| by_hand(&context, &a, &b).err();
        assert_eq!(
            refused(id("first.esp", 0x100), id("first.esp", 0x100)),
            Some(DoorRefusal::Same)
        );
        assert_eq!(
            refused(id("first.esp", 0x100), id("second.esp", 0x201)),
            Some(DoorRefusal::OtherPlace)
        );
        assert_eq!(
            refused(id("first.esp", 0x100), id("other.esp", 0x1)),
            Some(DoorRefusal::Missing)
        );
        // Doors into two different rooms.
        let mut apart = facts.clone();
        apart
            .doors
            .doors
            .push(door("first.esp", 0x300, room(0xE01), [0, 0, 0], None));
        apart
            .doors
            .doors
            .push(door("second.esp", 0x400, room(0xE02), [0, 0, 0], None));
        if let Some(first) = apart.doors.doors.get_mut(0) {
            first.teleport = Some(teleport_to(id("first.esp", 0x300)));
        }
        if let Some(second) = apart.doors.doors.get_mut(1) {
            second.teleport = Some(teleport_to(id("second.esp", 0x400)));
        }
        let context = Context::new(&apart, &NoModSource);
        assert_eq!(
            by_hand(&context, &id("first.esp", 0x100), &id("second.esp", 0x200)).err(),
            Some(DoorRefusal::LeadApart)
        );
    }

    /// One thing of one mod made of several doors.
    fn one_mods(doors: Vec<PlacedDoor>) -> Facts {
        Facts {
            doors: DoorFacts {
                doors,
                ..DoorFacts::default()
            },
            ..Facts::default()
        }
    }

    fn turned(mut door: PlacedDoor, turn: i32) -> PlacedDoor {
        door.rotation = [0, 0, turn];
        door
    }

    #[test]
    fn two_cabinet_doors_side_by_side_are_no_group() {
        // A cabinet's left and right door, half a metre apart, turned alike,
        // only opening: neither one mod's nor two mods' are a stack.
        let left = door("college.esp", 0x600, room(0xE05), [0, 0, 0], None);
        let right = door("college.esp", 0x601, room(0xE05), [36, 0, 0], None);
        assert_eq!(groups(&one_mods(vec![left.clone(), right])).spots.len(), 0);
        let other = door("other.esp", 0x601, room(0xE05), [36, 0, 0], None);
        assert_eq!(groups(&one_mods(vec![left, other])).spots.len(), 0);
    }

    #[test]
    fn a_gate_of_two_wings_is_no_group() {
        // Two wide wings of one gate, turned round, both leading into the
        // same city: one mod's gate, not two doors on top of each other.
        let wing = |local_id: u32, x: i32, turn: i32| {
            turned(
                gate(
                    "town.esp",
                    local_id,
                    outside(),
                    [x, 0, 0],
                    0,
                    ("town.esp", 0x900),
                ),
                turn,
            )
        };
        let facts = one_mods(vec![
            wing(0x800, -130, 4712),
            wing(0x801, 130, 1571),
            gate("town.esp", 0x900, city(), [0, 0, 0], 0, ("town.esp", 0x800)),
        ]);
        assert_eq!(groups(&facts).spots.len(), 0);
    }

    #[test]
    fn a_door_behind_a_door_is_no_group() {
        // A porch: a door out to the street and, 60 cm behind it, an inner
        // door that only opens; and a hatch to the cellar right behind a
        // door into the house, each leading somewhere else.
        let porch = vec![
            door(
                "house.esp",
                0x700,
                outside(),
                [0, 0, 0],
                Some(("house.esp", 0x710, [0, 0, 0])),
            ),
            door("house.esp", 0x701, outside(), [0, 40, 0], None),
            door("house.esp", 0x710, room(0xE07), [0, 0, 0], None),
        ];
        assert_eq!(groups(&one_mods(porch)).spots.len(), 0);
        let two_ways = vec![
            door(
                "house.esp",
                0x700,
                room(0xE07),
                [0, 0, 0],
                Some(("house.esp", 0x720, [0, 0, 0])),
            ),
            door(
                "house.esp",
                0x701,
                room(0xE07),
                [0, 30, 0],
                Some(("house.esp", 0x730, [0, 0, 0])),
            ),
            door(
                "house.esp",
                0x720,
                outside(),
                [0, 0, 0],
                Some(("house.esp", 0x700, [0, 0, 0])),
            ),
            door(
                "house.esp",
                0x730,
                room(0xE08),
                [0, 0, 0],
                Some(("house.esp", 0x701, [0, 0, 0])),
            ),
        ];
        assert_eq!(groups(&one_mods(two_ways)).spots.len(), 0);
    }
}
