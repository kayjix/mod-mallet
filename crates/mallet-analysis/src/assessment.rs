//! The trouble report of mods: what each mod does to the rest
//! of a setup, as numbers, a grade and the key of one reason; and the
//! pairs of mods that meet at many places.
//!
//! The report is computed from what the scan found anyway: the collision
//! spots of the map, the navigation meshes mods undo for each other, the
//! duels over files, and the records mods override. It reads nothing new.
//! Only mods the mod manager knows are graded; the game's own plugins and
//! files nobody claims are never "troublemakers".

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mallet_core::duel::{ModDuel, Topic};
use mallet_core::paths_between::{PathConflict, PathState};
use mallet_core::{
    Hotspot, ModRef, ModTrouble, PairTrouble, SpotLocation, TroubleGrade, TroublePartner,
    TroubleReason, TroubleReport, WorldMap,
};

use crate::Context;
use crate::recommendations::{Owner, PluginMods};

/// A cell of the world is this many cells wide in a region.
const REGION_CELLS: i32 = 8;

/// How many hotspots a mod's report keeps.
const MOD_HOTSPOTS: usize = 24;

/// How many hotspots a pair's report keeps.
const PAIR_HOTSPOTS: usize = 8;

/// How many partners a mod's report names.
const PARTNERS: usize = 5;

/// Two mods are a pair to ask about from this many shared spots on.
const MIN_PAIR_SPOTS: u32 = 5;

/// From this many spots a mod's trouble counts as severe...
const SEVERE_SPOTS: u32 = 100;
/// ... or from this many meshes of paths it undoes.
const SEVERE_PATHS: u32 = 5;
/// From this many spots it counts as notable...
const NOTABLE_SPOTS: u32 = 25;
/// ... or from this many files it loses.
const NOTABLE_FILES: u32 = 50;
/// A share of objects in a collision (in thousandths) that is a reason of
/// its own, from this many spots on, and only where the mod places at
/// least [`MIN_PLACED`] objects.
const SHARE_PERMILLE: u32 = 250;
const SHARE_SPOTS: u32 = 10;
const MIN_PLACED: u32 = 10;
/// A mod collides widely from this many regions or closed spaces on...
const SPREAD_AREAS: u32 = 8;
/// ... or with this many other mods.
const MANY_MODS: u32 = 5;

/// What is gathered about one mod.
#[derive(Default)]
struct Acc {
    plugins: BTreeSet<String>,
    spots: u32,
    others: BTreeSet<Owner>,
    partners: BTreeMap<ModRef, u32>,
    cells: BTreeSet<String>,
    regions: BTreeSet<String>,
    interiors: BTreeSet<String>,
    objects: HashSet<(String, u32)>,
    hot: BTreeMap<String, Hot>,
    broken_paths: u32,
    overridden_records: u32,
    lost_files: u32,
}

/// One place on a heat map, while it is gathered.
struct Hot {
    location: SpotLocation,
    spots: u32,
    position: Option<[i32; 3]>,
}

/// What is gathered about one pair of mods.
#[derive(Default)]
struct PairAcc {
    plugins: [BTreeSet<String>; 2],
    spots: u32,
    cells: BTreeSet<String>,
    regions: BTreeSet<String>,
    passages: u32,
    hot: BTreeMap<String, Hot>,
}

/// The key of a cell, and of its region where it is outside.
fn cell_keys(location: &SpotLocation) -> (String, Option<String>) {
    match location {
        SpotLocation::Exterior { world, x, y } => (
            format!("e:{world}:{x}:{y}"),
            Some(format!(
                "{world}:{}:{}",
                x.div_euclid(REGION_CELLS),
                y.div_euclid(REGION_CELLS)
            )),
        ),
        SpotLocation::Interior { cell } => (format!("i:{cell}"), None),
    }
}

fn heat(
    hot: &mut BTreeMap<String, Hot>,
    key: &str,
    location: &SpotLocation,
    position: Option<[i32; 3]>,
) {
    let entry = hot.entry(key.to_owned()).or_insert_with(|| Hot {
        location: location.clone(),
        spots: 0,
        position,
    });
    entry.spots += 1;
    if entry.position.is_none() {
        entry.position = position;
    }
}

fn hotspots(hot: BTreeMap<String, Hot>, keep: usize) -> Vec<Hotspot> {
    let mut list: Vec<(String, Hot)> = hot.into_iter().collect();
    list.sort_by(|a, b| b.1.spots.cmp(&a.1.spots).then_with(|| a.0.cmp(&b.0)));
    list.into_iter()
        .take(keep)
        .map(|(_, hot)| Hotspot {
            location: hot.location,
            spots: hot.spots,
            position: hot.position,
        })
        .collect()
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The mods in sorted order for a pair's identity: by lower-case name, then
/// identity, which do not depend on the load order.
fn order(a: &ModRef, b: &ModRef) -> bool {
    (a.name.to_lowercase(), &a.id) <= (b.name.to_lowercase(), &b.id)
}

/// The trouble report of the setup `context` describes, from the collision
/// spots and passages of `map`, the meshes of paths in `path_conflicts` and
/// the file duels in `duels`.
pub fn assess(
    context: &Context<'_>,
    map: &WorldMap,
    path_conflicts: &[PathConflict],
    duels: &[ModDuel],
) -> TroubleReport {
    let mods = PluginMods::new(context);
    let mut by_mod: BTreeMap<ModRef, Acc> = BTreeMap::new();
    let mut pairs: BTreeMap<(ModRef, ModRef), PairAcc> = BTreeMap::new();

    collide(&mods, map, &mut by_mod, &mut pairs);

    // Passages: where two mods build the same thing twice.
    for passage in &map.passages {
        let [first, second] = &passage.plugins;
        if let (Owner::Mod(a), Owner::Mod(b)) = (mods.owner(first), mods.owner(second))
            && a != b
        {
            let key = if order(&a, &b) { (a, b) } else { (b, a) };
            pairs.entry(key).or_default().passages += 1;
        }
    }

    // Meshes of paths: the mod whose version wins is the cause.
    for conflict in path_conflicts {
        if matches!(conflict.state, PathState::Broken { .. })
            && let Owner::Mod(cause) = mods.owner(&conflict.winner)
        {
            by_mod.entry(cause).or_default().broken_paths += 1;
        }
    }

    // Files lost in duels.
    let known: HashMap<(String, String), ModRef> = context
        .facts
        .plugins
        .iter()
        .filter_map(|plugin| context.mods.provider_of(&plugin.path))
        .map(|mod_ref| ((mod_ref.source.clone(), mod_ref.id.clone()), mod_ref))
        .collect();
    for duel in duels {
        for topic in &duel.topics {
            if !matches!(
                topic.topic,
                Topic::Textures | Topic::Meshes | Topic::Files | Topic::Faces
            ) {
                continue;
            }
            let Some(winning) = topic.winning else {
                continue;
            };
            let loser = duel.sides.get(usize::from(1 - winning.min(1)));
            if let Some(mod_ref) = loser.and_then(|side| side.mod_ref.clone()) {
                // A side built from a bare party carries the mod's id as its
                // name; the mod is the one the plugins know by its real name.
                let mod_ref = known
                    .get(&(mod_ref.source.clone(), mod_ref.id.clone()))
                    .cloned()
                    .unwrap_or(mod_ref);
                by_mod.entry(mod_ref).or_default().lost_files += topic.count;
            }
        }
    }

    // Records others override.
    for (mod_ref, lost) in overridden_records(context, &mods) {
        by_mod.entry(mod_ref).or_default().overridden_records += lost;
    }

    // What mods place.
    let mut placed: HashMap<ModRef, u32> = HashMap::new();
    for object in &context.facts.objects.placed {
        if let Owner::Mod(owner) = mods.owner(object.owner()) {
            *placed.entry(owner).or_default() += 1;
        }
    }

    let mut report_mods: Vec<ModTrouble> = by_mod
        .into_iter()
        .filter(|(_, acc)| {
            acc.spots > 0
                || acc.broken_paths > 0
                || acc.lost_files > 0
                || acc.overridden_records > 0
        })
        .map(|(mod_ref, acc)| {
            let placed = placed.get(&mod_ref).copied().unwrap_or_default();
            trouble_of(mod_ref, acc, placed)
        })
        .collect();
    report_mods.sort_by(|a, b| {
        b.grade
            .cmp(&a.grade)
            .then(b.score.cmp(&a.score))
            .then_with(|| {
                a.mod_ref
                    .name
                    .to_lowercase()
                    .cmp(&b.mod_ref.name.to_lowercase())
            })
    });

    let report_pairs = pair_report(pairs);

    TroubleReport {
        mods: report_mods,
        pairs: report_pairs,
    }
}

/// The pairs that meet at many places, the most spots first.
fn pair_report(pairs: BTreeMap<(ModRef, ModRef), PairAcc>) -> Vec<PairTrouble> {
    let mut report: Vec<PairTrouble> = pairs
        .into_iter()
        .filter(|(_, pair)| pair.spots >= MIN_PAIR_SPOTS || pair.passages > 0)
        .map(|((first, second), pair)| {
            let [first_plugins, second_plugins] = pair.plugins;
            PairTrouble {
                mods: [first, second],
                plugins: [
                    first_plugins.into_iter().collect(),
                    second_plugins.into_iter().collect(),
                ],
                spots: pair.spots,
                cells: count(pair.cells.len()),
                regions: count(pair.regions.len()),
                passages: pair.passages,
                hotspots: hotspots(pair.hot, PAIR_HOTSPOTS),
            }
        })
        .collect();
    report.sort_by(|a, b| {
        b.spots
            .cmp(&a.spots)
            .then_with(|| {
                a.mods[0]
                    .name
                    .to_lowercase()
                    .cmp(&b.mods[0].name.to_lowercase())
            })
            .then_with(|| {
                a.mods[1]
                    .name
                    .to_lowercase()
                    .cmp(&b.mods[1].name.to_lowercase())
            })
    });
    report
}

/// Gathers what the collision spots of `map` say about each mod and each
/// pair of mods.
fn collide(
    mods: &PluginMods,
    map: &WorldMap,
    by_mod: &mut BTreeMap<ModRef, Acc>,
    pairs: &mut BTreeMap<(ModRef, ModRef), PairAcc>,
) {
    for spot in &map.spots {
        let (cell, region) = cell_keys(&spot.location);
        let mut owners: Vec<(Owner, &str, &mallet_core::SpotPart)> = Vec::new();
        for part in &spot.parts {
            owners.push((mods.owner(&part.plugin), part.plugin.as_str(), part));
        }
        let distinct: BTreeSet<&Owner> = owners.iter().map(|(owner, _, _)| owner).collect();
        if distinct.len() < 2 {
            continue;
        }
        let mut seen: BTreeSet<ModRef> = BTreeSet::new();
        for (owner, plugin, part) in &owners {
            let Owner::Mod(own) = owner else {
                continue;
            };
            let acc = by_mod.entry(own.clone()).or_default();
            acc.plugins.insert((*plugin).to_owned());
            acc.objects
                .insert((part.object.plugin.to_lowercase(), part.object.local_id));
            if !seen.insert(own.clone()) {
                continue;
            }
            acc.spots += 1;
            acc.cells.insert(cell.clone());
            match (&region, &spot.location) {
                (Some(region), _) => {
                    acc.regions.insert(region.clone());
                }
                (None, SpotLocation::Interior { cell }) => {
                    acc.interiors.insert(cell.clone());
                }
                _ => {}
            }
            heat(&mut acc.hot, &cell, &spot.location, spot.position);
            for other in &distinct {
                if *other == owner {
                    continue;
                }
                acc.others.insert((*other).clone());
                if let Owner::Mod(other_mod) = other {
                    *acc.partners.entry(other_mod.clone()).or_default() += 1;
                }
            }
        }
        // The pairs of mods in this spot.
        let in_spot: Vec<&ModRef> = seen.iter().collect();
        for (index, first) in in_spot.iter().enumerate() {
            for second in in_spot.iter().skip(index + 1) {
                let (low, high) = if order(first, second) {
                    (*first, *second)
                } else {
                    (*second, *first)
                };
                let pair = pairs.entry((low.clone(), high.clone())).or_default();
                pair.spots += 1;
                pair.cells.insert(cell.clone());
                if let Some(region) = &region {
                    pair.regions.insert(region.clone());
                }
                heat(&mut pair.hot, &cell, &spot.location, spot.position);
                for (owner, plugin, _) in &owners {
                    if let Owner::Mod(own) = owner {
                        if own == low {
                            pair.plugins[0].insert((*plugin).to_owned());
                        } else if own == high {
                            pair.plugins[1].insert((*plugin).to_owned());
                        }
                    }
                }
            }
        }
    }
}

/// The records of each mod that other mods override without building on
/// them: placed objects and characters, as the suggestion of mods mostly
/// overridden counts them.
fn overridden_records(context: &Context<'_>, mods: &PluginMods) -> BTreeMap<ModRef, u32> {
    let mut lost: BTreeMap<ModRef, u32> = BTreeMap::new();
    for object in &context.facts.objects.placed {
        if object.moved.is_some() {
            continue;
        }
        let placer = object.id.plugin.to_lowercase();
        let winner = object.plugin.to_lowercase();
        let Some(owner) = mods.of(&placer) else {
            continue;
        };
        let same_mod = mods.of(&winner).as_ref() == Some(&owner);
        if winner != placer && !same_mod && !mods.builds_on(&winner, &placer) {
            *lost.entry(owner).or_default() += 1;
        }
    }
    let mut later: HashMap<&mallet_core::facts::RecordId, usize> = HashMap::new();
    for (index, plugin) in context.facts.plugins.iter().enumerate() {
        for npc in &plugin.npcs {
            later.insert(&npc.id, index);
        }
    }
    for (index, plugin) in context.facts.plugins.iter().enumerate() {
        let name = plugin.name.to_lowercase();
        let Some(owner) = mods.of(&name) else {
            continue;
        };
        for npc in &plugin.npcs {
            let Some(winner) = later
                .get(&npc.id)
                .filter(|&&winner| winner != index)
                .and_then(|&winner| context.facts.plugins.get(winner))
                .map(|winner| winner.name.to_lowercase())
            else {
                continue;
            };
            let same_mod = mods.of(&winner).as_ref() == Some(&owner);
            if !same_mod && !mods.builds_on(&winner, &name) {
                *lost.entry(owner.clone()).or_default() += 1;
            }
        }
    }
    lost
}

/// One mod's report, with its grade and reason.
fn trouble_of(mod_ref: ModRef, acc: Acc, placed: u32) -> ModTrouble {
    let spots = acc.spots;
    let in_conflict = count(acc.objects.len());
    let permille = if placed == 0 {
        0
    } else {
        u32::try_from(u64::from(in_conflict.min(placed)) * 1000 / u64::from(placed)).unwrap_or(1000)
    };
    let regions = count(acc.regions.len());
    let interiors = count(acc.interiors.len());
    let areas = regions + interiors;
    let other_mods = count(acc.others.len());
    let broken = acc.broken_paths;
    let lost = acc.lost_files;
    let share = placed >= MIN_PLACED && permille >= SHARE_PERMILLE && spots >= SHARE_SPOTS;

    let grade = if spots >= SEVERE_SPOTS
        || broken >= SEVERE_PATHS
        || (share && permille >= 500 && spots >= 2 * SHARE_SPOTS)
    {
        TroubleGrade::Severe
    } else if spots >= NOTABLE_SPOTS
        || broken >= 1
        || share
        || lost >= NOTABLE_FILES
        || areas >= SPREAD_AREAS
    {
        TroubleGrade::Notable
    } else if spots > 0 || lost > 0 {
        TroubleGrade::Minor
    } else {
        TroubleGrade::Fine
    };
    let reason = if grade == TroubleGrade::Fine {
        TroubleReason::None
    } else if broken >= SEVERE_PATHS || (broken >= 1 && grade >= TroubleGrade::Notable) {
        TroubleReason::BreaksPaths
    } else if share {
        TroubleReason::MostlyInConflict
    } else if areas >= SPREAD_AREAS {
        TroubleReason::SpreadWide
    } else if other_mods >= MANY_MODS {
        TroubleReason::ManyMods
    } else if lost >= NOTABLE_FILES {
        TroubleReason::LosesFiles
    } else if spots >= NOTABLE_SPOTS {
        TroubleReason::ManyPlaces
    } else if spots > 0 {
        TroubleReason::FewPlaces
    } else {
        TroubleReason::LosesFiles
    };
    let score = spots
        .saturating_add(broken.saturating_mul(20))
        .saturating_add(lost / 5)
        .saturating_add(permille / 10)
        .saturating_add(areas);

    let mut partners: Vec<TroublePartner> = acc
        .partners
        .into_iter()
        .map(|(mod_ref, spots)| TroublePartner { mod_ref, spots })
        .collect();
    partners.sort_by(|a, b| {
        b.spots
            .cmp(&a.spots)
            .then_with(|| a.mod_ref.name.cmp(&b.mod_ref.name))
    });
    partners.truncate(PARTNERS);

    ModTrouble {
        mod_ref,
        plugins: acc.plugins.into_iter().collect(),
        grade,
        reason,
        score,
        spots,
        other_mods,
        cells: count(acc.cells.len()),
        regions,
        interiors,
        broken_paths: broken,
        overridden_records: acc.overridden_records,
        lost_files: lost,
        placed,
        in_conflict,
        conflict_permille: permille,
        partners,
        hotspots: hotspots(acc.hot, MOD_HOTSPOTS),
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::duel::{DuelSide, DuelTopic};
    use mallet_core::facts::objects::{Place, PlacedObject};
    use mallet_core::facts::{NpcFacts, PluginFacts, RecordId};
    use mallet_core::paths_between::PathLocation;
    use mallet_core::{
        Facts, FindingId, GamePath, MapPassage, MapSpot, ObjectRef, PassageSeverity, SpotKind,
        SpotPart, Subject, kinds,
    };

    use super::*;
    use crate::assets::testing::{Mods, mod_ref};

    fn plugin(name: &str, masters: &[&str]) -> PluginFacts {
        PluginFacts {
            name: name.to_owned(),
            path: GamePath::new("data").join(name),
            masters: masters.iter().map(|master| (*master).to_owned()).collect(),
            npcs: Vec::new(),
        }
    }

    fn mods() -> Mods {
        Mods(vec![
            ("data/alpha.esp", "Alpha"),
            ("data/beta.esp", "Beta"),
            ("data/gamma.esp", "Gamma"),
            ("data/patch.esp", "Patch"),
        ])
    }

    fn part(plugin: &str, local_id: u32) -> SpotPart {
        SpotPart {
            object: ObjectRef {
                plugin: plugin.to_owned(),
                local_id,
            },
            plugin: plugin.to_owned(),
            name: "House".to_owned(),
            hideable: true,
            suggested: false,
        }
    }

    fn outside(x: i32, y: i32) -> SpotLocation {
        SpotLocation::Exterior {
            world: "Tamriel".to_owned(),
            x,
            y,
        }
    }

    fn spot(location: SpotLocation, first: (&str, u32), second: (&str, u32)) -> MapSpot {
        MapSpot {
            finding: FindingId::derive(
                kinds::OBJECTS_OVERLAPPING.id,
                &Subject::Mod {
                    source: "test".to_owned(),
                    id: format!("{}{}", first.1, second.1),
                },
            ),
            location,
            objects: String::new(),
            parts: vec![part(first.0, first.1), part(second.0, second.1)],
            console: String::new(),
            position: Some([100, 200, 0]),
            kind: SpotKind::Overlap,
            depth: None,
            doors: None,
        }
    }

    fn facts() -> Facts {
        Facts {
            plugins: vec![
                plugin("Skyrim.esm", &[]),
                plugin("Alpha.esp", &["Skyrim.esm"]),
                plugin("Beta.esp", &["Skyrim.esm"]),
                plugin("Gamma.esp", &["Skyrim.esm"]),
                plugin("Patch.esp", &["Alpha.esp"]),
            ],
            ..Facts::default()
        }
    }

    fn map_of(spots: Vec<MapSpot>) -> WorldMap {
        WorldMap {
            spots,
            ..WorldMap::default()
        }
    }

    fn assess_with(facts: &Facts, map: &WorldMap) -> TroubleReport {
        assess(&Context::new(facts, &mods()), map, &[], &[])
    }

    fn by_name<'a>(report: &'a TroubleReport, name: &str) -> &'a ModTrouble {
        report
            .mods
            .iter()
            .find(|trouble| trouble.mod_ref.name == name)
            .unwrap_or_else(|| panic!("no report for {name}"))
    }

    #[test]
    fn a_setup_without_collisions_has_nothing_to_report() {
        assert!(assess_with(&facts(), &WorldMap::default()).is_empty());
    }

    #[test]
    fn a_few_collisions_are_a_minor_trouble_for_both_mods() {
        let map = map_of(vec![
            spot(outside(1, 1), ("Alpha.esp", 1), ("Beta.esp", 1)),
            spot(outside(1, 1), ("Alpha.esp", 2), ("Beta.esp", 2)),
            spot(outside(9, 1), ("Alpha.esp", 3), ("Beta.esp", 3)),
        ]);
        let report = assess_with(&facts(), &map);
        let alpha = by_name(&report, "Alpha");
        assert_eq!(alpha.grade, TroubleGrade::Minor);
        assert_eq!(alpha.reason, TroubleReason::FewPlaces);
        assert_eq!(alpha.spots, 3);
        assert_eq!(alpha.other_mods, 1);
        assert_eq!(alpha.cells, 2);
        // The cells 1 and 9 lie in different blocks of 8 cells.
        assert_eq!(alpha.regions, 2);
        assert_eq!(alpha.in_conflict, 3);
        assert_eq!(alpha.hotspots.first().map(|hot| hot.spots), Some(2));
        assert_eq!(
            alpha.partners.first().map(|p| p.mod_ref.name.as_str()),
            Some("Beta")
        );
        assert_eq!(by_name(&report, "Beta").spots, 3);
    }

    #[test]
    fn the_games_own_plugin_is_never_graded() {
        let map = map_of(vec![spot(
            outside(1, 1),
            ("Alpha.esp", 1),
            ("Skyrim.esm", 1),
        )]);
        let report = assess_with(&facts(), &map);
        assert_eq!(report.mods.len(), 1);
        assert_eq!(by_name(&report, "Alpha").other_mods, 1);
    }

    #[test]
    fn two_plugins_of_one_mod_do_not_collide_with_each_other() {
        let map = map_of(vec![spot(
            outside(1, 1),
            ("Alpha.esp", 1),
            ("Patch.esp", 1),
        )]);
        let report = assess_with(&facts(), &map);
        // Patch is another mod in this list, so this is a pair of two mods.
        assert_eq!(report.mods.len(), 2);
        let same = map_of(vec![spot(
            outside(1, 1),
            ("Alpha.esp", 1),
            ("Alpha.esp", 2),
        )]);
        assert!(assess_with(&facts(), &same).is_empty());
    }

    #[test]
    fn many_collisions_are_severe_and_a_pair_is_named() {
        let spots: Vec<MapSpot> = (0..120_u32)
            .map(|index| {
                spot(
                    outside(i32::try_from(index % 10).unwrap() * 8, 3),
                    ("Alpha.esp", index),
                    ("Beta.esp", index),
                )
            })
            .collect();
        let report = assess_with(&facts(), &map_of(spots));
        let alpha = by_name(&report, "Alpha");
        assert_eq!(alpha.grade, TroubleGrade::Severe);
        assert_eq!(alpha.reason, TroubleReason::SpreadWide);
        assert!(alpha.hotspots.len() <= MOD_HOTSPOTS);
        let [pair] = report.pairs.as_slice() else {
            panic!("one pair expected");
        };
        assert_eq!(pair.mods[0].name, "Alpha");
        assert_eq!(pair.mods[1].name, "Beta");
        assert_eq!(pair.spots, 120);
        assert_eq!(pair.plugins[0], vec!["Alpha.esp".to_owned()]);
        assert!(pair.hotspots.len() <= PAIR_HOTSPOTS);
    }

    #[test]
    fn many_collisions_in_one_place_are_many_places_not_spread() {
        let spots: Vec<MapSpot> = (0..30)
            .map(|index| spot(outside(1, 1), ("Alpha.esp", index), ("Beta.esp", index)))
            .collect();
        let report = assess_with(&facts(), &map_of(spots));
        let alpha = by_name(&report, "Alpha");
        assert_eq!(alpha.grade, TroubleGrade::Notable);
        assert_eq!(alpha.reason, TroubleReason::ManyPlaces);
        assert_eq!(alpha.regions, 1);
    }

    #[test]
    fn few_shared_spots_make_no_pair() {
        let map = map_of(vec![spot(outside(1, 1), ("Alpha.esp", 1), ("Beta.esp", 1))]);
        assert_eq!(assess_with(&facts(), &map).pairs, Vec::new());
    }

    #[test]
    fn a_passage_makes_a_pair_of_two_mods() {
        let mut map = map_of(Vec::new());
        map.passages.push(MapPassage {
            plugins: ["Alpha.esp".to_owned(), "Beta.esp".to_owned()],
            location: outside(1, 1),
            console: String::new(),
            centre: [0; 3],
            min: [0; 3],
            max: [0; 3],
            parts: [Vec::new(), Vec::new()],
            spots: 1,
            duplicates: 0,
            inside: [0, 0],
            volumes: [0, 0],
            severity: PassageSeverity::Doubled,
            game: Vec::new(),
        });
        let report = assess_with(&facts(), &map);
        assert_eq!(report.pairs.first().map(|pair| pair.passages), Some(1));
    }

    #[test]
    fn a_large_share_of_a_mods_objects_in_conflict_is_the_reason() {
        let mut facts = facts();
        for local_id in 0..12 {
            facts.objects.placed.push(PlacedObject {
                id: RecordId {
                    plugin: "alpha.esp".to_owned(),
                    local_id,
                },
                plugin: "alpha.esp".to_owned(),
                base: RecordId {
                    plugin: "skyrim.esm".to_owned(),
                    local_id: 1,
                },
                place: Place::Exterior {
                    worldspace: RecordId {
                        plugin: "skyrim.esm".to_owned(),
                        local_id: 0x3C,
                    },
                },
                position: [0, 0, 0],
                rotation: [0, 0, 0],
                scale: 1000,
                persistent: false,
                large: false,
                moved: None,
            });
        }
        let spots: Vec<MapSpot> = (0..10)
            .map(|index| spot(outside(1, 1), ("Alpha.esp", index), ("Gamma.esp", index)))
            .collect();
        let report = assess_with(&facts, &map_of(spots));
        let alpha = by_name(&report, "Alpha");
        assert_eq!(alpha.placed, 12);
        assert_eq!(alpha.in_conflict, 10);
        assert_eq!(alpha.conflict_permille, 833);
        assert_eq!(alpha.reason, TroubleReason::MostlyInConflict);
        assert_eq!(alpha.grade, TroubleGrade::Notable);
    }

    #[test]
    fn a_mesh_of_paths_a_mod_undoes_is_its_trouble() {
        let conflict = PathConflict {
            navmesh: "skyrim.esm:0F33C4".to_owned(),
            place: "Whiterun".to_owned(),
            location: PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 1,
                y: 1,
            },
            winner: "Beta.esp".to_owned(),
            losers: vec!["Alpha.esp".to_owned()],
            doors_cut_off: 0,
            finding: String::new(),
            findings: Vec::new(),
            state: PathState::Broken {
                loser: "Alpha.esp".to_owned(),
                lost: Vec::new(),
            },
            repairable: false,
        };
        let facts = facts();
        let report = assess(
            &Context::new(&facts, &mods()),
            &WorldMap::default(),
            &[conflict],
            &[],
        );
        let beta = by_name(&report, "Beta");
        assert_eq!(beta.broken_paths, 1);
        assert_eq!(beta.grade, TroubleGrade::Notable);
        assert_eq!(beta.reason, TroubleReason::BreaksPaths);
        assert!(
            report
                .mods
                .iter()
                .all(|trouble| trouble.mod_ref.name != "Alpha")
        );
    }

    #[test]
    fn a_side_named_after_its_id_is_the_mod_the_plugins_know() {
        let loser = ModRef {
            name: "beta-id".to_owned(),
            ..mod_ref("Beta")
        };
        let duel = ModDuel {
            id: "duel:a|b".to_owned(),
            sides: [
                DuelSide {
                    mod_ref: Some(mod_ref("Alpha")),
                    name: "Alpha".to_owned(),
                    plugins: Vec::new(),
                },
                DuelSide {
                    mod_ref: Some(loser),
                    name: "beta-id".to_owned(),
                    plugins: Vec::new(),
                },
            ],
            topics: vec![DuelTopic {
                topic: Topic::Textures,
                count: 60,
                winning: Some(0),
            }],
            findings: Vec::new(),
            files: Vec::new(),
            suggestion: None,
            resolutions: Vec::new(),
        };
        let facts = facts();
        let report = assess(
            &Context::new(&facts, &mods()),
            &WorldMap::default(),
            &[],
            &[duel],
        );
        assert_eq!(report.mods.len(), 1);
        assert_eq!(by_name(&report, "Beta").lost_files, 60);
    }

    #[test]
    fn files_lost_in_a_duel_are_counted_for_the_side_that_loses() {
        let side = |name: &str| DuelSide {
            mod_ref: Some(mod_ref(name)),
            name: name.to_owned(),
            plugins: Vec::new(),
        };
        let duel = ModDuel {
            id: "duel:a|b".to_owned(),
            sides: [side("Alpha"), side("Beta")],
            topics: vec![
                DuelTopic {
                    topic: Topic::Textures,
                    count: 60,
                    winning: Some(0),
                },
                DuelTopic {
                    topic: Topic::Objects,
                    count: 99,
                    winning: Some(0),
                },
            ],
            findings: Vec::new(),
            files: Vec::new(),
            suggestion: None,
            resolutions: Vec::new(),
        };
        let facts = facts();
        let report = assess(
            &Context::new(&facts, &mods()),
            &WorldMap::default(),
            &[],
            &[duel],
        );
        let beta = by_name(&report, "Beta");
        assert_eq!(beta.lost_files, 60);
        assert_eq!(beta.grade, TroubleGrade::Notable);
        assert_eq!(beta.reason, TroubleReason::LosesFiles);
        assert!(
            report
                .mods
                .iter()
                .all(|trouble| trouble.mod_ref.name != "Alpha")
        );
    }

    #[test]
    fn records_another_mod_overrides_without_building_on_them_are_counted() {
        let mut facts = facts();
        let object = |placer: &str, winner: &str, local_id: u32| PlacedObject {
            id: RecordId {
                plugin: placer.to_owned(),
                local_id,
            },
            plugin: winner.to_owned(),
            base: RecordId {
                plugin: "skyrim.esm".to_owned(),
                local_id: 1,
            },
            place: Place::Exterior {
                worldspace: RecordId {
                    plugin: "skyrim.esm".to_owned(),
                    local_id: 0x3C,
                },
            },
            position: [0, 0, 0],
            rotation: [0, 0, 0],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        };
        // Beta replaces one of Alpha's objects; Patch builds on Alpha.
        facts.objects.placed = vec![
            object("alpha.esp", "beta.esp", 1),
            object("alpha.esp", "patch.esp", 2),
            object("alpha.esp", "alpha.esp", 3),
        ];
        if let Some(npc_plugin) = facts.plugins.get_mut(1) {
            npc_plugin.npcs.push(NpcFacts {
                id: RecordId {
                    plugin: "alpha.esp".to_owned(),
                    local_id: 7,
                },
                editor_id: None,
                inherits_appearance: false,
                appearance: Vec::new(),
            });
        }
        if let Some(npc_plugin) = facts.plugins.get_mut(3) {
            npc_plugin.npcs.push(NpcFacts {
                id: RecordId {
                    plugin: "alpha.esp".to_owned(),
                    local_id: 7,
                },
                editor_id: None,
                inherits_appearance: false,
                appearance: Vec::new(),
            });
        }
        let report = assess_with(&facts, &WorldMap::default());
        assert_eq!(by_name(&report, "Alpha").overridden_records, 2);
    }

    #[test]
    fn the_worst_mod_comes_first_and_the_order_does_not_depend_on_input_order() {
        let heavy: Vec<MapSpot> = (0..30)
            .map(|index| spot(outside(1, 1), ("Beta.esp", index), ("Gamma.esp", index)))
            .collect();
        let light = vec![spot(outside(2, 2), ("Alpha.esp", 100), ("Gamma.esp", 100))];
        let mut all = heavy.clone();
        all.extend(light.clone());
        let mut reversed = all.clone();
        reversed.reverse();
        let first = assess_with(&facts(), &map_of(all));
        let second = assess_with(&facts(), &map_of(reversed));
        assert_eq!(first, second);
        let names: Vec<&str> = first
            .mods
            .iter()
            .map(|trouble| trouble.mod_ref.name.as_str())
            .collect();
        assert_eq!(names.first().copied(), Some("Gamma"));
        assert_eq!(names.last().copied(), Some("Alpha"));
    }
}
