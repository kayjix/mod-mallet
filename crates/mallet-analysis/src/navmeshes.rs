//! Changes to where characters can walk that a later plugin undoes.
//!
//! A plugin that changes a navigation mesh replaces it as a whole, so of
//! several plugins that change the same one, only the last one's version
//! is used. That is fine when the last plugin was made with the earlier
//! ones as masters: its author saw their changes and could keep them. When
//! it was not, characters walk where the earlier mod's buildings now stand,
//! or no longer find the way into what the earlier mod added.
//!
//! Plugins are compared through all their masters: a plugin made on top of
//! a patch counts as made with everything the patch was made with.
//!
//! Where the earlier version connects a door that a mod added and the
//! winning version does not, nobody but the player can use that door any
//! more. That is reported as a warning; the rest as notes.

use std::collections::{HashMap, HashSet};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::NavmeshChange;
use mallet_core::paths_between::{PathConflict, PathLocation};
use mallet_core::{Facts, Finding, GamePath, KindInfo, Party, Subject, kinds};

use crate::{Analysis, Context, examples};

/// How many places a finding names.
const EXAMPLE_LIMIT: usize = 5;

/// Reports pairs of plugins where the later one undoes the earlier one's
/// changes to navigation meshes.
pub struct NavmeshConflicts;

/// What one plugin undoes of another.
#[derive(Default)]
struct Undone<'a> {
    /// How many navigation meshes.
    count: usize,
    /// Where they lie.
    places: Vec<&'a str>,
    /// How many doors that mods add they no longer connect.
    doors: usize,
    /// Where those doors are.
    door_places: Vec<&'a str>,
}

impl Analysis for NavmeshConflicts {
    fn id(&self) -> &'static str {
        "navmesh-conflicts"
    }

    fn run(&self, context: &Context<'_>) -> Vec<Finding> {
        undone(context.facts)
            .into_iter()
            .map(|((winner, loser), undone)| finding(context, winner, loser, undone))
            .collect()
    }
}

/// One mesh where the version the game uses undoes earlier ones.
struct Contested<'a> {
    /// The mesh.
    id: &'a RecordId,
    /// Where it lies, for people.
    place: Option<&'a str>,
    /// The plugin whose version the game uses.
    winner: &'a str,
    /// The plugins whose versions it undoes, in load order.
    losers: Vec<&'a str>,
    /// How many doors mods add that the losers connect and nothing the
    /// game uses does.
    doors: usize,
}

/// What each later plugin undoes of each earlier one, by (winner, loser).
fn undone(facts: &Facts) -> HashMap<(&str, &str), Undone<'_>> {
    contested(facts).0
}

/// The meshes behind the findings `navmeshes.door-cut-off` and
/// `navmeshes.changes-undone`, one by one, for the page of paths (ADR
/// 0093), each with the finding about its winner and its first loser:
/// those that cut doors off first, then by place.
pub fn conflicts(context: &Context<'_>) -> Vec<PathConflict> {
    let (pairs, meshes) = contested(context.facts);
    let mut conflicts: Vec<PathConflict> = meshes
        .into_iter()
        .filter_map(|mesh| {
            let place = mesh.place?;
            let location = PathLocation::parse(place)?;
            let first = *mesh.losers.first()?;
            let kind = if pairs
                .get(&(mesh.winner, first))
                .is_some_and(|undone| undone.doors > 0)
            {
                &kinds::NAVMESHES_DOOR_CUT_OFF
            } else {
                &kinds::NAVMESHES_CHANGES_UNDONE
            };
            Some(PathConflict {
                navmesh: mesh.id.to_string(),
                place: place.to_owned(),
                location,
                winner: mesh.winner.to_owned(),
                losers: mesh
                    .losers
                    .iter()
                    .map(|loser| (*loser).to_owned())
                    .collect(),
                doors_cut_off: u32::try_from(mesh.doors).unwrap_or(u32::MAX),
                finding: pair_finding(context, kind, mesh.winner, first)
                    .id
                    .to_string(),
            })
        })
        .collect();
    conflicts.sort_by(|a, b| {
        b.doors_cut_off
            .cmp(&a.doors_cut_off)
            .then_with(|| a.place.cmp(&b.place))
            .then_with(|| a.navmesh.cmp(&b.navmesh))
    });
    conflicts
}

/// What each later plugin undoes of each earlier one, by (winner, loser),
/// and the meshes it happens in.
fn contested(facts: &Facts) -> (HashMap<(&str, &str), Undone<'_>>, Vec<Contested<'_>>) {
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
    let masters: HashMap<String, Vec<String>> = facts
        .plugins
        .iter()
        .map(|plugin| {
            let masters = plugin.masters.iter().map(|master| master.to_lowercase());
            (plugin.name.to_lowercase(), masters.collect())
        })
        .collect();
    let mut ancestors: HashMap<String, HashSet<String>> = HashMap::new();

    let mut undone: HashMap<(&str, &str), Undone<'_>> = HashMap::new();
    let mut meshes = Vec::new();
    for (id, plugins) in &changed_by {
        let Some(((winner, used), earlier)) = plugins.split_last() else {
            continue;
        };
        let mut mesh = Contested {
            id,
            place: used.place.as_deref(),
            winner,
            losers: Vec::new(),
            doors: 0,
        };
        let built_on = ancestors
            .entry(winner.to_lowercase())
            .or_insert_with_key(|winner| all_masters(winner, &masters));
        for (loser, change) in earlier {
            if built_on.contains(&loser.to_lowercase()) {
                continue;
            }
            let entry = undone.entry((*winner, *loser)).or_default();
            entry.count += 1;
            entry.places.extend(change.place.as_deref());
            let cut_off = doors.cut_off(change, used);
            if cut_off > 0 {
                entry.doors += cut_off;
                entry.door_places.extend(change.place.as_deref());
            }
            mesh.losers.push(loser);
            mesh.doors += cut_off;
        }
        if !mesh.losers.is_empty() {
            meshes.push(mesh);
        }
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

/// The finding about what `winner` undoes of `loser`.
fn finding(context: &Context<'_>, winner: &str, loser: &str, undone: Undone<'_>) -> Finding {
    let (kind, count, places) = if undone.doors > 0 {
        (
            &kinds::NAVMESHES_DOOR_CUT_OFF,
            undone.doors,
            undone.door_places,
        )
    } else {
        (
            &kinds::NAVMESHES_CHANGES_UNDONE,
            undone.count,
            undone.places,
        )
    };
    pair_finding(context, kind, winner, loser)
        .with_arg("winner", winner)
        .with_arg("loser", loser)
        .with_arg("count", i64::try_from(count).unwrap_or(i64::MAX))
        .with_arg("places", examples(places, EXAMPLE_LIMIT))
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
    use mallet_core::facts::navmeshes::{NavmeshChanges, NavmeshFacts};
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
            plugin: plugin.to_owned(),
            navmeshes: vec![NavmeshChange {
                id: id("skyrim.esm", 0x10),
                place: Some("Riverwood".to_owned()),
                doors: Some(doors),
            }],
            connected: Vec::new(),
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
