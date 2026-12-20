//! Gathers the findings about two mods into duels, and suggests a side.
//!
//! Three rules decide the suggestion, in this order (built on, technical
//! files, specialist):
//!
//! 1. **Built on.** If a plugin of one side names a plugin of the other as
//!    its master, it was made to change that mod: it wins.
//! 2. **Technical files.** If the duel is about nothing but files that a
//!    name-based rule covers (see `technical`), and every rule gives the
//!    same side, that side wins.
//! 3. **Specialist.** For the topic the pair disagrees about most, compare
//!    how much of each side's disagreements, with any mod, are about that
//!    topic. A mod whose disagreements are mostly faces is a face mod; a
//!    mod whose disagreements spread over everything touches faces in
//!    passing. The specialist wins its topic, if the difference is clear.
//!
//! Otherwise there is no suggestion: it is a matter of taste, which the
//! pictures help with.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::duel::{
    DuelFile, DuelResolution, DuelSide, DuelSuggestion, DuelTopic, ModDuel, SuggestionReason, Topic,
};
use mallet_core::facts::PluginFacts;
use mallet_core::{Action, Facts, Finding, GamePath, ModRef, Party, Subject, kinds};

use crate::meshes::{Bypassed, bypassed};
use crate::technical;
use crate::{Context, ScriptOwners};

/// How much larger one side's share of a topic must be than the other's
/// for it to count as the specialist.
const SPECIALIST_MARGIN: f64 = 0.25;

/// The topic of a finding, if it is about two mods disagreeing.
fn topic_of(finding: &Finding) -> Option<Topic> {
    let kind = finding.kind.as_str();
    match kind {
        "npcs.face-mismatch" => Some(Topic::Faces),
        "meshes.retexture-bypassed" => Some(Topic::Meshes),
        "plugins.contained" => Some(Topic::Contained),
        _ if kind.starts_with("assets.") => Some(Topic::Textures),
        _ if kind.starts_with("objects.") => Some(Topic::Objects),
        _ => None,
    }
}

/// One side as found in a finding: its key and how to show it.
#[derive(Clone)]
struct Found {
    key: String,
    side: DuelSide,
}

fn side_of(party: &Party, context: &Context<'_>) -> Option<Found> {
    let mut found = side_without_plugins(party, context)?;
    if let Party::File { path } = party {
        let name = path.file_name();
        let plugin = std::path::Path::new(name)
            .extension()
            .is_some_and(|extension| {
                ["esp", "esm", "esl"]
                    .iter()
                    .any(|known| extension.eq_ignore_ascii_case(known))
            });
        if plugin {
            found.side.plugins.push(name.to_owned());
        }
    }
    Some(found)
}

fn side_without_plugins(party: &Party, context: &Context<'_>) -> Option<Found> {
    match party {
        Party::File { path } => Some(match context.mods.provider_of(path) {
            Some(mod_ref) => from_mod(mod_ref),
            None => Found {
                key: format!("file:{path}"),
                side: DuelSide {
                    mod_ref: None,
                    name: path.file_name().to_owned(),
                    plugins: Vec::new(),
                },
            },
        }),
        Party::Mod { source, id } => Some(from_mod(ModRef {
            source: source.clone(),
            id: id.clone(),
            name: id.clone(),
        })),
        Party::Unmanaged => None,
    }
}

fn from_mod(mod_ref: ModRef) -> Found {
    Found {
        key: format!("mod:{}:{}", mod_ref.source, mod_ref.id),
        side: DuelSide {
            name: mod_ref.name.clone(),
            mod_ref: Some(mod_ref),
            plugins: Vec::new(),
        },
    }
}

/// The two sides of a finding: the winner first where there is one.
fn sides_of(finding: &Finding, context: &Context<'_>) -> Option<(Found, Found, bool)> {
    match &finding.subject {
        Subject::Override { winner, loser } => {
            Some((side_of(winner, context)?, side_of(loser, context)?, true))
        }
        Subject::Pair { first, second } => {
            Some((side_of(first, context)?, side_of(second, context)?, false))
        }
        _ => None,
    }
}

/// What the findings of one duel say about one topic.
#[derive(Default)]
struct TopicTally {
    count: u32,
    /// The side the game takes the topic from now, as far as the findings
    /// that name a winner agree.
    winning: Option<u8>,
    /// Two findings named different winners: no side wins the topic as a
    /// whole.
    mixed: bool,
}

impl TopicTally {
    fn add(&mut self, count: u32, winner: Option<u8>) {
        self.count += count;
        match (self.winning, winner) {
            (Some(known), Some(now)) if known != now => self.mixed = true,
            (None, Some(now)) => self.winning = Some(now),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Gathered {
    sides: [Option<DuelSide>; 2],
    keys: [String; 2],
    topics: BTreeMap<Topic, TopicTally>,
    findings: Vec<mallet_core::FindingId>,
    resolutions: Vec<DuelResolution>,
    files: Vec<DuelFile>,
}

/// What is needed to settle a duel's technical files once the owners of
/// its scripts are known.
struct Settling {
    /// The suggestion before the technical files had their say.
    base: Option<DuelSuggestion>,
    /// The plugin names of each side, without ending, lower case.
    stems: [BTreeSet<String>; 2],
}

/// The duels among `findings`, most disputed first.
pub fn duels(findings: &[Finding], context: &Context<'_>) -> Vec<ModDuel> {
    duels_learning(findings, context, |_| ScriptOwners::new())
}

/// The duels among `findings`, most disputed first, the duels over scripts
/// settled by the plugin that attaches the script. `learn` is given the
/// duels as they stand without that knowledge and returns which plugins
/// attach the scripts they are about; everything else is computed once.
#[allow(clippy::too_many_lines)]
pub fn duels_learning(
    findings: &[Finding],
    context: &Context<'_>,
    learn: impl FnOnce(&[ModDuel]) -> ScriptOwners,
) -> Vec<ModDuel> {
    let mut gathered: BTreeMap<(String, String), Gathered> = BTreeMap::new();
    // How many things each side disagrees about, per topic, with any mod.
    let mut footprint: HashMap<String, BTreeMap<Topic, u32>> = HashMap::new();
    let objects = objects_by_model(context);
    // Every mesh of the findings about meshes, not only the few they name.
    let meshes = if findings
        .iter()
        .any(|finding| finding.kind == kinds::MESHES_RETEXTURE_BYPASSED.id)
    {
        bypassed(context)
    } else {
        Bypassed::new()
    };

    for finding in findings {
        let Some(topic) = topic_of(finding) else {
            continue;
        };
        let Some((a, b, a_wins)) = sides_of(finding, context) else {
            continue;
        };
        if a.key == b.key {
            continue;
        }
        let parts = parts_of(finding, topic);
        for found in [&a, &b] {
            let mine = footprint.entry(found.key.clone()).or_default();
            for (part, count) in &parts {
                *mine.entry(*part).or_default() += count;
            }
        }

        // Sides in a fixed order, by key, so that the duel's identity does
        // not depend on who wins now.
        let (first, second, winner) = if a.key <= b.key {
            (a, b, a_wins.then_some(0u8))
        } else {
            (b, a, a_wins.then_some(1u8))
        };
        let entry = gathered
            .entry((first.key.clone(), second.key.clone()))
            .or_default();
        entry.keys = [first.key.clone(), second.key.clone()];
        for (slot, found) in entry.sides.iter_mut().zip([&first, &second]) {
            let side = slot.get_or_insert_with(|| found.side.clone());
            for plugin in &found.side.plugins {
                if !side.plugins.contains(plugin) {
                    side.plugins.push(plugin.clone());
                }
            }
        }
        for (part, count) in &parts {
            entry.topics.entry(*part).or_default().add(*count, winner);
        }
        entry.findings.push(finding.id.clone());
        add_files(&mut entry.files, finding, topic, &objects);

        // Actions that hand the win to one side, each once.
        let mut resolutions = resolutions_of(finding, &entry.keys, context);
        resolutions.extend(file_resolutions(finding, &entry.keys, context, &meshes));
        add_once(&mut entry.resolutions, resolutions);
    }

    let built_on = masters_by_side(context);
    let plugin_stems = plugin_stems_by_side(context);
    let mut settling: HashMap<String, Settling> = HashMap::new();
    let mut duels: Vec<ModDuel> = gathered
        .into_iter()
        .filter_map(|((first_key, second_key), mut gathered)| {
            let [Some(first), Some(second)] = gathered.sides else {
                return None;
            };
            let mut topics: Vec<DuelTopic> = gathered
                .topics
                .iter()
                .map(|(topic, tally)| DuelTopic {
                    topic: *topic,
                    count: tally.count,
                    winning: if tally.mixed { None } else { tally.winning },
                })
                .collect();
            topics.sort_by(|a, b| b.count.cmp(&a.count).then(a.topic.cmp(&b.topic)));
            let none = BTreeSet::new();
            let stems = [
                plugin_stems.get(&first_key).unwrap_or(&none).clone(),
                plugin_stems.get(&second_key).unwrap_or(&none).clone(),
            ];
            let base = suggest(
                [&first_key, &second_key],
                topics.first().map(|topic| topic.topic),
                &footprint,
                &built_on,
            );
            let id = format!("duel:{first_key}|{second_key}");
            let suggestion = suggest_for(
                &mut gathered.files,
                &topics,
                &stems,
                &ScriptOwners::new(),
                base.clone(),
            );
            settling.insert(id.clone(), Settling { base, stems });
            Some(ModDuel {
                id,
                sides: [first, second],
                topics,
                findings: gathered.findings,
                files: gathered.files,
                suggestion,
                resolutions: gathered.resolutions,
            })
        })
        .collect();
    let owners = learn(&duels);
    if !owners.is_empty() {
        for duel in &mut duels {
            if let Some(settled) = settling.get(&duel.id) {
                duel.suggestion = suggest_for(
                    &mut duel.files,
                    &duel.topics,
                    &settled.stems,
                    &owners,
                    settled.base.clone(),
                );
            }
        }
    }
    duels.sort_by(|a, b| {
        let total = |duel: &ModDuel| duel.topics.iter().map(|topic| topic.count).sum::<u32>();
        total(b).cmp(&total(a)).then(a.id.cmp(&b.id))
    });
    duels
}

/// The side of a duel that has `key`: 0 or 1. None if neither has it, as when
/// a plugin belongs to a third mod.
fn side_with_key(keys: &[String; 2], key: &str) -> Option<u8> {
    keys.iter()
        .position(|candidate| candidate == key)
        .map(|index| u8::from(index != 0))
}

/// The `LoadAfter` actions of `finding` (the only kind kept; others are
/// left out) that make one side win, with that side: 0 if
/// it is the side with the first of `keys`. An action of a plugin that
/// belongs to neither side is left out.
fn resolutions_of(
    finding: &Finding,
    keys: &[String; 2],
    context: &Context<'_>,
) -> Vec<DuelResolution> {
    finding
        .actions
        .iter()
        .filter_map(|action| {
            let Action::LoadAfter { plugin, .. } = action else {
                return None;
            };
            let owner = context
                .mods
                .provider_of(&GamePath::new(&format!("data/{plugin}")));
            let key = owner.map_or_else(
                || format!("file:data/{}", plugin.to_lowercase()),
                |mod_ref| format!("mod:{}:{}", mod_ref.source, mod_ref.id),
            );
            Some(DuelResolution {
                side: side_with_key(keys, &key)?,
                finding: finding.id.clone(),
                action: action.clone(),
            })
        })
        .collect()
}

/// Adds each of `new` to `known` unless it is there already for its side.
fn add_once(known: &mut Vec<DuelResolution>, new: Vec<DuelResolution>) {
    for resolution in new {
        if !known
            .iter()
            .any(|had| had.side == resolution.side && had.action == resolution.action)
        {
            known.push(resolution);
        }
    }
}

/// The key of a side that is a mod.
fn mod_key(mod_ref: &ModRef) -> String {
    format!("mod:{}:{}", mod_ref.source, mod_ref.id)
}

/// Whether `mod_ref` is the mod `party` stands for.
fn is_party(mod_ref: &ModRef, party: &Party) -> bool {
    matches!(party, Party::Mod { source, id } if *source == mod_ref.source && *id == mod_ref.id)
}

/// A file as the mod manager names it: below the data directory.
fn in_data(path: &GamePath) -> String {
    path.as_str()
        .strip_prefix("data/")
        .unwrap_or(path.as_str())
        .to_owned()
}

/// The actions that make the side that loses a finding about files win it
/// in the game (ADR 0115), with that side: 0 if it has the first of
/// `keys`. The side that wins now needs none.
///
/// * Loose files over another mod's archive: the loose mod leaves those
///   files out, so that the archive's copies show.
/// * An archive over another mod's archive: the losing archive's plugin
///   loads after the winning one's, which brings its archive later too.
///   Only for a plain plugin the other does not build on, as for faces.
/// * Replacement meshes that bypass a texture mod: the mesh mod leaves
///   those meshes out, so that the meshes the textures were made for show.
fn file_resolutions(
    finding: &Finding,
    keys: &[String; 2],
    context: &Context<'_>,
    meshes: &Bypassed<'_>,
) -> Vec<DuelResolution> {
    let Subject::Override { winner, loser } = &finding.subject else {
        return Vec::new();
    };
    let kind = finding.kind.as_str();
    let found = if kind == kinds::ASSETS_LOOSE_OVER_ARCHIVE.id {
        leave_out_loose(winner, loser, context)
    } else if kind == kinds::ASSETS_ARCHIVE_OVER_ARCHIVE.id {
        load_archive_later(winner, loser, context)
    } else if kind == kinds::MESHES_RETEXTURE_BYPASSED.id {
        leave_out_meshes(winner, loser, meshes)
    } else {
        None
    };
    found
        .and_then(|(key, action)| {
            Some(DuelResolution {
                side: side_with_key(keys, &key)?,
                finding: finding.id.clone(),
                action,
            })
        })
        .into_iter()
        .collect()
}

/// Every file of the archive `loser` that the loose files of the mod
/// `winner` replace, for that mod to leave out; with the key of the
/// archive's side.
fn leave_out_loose(
    winner: &Party,
    loser: &Party,
    context: &Context<'_>,
) -> Option<(String, Action)> {
    let Party::File { path } = loser else {
        return None;
    };
    let archive = context
        .facts
        .archives
        .iter()
        .find(|archive| archive.path == *path)?;
    let owner = context.mods.provider_of(&archive.path)?;
    let mut loose_mod = None;
    let mut files = Vec::new();
    for file in &archive.files {
        if !context.assets.is_loose(file) {
            continue;
        }
        let Some(provider) = context.mods.provider_of(file) else {
            continue;
        };
        if is_party(&provider, winner) {
            files.push(in_data(file));
            loose_mod.get_or_insert(provider);
        }
    }
    let loose_mod = loose_mod?;
    Some((
        mod_key(&owner),
        Action::FileOverrides {
            files,
            leave_out: vec![loose_mod],
            provide: Vec::new(),
        },
    ))
}

/// The rule that loads the plugin of the archive `loser` after the plugin
/// of the archive `winner`, if it can be had; with the key of the losing
/// archive's side.
fn load_archive_later(
    winner: &Party,
    loser: &Party,
    context: &Context<'_>,
) -> Option<(String, Action)> {
    let (Party::File { path: winning }, Party::File { path: losing }) = (winner, loser) else {
        return None;
    };
    let owner = context.mods.provider_of(losing)?;
    let plugin = plugin_of(context.facts, losing)?;
    let after = plugin_of(context.facts, winning)?;
    // Masters and light masters load before every plain plugin, and a
    // plugin loads after its masters whatever a rule says.
    let plain = std::path::Path::new(&plugin.name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("esp"));
    let movable = plain
        && !plugin.name.eq_ignore_ascii_case(&after.name)
        && !after
            .masters
            .iter()
            .any(|master| master.eq_ignore_ascii_case(&plugin.name));
    movable.then(|| {
        (
            mod_key(&owner),
            Action::LoadAfter {
                plugin: plugin.name.clone(),
                after: after.name.clone(),
            },
        )
    })
}

/// The active plugin that loads the archive at `archive`: the one its name
/// begins with (`Name.bsa`, `Name - Textures.bsa`, `Name - Main.ba2`), the
/// longest if several do.
fn plugin_of<'a>(facts: &'a Facts, archive: &GamePath) -> Option<&'a PluginFacts> {
    let name = archive.file_name().to_ascii_lowercase();
    let base = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(base, _)| base);
    facts
        .plugins
        .iter()
        .filter(|plugin| {
            let lower = plugin.name.to_ascii_lowercase();
            let stem = lower
                .rsplit_once('.')
                .map_or(lower.as_str(), |(stem, _)| stem);
            base == stem
                || base
                    .strip_prefix(stem)
                    .is_some_and(|rest| rest.starts_with(" - "))
        })
        .max_by_key(|plugin| plugin.name.len())
}

/// Every replacement mesh of the mod `winner` that bypasses the textures
/// of the mod `loser`, for the mesh mod to leave out; with the key of the
/// texture mod's side.
fn leave_out_meshes(
    winner: &Party,
    loser: &Party,
    meshes: &Bypassed<'_>,
) -> Option<(String, Action)> {
    let ((mesh_mod, texture_mod), found) = meshes.iter().find(|((mesh_mod, texture_mod), _)| {
        mesh_mod
            .as_ref()
            .is_some_and(|mesh_mod| is_party(mesh_mod, winner))
            && is_party(texture_mod, loser)
    })?;
    let mesh_mod = mesh_mod.as_ref()?;
    let mut files: Vec<String> = found.iter().map(|mesh| in_data(&mesh.path)).collect();
    files.sort();
    files.dedup();
    Some((
        mod_key(texture_mod),
        Action::FileOverrides {
            files,
            leave_out: vec![mesh_mod.clone()],
            provide: Vec::new(),
        },
    ))
}

/// Which object uses which model, to name the files of a duel.
fn objects_by_model<'a>(context: &'a Context<'_>) -> HashMap<&'a str, (String, &'static str)> {
    context
        .facts
        .objects
        .bases
        .iter()
        .filter_map(|base| {
            let name = base.name.clone().or_else(|| base.editor_id.clone())?;
            Some((base.model.as_deref()?, (name, kind_label(base.kind))))
        })
        .collect()
}

/// How many things of each topic `finding`, about `topic`, is about. A
/// finding about the files of archives counts its meshes, textures and
/// other files apart, so that a mesh is never counted as a texture.
fn parts_of(finding: &Finding, topic: Topic) -> Vec<(Topic, u32)> {
    let number = |name: &str| {
        finding.args.get(name).and_then(|value| match value {
            mallet_core::ArgValue::Number(number) => u32::try_from(*number).ok(),
            mallet_core::ArgValue::Text(_) => None,
        })
    };
    let count = number("count").unwrap_or(1).max(1);
    if !finding.kind.as_str().starts_with("assets.") {
        return vec![(topic, count)];
    }
    // Findings kept from before the files were counted by kind.
    let (Some(meshes), Some(textures)) = (number("meshes"), number("textures")) else {
        return vec![(topic, count)];
    };
    let other = count.saturating_sub(meshes).saturating_sub(textures);
    let parts: Vec<(Topic, u32)> = [
        (Topic::Meshes, meshes),
        (Topic::Textures, textures),
        (Topic::Files, other),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .collect();
    if parts.is_empty() {
        vec![(Topic::Files, count)]
    } else {
        parts
    }
}

/// The topic of one file of a finding about `topic`: for the files of
/// archives, by the file's kind.
fn file_topic(path: &str, topic: Topic) -> Topic {
    if topic != Topic::Textures {
        return topic;
    }
    let extension = std::path::Path::new(path)
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref() {
        Some("nif") => Topic::Meshes,
        Some("dds") => Topic::Textures,
        _ => Topic::Files,
    }
}

/// Adds the files `finding` names to `files`, each once.
fn add_files(
    files: &mut Vec<DuelFile>,
    finding: &Finding,
    topic: Topic,
    objects: &HashMap<&str, (String, &'static str)>,
) {
    for path in &finding.previews {
        let path = path.as_str().trim_start_matches("data/").to_owned();
        if files.iter().any(|file| file.path == path) {
            continue;
        }
        let object = objects.get(path.as_str());
        files.push(DuelFile {
            topic: file_topic(&path, topic),
            object: object.map(|(name, _)| name.clone()),
            object_kind: object.map(|(_, kind)| (*kind).to_owned()),
            technical: None,
            path,
        });
    }
}

/// A short fixed word for a kind of object.
fn kind_label(kind: mallet_core::facts::objects::BaseKind) -> &'static str {
    use mallet_core::facts::objects::BaseKind;
    match kind {
        BaseKind::Static => "static",
        BaseKind::MovableStatic => "movable-static",
        BaseKind::StaticCollection => "static-collection",
        BaseKind::Tree => "tree",
        BaseKind::Furniture => "furniture",
        BaseKind::Container => "container",
        BaseKind::Door => "door",
        BaseKind::Activator => "activator",
    }
}

/// For each side, the sides whose plugins its plugins name as masters.
fn masters_by_side(context: &Context<'_>) -> HashMap<String, Vec<String>> {
    let key_of = |plugin: &str| {
        let path = GamePath::new(&format!("data/{plugin}"));
        context.mods.provider_of(&path).map_or_else(
            || format!("file:{path}"),
            |mod_ref| format!("mod:{}:{}", mod_ref.source, mod_ref.id),
        )
    };
    let mut built_on: HashMap<String, Vec<String>> = HashMap::new();
    for plugin in &context.facts.plugins {
        let own = key_of(&plugin.name);
        for master in &plugin.masters {
            let other = key_of(master);
            if other != own {
                built_on.entry(own.clone()).or_default().push(other);
            }
        }
    }
    built_on
}

/// The names of the plugins each side brings, by the side's key.
fn plugin_stems_by_side(context: &Context<'_>) -> HashMap<String, BTreeSet<String>> {
    technical::stems_by_key(context.facts.plugins.iter().map(|plugin| {
        let path = GamePath::new(&format!("data/{}", plugin.name));
        let key = context.mods.provider_of(&path).map_or_else(
            || format!("file:{path}"),
            |mod_ref| format!("mod:{}:{}", mod_ref.source, mod_ref.id),
        );
        (key, plugin.name.clone())
    }))
}

/// The suggestion for a duel: `base` (the one `suggest` gives), unless it
/// is "built on" and every file is a technical one a clear rule gives to one
/// side (which also marks each file with what the rule says of it).
fn suggest_for(
    files: &mut [DuelFile],
    topics: &[DuelTopic],
    stems: &[BTreeSet<String>; 2],
    owners: &ScriptOwners,
    base: Option<DuelSuggestion>,
) -> Option<DuelSuggestion> {
    technical::annotate(
        files,
        stems,
        topics
            .iter()
            .find(|topic| topic.topic == Topic::Files)
            .and_then(|topic| topic.winning),
        owners,
    );
    let only_files = topics.iter().all(|topic| topic.topic == Topic::Files);
    let files_count = topics.first().map_or(0, |topic| topic.count);
    // Files nobody has taste about come after what the plugins say and
    // before the specialist, which says nothing of them.
    if base
        .as_ref()
        .is_none_or(|found| found.reason != SuggestionReason::BuiltOn)
        && let Some(side) = technical::agreed_side(files, only_files, files_count)
    {
        return Some(DuelSuggestion {
            side,
            reason: SuggestionReason::TechnicalFiles,
            topic: Some(Topic::Files),
        });
    }
    base
}

fn suggest(
    keys: [&String; 2],
    main_topic: Option<Topic>,
    footprint: &HashMap<String, BTreeMap<Topic, u32>>,
    built_on: &HashMap<String, Vec<String>>,
) -> Option<DuelSuggestion> {
    let [first, second] = keys;
    let builds_on =
        |a: &String, b: &String| built_on.get(a).is_some_and(|masters| masters.contains(b));
    match (builds_on(first, second), builds_on(second, first)) {
        (true, false) => {
            return Some(DuelSuggestion {
                side: 0,
                reason: SuggestionReason::BuiltOn,
                topic: None,
            });
        }
        (false, true) => {
            return Some(DuelSuggestion {
                side: 1,
                reason: SuggestionReason::BuiltOn,
                topic: None,
            });
        }
        _ => {}
    }
    let topic = main_topic?;
    let share = |key: &String| {
        let topics = footprint.get(key)?;
        let total: u32 = topics.values().sum();
        let here = topics.get(&topic).copied().unwrap_or(0);
        (total > 0).then(|| f64::from(here) / f64::from(total))
    };
    let (a, b) = (share(first)?, share(second)?);
    if (a - b).abs() < SPECIALIST_MARGIN {
        return None;
    }
    Some(DuelSuggestion {
        side: u8::from(b > a),
        reason: SuggestionReason::Specialist,
        topic: Some(topic),
    })
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::PluginFacts;
    use mallet_core::{Facts, GamePath, ModSource, kinds};

    use super::*;

    /// Every plugin is its own mod, named like the plugin without extension.
    struct ByName;

    impl ModSource for ByName {
        fn provider_of(&self, path: &GamePath) -> Option<ModRef> {
            let name = path.file_name();
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            Some(ModRef {
                source: "test".to_owned(),
                id: stem.to_owned(),
                name: stem.to_owned(),
            })
        }
    }

    fn file(name: &str) -> Party {
        Party::File {
            path: GamePath::new(&format!("data/{name}")),
        }
    }

    fn faces(winner: &str, face: &str, count: i64) -> Finding {
        Finding::new(
            &kinds::NPCS_FACE_MISMATCH,
            Subject::Override {
                winner: file(winner),
                loser: file(face),
            },
        )
        .with_arg("count", count)
        .with_action(Action::LoadAfter {
            plugin: face.to_owned(),
            after: winner.to_owned(),
        })
    }

    fn overlap(first: &str, second: &str, count: i64) -> Finding {
        Finding::new(
            &kinds::OBJECTS_OVERLAPPING,
            Subject::Pair {
                first: file(first),
                second: file(second),
            },
        )
        .with_arg("count", count)
    }

    fn plugin(name: &str, masters: &[&str]) -> PluginFacts {
        PluginFacts {
            name: name.to_owned(),
            path: GamePath::new(&format!("data/{name}")),
            masters: masters.iter().map(|master| (*master).to_owned()).collect(),
            npcs: Vec::new(),
        }
    }

    #[test]
    fn the_findings_of_two_mods_become_one_duel() {
        let facts = Facts::default();
        let context = Context::new(&facts, &ByName);
        let found = duels(
            &[
                faces("Content.esp", "Faces.esp", 34),
                overlap("Content.esp", "Faces.esp", 2),
                overlap("Town.esp", "Trees.esp", 1),
            ],
            &context,
        );
        assert_eq!(found.len(), 2);
        let duel = &found[0];
        assert_eq!(duel.sides[0].name, "content");
        assert_eq!(duel.sides[1].name, "faces");
        assert_eq!(duel.findings.len(), 2);
        assert_eq!(duel.sides[1].plugins, ["faces.esp"]);
        assert_eq!(duel.topics[0].topic, Topic::Faces);
        assert_eq!(duel.topics[0].count, 34);
        // Content's plugin wins the faces now.
        assert_eq!(duel.topics[0].winning, Some(0));
        assert_eq!(duel.topics[1].winning, None);
        // Loading the face plugin last makes the face mod win.
        assert_eq!(duel.resolutions.len(), 1);
        assert_eq!(duel.resolutions[0].side, 1);
    }

    #[test]
    fn a_topic_whose_findings_name_different_winners_has_no_winner() {
        let facts = Facts::default();
        let context = Context::new(&facts, &ByName);
        let found = duels(
            &[
                faces("Content.esp", "Faces.esp", 3),
                faces("Faces.esp", "Content.esp", 2),
            ],
            &context,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].topics[0].count, 5);
        assert_eq!(found[0].topics[0].winning, None);
    }

    #[test]
    fn an_action_of_a_third_mods_plugin_hands_the_win_to_no_side() {
        let facts = Facts::default();
        let context = Context::new(&facts, &ByName);
        // The finding's action loads Third.esp, which belongs to neither
        // of the mods in the duel.
        let mut finding = faces("Content.esp", "Faces.esp", 3);
        finding.actions = vec![Action::LoadAfter {
            plugin: "Third.esp".to_owned(),
            after: "Content.esp".to_owned(),
        }];
        let found = duels(&[finding], &context);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].resolutions, []);
    }

    #[test]
    fn menu_texts_and_scripts_go_to_the_mod_with_the_plugin() {
        let mut facts = Facts::default();
        facts.plugins.push(plugin("Menus.esp", &[]));
        let context = Context::new(&facts, &ByName);
        let finding = Finding::new(
            &kinds::ASSETS_ARCHIVE_OVER_ARCHIVE,
            Subject::Override {
                winner: file("Menus.esp"),
                loser: file("Content.esp"),
            },
        )
        .with_arg("count", 2)
        .with_arg("meshes", 0)
        .with_arg("textures", 0)
        .with_previews([
            GamePath::new("data/interface/translations/Menus_english.txt"),
            GamePath::new("data/scripts/menus.pex"),
        ]);
        let found = duels(&[finding], &context);
        let duel = &found[0];
        assert!(duel.files.iter().all(|file| file.technical.is_some()));
        // The menu text goes to Menus, the script to who wins it now:
        // Menus, the second side.
        let suggestion = duel.suggestion.as_ref().unwrap();
        assert_eq!(suggestion.side, 1);
        assert_eq!(suggestion.reason, SuggestionReason::TechnicalFiles);
    }

    #[test]
    fn the_specialist_wins_its_topic() {
        let facts = Facts::default();
        let context = Context::new(&facts, &ByName);
        // Faces.esp disagrees about nothing but faces; Content.esp about
        // objects with others as well.
        let found = duels(
            &[
                faces("Content.esp", "Faces.esp", 10),
                overlap("Content.esp", "Town.esp", 40),
            ],
            &context,
        );
        let duel = found
            .iter()
            .find(|duel| duel.sides[1].name == "faces")
            .unwrap();
        let suggestion = duel.suggestion.as_ref().unwrap();
        assert_eq!(suggestion.side, 1);
        assert_eq!(suggestion.reason, SuggestionReason::Specialist);
        assert_eq!(suggestion.topic, Some(Topic::Faces));
    }

    #[test]
    fn a_plugin_built_on_the_other_wins() {
        let facts = Facts {
            plugins: vec![plugin("Base.esp", &[]), plugin("Patch.esp", &["Base.esp"])],
            ..Facts::default()
        };
        let context = Context::new(&facts, &ByName);
        let found = duels(&[overlap("Base.esp", "Patch.esp", 3)], &context);
        let suggestion = found[0].suggestion.as_ref().unwrap();
        assert_eq!(found[0].sides[usize::from(suggestion.side)].name, "patch");
        assert_eq!(suggestion.reason, SuggestionReason::BuiltOn);
    }

    #[test]
    fn files_of_archives_are_counted_by_their_kind() {
        let facts = Facts::default();
        let context = Context::new(&facts, &ByName);
        // Two skeletons and a script: meshes and another file, no texture.
        let finding = Finding::new(
            &kinds::ASSETS_ARCHIVE_OVER_ARCHIVE,
            Subject::Override {
                winner: file("Skeleton.bsa"),
                loser: file("Patch.bsa"),
            },
        )
        .with_arg("count", 3)
        .with_arg("meshes", 2)
        .with_arg("textures", 0)
        .with_previews(vec![
            GamePath::new("data/meshes/actors/werewolfbeast/character assets/skeleton.nif"),
            GamePath::new("data/meshes/actors/vampirelord/character assets/skeleton.nif"),
            GamePath::new("data/scripts/werewolf.pex"),
        ]);
        let found = duels(&[finding], &context);
        let topics: Vec<(Topic, u32)> = found[0]
            .topics
            .iter()
            .map(|topic| (topic.topic, topic.count))
            .collect();
        assert_eq!(topics, [(Topic::Meshes, 2), (Topic::Files, 1)]);
        let files: Vec<(&str, Topic)> = found[0]
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.topic))
            .collect();
        assert_eq!(
            files,
            [
                (
                    "meshes/actors/werewolfbeast/character assets/skeleton.nif",
                    Topic::Meshes
                ),
                (
                    "meshes/actors/vampirelord/character assets/skeleton.nif",
                    Topic::Meshes
                ),
                ("scripts/werewolf.pex", Topic::Files),
            ]
        );
    }

    #[test]
    fn learning_the_script_owners_settles_the_duel_without_a_second_run() {
        let facts = Facts {
            plugins: vec![plugin("Base.esp", &[]), plugin("Patch.esp", &[])],
            ..Facts::default()
        };
        let context = Context::new(&facts, &ByName);
        let finding = Finding::new(
            &kinds::ASSETS_ARCHIVE_OVER_ARCHIVE,
            Subject::Override {
                winner: file("Base.bsa"),
                loser: file("Patch.bsa"),
            },
        )
        .with_arg("count", 1)
        .with_arg("meshes", 0)
        .with_arg("textures", 0)
        .with_previews(vec![GamePath::new("data/scripts/gate.pex")]);
        let findings = [finding];
        let plain = duels(&findings, &context);
        assert_eq!(plain.len(), 1);

        // Nothing learned: the same as the plain run.
        let mut asked = 0;
        let same = duels_learning(&findings, &context, |_| {
            asked += 1;
            ScriptOwners::new()
        });
        assert_eq!(asked, 1);
        assert_eq!(same, plain);

        // The patch's plugin attaches the script: the duel is settled by it.
        let mut seen = Vec::new();
        let settled = duels_learning(&findings, &context, |found| {
            seen = found.to_vec();
            ScriptOwners::from([("gate".to_owned(), vec!["patch".to_owned()])])
        });
        assert_eq!(seen, plain);
        let side = |duel: &ModDuel| duel.files[0].technical.and_then(|call| call.side);
        assert_eq!(side(&settled[0]), Some(1));
        assert_eq!(
            settled[0].suggestion.as_ref().map(|found| found.side),
            Some(1)
        );
    }

    #[test]
    fn findings_about_one_mod_are_no_duel() {
        let facts = Facts::default();
        let context = Context::new(&facts, &ByName);
        let single = Finding::new(
            &kinds::EXTENDER_PLUGIN_INCOMPATIBLE,
            Subject::File {
                path: GamePath::new("data/skse/plugins/a.dll"),
            },
        );
        assert_eq!(duels(&[single], &context), Vec::new());
    }

    /// The file-level tests below run the real analyses on made-up facts.
    mod files {
        use mallet_core::facts::{ArchiveFacts, MeshOverride};

        use super::*;
        use crate::assets::testing::{Mods, mod_ref};

        fn paths(paths: &[&str]) -> Vec<GamePath> {
            paths.iter().map(|path| GamePath::new(path)).collect()
        }

        fn archive(path: &str, files: &[&str]) -> ArchiveFacts {
            ArchiveFacts {
                path: GamePath::new(path),
                files: paths(files),
            }
        }

        fn duels_of(facts: &Facts, mods: &Mods) -> Vec<ModDuel> {
            let context = Context::new(facts, mods);
            duels(&crate::run_all(&context), &context)
        }

        #[test]
        fn picking_an_archive_over_loose_files_leaves_every_loose_copy_out() {
            let facts = Facts {
                loose_files: paths(&["data/meshes/grass/fern.nif", "data/textures/grass/fern.dds"]),
                archives: vec![archive(
                    "data/grass.bsa",
                    &[
                        "data/meshes/grass/fern.nif",
                        "data/textures/grass/fern.dds",
                        "data/textures/grass/moss.dds",
                    ],
                )],
                ..Facts::default()
            };
            let mods = Mods(vec![
                ("data/grass.bsa", "Grass Mod"),
                ("data/meshes/grass/fern.nif", "Flora Mod"),
                ("data/textures/grass/fern.dds", "Flora Mod"),
            ]);
            let [duel] = duels_of(&facts, &mods).try_into().unwrap();
            assert_eq!(duel.sides[0].name, "Flora Mod");
            // Flora wins now and needs nothing; Grass wins once Flora's
            // two loose files are left out.
            assert_eq!(
                duel.resolutions
                    .iter()
                    .map(|resolution| (resolution.side, &resolution.action))
                    .collect::<Vec<_>>(),
                [(
                    1,
                    &Action::FileOverrides {
                        files: vec![
                            "meshes/grass/fern.nif".to_owned(),
                            "textures/grass/fern.dds".to_owned(),
                        ],
                        leave_out: vec![mod_ref("Flora Mod")],
                        provide: Vec::new(),
                    }
                )]
            );
        }

        /// An older mod's archive that wins over a province mod's,
        /// because its plugin loads later.
        fn two_archives(province_masters: &[&str], older_masters: &[&str]) -> (Facts, Mods) {
            let facts = Facts {
                archives: vec![
                    archive("data/province - textures.bsa", &["data/textures/wall.dds"]),
                    archive("data/older.bsa", &["data/textures/wall.dds"]),
                ],
                plugins: vec![
                    plugin("Province.esp", province_masters),
                    plugin("Older.esp", older_masters),
                ],
                ..Facts::default()
            };
            let mods = Mods(vec![
                ("data/province - textures.bsa", "Province"),
                ("data/province.esp", "Province"),
                ("data/older.bsa", "Older Mod"),
                ("data/older.esp", "Older Mod"),
            ]);
            (facts, mods)
        }

        #[test]
        fn picking_the_earlier_archive_loads_its_plugin_later() {
            let (facts, mods) = two_archives(&[], &[]);
            let found = duels_of(&facts, &mods);
            let duel = found
                .iter()
                .find(|duel| duel.sides[1].name == "Province")
                .unwrap();
            assert_eq!(
                duel.resolutions
                    .iter()
                    .map(|resolution| (resolution.side, &resolution.action))
                    .collect::<Vec<_>>(),
                [(
                    1,
                    &Action::LoadAfter {
                        plugin: "Province.esp".to_owned(),
                        after: "Older.esp".to_owned(),
                    }
                )]
            );
        }

        #[test]
        fn a_plugin_the_winner_builds_on_cannot_load_later() {
            let (facts, mods) = two_archives(&[], &["Province.esp"]);
            for duel in duels_of(&facts, &mods) {
                assert!(
                    !duel
                        .resolutions
                        .iter()
                        .any(|resolution| matches!(resolution.action, Action::LoadAfter { .. })),
                    "{duel:?}"
                );
            }
        }

        #[test]
        fn picking_the_texture_mod_leaves_out_the_meshes_that_bypass_it() {
            const MESH: &str = "data/meshes/architecture/wall.nif";
            const TEXTURE: &str = "data/textures/architecture/wall.dds";
            const OWN: &str = "data/textures/meshmod/wall.dds";
            let facts = Facts {
                loose_files: paths(&[MESH, TEXTURE, OWN]),
                archives: vec![archive("data/skyrim - meshes0.bsa", &[MESH])],
                mesh_overrides: vec![MeshOverride {
                    path: GamePath::new(MESH),
                    textures: paths(&[OWN]),
                    replaced_in: GamePath::new("data/skyrim - meshes0.bsa"),
                    replaced_textures: paths(&[TEXTURE]),
                }],
                ..Facts::default()
            };
            let mods = Mods(vec![
                (MESH, "Mesh Mod"),
                (OWN, "Mesh Mod"),
                (TEXTURE, "Texture Mod"),
            ]);
            let found = duels_of(&facts, &mods);
            let duel = found
                .iter()
                .find(|duel| duel.sides[1].name == "Texture Mod")
                .unwrap();
            assert_eq!(
                duel.resolutions
                    .iter()
                    .map(|resolution| (resolution.side, &resolution.action))
                    .collect::<Vec<_>>(),
                [(
                    1,
                    &Action::FileOverrides {
                        files: vec!["meshes/architecture/wall.nif".to_owned()],
                        leave_out: vec![mod_ref("Mesh Mod")],
                        provide: Vec::new(),
                    }
                )]
            );
        }
    }
}
