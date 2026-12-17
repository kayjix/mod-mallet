//! Noticing that a setup changed, and reading again only what that changes
//! (ADR 0120).
//!
//! Two halves:
//!
//! * the **watcher** compares what the places a scan starts from hold,
//!   by content where Vortex rewrites a file without changing it, waits
//!   until the changes have settled and says how much is to be read
//!   again: nothing, the patches, what the mod manager says, or
//!   everything. Mod Mallet's own actions announce what they will change,
//!   so that those changes are not mistaken for a mod being installed;
//! * the **re-check** reads those parts again from the facts the last scan
//!   kept in memory, and builds the new report from the old one.
//!
//! Only reads, like a scan.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use mallet_core::{
    ChangeSource, Facts, Finding, LocationRole, Progress, RecheckPart, RecheckPlan, ScanReport,
    ScanStep, WatchPoll,
};
use mallet_game_bethesda::{locate, swap};
use mallet_store::Store;

use crate::{EngineError, ScanOptions, installers, managers, settings};

/// How long nothing may change before the changes are read: Vortex
/// deploys in bursts, and a person ticks several things in a row.
const SETTLE: Duration = Duration::from_secs(5);

/// How long an announced change is waited for while the action that causes
/// it is still being carried out.
const EXPECTED_FOR: Duration = Duration::from_secs(600);

/// How long an announced change is still waited for once the action has
/// been handed to the mod manager successfully: Vortex's deployments take
/// two to three minutes.
const EXPECTED_AFTER: Duration = Duration::from_secs(240);

/// What the places a scan starts from held at one look: one short text per
/// source.
pub(crate) type Watch = BTreeMap<ChangeSource, String>;

/// A change Mod Mallet itself is about to cause by an action of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Announced {
    /// Files of mods are decided by the mod manager's file overrides and
    /// deployed. `top_level` if one of the files lies directly in the
    /// data directory.
    FileOverrides {
        /// Whether a file lies directly in the data directory.
        top_level: bool,
    },
    /// A patch of swap files is installed as a mod of its own.
    PatchInstalled,
}

impl Announced {
    /// The sources that may change because of it without that meaning a
    /// mod was installed, removed or switched.
    fn allows(self) -> &'static [ChangeSource] {
        match self {
            Self::FileOverrides { top_level: true } => &[
                ChangeSource::Deployment,
                ChangeSource::ManagerRecords,
                ChangeSource::DataDir,
            ],
            Self::FileOverrides { top_level: false } => {
                &[ChangeSource::Deployment, ChangeSource::ManagerRecords]
            }
            Self::PatchInstalled => &[
                ChangeSource::Patches,
                ChangeSource::Deployment,
                ChangeSource::ManagerRecords,
                ChangeSource::ModSet,
                ChangeSource::Staging,
            ],
        }
    }
}

/// What a comparison of two looks made of the changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decision {
    pub(crate) plan: RecheckPlan,
    /// The sources that differ.
    pub(crate) changed: Vec<ChangeSource>,
}

/// How much is to be read again because `after` differs from `before`.
/// `allowed` are the sources an announced action may change.
///
/// * The files of Mod Mallet's patches: the patches.
/// * The mod manager's list of deployed files or its records: what the mod
///   manager says.
/// * The plugin list or LOOT's masterlist: the *plugins* part, which reads
///   the load order and LOOT's rules again and, only if the same plugins are
///   active in the same order, rebuilds what depends on them; if not, the
///   re-check ends and the shell scans in full.
/// * What an announced action changes anyway (the set of mods when a patch
///   is installed, a file in the data directory when an override moves
///   it): what the mod manager says.
/// * Everything else: the whole setup. A new plugin, another load order, a
///   mod installed or removed, a game update change what the facts are.
pub(crate) fn decide(before: &Watch, after: &Watch, allowed: &[ChangeSource]) -> Decision {
    let sources: BTreeSet<ChangeSource> = before.keys().chain(after.keys()).copied().collect();
    let changed: Vec<ChangeSource> = sources
        .into_iter()
        .filter(|source| before.get(source) != after.get(source))
        .collect();
    let mut parts = BTreeSet::new();
    let mut full = false;
    for source in &changed {
        let announced = allowed.contains(source);
        match source {
            ChangeSource::Patches => {
                parts.insert(RecheckPart::Patches);
            }
            // The extender's log is read again with what the mod manager
            // says; it is rewritten at every start of the game.
            ChangeSource::Deployment | ChangeSource::ManagerRecords | ChangeSource::ExtenderLog => {
                parts.insert(RecheckPart::Manager);
            }
            // The list of plugins and LOOT's rules: the engine reads the
            // list again and takes the targeted way only if the same
            // plugins are active in the same order, else it scans.
            ChangeSource::PluginList | ChangeSource::Masterlist => {
                parts.insert(RecheckPart::Plugins);
            }
            ChangeSource::ModSet | ChangeSource::Staging | ChangeSource::DataDir if announced => {
                parts.insert(RecheckPart::Manager);
            }
            _ => full = true,
        }
    }
    let plan = if full {
        RecheckPlan::Full
    } else if parts.is_empty() {
        RecheckPlan::Nothing
    } else {
        RecheckPlan::Targeted {
            parts: parts.into_iter().collect(),
        }
    };
    Decision { plan, changed }
}

/// Watches a setup between two reports: remembers what it looked like at
/// the end of the last one, notices when that changed and when the changes
/// have stopped.
#[derive(Debug, Default)]
pub(crate) struct Watcher {
    /// What the setup looked like when the last report was made.
    baseline: Option<Watch>,
    /// The look that differs from the baseline, and since when it has
    /// been the same.
    changing: Option<(Watch, Instant)>,
    /// The look the shell was told about, so that it is told once.
    told: Option<Watch>,
    /// Changes announced by Mod Mallet's own actions, until when each
    /// counts.
    announced: Vec<(Announced, Instant)>,
    /// The look taken when the running scan or re-check began.
    pending: Option<Watch>,
}

impl Watcher {
    /// What to tell the shell at `now`, given what the setup looks like
    /// and whether the mod manager says it is deploying.
    pub(crate) fn poll(&mut self, current: Watch, now: Instant, deploying: bool) -> WatchPoll {
        self.announced.retain(|(_, until)| *until > now);
        let Some(baseline) = self.baseline.as_ref() else {
            self.baseline = Some(current);
            return WatchPoll::Idle;
        };
        if *baseline == current {
            self.changing = None;
            self.told = None;
            return WatchPoll::Idle;
        }
        if self.told.as_ref() == Some(&current) {
            return WatchPoll::Idle;
        }
        let since = match self.changing.take() {
            Some((seen, since)) if seen == current => since,
            _ => now,
        };
        if deploying {
            // The mod manager is writing; the clock starts when it stops.
            self.changing = Some((current, now));
            return WatchPoll::Settling;
        }
        if now.saturating_duration_since(since) < SETTLE {
            self.changing = Some((current, since));
            return WatchPoll::Settling;
        }
        let allowed: Vec<ChangeSource> = self
            .announced
            .iter()
            .flat_map(|(announced, _)| announced.allows().iter().copied())
            .collect();
        let decision = decide(baseline, &current, &allowed);
        tracing::info!(
            changed = ?decision.changed,
            plan = ?decision.plan,
            announced = self.announced.len(),
            "the setup changed and has settled"
        );
        self.changing = None;
        // An announcement stays until its time runs out: the change it
        // explains may come in several steps (Vortex writes the override at
        // once and deploys minutes later).
        if decision.plan == RecheckPlan::Nothing {
            self.baseline = Some(current);
            self.told = None;
            return WatchPoll::Idle;
        }
        self.told = Some(current);
        WatchPoll::Due {
            plan: decision.plan,
            changed: decision.changed,
        }
    }

    /// Notes what the setup looks like just before a scan or re-check reads
    /// it: that is what its report will be from.
    pub(crate) fn begin(&mut self, look: Watch) {
        self.pending = Some(look);
    }

    /// Takes what the setup looked like when the scan or re-check began
    /// (`current` if none did) as what the report is from, so that what
    /// changed while it ran is noticed by the next poll.
    pub(crate) fn rebase(&mut self, current: Watch) {
        self.baseline = Some(self.pending.take().unwrap_or(current));
        self.changing = None;
        self.told = None;
    }

    /// Notes that an action of Mod Mallet is about to change something.
    pub(crate) fn announce(&mut self, announced: Announced, now: Instant) {
        self.announced.push((announced, now + EXPECTED_FOR));
    }

    /// Notes that the action that announced `announced` is over. If the
    /// mod manager took it, the change is waited for a little longer (a
    /// deployment follows); if not, nothing is going to change and the
    /// announcement is withdrawn, so that a mod installed by hand is not
    /// taken for it.
    pub(crate) fn finish(&mut self, announced: Announced, took_effect: bool, now: Instant) {
        let Some(at) = self
            .announced
            .iter()
            .rposition(|(known, _)| *known == announced)
        else {
            return;
        };
        if took_effect {
            if let Some((_, until)) = self.announced.get_mut(at) {
                *until = (*until).min(now + EXPECTED_AFTER);
            }
        } else {
            self.announced.remove(at);
        }
    }
}

static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);

fn with_watcher<T>(work: impl FnOnce(&mut Watcher) -> T) -> Option<T> {
    let mut guard = WATCHER.lock().ok()?;
    Some(work(guard.get_or_insert_with(Watcher::default)))
}

/// Looks at the setup `options` describe and says whether it changed since
/// the last [`rebase_changes`], and if so how much a re-check has to read
/// again. Cheap enough to ask every few seconds; changes are only
/// reported once they have stopped.
pub fn poll_changes(options: &ScanOptions) -> WatchPoll {
    let current = watch(options);
    let deploying = link_deploying();
    with_watcher(|watcher| watcher.poll(current, Instant::now(), deploying))
        .unwrap_or(WatchPoll::Idle)
}

/// Takes the setup as it was when the scan or re-check that just ended
/// began (see [`begin_look`]) as what the report is from: what changed
/// meanwhile is then noticed by the next [`poll_changes`]. Call it only
/// when the scan or re-check succeeded.
pub fn rebase_changes(options: &ScanOptions) {
    let current = watch(options);
    with_watcher(|watcher| watcher.rebase(current));
}

/// Notes what the setup looks like now, at the start of a scan or re-check.
/// [`rebase_changes`] takes it as the baseline when the report is made, so
/// that what changes while the scan runs is noticed afterwards.
pub fn begin_look(options: &ScanOptions) {
    let current = watch(options);
    with_watcher(|watcher| watcher.begin(current));
}

/// Tells the watcher what an action the user asked for is about to
/// change. Called by the engine itself when it hands such an action to the
/// mod manager.
pub fn announce_changes(announced: Announced) {
    with_watcher(|watcher| watcher.announce(announced, Instant::now()));
}

/// Tells the watcher that the action that announced `announced` is over:
/// `took_effect` if the mod manager took the request, else nothing is going
/// to change and the announcement is withdrawn.
pub fn finish_announced(announced: Announced, took_effect: bool) {
    with_watcher(|watcher| watcher.finish(announced, took_effect, Instant::now()));
}

/// Whether the link says the mod manager is deploying right now (extension
/// 0.13.0 and later write it while Vortex deploys; an older one never does,
/// and only the quiet before a change is acted on protects then).
fn link_deploying() -> bool {
    let Some(dir) = crate::actions::default_link_dir() else {
        return false;
    };
    mallet_source_vortex::link::Link::new(dir).deploying()
}

// ---------------------------------------------------------------------
// Looking at the setup

/// What `options` describe looks like now, by source.
pub(crate) fn watch(options: &ScanOptions) -> Watch {
    let mut hashers: BTreeMap<ChangeSource, std::collections::hash_map::DefaultHasher> =
        BTreeMap::new();
    let mut add =
        |source: ChangeSource, item: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| {
            item(hashers.entry(source).or_default());
        };
    let game = options.game().ok();
    for location in settings::planned_locations(options) {
        let path = PathBuf::from(&location.path);
        match location.role {
            LocationRole::GameDir => {
                let data = locate::data_dir(&path);
                let (data_dir, patches) = data_dir_listing(&data);
                add(ChangeSource::DataDir, &|hasher| data_dir.hash(hasher));
                add(ChangeSource::Patches, &|hasher| patches.hash(hasher));
                if let Some(game) = game {
                    let install = locate::install_dir(game, &path);
                    for (folder, _) in game.unreal_pak_folders() {
                        let stamp = stamp(&install.join(folder));
                        add(ChangeSource::DataDir, &|hasher| stamp.hash(hasher));
                    }
                }
            }
            LocationRole::PluginList => {
                let digest = content_digest(&path);
                add(ChangeSource::PluginList, &|hasher| digest.hash(hasher));
            }
            LocationRole::ExtenderLog => {
                let digest = content_digest(&path);
                add(ChangeSource::ExtenderLog, &|hasher| digest.hash(hasher));
            }
            LocationRole::DeploymentManifest => {
                let digest = content_digest(&path);
                add(ChangeSource::Deployment, &|hasher| digest.hash(hasher));
            }
            LocationRole::Masterlist => {
                let stamp = stamp(&path);
                add(ChangeSource::Masterlist, &|hasher| stamp.hash(hasher));
            }
            LocationRole::ModStaging if !location.path.is_empty() => {
                let stamp = stamp(&path);
                add(ChangeSource::Staging, &|hasher| stamp.hash(hasher));
            }
            LocationRole::ManagerInstance | LocationRole::ManagerMods => {
                let stamp = stamp(&path);
                add(ChangeSource::ManagerFiles, &|hasher| stamp.hash(hasher));
            }
            // The state is read from both of its files below; downloads,
            // the unpacker and crash reports do not change what a report
            // says.
            _ => {}
        }
    }
    for path in managers::watched_files(options) {
        let stamp = stamp(&path);
        add(ChangeSource::ManagerFiles, &|hasher| stamp.hash(hasher));
    }
    let game_id = options.game_id();
    // Only the file a scan would read: the link's copy while it is the
    // newer, else the backup. Both together would make a mod's install
    // show twice, once now and once when the hourly backup catches up.
    if let Some((path, _)) = installers::planned_state(options) {
        let (mods, records) = state_digests(&path, game_id);
        add(ChangeSource::ModSet, &|hasher| mods.hash(hasher));
        add(ChangeSource::ManagerRecords, &|hasher| records.hash(hasher));
    }
    hashers
        .into_iter()
        .map(|(source, hasher)| (source, format!("{:016x}", hasher.finish())))
        .collect()
}

/// What lies directly in the data directory, and apart from it the files
/// of Mod Mallet's patches: names, and size and time of files.
fn data_dir_listing(data: &Path) -> (Vec<String>, Vec<String>) {
    let mut others = Vec::new();
    let mut patches = Vec::new();
    for entry in std::fs::read_dir(data).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            others.push(format!("{name}/"));
            continue;
        }
        let line = format!("{name}:{}:{}", meta.len(), seconds(meta.modified().ok()));
        if swap::is_swap_file(&name) {
            patches.push(line);
        } else {
            others.push(line);
        }
    }
    others.sort();
    patches.sort();
    (others, patches)
}

fn seconds(time: Option<SystemTime>) -> u128 {
    time.and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_millis())
}

/// A file's or folder's size and time of change, or a note that it is not
/// there.
fn stamp(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => format!("{}:{}", meta.len(), seconds(meta.modified().ok())),
        Err(_) => "missing".to_owned(),
    }
}

/// What a file's content hashes to, read again only when its size or time
/// of change differ from the last look: a file rewritten with the same
/// content (Vortex does it for its deployment list and plugin list) looks
/// the same.
fn content_digest(path: &Path) -> String {
    static KNOWN: Mutex<Option<HashMap<PathBuf, (String, String)>>> = Mutex::new(None);
    let stamp = stamp(path);
    if let Ok(known) = KNOWN.lock()
        && let Some((known_stamp, digest)) = known.as_ref().and_then(|known| known.get(path))
        && *known_stamp == stamp
    {
        return digest.clone();
    }
    let digest = match std::fs::read(path) {
        Ok(bytes) => digest_of(&bytes),
        Err(_) => "missing".to_owned(),
    };
    if let Ok(mut known) = KNOWN.lock() {
        known
            .get_or_insert_with(HashMap::new)
            .insert(path.to_path_buf(), (stamp, digest.clone()));
    }
    digest
}

/// A number that stands for `text`.
pub(crate) fn digest(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn digest_of(bytes: &[u8]) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The two texts that tell Vortex's state apart: the one for which mods
/// are installed and switched on, the other for what is recorded about
/// them (versions, tools). Both ignore when the state was written, and
/// what Vortex keeps in its state besides.
fn state_digests(path: &Path, game: &str) -> (String, String) {
    type Kept = HashMap<PathBuf, (String, (String, String))>;
    static KNOWN: Mutex<Option<Kept>> = Mutex::new(None);
    let stamp = stamp(path);
    if let Ok(known) = KNOWN.lock()
        && let Some((known_stamp, digests)) = known.as_ref().and_then(|known| known.get(path))
        && *known_stamp == stamp
    {
        return digests.clone();
    }
    let digests = match std::fs::read(path) {
        Ok(bytes) => digests_of_state(&bytes, game),
        Err(_) => ("missing".to_owned(), "missing".to_owned()),
    };
    if let Ok(mut known) = KNOWN.lock() {
        known
            .get_or_insert_with(HashMap::new)
            .insert(path.to_path_buf(), (stamp, digests.clone()));
    }
    digests
}

/// What the text of a state of Vortex says, as the two digests of
/// [`state_digests`]. A text that is not a state counts as one set of
/// mods with no records, so that its change is read as a mod being
/// installed.
pub(crate) fn digests_of_state(bytes: &[u8], game: &str) -> (String, String) {
    let Ok(state) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return (digest_of(bytes), String::new());
    };
    let null = serde_json::Value::Null;
    let at = |path: &[&str]| {
        path.iter()
            .try_fold(&state, |value, key| value.get(*key))
            .unwrap_or(&null)
    };
    let profile = at(&["settings", "profiles", "lastActiveProfile", game])
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mods = at(&["persistent", "mods", game]);
    let mut installed: BTreeMap<String, String> = BTreeMap::new();
    let mut records: BTreeMap<String, String> = BTreeMap::new();
    for (id, installed_mod) in mods.as_object().into_iter().flatten() {
        installed.insert(
            id.clone(),
            format!(
                "{}|{}",
                installed_mod.get("installationPath").unwrap_or(&null),
                installed_mod.get("archiveId").unwrap_or(&null)
            ),
        );
        let attributes = installed_mod.get("attributes").unwrap_or(&null);
        let kept: BTreeMap<&str, &serde_json::Value> = RECORDED_ATTRIBUTES
            .iter()
            .filter_map(|name| Some((*name, attributes.get(*name)?)))
            .collect();
        records.insert(id.clone(), format!("{kept:?}"));
    }
    let switched: BTreeMap<String, bool> = at(&["persistent", "profiles", &profile, "modState"])
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, entry)| {
            (
                id.clone(),
                entry.get("enabled").and_then(serde_json::Value::as_bool) == Some(true),
            )
        })
        .collect();
    let tools = at(&["settings", "gameMode", "discovered", game, "tools"]).to_string();
    let downloads = at(&["settings", "downloads", "path"]).to_string();
    (
        digest_of(format!("{profile}|{installed:?}|{switched:?}").as_bytes()),
        digest_of(format!("{records:?}|{tools}|{downloads}").as_bytes()),
    )
}

/// The attributes of a mod the link passes on, besides what tells which
/// mod it is.
const RECORDED_ATTRIBUTES: &[&str] = &[
    "customFileName",
    "logicalFileName",
    "modName",
    "name",
    "installerChoices",
    "version",
    "newestVersion",
    "author",
    "homepage",
    "source",
    "downloadGame",
    "modId",
];

// ---------------------------------------------------------------------
// Reading parts again

/// What the last scan of this run kept, to build a re-check on.
struct Retained {
    /// Which setup it is of.
    key: String,
    report: ScanReport,
    facts: Facts,
    by_analysis: Vec<(String, Vec<Finding>)>,
}

static RETAINED: Mutex<Option<Retained>> = Mutex::new(None);

/// A text that tells setups apart: the scan options.
pub(crate) fn key_of(options: &ScanOptions) -> String {
    format!("{options:?}")
}

/// Keeps what a scan made, for a re-check to build on.
pub(crate) fn retain(
    key: String,
    report: &ScanReport,
    facts: Facts,
    by_analysis: Vec<(String, Vec<Finding>)>,
) {
    if let Ok(mut kept) = RETAINED.lock() {
        *kept = Some(Retained {
            key,
            report: report.clone(),
            facts,
            by_analysis,
        });
    }
}

/// Reads `parts` of the last scan's report again and returns the new
/// report; with `cache_path`, it is also kept as the last report. Nothing
/// else is read: the plugins, archives, meshes and models of the facts are
/// those of the last scan.
///
/// # Errors
///
/// [`EngineError::NothingToRecheck`] if no scan of this setup was made in
/// this run of the program: the caller scans in full then. The same if
/// something the parts read cannot be read.
pub fn recheck(
    options: &ScanOptions,
    cache_path: Option<&Path>,
    parts: &[RecheckPart],
    progress: &Progress<'_>,
) -> Result<ScanReport, EngineError> {
    let started = Instant::now();
    begin_look(options);
    let taken = RETAINED.lock().ok().and_then(|mut kept| {
        if kept
            .as_ref()
            .is_some_and(|known| known.key == key_of(options))
        {
            kept.take()
        } else {
            None
        }
    });
    let Some(retained) = taken else {
        return Err(EngineError::NothingToRecheck);
    };
    // Whatever happens, what was kept is put back.
    let mut working = retained;
    let mut store = match cache_path {
        Some(path) => Some(crate::open_store(&crate::game_cache_path(
            path,
            options.game()?,
        ))?),
        None => None,
    };
    let result = recheck_in(options, &mut working, parts, store.as_ref(), progress);
    let report = working.report.clone();
    if let Ok(mut kept) = RETAINED.lock() {
        *kept = Some(working);
    }
    let reread = result?;
    if let Some(store) = store.as_mut() {
        progress.step(ScanStep::Saving);
        store.save_scan(&report)?;
    }
    tracing::info!(
        reread = ?reread,
        findings = report.findings.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "re-checked the setup"
    );
    Ok(report)
}

/// What the mod manager said when asked again.
struct Asked {
    game: mallet_game_bethesda::Game,
    game_dir: PathBuf,
    local_dir: Option<PathBuf>,
    mods: Box<dyn mallet_core::ModSource>,
    installers: Vec<mallet_core::facts::InstallerFacts>,
    mod_infos: Vec<mallet_core::ModInfo>,
    installed_patch: Option<mallet_core::InstalledPatch>,
    object_swapper: bool,
    /// Where the game sees plugins besides its data directory.
    virtual_data: mallet_game_bethesda::ingest::VirtualData,
    /// The options with what the mod manager adds, if it adds any.
    effective: Option<ScanOptions>,
}

/// Reads `parts` again into `working`. Returns what was read.
fn recheck_in(
    options: &ScanOptions,
    working: &mut Retained,
    parts: &[RecheckPart],
    store: Option<&Store>,
    progress: &Progress<'_>,
) -> Result<Vec<&'static str>, EngineError> {
    let want_plugins = parts.contains(&RecheckPart::Plugins);
    let want_manager = parts.contains(&RecheckPart::Manager) || want_plugins;
    if !want_manager && !parts.contains(&RecheckPart::Patches) {
        return Ok(Vec::new());
    }
    progress.step(ScanStep::Mods);
    let asked = ask_manager(options, store)?;
    let mut reread = Vec::new();
    if want_plugins {
        reread_plugins(options, working, &asked)?;
        reread.push("load order");
        reread.push("LOOT's rules");
    }
    if want_manager {
        reread.extend(reread_manager(options, working, asked, progress)?);
    } else {
        reread.extend(reread_patches(working, asked, progress));
    }
    Ok(reread)
}

/// Whether `active`, the plugins the load order names now, are the plugins
/// of `facts` in the same order: those the last scan could not read are
/// skipped on both sides. A plugin that is new, gone or moved changes
/// what the facts are.
pub(crate) fn same_plugins(facts: &Facts, active: &[String]) -> bool {
    let lower = |name: &str| name.to_lowercase();
    let known: BTreeSet<String> = facts
        .plugins
        .iter()
        .map(|plugin| lower(&plugin.name))
        .collect();
    let unreadable: BTreeSet<String> = facts
        .unreadable
        .iter()
        .map(|file| lower(file.path.file_name()))
        .collect();
    let mut seen = Vec::new();
    for name in active {
        let name = lower(name);
        if known.contains(&name) {
            seen.push(name);
        } else if !unreadable.contains(&name) {
            return false;
        }
    }
    seen.len() == facts.plugins.len()
        && seen
            .iter()
            .zip(&facts.plugins)
            .all(|(seen, plugin)| *seen == lower(&plugin.name))
}

/// The load order and LOOT's rules, read again. Only if the same plugins
/// are active in the same order: the facts about their records, archives
/// and meshes are then still right, and the rules are applied to them
/// anew. Otherwise the re-check ends and the shell scans in full.
fn reread_plugins(
    options: &ScanOptions,
    working: &mut Retained,
    asked: &Asked,
) -> Result<(), EngineError> {
    let active: Vec<String> = mallet_game_bethesda::ingest::active_plugin_files_in(
        asked.game,
        &asked.game_dir,
        asked.local_dir.as_deref(),
        &asked.virtual_data,
    )
    .into_iter()
    .map(|(name, _)| name)
    .collect();
    if !same_plugins(&working.facts, &active) {
        tracing::info!("the active plugins changed: the setup is scanned in full");
        return Err(EngineError::PluginsChanged);
    }
    let effective = asked.effective.as_ref().unwrap_or(options);
    working.facts.knowledge = crate::knowledge::read(
        effective,
        asked.game,
        &asked.game_dir,
        &working.facts.plugins,
        &mut Vec::new(),
    );
    Ok(())
}

/// Asks the mod manager again, and reads the patches in the game.
fn ask_manager(options: &ScanOptions, store: Option<&Store>) -> Result<Asked, EngineError> {
    let game = options.game()?;
    let (game_dir, _) = options
        .located_game_dir()
        .ok_or(EngineError::GameNotFound)?;
    let mut locations = Vec::new();
    let manager = managers::ScanManager::read(options, game, &mut locations);
    let virtual_data = manager.virtual_data();
    let effective = manager.scan_options(options);
    let scan_options = effective.as_ref().unwrap_or(options);
    let (mods, installers, mod_infos) =
        manager.into_parts(scan_options, &game_dir, store, &mut locations)?;
    let installed_patch = game
        .has_object_swapper()
        .then(|| crate::installed_patch(&game_dir, &virtual_data, mods.as_ref()))
        .flatten();
    let object_swapper = crate::object_swapper_installed(game, &game_dir, &virtual_data);
    Ok(Asked {
        game,
        game_dir,
        local_dir: scan_options.local_dir.clone(),
        mods,
        installers,
        mod_infos,
        installed_patch,
        object_swapper,
        virtual_data,
        effective,
    })
}

/// What the mod manager says, and everything the analyses derive from it,
/// over the facts of the last scan.
fn reread_manager(
    options: &ScanOptions,
    working: &mut Retained,
    asked: Asked,
    progress: &Progress<'_>,
) -> Result<Vec<&'static str>, EngineError> {
    // A deployment can add, remove or replace files in the data folder or
    // archives; what the kept facts say of files would then be wrong, and
    // only a scan in full reads them.
    if files_changed(&working.facts, &asked) {
        tracing::info!("the files of the game changed: the setup is scanned in full");
        return Err(EngineError::PluginsChanged);
    }
    working.facts.extender = crate::read_extender(
        asked.effective.as_ref().unwrap_or(options),
        asked.game,
        &asked.game_dir,
        &asked.virtual_data,
    )?;
    // The files the 3D views read may differ now.
    crate::forget_setup_reads();
    crate::apply_manager_facts(
        &mut working.facts,
        asked.game,
        &asked.game_dir,
        asked.local_dir.as_deref(),
        asked.mods.as_ref(),
        asked.installers,
    );
    working.facts.versions.newer_versions = asked
        .mod_infos
        .iter()
        .filter_map(|info| Some((info.mod_ref.id.clone(), info.newer_version.clone()?)))
        .collect();
    working.facts.hidden_objects = crate::walkways::hidden_by(asked.installed_patch.as_ref());
    progress.step(ScanStep::Checking);
    let analysed = crate::analyse(
        asked.game,
        &asked.game_dir,
        &working.facts,
        asked.mods.as_ref(),
        &asked.mod_infos,
    );
    let snapshot = mallet_analysis::versions::snapshot(&working.facts);
    let report = &mut working.report;
    report.scanned_at = crate::now();
    report.installers_checked = crate::count(working.facts.installers.len());
    report.unreal_paks = crate::unreal::paks(asked.game, &asked.game_dir, &asked.mod_infos);
    report
        .switched_off_plugins
        .clone_from(&working.facts.switched_off_plugins);
    report.mods = asked.mod_infos;
    report.installed_patch = asked.installed_patch;
    report.object_swapper = asked.object_swapper;
    report.versions = snapshot;
    report.extender_plugins_checked = match crate::read_plugins(&working.facts) {
        0 => working
            .facts
            .extender
            .as_ref()
            .map_or(0, |extender| crate::count(extender.plugins.len())),
        read => read,
    };
    report.findings = analysed.findings;
    report.version_changes = analysed.version_changes;
    report.map = analysed.map;
    report.duels = analysed.duels;
    report.path_conflicts = analysed.path_conflicts;
    report.path_stacks = analysed.path_stacks;
    report.unlaid_paths = analysed.unlaid_paths;
    report.door_merges_refused = analysed.door_merges_refused;
    report.load_order = analysed.load_order;
    report.missing_masters = analysed.missing_masters;
    report.trouble = analysed.trouble;
    working.by_analysis = analysed.by_analysis;
    Ok(vec![
        "mods",
        "deployment",
        "installers",
        "findings",
        "duels",
    ])
}

/// Whether the files the game sees in its data folder, the loose ones and
/// the archives it loads, are not those of the kept facts.
fn files_changed(facts: &Facts, asked: &Asked) -> bool {
    let Some((loose, archives)) = mallet_game_bethesda::ingest::file_lists_in(
        asked.game,
        &asked.game_dir,
        asked.local_dir.as_deref(),
        &asked.virtual_data,
    ) else {
        return true;
    };
    let now: BTreeSet<&mallet_core::GamePath> = loose.iter().collect();
    let before: BTreeSet<&mallet_core::GamePath> = facts.loose_files.iter().collect();
    if now != before {
        return true;
    }
    // Archives the last scan could not read are not among its facts.
    let unreadable: BTreeSet<&mallet_core::GamePath> =
        facts.unreadable.iter().map(|file| &file.path).collect();
    let loaded: Vec<&mallet_core::GamePath> = archives
        .iter()
        .filter(|path| !unreadable.contains(path))
        .collect();
    let kept: Vec<&mallet_core::GamePath> =
        facts.archives.iter().map(|archive| &archive.path).collect();
    loaded != kept
}

/// The patches in the game, and the findings about the objects they hide
/// if those are not the same as before.
fn reread_patches(
    working: &mut Retained,
    asked: Asked,
    progress: &Progress<'_>,
) -> Vec<&'static str> {
    let hidden = crate::walkways::hidden_by(asked.installed_patch.as_ref());
    let report = &mut working.report;
    report.installed_patch = asked.installed_patch;
    report.object_swapper = asked.object_swapper;
    report.scanned_at = crate::now();
    let mut reread = vec!["patches"];
    if working.facts.hidden_objects == hidden {
        return reread;
    }
    working.facts.hidden_objects = hidden;
    progress.step(ScanStep::Checking);
    let context = mallet_analysis::Context::new(&working.facts, asked.mods.as_ref());
    let again =
        mallet_analysis::run_each(&context, Some(mallet_analysis::DEPEND_ON_HIDDEN_OBJECTS));
    for (id, list) in again {
        match working
            .by_analysis
            .iter_mut()
            .find(|(known, _)| known == id)
        {
            Some((_, kept)) => *kept = list,
            None => working.by_analysis.push((id.to_owned(), list)),
        }
    }
    let findings =
        mallet_analysis::in_report_order(working.by_analysis.iter().map(|(_, list)| list.clone()));
    report.version_changes = working
        .facts
        .versions
        .changes
        .clone()
        .map(|changes| mallet_analysis::versions::with_unfit(changes, &findings));
    report.duels = crate::script_owners::duels(&findings, &context, &asked.game_dir);
    report.findings = findings;
    reread.push("findings about hidden objects");
    reread
}

/// What the checks of the places between mods depend on, as one text:
/// the plugins, what lies in the data directory, the patches, the mods
/// and what the mod manager deployed. The records of the mod manager
/// (versions, tools) and the script extender's log do not matter to them.
pub(crate) fn paths_fingerprint(options: &ScanOptions) -> String {
    watch(options)
        .into_iter()
        .filter(|(source, _)| {
            !matches!(
                source,
                ChangeSource::ManagerRecords | ChangeSource::ExtenderLog | ChangeSource::Masterlist
            )
        })
        .map(|(source, digest)| format!("{source:?}={digest}"))
        .collect::<Vec<_>>()
        .join("|")
}

/// Text the window kept about the setup in the cache at `cache_path`, if
/// the setup still looks as it did when it was kept: what was measured of
/// the places, for example, which takes a while to measure again (ADR
/// 0120).
pub fn kept_text(
    options: &ScanOptions,
    cache_path: Option<&Path>,
    namespace: &str,
    key: &str,
) -> Option<String> {
    let fingerprint = paths_fingerprint(options);
    let key = format!("{}|{key}", options.game_id());
    crate::thumbnail::with_cache(cache_path, |store| {
        store
            .cached_text(&format!("kept-{namespace}"), &key, &fingerprint)
            .ok()
            .flatten()
    })
    .flatten()
}

/// Keeps `value` for [`kept_text`], for as long as the setup looks as it does
/// now.
pub fn keep_text(
    options: &ScanOptions,
    cache_path: Option<&Path>,
    namespace: &str,
    key: &str,
    value: &str,
) {
    let fingerprint = paths_fingerprint(options);
    let key = format!("{}|{key}", options.game_id());
    crate::thumbnail::with_cache(cache_path, |store| {
        if let Err(error) =
            store.cache_text(&format!("kept-{namespace}"), &key, &fingerprint, value)
        {
            tracing::warn!(%error, "what the window kept could not be stored");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChangeSource::{DataDir, Deployment, ManagerRecords, ModSet, Patches, PluginList, Staging};

    fn look(entries: &[(ChangeSource, &str)]) -> Watch {
        entries
            .iter()
            .map(|(source, text)| (*source, (*text).to_owned()))
            .collect()
    }

    fn base() -> Watch {
        look(&[
            (PluginList, "a"),
            (ModSet, "a"),
            (ManagerRecords, "a"),
            (Deployment, "a"),
            (DataDir, "a"),
            (Patches, "a"),
            (Staging, "a"),
        ])
    }

    fn with(source: ChangeSource, text: &str) -> Watch {
        let mut look = base();
        look.insert(source, text.to_owned());
        look
    }

    fn targeted(parts: &[RecheckPart]) -> RecheckPlan {
        RecheckPlan::Targeted {
            parts: parts.to_vec(),
        }
    }

    #[test]
    fn nothing_changed_reads_nothing() {
        let decision = decide(&base(), &base(), &[]);
        assert_eq!(decision.plan, RecheckPlan::Nothing);
        assert_eq!(decision.changed.len(), 0);
    }

    #[test]
    fn a_changed_patch_reads_only_the_patches() {
        let decision = decide(&base(), &with(Patches, "b"), &[]);
        assert_eq!(decision.plan, targeted(&[RecheckPart::Patches]));
        assert_eq!(decision.changed, vec![Patches]);
    }

    #[test]
    fn a_deployment_or_new_records_read_what_the_manager_says() {
        for source in [Deployment, ManagerRecords] {
            assert_eq!(
                decide(&base(), &with(source, "b"), &[]).plan,
                targeted(&[RecheckPart::Manager])
            );
        }
    }

    #[test]
    fn the_patches_and_the_manager_are_both_read_when_both_changed() {
        let mut after = with(Patches, "b");
        after.insert(Deployment, "b".to_owned());
        assert_eq!(
            decide(&base(), &after, &[]).plan,
            targeted(&[RecheckPart::Patches, RecheckPart::Manager])
        );
    }

    #[test]
    fn what_changes_the_facts_scans_everything() {
        for source in [ModSet, DataDir, Staging] {
            assert_eq!(
                decide(&base(), &with(source, "b"), &[]).plan,
                RecheckPlan::Full,
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_changed_plugin_list_or_masterlist_reads_the_plugins_again() {
        for source in [PluginList, ChangeSource::Masterlist] {
            assert_eq!(
                decide(&base(), &with(source, "b"), &[]).plan,
                targeted(&[RecheckPart::Plugins]),
                "{source:?}"
            );
        }
    }

    #[test]
    fn one_change_that_needs_a_scan_makes_the_rest_a_scan_too() {
        let mut after = with(Patches, "b");
        after.insert(ModSet, "b".to_owned());
        assert_eq!(decide(&base(), &after, &[]).plan, RecheckPlan::Full);
    }

    #[test]
    fn a_mod_the_patch_is_installed_as_is_not_a_mod_installed_by_hand() {
        let mut after = with(ModSet, "b");
        after.insert(Staging, "b".to_owned());
        after.insert(Patches, "b".to_owned());
        let allowed = Announced::PatchInstalled.allows();
        assert_eq!(
            decide(&base(), &after, allowed).plan,
            targeted(&[RecheckPart::Patches, RecheckPart::Manager])
        );
        // The same change unannounced is a mod being installed.
        assert_eq!(decide(&base(), &after, &[]).plan, RecheckPlan::Full);
    }

    #[test]
    fn a_file_override_moving_a_top_level_file_is_announced_only_as_such() {
        let after = with(DataDir, "b");
        let top = Announced::FileOverrides { top_level: true }.allows();
        let nested = Announced::FileOverrides { top_level: false }.allows();
        assert_eq!(
            decide(&base(), &after, top).plan,
            targeted(&[RecheckPart::Manager])
        );
        assert_eq!(decide(&base(), &after, nested).plan, RecheckPlan::Full);
    }

    #[test]
    fn an_announced_file_override_changes_the_deployment_and_nothing_else() {
        // What picking a winner of an asset duel does: Vortex's list of
        // deployed files changes. Nothing needs a scan.
        let allowed = Announced::FileOverrides { top_level: false }.allows();
        let mut after = with(Deployment, "b");
        after.insert(ManagerRecords, "b".to_owned());
        assert_eq!(
            decide(&base(), &after, allowed).plan,
            targeted(&[RecheckPart::Manager])
        );
    }

    fn start() -> Instant {
        Instant::now()
    }

    #[test]
    fn a_change_is_reported_when_it_has_been_quiet_for_the_settling_time() {
        let t0 = start();
        let mut watcher = Watcher::default();
        assert_eq!(watcher.poll(base(), t0, false), WatchPoll::Idle);
        let changed = with(Deployment, "b");
        assert_eq!(
            watcher.poll(changed.clone(), t0, false),
            WatchPoll::Settling
        );
        assert_eq!(
            watcher.poll(changed.clone(), t0 + Duration::from_secs(4), false),
            WatchPoll::Settling
        );
        assert_eq!(
            watcher.poll(changed, t0 + SETTLE, false),
            WatchPoll::Due {
                plan: targeted(&[RecheckPart::Manager]),
                changed: vec![Deployment],
            }
        );
    }

    #[test]
    fn a_change_that_goes_on_starts_the_waiting_again() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        watcher.poll(with(Deployment, "b"), t0, false);
        // Still changing four seconds later: the clock starts again.
        let later = t0 + Duration::from_secs(4);
        assert_eq!(
            watcher.poll(with(Deployment, "c"), later, false),
            WatchPoll::Settling
        );
        assert_eq!(
            watcher.poll(with(Deployment, "c"), later + Duration::from_secs(4), false),
            WatchPoll::Settling
        );
        assert!(matches!(
            watcher.poll(with(Deployment, "c"), later + SETTLE, false),
            WatchPoll::Due { .. }
        ));
    }

    #[test]
    fn while_the_manager_deploys_nothing_is_due() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        let changed = with(Deployment, "b");
        assert_eq!(watcher.poll(changed.clone(), t0, true), WatchPoll::Settling);
        // Long after, but still deploying.
        let later = t0 + Duration::from_secs(60);
        assert_eq!(
            watcher.poll(changed.clone(), later, true),
            WatchPoll::Settling
        );
        // It stops: the quiet time is counted from there.
        assert_eq!(
            watcher.poll(changed.clone(), later, false),
            WatchPoll::Settling
        );
        assert!(matches!(
            watcher.poll(changed, later + SETTLE, false),
            WatchPoll::Due { .. }
        ));
    }

    #[test]
    fn a_due_change_is_told_once_and_taken_as_known_after_the_check() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        let changed = with(Patches, "b");
        watcher.poll(changed.clone(), t0, false);
        let due = t0 + SETTLE;
        assert!(matches!(
            watcher.poll(changed.clone(), due, false),
            WatchPoll::Due { .. }
        ));
        // The shell is busy with it: asking again says nothing new.
        assert_eq!(watcher.poll(changed.clone(), due, false), WatchPoll::Idle);
        // When the check ends, the setup as it is now is the baseline.
        watcher.rebase(changed.clone());
        assert_eq!(watcher.poll(changed, due, false), WatchPoll::Idle);
    }

    #[test]
    fn what_changes_during_a_check_is_noticed_after_it() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        let first = with(Patches, "b");
        watcher.poll(first.clone(), t0, false);
        assert!(matches!(
            watcher.poll(first.clone(), t0 + SETTLE, false),
            WatchPoll::Due { .. }
        ));
        // The check ran; meanwhile the deployment changed too.
        let second = {
            let mut look = first.clone();
            look.insert(Deployment, "b".to_owned());
            look
        };
        watcher.rebase(first);
        let t1 = t0 + Duration::from_secs(30);
        assert_eq!(watcher.poll(second.clone(), t1, false), WatchPoll::Settling);
        assert!(matches!(
            watcher.poll(second, t1 + SETTLE, false),
            WatchPoll::Due { .. }
        ));
    }

    #[test]
    fn a_change_that_does_not_matter_is_never_reported() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        // Something outside the sources appears and goes again.
        assert_eq!(watcher.poll(base(), t0 + SETTLE, false), WatchPoll::Idle);
    }

    #[test]
    fn announced_changes_last_until_they_expire() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        watcher.announce(Announced::PatchInstalled, t0);
        let installed = {
            let mut look = with(ModSet, "b");
            look.insert(Patches, "b".to_owned());
            look
        };
        watcher.poll(installed.clone(), t0, false);
        assert_eq!(
            watcher.poll(installed.clone(), t0 + SETTLE, false),
            WatchPoll::Due {
                plan: targeted(&[RecheckPart::Patches, RecheckPart::Manager]),
                changed: vec![ModSet, Patches],
            }
        );
        // Not used up: what it explains may come in steps.
        assert_eq!(watcher.announced.len(), 1);
        watcher.rebase(base());
        watcher.poll(installed.clone(), t0, false);
        assert!(matches!(
            watcher.poll(installed, t0 + SETTLE, false),
            WatchPoll::Due {
                plan: RecheckPlan::Targeted { .. },
                ..
            }
        ));
        // An announcement nobody acted on runs out.
        let long_after = t0 + EXPECTED_FOR + Duration::from_secs(1);
        watcher.poll(base(), long_after, false);
        assert_eq!(watcher.announced.len(), 0);
    }

    #[test]
    fn a_deployment_after_the_records_is_still_explained_by_the_announcement() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        watcher.announce(Announced::FileOverrides { top_level: true }, t0);
        let records = with(ManagerRecords, "b");
        watcher.poll(records.clone(), t0, false);
        assert!(matches!(
            watcher.poll(records.clone(), t0 + SETTLE, false),
            WatchPoll::Due {
                plan: RecheckPlan::Targeted { .. },
                ..
            }
        ));
        watcher.rebase(records.clone());
        let mut moved = records;
        moved.insert(DataDir, "b".to_owned());
        let t1 = t0 + Duration::from_secs(120);
        watcher.poll(moved.clone(), t1, false);
        assert!(matches!(
            watcher.poll(moved, t1 + SETTLE, false),
            WatchPoll::Due {
                plan: RecheckPlan::Targeted { .. },
                ..
            }
        ));
    }

    #[test]
    fn a_check_takes_the_look_from_before_it_read_as_its_baseline() {
        let t0 = start();
        let mut watcher = Watcher::default();
        watcher.poll(base(), t0, false);
        let before = with(Deployment, "b");
        watcher.begin(before);
        // Meanwhile Vortex deployed again.
        let during = with(Deployment, "c");
        watcher.rebase(during.clone());
        watcher.poll(during.clone(), t0, false);
        assert!(matches!(
            watcher.poll(during, t0 + SETTLE, false),
            WatchPoll::Due { .. }
        ));
    }

    #[test]
    fn a_changed_extender_log_is_read_again_with_the_managers_part() {
        let decision = decide(&base(), &with(ChangeSource::ExtenderLog, "b"), &[]);
        assert_eq!(decision.plan, targeted(&[RecheckPart::Manager]));
    }

    #[test]
    fn a_failed_action_withdraws_its_announcement_and_a_taken_one_runs_out_sooner() {
        let t0 = start();
        let mut watcher = Watcher::default();
        let overrides = Announced::FileOverrides { top_level: false };
        watcher.announce(overrides, t0);
        watcher.announce(Announced::PatchInstalled, t0);
        // The mod manager was not running: nothing is going to change.
        watcher.finish(Announced::PatchInstalled, false, t0);
        assert_eq!(watcher.announced.len(), 1);
        // It took the other: a deployment is waited for, but not for ten
        // minutes.
        watcher.finish(overrides, true, t0 + Duration::from_secs(20));
        watcher.poll(base(), t0 + Duration::from_secs(19) + EXPECTED_AFTER, false);
        assert_eq!(watcher.announced.len(), 1);
        watcher.poll(base(), t0 + Duration::from_secs(20) + EXPECTED_AFTER, false);
        assert_eq!(watcher.announced.len(), 0);
        // Finishing what was never announced does nothing.
        watcher.finish(overrides, false, t0);
    }

    fn plugin(name: &str) -> mallet_core::facts::PluginFacts {
        mallet_core::facts::PluginFacts {
            name: name.to_owned(),
            path: mallet_core::GamePath::new(&format!("Data/{name}")),
            masters: Vec::new(),
            npcs: Vec::new(),
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn only_the_same_plugins_in_the_same_order_are_read_again_in_part() {
        let facts = Facts {
            plugins: vec![plugin("A.esp"), plugin("B.esp")],
            unreadable: vec![mallet_core::facts::UnreadableFile {
                path: mallet_core::GamePath::new("Data/Broken.esp"),
                reason: "x".to_owned(),
            }],
            ..Facts::default()
        };
        assert!(same_plugins(&facts, &names(&["A.esp", "B.esp"])));
        // Case does not matter; a plugin the last scan could not read is
        // not one that is new.
        assert!(same_plugins(
            &facts,
            &names(&["a.ESP", "Broken.esp", "B.esp"])
        ));
        assert!(!same_plugins(&facts, &names(&["B.esp", "A.esp"])));
        assert!(!same_plugins(&facts, &names(&["A.esp"])));
        assert!(!same_plugins(&facts, &names(&["A.esp", "B.esp", "C.esp"])));
        assert!(!same_plugins(&facts, &names(&["A.esp", "C.esp"])));
    }

    #[test]
    fn a_state_that_is_newer_in_the_backup_than_the_link_does_not_look_changed() {
        // Only the file a scan reads is compared: when the hourly backup
        // catches up with the same content, nothing changes.
        let root = tempfile::tempdir().unwrap();
        let options = setup(root.path());
        let before = watch(&options);
        std::fs::write(root.path().join("state.json"), state(99, true, "1.0")).unwrap();
        assert_eq!(watch(&options), before);
    }

    // -- The state of Vortex

    fn state(written_at: u64, enabled: bool, version: &str) -> String {
        format!(
            r#"{{"writtenAt":{written_at},"settings":{{"profiles":{{"lastActiveProfile":{{"skyrimse":"p"}}}},
            "downloads":{{"path":"d"}},"gameMode":{{"discovered":{{"skyrimse":{{"tools":{{}}}}}}}}}},
            "persistent":{{"profiles":{{"p":{{"modState":{{"m1":{{"enabled":{enabled}}}}}}}}},
            "mods":{{"skyrimse":{{"m1":{{"installationPath":"m1","archiveId":"x",
            "attributes":{{"version":"{version}","lastUpdate":{written_at}}}}}}}}}}}}}"#
        )
    }

    #[test]
    fn when_the_state_was_written_does_not_change_it() {
        let a = digests_of_state(state(1, true, "1.0").as_bytes(), "skyrimse");
        let b = digests_of_state(state(2, true, "1.0").as_bytes(), "skyrimse");
        assert_eq!(a, b);
    }

    #[test]
    fn switching_a_mod_changes_the_mods_and_a_version_only_the_records() {
        let old = digests_of_state(state(1, true, "1.0").as_bytes(), "skyrimse");
        let switched = digests_of_state(state(1, false, "1.0").as_bytes(), "skyrimse");
        assert_ne!(old.0, switched.0);
        assert_eq!(old.1, switched.1);
        let newer = digests_of_state(state(1, true, "1.1").as_bytes(), "skyrimse");
        assert_eq!(old.0, newer.0);
        assert_ne!(old.1, newer.1);
    }

    #[test]
    fn text_that_is_not_a_state_counts_as_other_mods() {
        let a = digests_of_state(b"not json", "skyrimse");
        let b = digests_of_state(b"also not", "skyrimse");
        assert_ne!(a.0, b.0);
    }

    proptest::proptest! {
        #[test]
        fn reading_a_state_never_panics(bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..300)) {
            let _ = digests_of_state(&bytes, "skyrimse");
        }
    }

    // -- A setup on disk

    fn setup(root: &Path) -> ScanOptions {
        let game_dir = root.join("Game");
        let local_dir = root.join("Local");
        std::fs::create_dir_all(game_dir.join("Data")).unwrap();
        std::fs::create_dir_all(&local_dir).unwrap();
        std::fs::write(local_dir.join("plugins.txt"), "*A.esp\n").unwrap();
        std::fs::write(game_dir.join("Data").join("A.esp"), b"x").unwrap();
        std::fs::write(root.join("state.json"), state(1, true, "1.0")).unwrap();
        ScanOptions {
            game_dir: Some(game_dir),
            local_dir: Some(local_dir),
            manager_state: Some(root.join("state.json")),
            ..ScanOptions::default()
        }
    }

    #[test]
    fn a_file_rewritten_with_the_same_content_looks_the_same() {
        let root = tempfile::tempdir().unwrap();
        let options = setup(root.path());
        let before = watch(&options);
        std::thread::sleep(Duration::from_millis(20));
        let plugins = options.local_dir.as_ref().unwrap().join("plugins.txt");
        std::fs::write(&plugins, "*A.esp\n").unwrap();
        std::fs::write(root.path().join("state.json"), state(99, true, "1.0")).unwrap();
        assert_eq!(watch(&options), before);
    }

    #[test]
    fn kept_text_is_returned_while_the_setup_looks_the_same() {
        let root = tempfile::tempdir().unwrap();
        let options = setup(root.path());
        let cache = root.path().join("cache.sqlite");
        let cache = Some(cache.as_path());
        assert_eq!(kept_text(&options, cache, "measured", "survey"), None);
        keep_text(&options, cache, "measured", "survey", "{}");
        assert_eq!(
            kept_text(&options, cache, "measured", "survey").as_deref(),
            Some("{}")
        );
        // What Vortex does on its own changes nothing.
        std::fs::write(root.path().join("state.json"), state(7, true, "1.0")).unwrap();
        assert!(kept_text(&options, cache, "measured", "survey").is_some());
        // A new plugin does.
        std::fs::write(
            options.game_dir.clone().unwrap().join("Data").join("B.esp"),
            b"y",
        )
        .unwrap();
        assert_eq!(kept_text(&options, cache, "measured", "survey"), None);
    }

    #[test]
    fn the_fingerprint_of_the_setup_ignores_when_the_state_was_written() {
        let root = tempfile::tempdir().unwrap();
        let options = setup(root.path());
        let state_file = root.path().join("state.json");
        let before = crate::setup_fingerprint(&options);
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&state_file, state(500, true, "1.0")).unwrap();
        assert_eq!(crate::setup_fingerprint(&options), before);
        assert!(!crate::setup_changed_since(&options, seconds_now() + 60));
        std::fs::write(&state_file, state(500, false, "1.0")).unwrap();
        assert_ne!(crate::setup_fingerprint(&options), before);
    }

    fn seconds_now() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[test]
    fn each_kind_of_change_shows_in_its_own_source() {
        let root = tempfile::tempdir().unwrap();
        let options = setup(root.path());
        let data = options.game_dir.clone().unwrap().join("Data");
        let before = watch(&options);
        let changed = |after: &Watch| -> Vec<ChangeSource> { decide(&before, after, &[]).changed };

        std::fs::write(data.join("Mallet_swap.ini"), "x").unwrap();
        assert_eq!(changed(&watch(&options)), vec![Patches]);
        std::fs::remove_file(data.join("Mallet_swap.ini")).unwrap();
        assert_eq!(changed(&watch(&options)), Vec::<ChangeSource>::new());

        std::fs::write(data.join("B.esp"), b"y").unwrap();
        assert_eq!(changed(&watch(&options)), vec![DataDir]);
        std::fs::remove_file(data.join("B.esp")).unwrap();

        std::fs::write(
            options.local_dir.as_ref().unwrap().join("plugins.txt"),
            "*A.esp\n*B.esp\n",
        )
        .unwrap();
        assert_eq!(changed(&watch(&options)), vec![PluginList]);

        std::fs::write(root.path().join("state.json"), state(1, false, "1.0")).unwrap();
        assert!(changed(&watch(&options)).contains(&ModSet));
    }
}
