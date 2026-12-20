//! Changes to where characters can walk that a later plugin undoes.
//!
//! A plugin that changes a navigation mesh replaces it as a whole, so of
//! several plugins that change the same one, only the last one's version
//! is used. That is fine when the last plugin was made with the earlier
//! ones as masters: its author saw their changes and could keep them. When
//! it was not, characters may walk where the earlier mod's buildings now
//! stand, or no longer find the way into what the earlier mod added.
//!
//! Plugins are compared through all their masters: a plugin made on top of
//! a patch counts as made with everything the patch was made with. Mod
//! Mallet's own plugins of paths are no loser and no winner: where one is
//! the version the game uses and was made with the losers' versions, the
//! mesh is repaired.
//!
//! Most such meshes still work. Where the paths around were read, each
//! mesh is looked at with the loser's version and with the game's (ADR
//! 0097, [`crate::paths_lost`]): a pair whose meshes lose characters a
//! door, a bed, a work place or a whole place is a warning, the rest is a
//! note. Where they were not read, a door that a mod added and only the
//! earlier version connects is the warning, as before.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::NavmeshChange;
use mallet_core::paths_between::{LostPlace, PathConflict, PathLocation, PathState};
use mallet_core::walkway_repair::is_paths_plugin;
use mallet_core::{Facts, Finding, GamePath, KindInfo, Party, Subject, kinds};

use crate::paths_lost::{Around, Diagnosis};
use crate::{Analysis, Context, examples};

/// How many places a finding names.
const EXAMPLE_LIMIT: usize = 5;

/// Reports pairs of plugins where the later one undoes the earlier one's
/// changes to navigation meshes.
pub struct NavmeshConflicts;

/// What one plugin undoes of another.
#[derive(Default)]
struct Undone {
    /// How many navigation meshes.
    count: usize,
    /// Where they lie.
    places: Vec<String>,
    /// How many doors that mods add they no longer connect.
    doors: usize,
    /// Where those doors are.
    door_places: Vec<String>,
    /// How many places characters reach with the earlier plugin's versions
    /// and not with the later one's (ADR 0097).
    lost: usize,
    /// Where those meshes lie.
    lost_places: Vec<String>,
}

impl Undone {
    /// Takes one mesh at `place` back out, with the `doors` it counted:
    /// its loser turned out to have changed nothing there.
    fn forget(&mut self, place: Option<&str>, doors: usize) {
        self.count = self.count.saturating_sub(1);
        if let Some(place) = place
            && let Some(at) = self.places.iter().position(|known| known == place)
        {
            self.places.remove(at);
        }
        if doors > 0 {
            self.doors = self.doors.saturating_sub(doors);
            if let Some(place) = place
                && let Some(at) = self.door_places.iter().position(|known| known == place)
            {
                self.door_places.remove(at);
            }
        }
    }
}

impl Analysis for NavmeshConflicts {
    fn id(&self) -> &'static str {
        "navmesh-conflicts"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        let between = context.paths_between();
        between
            .pairs
            .iter()
            .map(|((winner, loser), undone)| {
                finding(context, winner, loser, undone, between.checked)
            })
            .collect()
    }
}

/// One mesh where the version the game uses undoes earlier ones.
struct Contested {
    /// The mesh.
    id: RecordId,
    /// Where it lies, for people.
    place: Option<String>,
    /// The plugin whose version the game uses, Mod Mallet's own plugins of
    /// paths left out.
    winner: String,
    /// The plugins whose versions it undoes, in load order.
    losers: Vec<String>,
    /// How many doors mods add that each loser connects and nothing the
    /// game uses does, beside [`Self::losers`].
    loser_doors: Vec<usize>,
    /// How many doors mods add that the losers connect and nothing the
    /// game uses does.
    doors: usize,
    /// Mod Mallet's plugin of paths whose version the game uses, made with
    /// every loser's: the mesh is repaired.
    repaired_by: Option<String>,
    /// Where it is repaired and the repair was read back: what characters
    /// still do not reach that a loser's version leads them to.
    still_lost: Option<Vec<LostPlace>>,
    /// What it does to the game, where the paths around were read.
    diagnosis: Option<Diagnosis>,
}

/// The meshes between mods and what they do, made once per scan and
/// shared by the findings and the page of paths.
pub struct Between {
    /// What each later plugin undoes of each earlier one, by (winner,
    /// loser).
    pairs: HashMap<(String, String), Undone>,
    /// The meshes, the repaired ones included.
    meshes: Vec<Contested>,
    /// Whether the paths around were read, so that broken and working
    /// meshes are told apart.
    checked: bool,
}

/// Compares the versions of every mesh that mods change, and where the
/// paths around were read, looks at what characters lose.
pub(crate) fn compute(context: &Context<'_>) -> Between {
    let facts = context.facts;
    let (mut pairs, mut meshes) = contested(facts);
    let masters = masters_of(facts);
    let ancestors: RefCell<HashMap<String, HashSet<String>>> = RefCell::new(HashMap::new());
    let builds_on = |plugin: &str, master: &str| {
        let mut known = ancestors.borrow_mut();
        known
            .entry(plugin.to_lowercase())
            .or_insert_with_key(|plugin| all_masters(plugin, &masters))
            .contains(&master.to_lowercase())
    };
    // Mod Mallet's own repairs are diagnosed like any winner (the losers'
    // versions against the plugin of paths), where they were read.
    if let Some(read) = facts.navmeshes.repaired.as_ref() {
        let around = Around::new(read);
        for mesh in &mut meshes {
            let (Some(own), Some(location)) = (
                mesh.repaired_by.as_deref(),
                mesh.place.as_deref().and_then(PathLocation::parse),
            ) else {
                continue;
            };
            mesh.still_lost = around.still_lost(&mesh.id, &location, own, &builds_on);
        }
    }
    let Some(read) = facts.navmeshes.between.as_ref() else {
        return Between {
            pairs,
            meshes,
            checked: false,
        };
    };
    let around = Around::new(read);
    for mesh in &mut meshes {
        if mesh.repaired_by.is_some() {
            continue;
        }
        let Some(location) = mesh.place.as_deref().and_then(PathLocation::parse) else {
            continue;
        };
        let diagnosis = around.diagnose(&mesh.id, &location, &builds_on);
        // A mod that saved the mesh again unchanged loses nothing: it is no
        // loser here, and a pair left without a mesh has no finding.
        if !diagnosis.unchanged.is_empty() {
            let mut index = 0;
            while let Some(loser) = mesh.losers.get(index) {
                if !diagnosis
                    .unchanged
                    .iter()
                    .any(|copy| copy.eq_ignore_ascii_case(loser))
                {
                    index += 1;
                    continue;
                }
                let doors = mesh.loser_doors.get(index).copied().unwrap_or(0);
                let key = (mesh.winner.clone(), loser.clone());
                if let Some(entry) = pairs.get_mut(&key) {
                    entry.forget(mesh.place.as_deref(), doors);
                    if entry.count == 0 {
                        pairs.remove(&key);
                    }
                }
                mesh.doors = mesh.doors.saturating_sub(doors);
                mesh.losers.remove(index);
                if index < mesh.loser_doors.len() {
                    mesh.loser_doors.remove(index);
                }
            }
        }
        for (loser, count) in &diagnosis.lost_by {
            let Some(name) = mesh
                .losers
                .iter()
                .find(|known| known.eq_ignore_ascii_case(loser))
            else {
                continue;
            };
            let entry = pairs
                .entry((mesh.winner.clone(), name.clone()))
                .or_default();
            entry.lost += count;
            entry.lost_places.extend(mesh.place.clone());
        }
        mesh.diagnosis = Some(diagnosis);
    }
    meshes.retain(|mesh| !mesh.losers.is_empty());
    Between {
        pairs,
        meshes,
        checked: true,
    }
}

/// The places of the meshes whose version the game uses is one of Mod
/// Mallet's plugins of paths, made with every loser's: read with that plugin,
/// to tell whether each repair holds.
pub fn repaired_places_to_read(facts: &Facts) -> Vec<PathLocation> {
    let (_, meshes) = contested(facts);
    let mut places: Vec<PathLocation> = meshes
        .iter()
        .filter(|mesh| mesh.repaired_by.is_some())
        .filter_map(|mesh| mesh.place.as_deref().and_then(PathLocation::parse))
        .collect();
    places.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    places.dedup();
    places
}

/// The places of the meshes between mods, to read the paths around them
/// before the analyses run (ADR 0097): Mod Mallet's repaired ones left out.
pub fn places_to_read(facts: &Facts) -> Vec<PathLocation> {
    let (_, meshes) = contested(facts);
    let mut places: Vec<PathLocation> = meshes
        .iter()
        .filter(|mesh| mesh.repaired_by.is_none())
        .filter_map(|mesh| mesh.place.as_deref().and_then(PathLocation::parse))
        .collect();
    places.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    places.dedup();
    places
}

/// The meshes behind the findings `navmeshes.paths-broken`,
/// `navmeshes.door-cut-off` and `navmeshes.changes-undone`, one by one,
/// for the page of paths (ADR 0093, 0097), each with the finding about its
/// winner and the loser that matters: broken ones first, those that lose
/// most first, then those not checked, working and repaired ones, each by
/// place.
pub fn conflicts(context: &Context<'_>) -> Vec<PathConflict> {
    let between = context.paths_between();
    let mut conflicts: Vec<(usize, PathConflict)> = between
        .meshes
        .iter()
        .filter_map(|mesh| {
            let place = mesh.place.as_deref()?;
            let location = PathLocation::parse(place)?;
            let (state, repairable) = match (&mesh.repaired_by, &mesh.diagnosis) {
                (Some(plugin), _) => (
                    PathState::Repaired {
                        plugin: plugin.clone(),
                        checked: mesh.still_lost.is_some(),
                        lost: mesh.still_lost.clone().unwrap_or_default(),
                    },
                    false,
                ),
                (None, Some(diagnosis)) => (diagnosis.state.clone(), diagnosis.repairable),
                (None, None) => (PathState::Unchecked, false),
            };
            let first = mesh.losers.first()?.as_str();
            let loser = match &state {
                PathState::Broken { loser, .. } => mesh
                    .losers
                    .iter()
                    .find(|known| known.eq_ignore_ascii_case(loser))
                    .map_or(first, String::as_str),
                _ => first,
            };
            let kind = between.kind_of(&mesh.winner, loser);
            let lost = match &state {
                PathState::Broken { lost, .. } => lost.len(),
                _ => 0,
            };
            let finding = pair_finding(context, kind, &mesh.winner, loser)
                .id
                .to_string();
            // Where something is lost, the findings of the losers that lose
            // it; elsewhere, of every loser.
            let losing = |other: &String| match (&state, &mesh.diagnosis) {
                (PathState::Broken { .. }, Some(diagnosis)) => diagnosis
                    .lost_by
                    .keys()
                    .any(|known| known.eq_ignore_ascii_case(other)),
                _ => true,
            };
            let mut findings = vec![finding.clone()];
            for other in mesh.losers.iter().filter(|other| losing(other)) {
                let id = pair_finding(
                    context,
                    between.kind_of(&mesh.winner, other),
                    &mesh.winner,
                    other,
                )
                .id
                .to_string();
                if !findings.contains(&id) {
                    findings.push(id);
                }
            }
            Some((
                lost,
                PathConflict {
                    navmesh: mesh.id.to_string(),
                    place: place.to_owned(),
                    location,
                    winner: mesh.winner.clone(),
                    losers: mesh.losers.clone(),
                    doors_cut_off: u32::try_from(mesh.doors).unwrap_or(u32::MAX),
                    finding,
                    findings,
                    state,
                    repairable,
                },
            ))
        })
        .collect();
    let rank = |state: &PathState| match state {
        PathState::Broken { .. } => 0,
        PathState::Unchecked => 1,
        PathState::Works => 2,
        PathState::Repaired { .. } => 3,
    };
    conflicts.sort_by(|(a_lost, a), (b_lost, b)| {
        rank(&a.state)
            .cmp(&rank(&b.state))
            .then_with(|| b_lost.cmp(a_lost))
            .then_with(|| b.doors_cut_off.cmp(&a.doors_cut_off))
            .then_with(|| a.place.cmp(&b.place))
            .then_with(|| a.navmesh.cmp(&b.navmesh))
    });
    conflicts
        .into_iter()
        .map(|(_, conflict)| conflict)
        .collect()
}

impl Between {
    /// The kind of the finding about `winner` and `loser`.
    fn kind_of(&self, winner: &str, loser: &str) -> &'static KindInfo {
        let undone = self.pairs.get(&(winner.to_owned(), loser.to_owned()));
        kind_for(undone, self.checked)
    }
}

/// The kind of the finding about a pair that undoes `undone`.
fn kind_for(undone: Option<&Undone>, checked: bool) -> &'static KindInfo {
    match undone {
        Some(undone) if checked && undone.lost > 0 => &kinds::NAVMESHES_PATHS_BROKEN,
        Some(undone) if !checked && undone.doors > 0 => &kinds::NAVMESHES_DOOR_CUT_OFF,
        _ => &kinds::NAVMESHES_CHANGES_UNDONE,
    }
}

/// Each plugin's masters, in lower case.
fn masters_of(facts: &Facts) -> HashMap<String, Vec<String>> {
    facts
        .plugins
        .iter()
        .map(|plugin| {
            let masters = plugin.masters.iter().map(|master| master.to_lowercase());
            (plugin.name.to_lowercase(), masters.collect())
        })
        .collect()
}

/// What each later plugin undoes of each earlier one, by (winner, loser),
/// and the meshes it happens in.
// One pass over every mesh and its versions.
#[allow(clippy::too_many_lines)]
fn contested(facts: &Facts) -> (HashMap<(String, String), Undone>, Vec<Contested>) {
    let mut changed_by: HashMap<&RecordId, Vec<(&str, &NavmeshChange)>> = HashMap::new();
    for changes in &facts.navmeshes.changes {
        for navmesh in &changes.navmeshes {
            changed_by
                .entry(&navmesh.id)
                .or_default()
                .push((changes.plugin.as_str(), navmesh));
        }
    }
    let doors = Doors {
        // A door of the game that a mod moves keeps its identity, and
        // versions made from the game's mesh connect it too.
        added: facts
            .objects
            .placed
            .iter()
            .filter(|object| object.moved.is_none())
            .map(|object| &object.id)
            .collect(),
        // What the versions the game uses connect: of each changed mesh the
        // last version, and the mods' own meshes.
        connected: changed_by
            .values()
            .filter_map(|versions| versions.last())
            .filter_map(|(_, used)| used.doors.as_ref())
            .chain(
                facts
                    .navmeshes
                    .changes
                    .iter()
                    .map(|changes| &changes.connected),
            )
            .flatten()
            .collect(),
    };
    let masters = masters_of(facts);
    let mut ancestors: HashMap<String, HashSet<String>> = HashMap::new();

    let mut undone: HashMap<(String, String), Undone> = HashMap::new();
    let mut meshes = Vec::new();
    for (id, all) in &changed_by {
        // Mod Mallet's own plugins of paths are neither winner nor loser.
        let own = all
            .last()
            .filter(|(plugin, _)| is_paths_plugin(plugin))
            .map(|(plugin, _)| *plugin);
        let plugins: Vec<(&str, &NavmeshChange)> = all
            .iter()
            .filter(|(plugin, _)| !is_paths_plugin(plugin))
            .copied()
            .collect();
        let Some(((winner, used), earlier)) = plugins.split_last() else {
            continue;
        };
        let built_on = ancestors
            .entry(winner.to_lowercase())
            .or_insert_with_key(|winner| all_masters(winner, &masters))
            .clone();
        let losers: Vec<(&str, &NavmeshChange)> = earlier
            .iter()
            .filter(|(loser, _)| !built_on.contains(&loser.to_lowercase()))
            .copied()
            .collect();
        if losers.is_empty() {
            continue;
        }
        let repaired_by = own.filter(|own| {
            let own_masters = ancestors
                .entry(own.to_lowercase())
                .or_insert_with_key(|own| all_masters(own, &masters));
            losers
                .iter()
                .all(|(loser, _)| own_masters.contains(&loser.to_lowercase()))
        });
        let mut mesh = Contested {
            id: (*id).clone(),
            place: used.place.clone(),
            winner: (*winner).to_owned(),
            losers: Vec::new(),
            loser_doors: Vec::new(),
            doors: 0,
            repaired_by: repaired_by.map(str::to_owned),
            still_lost: None,
            diagnosis: None,
        };
        for (loser, change) in losers {
            mesh.losers.push(loser.to_owned());
            if repaired_by.is_some() {
                mesh.loser_doors.push(0);
                continue;
            }
            let entry = undone
                .entry(((*winner).to_owned(), loser.to_owned()))
                .or_default();
            entry.count += 1;
            entry.places.extend(change.place.clone());
            let cut_off = doors.cut_off(change, used);
            if cut_off > 0 {
                entry.doors += cut_off;
                entry.door_places.extend(change.place.clone());
            }
            mesh.doors += cut_off;
            mesh.loser_doors.push(cut_off);
        }
        meshes.push(mesh);
    }
    (undone, meshes)
}

/// The doors that matter for whether characters can still use them.
struct Doors<'a> {
    /// The doors mods add.
    added: HashSet<&'a RecordId>,
    /// The doors some navigation mesh in the version the game uses
    /// connects.
    connected: HashSet<&'a RecordId>,
}

impl Doors<'_> {
    /// How many doors that mods add the `lost` version of a navigation mesh
    /// connects and no navigation mesh the game uses does, the `used`
    /// version of this one included. Zero where either version's doors are
    /// unknown.
    fn cut_off(&self, lost: &NavmeshChange, used: &NavmeshChange) -> usize {
        let (Some(lost), Some(_)) = (&lost.doors, &used.doors) else {
            return 0;
        };
        lost.iter()
            .filter(|door| self.added.contains(door) && !self.connected.contains(door))
            .count()
    }
}

/// The finding of `kind` about `winner` and `loser`, without its arguments.
/// Its identity does not depend on which of the two wins.
fn pair_finding(
    context: &Context<'_>,
    kind: &'static KindInfo,
    winner: &str,
    loser: &str,
) -> Finding {
    let path_of = |name: &str| {
        context
            .facts
            .plugins
            .iter()
            .find(|plugin| plugin.name.eq_ignore_ascii_case(name))
            .map_or_else(
                || GamePath::new("data").join(name),
                |plugin| plugin.path.clone(),
            )
    };
    let (winner_path, loser_path) = (path_of(winner), path_of(loser));
    // The pair in a fixed order, so that the identity does not change when
    // the load order does.
    let (first, second) = if winner_path <= loser_path {
        (winner_path, loser_path.clone())
    } else {
        (loser_path.clone(), winner_path)
    };
    Finding::new(
        kind,
        Subject::Pair {
            first: Party::File { path: first },
            second: Party::File { path: second },
        },
    )
    .with_provider(context.mods.provider_of(&loser_path))
}

/// The finding about what `winner` undoes of `loser`; `checked` when the
/// paths around were read and what is lost is known.
fn finding(
    context: &Context<'_>,
    winner: &str,
    loser: &str,
    undone: &Undone,
    checked: bool,
) -> Finding {
    let kind = kind_for(Some(undone), checked);
    let (count, places) = if kind.id == kinds::NAVMESHES_PATHS_BROKEN.id {
        (undone.lost, &undone.lost_places)
    } else if kind.id == kinds::NAVMESHES_DOOR_CUT_OFF.id {
        (undone.doors, &undone.door_places)
    } else {
        (undone.count, &undone.places)
    };
    pair_finding(context, kind, winner, loser)
        .with_arg("winner", winner)
        .with_arg("loser", loser)
        .with_arg("count", i64::try_from(count).unwrap_or(i64::MAX))
        .with_arg(
            "places",
            examples(places.iter().map(String::as_str), EXAMPLE_LIMIT),
        )
}

/// Every plugin that `plugin` builds on, directly or through other masters,
/// in lower case.
fn all_masters(plugin: &str, masters: &HashMap<String, Vec<String>>) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut open: Vec<&String> = masters.get(plugin).into_iter().flatten().collect();
    while let Some(master) = open.pop() {
        if seen.insert(master.clone()) {
            open.extend(masters.get(master).into_iter().flatten());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::PluginFacts;
    use mallet_core::facts::navmeshes::{NavmeshChanges, NavmeshFacts, NavmeshShape};
    use mallet_core::facts::objects::{ObjectFacts, Place, PlacedObject};
    use mallet_core::{ArgValue, Confidence, NoModSource, Severity};

    use super::*;
    use crate::run_all;

    fn plugin(name: &str, masters: &[&str]) -> PluginFacts {
        PluginFacts {
            name: name.to_owned(),
            path: GamePath::new("data").join(name),
            masters: masters.iter().map(|master| (*master).to_owned()).collect(),
            npcs: Vec::new(),
        }
    }

    fn changes(plugin: &str, navmeshes: &[(u32, &str)]) -> NavmeshChanges {
        NavmeshChanges {
            deleted: Vec::new(),
            plugin: plugin.to_owned(),
            navmeshes: navmeshes
                .iter()
                .map(|(local_id, place)| NavmeshChange {
                    id: RecordId {
                        plugin: "skyrim.esm".to_owned(),
                        local_id: *local_id,
                    },
                    place: Some((*place).to_owned()),
                    doors: None,
                })
                .collect(),
            connected: Vec::new(),
            added: Vec::new(),
        }
    }

    fn navmesh_findings(facts: &Facts) -> Vec<Finding> {
        navmesh_findings_of(facts, "navmeshes.changes-undone")
    }

    fn navmesh_findings_of(facts: &Facts, kind: &str) -> Vec<Finding> {
        run_all(&Context::new(facts, &NoModSource))
            .into_iter()
            .filter(|finding| finding.kind == kind)
            .collect()
    }

    fn facts(plugins: Vec<PluginFacts>, changes: Vec<NavmeshChanges>) -> Facts {
        Facts {
            plugins,
            navmeshes: NavmeshFacts {
                changes,
                ..NavmeshFacts::default()
            },
            ..Facts::default()
        }
    }

    #[test]
    fn a_later_plugin_that_undoes_an_earlier_ones_navmesh_is_reported() {
        let facts = facts(
            vec![
                plugin("Skyrim.esm", &[]),
                plugin("Town.esp", &["Skyrim.esm"]),
                plugin("Farm.esp", &["Skyrim.esm"]),
            ],
            vec![
                changes("Town.esp", &[(0x10, "Riverwood"), (0x11, "Tamriel 5,-3")]),
                changes("Farm.esp", &[(0x10, "Riverwood"), (0x11, "Tamriel 5,-3")]),
            ],
        );
        let findings = run_all(&Context::new(&facts, &NoModSource));

        let [finding] = findings.as_slice() else {
            panic!("expected one finding, got {findings:?}");
        };
        assert_eq!(finding.kind, "navmeshes.changes-undone");
        assert_eq!(finding.severity, Severity::Info);
        assert_eq!(finding.confidence, Confidence::Likely);
        assert_eq!(
            finding.id.as_str(),
            "navmeshes.changes-undone:pair:file:data/farm.esp+file:data/town.esp"
        );
        assert_eq!(finding.args["winner"], ArgValue::from("Farm.esp"));
        assert_eq!(finding.args["loser"], ArgValue::from("Town.esp"));
        assert_eq!(finding.args["count"], ArgValue::Number(2));
        assert_eq!(
            finding.args["places"],
            ArgValue::from("Riverwood, Tamriel 5,-3")
        );
    }

    #[test]
    fn a_patch_made_with_both_plugins_undoes_nothing() {
        let facts = facts(
            vec![
                plugin("Town.esp", &["Skyrim.esm"]),
                plugin("Farm.esp", &["Skyrim.esm"]),
                plugin("Town - Farm Patch.esp", &["Town.esp", "Farm.esp"]),
            ],
            vec![
                changes("Town.esp", &[(0x10, "Riverwood")]),
                changes("Farm.esp", &[(0x10, "Riverwood")]),
                changes("Town - Farm Patch.esp", &[(0x10, "Riverwood")]),
            ],
        );
        assert_eq!(navmesh_findings(&facts), Vec::new());
    }

    #[test]
    fn only_the_plugins_the_winner_was_not_made_with_lose() {
        let facts = facts(
            vec![
                plugin("Town.esp", &["Skyrim.esm"]),
                plugin("Farm.esp", &["Skyrim.esm"]),
                plugin("Farm Extended.esp", &["Farm.esp"]),
            ],
            vec![
                changes("Town.esp", &[(0x10, "Riverwood")]),
                changes("Farm.esp", &[(0x10, "Riverwood")]),
                changes("Farm Extended.esp", &[(0x10, "Riverwood")]),
            ],
        );
        let findings = navmesh_findings(&facts);
        let [finding] = findings.as_slice() else {
            panic!("expected one finding, got {findings:?}");
        };
        assert_eq!(finding.args["winner"], ArgValue::from("Farm Extended.esp"));
        assert_eq!(finding.args["loser"], ArgValue::from("Town.esp"));
    }

    fn id(plugin: &str, local_id: u32) -> RecordId {
        RecordId {
            plugin: plugin.to_owned(),
            local_id,
        }
    }

    /// The navigation mesh 0x10 in `plugin`'s version, connecting `doors`.
    fn with_doors(plugin: &str, doors: Vec<RecordId>) -> NavmeshChanges {
        NavmeshChanges {
            deleted: Vec::new(),
            plugin: plugin.to_owned(),
            navmeshes: vec![NavmeshChange {
                id: id("skyrim.esm", 0x10),
                place: Some("Riverwood".to_owned()),
                doors: Some(doors),
            }],
            connected: Vec::new(),
            added: Vec::new(),
        }
    }

    fn door(id: RecordId) -> PlacedObject {
        PlacedObject {
            plugin: "House.esp".to_owned(),
            id,
            base: RecordId {
                plugin: "skyrim.esm".to_owned(),
                local_id: 0x20,
            },
            place: Place::Interior {
                cell: RecordId {
                    plugin: "skyrim.esm".to_owned(),
                    local_id: 0x30,
                },
            },
            position: [0; 3],
            rotation: [0; 3],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        }
    }

    #[test]
    fn a_door_the_winning_version_does_not_connect_is_a_warning() {
        let house_door = id("house.esp", 0x0800);
        let game_door = id("skyrim.esm", 0x40);
        let mut facts = facts(
            vec![
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
            ],
            vec![
                with_doors("House.esp", vec![game_door.clone(), house_door.clone()]),
                with_doors("Paths.esp", vec![game_door]),
            ],
        );
        facts.objects = ObjectFacts {
            placed: vec![door(house_door)],
            ..ObjectFacts::default()
        };
        let findings = navmesh_findings_of(&facts, "navmeshes.door-cut-off");

        let [finding] = findings.as_slice() else {
            panic!("expected one finding, got {findings:?}");
        };
        assert_eq!(finding.severity, Severity::Warning);
        assert_eq!(finding.args["winner"], ArgValue::from("Paths.esp"));
        assert_eq!(finding.args["loser"], ArgValue::from("House.esp"));
        assert_eq!(finding.args["count"], ArgValue::Number(1));
        assert_eq!(finding.args["places"], ArgValue::from("Riverwood"));
        // The same pair is not reported as a note as well.
        assert_eq!(navmesh_findings(&facts), Vec::new());
    }

    #[test]
    fn a_door_the_winner_connects_in_a_mesh_of_its_own_is_no_warning() {
        let house_door = id("house.esp", 0x0800);
        let mut paths = with_doors("Paths.esp", Vec::new());
        paths.connected.push(house_door.clone());
        let mut facts = facts(
            vec![
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
            ],
            vec![with_doors("House.esp", vec![house_door.clone()]), paths],
        );
        facts.objects = ObjectFacts {
            placed: vec![door(house_door)],
            ..ObjectFacts::default()
        };
        assert_eq!(
            navmesh_findings_of(&facts, "navmeshes.door-cut-off"),
            Vec::new()
        );
    }

    #[test]
    fn doors_of_the_game_and_doors_still_connected_are_no_warning() {
        let house_door = id("house.esp", 0x0800);
        let mut facts = facts(
            vec![
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
            ],
            vec![
                with_doors(
                    "House.esp",
                    vec![id("skyrim.esm", 0x40), house_door.clone()],
                ),
                with_doors("Paths.esp", vec![house_door.clone()]),
            ],
        );
        facts.objects = ObjectFacts {
            placed: vec![door(house_door)],
            ..ObjectFacts::default()
        };
        assert_eq!(
            navmesh_findings_of(&facts, "navmeshes.door-cut-off"),
            Vec::new()
        );
        assert_eq!(navmesh_findings(&facts).len(), 1);
    }

    #[test]
    fn each_mesh_behind_the_findings_is_listed_with_its_finding() {
        let house_door = id("house.esp", 0x0800);
        let mut facts = facts(
            vec![
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
            ],
            vec![
                with_doors("House.esp", vec![house_door.clone()]),
                with_doors("Paths.esp", Vec::new()),
                changes("House.esp", &[(0x11, "Tamriel 5,-3")]),
                changes("Paths.esp", &[(0x11, "Tamriel 5,-3")]),
            ],
        );
        facts.objects = ObjectFacts {
            placed: vec![door(house_door)],
            ..ObjectFacts::default()
        };
        let context = Context::new(&facts, &NoModSource);
        let finding = navmesh_findings_of(&facts, "navmeshes.door-cut-off");
        let listed = conflicts(&context);
        assert_eq!(listed.len(), 2);
        // The mesh that cuts a door off comes first.
        assert_eq!(listed[0].navmesh, "skyrim.esm:000010");
        assert_eq!(
            listed[0].location,
            PathLocation::Interior {
                cell: "Riverwood".to_owned()
            }
        );
        assert_eq!(listed[0].winner, "Paths.esp");
        assert_eq!(listed[0].losers, vec!["House.esp".to_owned()]);
        assert_eq!(listed[0].doors_cut_off, 1);
        assert_eq!(listed[0].finding, finding[0].id.as_str());
        assert_eq!(
            listed[1].location,
            PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 5,
                y: -3
            }
        );
        assert_eq!(listed[1].doors_cut_off, 0);
        assert_eq!(listed[1].finding, finding[0].id.as_str());
    }

    #[test]
    fn masters_count_through_other_masters() {
        let facts = facts(
            vec![
                plugin("Town.esp", &["Skyrim.esm"]),
                plugin("Town Extended.esp", &["Town.esp"]),
                plugin("Town Extended - Fixes.esp", &["Town Extended.esp"]),
            ],
            vec![
                changes("Town.esp", &[(0x10, "Riverwood")]),
                changes("Town Extended - Fixes.esp", &[(0x10, "Riverwood")]),
            ],
        );
        assert_eq!(navmesh_findings(&facts), Vec::new());
    }

    #[test]
    fn different_navmeshes_do_not_clash() {
        let facts = facts(
            vec![
                plugin("Town.esp", &["Skyrim.esm"]),
                plugin("Farm.esp", &["Skyrim.esm"]),
            ],
            vec![
                changes("Town.esp", &[(0x10, "Riverwood")]),
                changes("Farm.esp", &[(0x20, "Whiterun")]),
            ],
        );
        assert_eq!(navmesh_findings(&facts), Vec::new());
    }

    /// House.esp and Paths.esp change the mesh in Tamriel 0,0, as
    /// [`crate::paths_lost::tests`] makes it up, with `winner` the version
    /// of Paths.esp that was read.
    fn read_between(winner: NavmeshShape) -> Facts {
        let mut facts = facts(
            vec![
                plugin("Skyrim.esm", &[]),
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
            ],
            vec![
                changes("House.esp", &[(0x10, "Tamriel 0,0")]),
                changes("Paths.esp", &[(0x10, "Tamriel 0,0")]),
            ],
        );
        facts.navmeshes.between = Some(crate::paths_lost::tests::read(winner));
        facts
    }

    #[test]
    fn a_pair_whose_paths_lose_a_place_is_a_warning_with_the_mesh_broken() {
        use crate::paths_lost::tests::strip;
        let facts = read_between(strip("Paths.esp", 5, true));
        let findings = navmesh_findings_of(&facts, "navmeshes.paths-broken");
        let [finding] = findings.as_slice() else {
            panic!("expected one finding, got {findings:?}");
        };
        assert_eq!(finding.severity, Severity::Warning);
        assert_eq!(finding.args["winner"], ArgValue::from("Paths.esp"));
        assert_eq!(finding.args["loser"], ArgValue::from("House.esp"));
        // The door and the bed.
        assert_eq!(finding.args["count"], ArgValue::Number(2));
        assert_eq!(finding.args["places"], ArgValue::from("Tamriel 0,0"));
        assert_eq!(navmesh_findings(&facts), Vec::new());

        let listed = conflicts(&Context::new(&facts, &NoModSource));
        let [mesh] = listed.as_slice() else {
            panic!("expected one mesh, got {listed:?}");
        };
        assert!(matches!(&mesh.state, PathState::Broken { lost, .. } if lost.len() == 2));
        assert!(mesh.repairable);
        assert_eq!(mesh.finding, finding.id.as_str());
    }

    #[test]
    fn a_pair_whose_paths_still_lead_everywhere_is_a_note() {
        use crate::paths_lost::tests::{door, strip};
        let mut winner = strip("Paths.esp", 8, true);
        winner.doors.push((15, door()));
        let facts = read_between(winner);
        assert_eq!(
            navmesh_findings_of(&facts, "navmeshes.paths-broken"),
            Vec::new()
        );
        let notes = navmesh_findings(&facts);
        assert_eq!(notes.len(), 1);
        let listed = conflicts(&Context::new(&facts, &NoModSource));
        assert_eq!(
            listed.iter().map(|mesh| &mesh.state).collect::<Vec<_>>(),
            vec![&PathState::Works]
        );
        assert_eq!(
            listed.first().map(|mesh| mesh.finding.clone()),
            notes.first().map(|note| note.id.to_string())
        );
    }

    #[test]
    fn a_mesh_mod_mallets_plugin_of_paths_carries_is_repaired_and_reported_no_more() {
        let own = "Mod Mallet Patch - Mod Mallet Paths.esp";
        let facts = facts(
            vec![
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
                plugin(own, &["Skyrim.esm", "House.esp", "Paths.esp"]),
            ],
            vec![
                changes("House.esp", &[(0x10, "Tamriel 0,0")]),
                changes("Paths.esp", &[(0x10, "Tamriel 0,0")]),
                changes(own, &[(0x10, "Tamriel 0,0")]),
            ],
        );
        assert_eq!(navmesh_findings(&facts), Vec::new());
        assert_eq!(
            navmesh_findings_of(&facts, "navmeshes.paths-broken"),
            Vec::new()
        );
        let listed = conflicts(&Context::new(&facts, &NoModSource));
        let [mesh] = listed.as_slice() else {
            panic!("expected one mesh, got {listed:?}");
        };
        assert_eq!(mesh.winner, "Paths.esp");
        assert_eq!(mesh.losers, vec!["House.esp".to_owned()]);
        assert_eq!(
            mesh.state,
            PathState::Repaired {
                plugin: own.to_owned(),
                checked: false,
                lost: Vec::new(),
            }
        );
        assert_eq!(places_to_read(&facts), Vec::new());
        // Read again with the plugin of paths, to tell whether it holds.
        assert_eq!(repaired_places_to_read(&facts).len(), 1);
    }

    #[test]
    fn a_stale_copy_of_mod_mallets_paths_leaves_the_mods_pair() {
        // Written before House.esp came: no master of it.
        let own = "Mod Mallet Patch - Mod Mallet Paths.esp";
        let facts = facts(
            vec![
                plugin("House.esp", &["Skyrim.esm"]),
                plugin("Paths.esp", &["Skyrim.esm"]),
                plugin(own, &["Skyrim.esm", "Paths.esp"]),
            ],
            vec![
                changes("House.esp", &[(0x10, "Tamriel 0,0")]),
                changes("Paths.esp", &[(0x10, "Tamriel 0,0")]),
                changes(own, &[(0x10, "Tamriel 0,0")]),
            ],
        );
        let findings = navmesh_findings(&facts);
        let [finding] = findings.as_slice() else {
            panic!("expected one finding, got {findings:?}");
        };
        assert_eq!(finding.args["winner"], ArgValue::from("Paths.esp"));
        assert_eq!(finding.args["loser"], ArgValue::from("House.esp"));
        let listed = conflicts(&Context::new(&facts, &NoModSource));
        assert_eq!(
            listed.first().map(|mesh| &mesh.state),
            Some(&PathState::Unchecked)
        );
    }

    #[test]
    fn masters_that_build_on_each_other_in_a_circle_end() {
        let masters = HashMap::from([
            ("a.esp".to_owned(), vec!["b.esp".to_owned()]),
            ("b.esp".to_owned(), vec!["a.esp".to_owned()]),
        ]);
        assert_eq!(
            all_masters("a.esp", &masters),
            HashSet::from(["a.esp".to_owned(), "b.esp".to_owned()])
        );
    }
}
