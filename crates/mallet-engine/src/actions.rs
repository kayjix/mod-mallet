//! Carries out actions by handing them to the tool that owns the change.
//!
//! Today there is one such tool, Vortex, reached through the link in
//! `mallet-source-vortex`. An action never fails with an error: whatever
//! happens is an [`ActionOutcome`] that can be put into words for the
//! user.

use std::path::PathBuf;
use std::time::Duration;

use mallet_core::action::{Action, ActionOutcome, ActionStatus, OptionToTick};
use mallet_core::moves::ObjectMove;
use mallet_core::{DEFAULT_PATCH_NAME, Patch, PatchPhase};
use mallet_game_bethesda::moves::MovedAt;
use mallet_game_bethesda::swap;
use mallet_source_vortex::SOURCE_ID;
use mallet_source_vortex::link::{self, Link, LinkError};

use crate::EngineError;

/// How long Vortex is given to answer. The extension looks for requests
/// once a second.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Where the mod manager is. Every field that is `None` is the standard
/// place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManagerOptions {
    /// The game whose mods are meant, by its identifier (`skyrimse`).
    /// Skyrim Special Edition if `None`.
    pub game: Option<String>,
    /// The directory in which Vortex keeps its data.
    pub vortex_data_dir: Option<PathBuf>,
    /// The folder shared with the Vortex extension.
    pub link_dir: Option<PathBuf>,
    /// How long to wait for the mod manager's answer.
    pub timeout: Option<Duration>,
    /// Where the game's setup is, for actions that read it before they
    /// hand something to the mod manager, such as moving objects.
    pub setup: Option<crate::ScanOptions>,
    /// Whether the mod manager takes no requests from outside, as Mod
    /// Organizer 2: every action is then left to the user, who makes the
    /// change in the manager as the action describes (ADR 0064).
    pub by_hand: bool,
}

impl ManagerOptions {
    /// The game whose mods are meant. An unknown identifier is taken for
    /// what it says: Vortex knows more games than Mod Mallet.
    pub(crate) fn vortex_game(&self) -> &str {
        self.game
            .as_deref()
            .unwrap_or_else(|| mallet_game_bethesda::Game::default().id())
    }

    pub(crate) fn vortex_data_dir(&self) -> Option<PathBuf> {
        self.vortex_data_dir
            .clone()
            .or_else(|| Some(dirs::config_dir()?.join("Vortex")))
    }

    pub(crate) fn link_dir(&self) -> Option<PathBuf> {
        self.link_dir.clone().or_else(default_link_dir)
    }
}

/// The folder shared with the Vortex extension, in its standard place.
pub(crate) fn default_link_dir() -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("mod-mallet")
            .join("vortex-bridge"),
    )
}

/// How things stand between Mod Mallet and the mod manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerLink {
    /// Whether the link is installed in the mod manager in the version
    /// this Mod Mallet needs.
    pub installed: bool,
    /// Whether the link is answering right now.
    pub running: bool,
    /// Whether the mod manager is still running an older version of the
    /// link than the one installed, and has to be restarted to load it.
    pub restart_needed: bool,
}

/// Looks at whether actions can be handed to the mod manager.
pub fn manager_link(options: &ManagerOptions) -> ManagerLink {
    let installed = options
        .vortex_data_dir()
        .map(|dir| link::installed_extension(&dir));
    let running = options.link_dir().and_then(|dir| Link::new(dir).running());
    let current = installed
        .as_ref()
        .is_some_and(|found| found.files == link::ExtensionFiles::Current);
    ManagerLink {
        installed: current,
        // The files are right, but Vortex loaded older code: another
        // version, or the same version string with code written after
        // Vortex started.
        restart_needed: current
            && installed
                .as_ref()
                .zip(running.as_ref())
                .is_some_and(|(installed, running)| link::runs_other_code(installed, running)),
        running: running.is_some(),
    }
}

/// Installs the link into the mod manager, replacing an older version, and
/// returns the folder it was put in. The mod manager loads it the next time
/// it starts.
///
/// This writes two files into Vortex's plugin folder. It must only be
/// called when the user asked for it.
pub fn install_manager_link(options: &ManagerOptions) -> Result<PathBuf, EngineError> {
    let vortex_data_dir = options
        .vortex_data_dir()
        .ok_or(EngineError::ManagerNotFound)?;
    if !vortex_data_dir.is_dir() {
        return Err(EngineError::ManagerNotFound);
    }
    link::install_extension(&vortex_data_dir).map_err(|source| EngineError::Read {
        path: link::extension_dir(&vortex_data_dir),
        source,
    })
}

/// Hands `action` to the tool that carries it out and says what became of
/// it.
pub fn run_action(action: &Action, options: &ManagerOptions) -> ActionOutcome {
    if options.by_hand {
        return by_hand(action, options);
    }
    match action {
        Action::ReinstallMod {
            mod_ref,
            tick,
            untick,
        } if mod_ref.source == SOURCE_ID => reinstall_in_vortex(&mod_ref.id, tick, untick, options),
        Action::HideObjects { patch } => hide_objects(patch, options),
        Action::LoadAfter { plugin, after } => in_vortex(options, |link, timeout| {
            tracing::info!(plugin, after, "asking Vortex for a plugin rule");
            link.load_after(options.vortex_game(), plugin, after, timeout)
        }),
        Action::DisableMod { mod_ref } if mod_ref.source == SOURCE_ID => {
            in_vortex(options, |link, timeout| {
                tracing::info!(mod_id = mod_ref.id, "asking Vortex to disable a mod");
                link.set_mod_enabled(options.vortex_game(), &mod_ref.id, false, timeout)
            })
        }
        Action::DisablePlugins { plugins } => {
            let plugins: Vec<&str> = plugins.iter().map(String::as_str).collect();
            in_vortex(options, |link, timeout| {
                tracing::info!(?plugins, "asking Vortex to switch plugins off");
                link.set_plugins_enabled(options.vortex_game(), &plugins, false, timeout)
            })
        }
        Action::EnableMod { mod_ref } if mod_ref.source == SOURCE_ID => {
            in_vortex(options, |link, timeout| {
                tracing::info!(mod_id = mod_ref.id, "asking Vortex to enable a mod");
                link.set_mod_enabled(options.vortex_game(), &mod_ref.id, true, timeout)
            })
        }
        Action::FileOverrides {
            files,
            leave_out,
            provide,
        } => file_overrides(files, leave_out, provide, true, options),
        Action::Deploy => {
            if let Some(old) = older_extension(options) {
                return old;
            }
            in_vortex(options, |link, timeout| {
                tracing::info!("asking Vortex to deploy");
                link.deploy(options.vortex_game(), timeout)
            })
        }
        Action::EnablePlugins { plugins } => {
            let plugins: Vec<&str> = plugins.iter().map(String::as_str).collect();
            in_vortex(options, |link, timeout| {
                tracing::info!(?plugins, "asking Vortex to switch plugins on");
                link.set_plugins_enabled(options.vortex_game(), &plugins, true, timeout)
            })
        }
        Action::SortPlugins => housekeeping(options, |link, timeout| {
            tracing::info!("asking Vortex to sort the plugins");
            link.sort_plugins(options.vortex_game(), timeout)
        }),
        Action::LoadLast { plugins, except } => {
            let plugins: Vec<&str> = plugins.iter().map(String::as_str).collect();
            let except: Vec<&str> = except.iter().map(String::as_str).collect();
            housekeeping(options, |link, timeout| {
                tracing::info!(
                    ?plugins,
                    except = except.len(),
                    "asking Vortex to load plugins last"
                );
                link.load_last(options.vortex_game(), &plugins, &except, timeout)
            })
        }
        Action::StopLoadLast { plugins } => {
            let plugins: Vec<&str> = plugins.iter().map(String::as_str).collect();
            housekeeping(options, |link, timeout| {
                tracing::info!(?plugins, "asking Vortex to stop loading plugins last");
                link.stop_load_last(options.vortex_game(), &plugins, timeout)
            })
        }
        Action::RemoveLoadAfter { plugin, after } => housekeeping(options, |link, timeout| {
            tracing::info!(plugin, after, "asking Vortex to take a plugin rule back");
            link.remove_load_after(options.vortex_game(), plugin, after, timeout)
        }),
        Action::ReinstallMod { mod_ref, .. }
        | Action::DisableMod { mod_ref }
        | Action::EnableMod { mod_ref } => ActionOutcome {
            status: ActionStatus::Unsupported,
            detail: Some(format!("no link to the mod manager `{}`", mod_ref.source)),
        },
    }
}

/// Hands `actions` to the tool that carries them out, one after the other,
/// and says what became of each (ADR 0115). File overrides are not
/// deployed one by one: if `deploy` and any was applied, the mod manager is
/// asked once at the end to deploy, and that outcome comes last. Stops
/// after the first outcome that says no further request can succeed.
///
/// Only to be called because the user pressed a button.
pub fn run_actions(
    actions: &[Action],
    deploy: bool,
    options: &ManagerOptions,
) -> Vec<ActionOutcome> {
    let mut outcomes = Vec::new();
    let mut to_deploy = false;
    for action in actions {
        let outcome = match action {
            Action::FileOverrides {
                files,
                leave_out,
                provide,
            } if !options.by_hand => {
                let outcome = file_overrides(files, leave_out, provide, false, options);
                to_deploy |= outcome.status == ActionStatus::Applied;
                outcome
            }
            _ => run_action(action, options),
        };
        let stop = cannot_go_on(outcome.status);
        outcomes.push(outcome);
        if stop {
            return outcomes;
        }
    }
    if deploy && to_deploy {
        outcomes.push(run_action(&Action::Deploy, options));
    }
    outcomes
}

/// Whether after an outcome with `status` no further request to the mod
/// manager can succeed either.
fn cannot_go_on(status: ActionStatus) -> bool {
    matches!(
        status,
        ActionStatus::LinkMissing
            | ActionStatus::ManagerNotRunning
            | ActionStatus::NoAnswer
            | ActionStatus::WrongGame
            | ActionStatus::Unsupported
    )
}

/// Asks Vortex for file overrides (ADR 0054), in requests of at most
/// [`link::MAX_OVERRIDE_FILES`] files, and to deploy after the last if
/// `deploy`. Stops at the first request that is not applied.
fn file_overrides(
    files: &[String],
    leave_out: &[mallet_core::ModRef],
    provide: &[mallet_core::ModRef],
    deploy: bool,
    options: &ManagerOptions,
) -> ActionOutcome {
    fn ids(mods: &[mallet_core::ModRef]) -> Option<Vec<&str>> {
        mods.iter()
            .map(|mod_ref| (mod_ref.source == SOURCE_ID).then_some(mod_ref.id.as_str()))
            .collect()
    }
    if options.by_hand {
        return ActionOutcome::new(ActionStatus::ByHand);
    }
    let (Some(leave_out), Some(provide)) = (ids(leave_out), ids(provide)) else {
        return ActionOutcome {
            status: ActionStatus::Unsupported,
            detail: Some("file overrides only through Vortex".to_owned()),
        };
    };
    if let Some(old) = older_extension(options) {
        return old;
    }
    if files.is_empty() {
        return ActionOutcome {
            status: ActionStatus::Failed,
            detail: Some("no files named".to_owned()),
        };
    }
    // What the mod manager changes next is not a mod installed (ADR 0120).
    let announced = crate::recheck::Announced::FileOverrides {
        top_level: files.iter().any(|file| !file.contains(['/', '\\'])),
    };
    crate::recheck::announce_changes(announced);
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let chunks: Vec<&[&str]> = files.chunks(link::MAX_OVERRIDE_FILES).collect();
    let mut outcome = ActionOutcome::new(ActionStatus::Applied);
    for (at, chunk) in chunks.iter().enumerate() {
        let last = at + 1 == chunks.len();
        outcome = in_vortex(options, |link, timeout| {
            tracing::info!(
                files = chunk.len(),
                leave_out = leave_out.len(),
                provide = provide.len(),
                deploy = deploy && last,
                "asking Vortex for file overrides"
            );
            link.file_overrides(
                options.vortex_game(),
                chunk,
                &leave_out,
                &provide,
                deploy && last,
                timeout,
            )
        });
        if outcome.status != ActionStatus::Applied {
            break;
        }
    }
    crate::recheck::finish_announced(announced, took_effect(outcome.status));
    outcome
}

/// Whether the mod manager took the request and will change something.
fn took_effect(status: ActionStatus) -> bool {
    matches!(
        status,
        ActionStatus::Started
            | ActionStatus::Installing
            | ActionStatus::Applied
            | ActionStatus::Deploying
    )
}

/// `Unsupported` if Vortex still runs a link older than the one installed,
/// which does not know the requests of extension 0.11.0 (ADR 0115): only a
/// restart of Vortex loads the new one.
fn older_extension(options: &ManagerOptions) -> Option<ActionOutcome> {
    let state = manager_link(options);
    (state.installed && state.restart_needed).then(|| ActionOutcome {
        status: ActionStatus::Unsupported,
        detail: Some("Vortex still runs an older Mod Mallet link".to_owned()),
    })
}

/// The version of the link Vortex runs, if it is answering.
fn running_extension(options: &ManagerOptions) -> Option<String> {
    options
        .link_dir()
        .and_then(|dir| Link::new(dir).running_extension())
}

/// `Unsupported` if Vortex runs a link older than 0.12.0, which does not
/// know the requests of patch housekeeping (ADR 0116): it would refuse
/// them anyway, and this says why in Mod Mallet's words.
fn older_than_housekeeping(options: &ManagerOptions) -> Option<ActionOutcome> {
    let running = running_extension(options)?;
    (!link::at_least(&running, link::HOUSEKEEPING_SINCE)).then(|| ActionOutcome {
        status: ActionStatus::Unsupported,
        detail: Some(format!(
            "Vortex runs Mod Mallet link {running}, which cannot do this; 0.12.0 can"
        )),
    })
}

/// Hands a request of patch housekeeping to Vortex (ADR 0116), unless the
/// link it runs is too old for it.
fn housekeeping(
    options: &ManagerOptions,
    request: impl FnOnce(&Link, Duration) -> Result<link::Reply, LinkError>,
) -> ActionOutcome {
    if let Some(old) = older_extension(options).or_else(|| older_than_housekeeping(options)) {
        return old;
    }
    in_vortex(options, request)
}

/// Asks Vortex to list Mod Mallet among its tools for the game in use, or
/// to take it off the list (ADR 0063). Only to be called because the user
/// pressed the button.
pub fn set_mallet_tool(options: &ManagerOptions, add: bool) -> ActionOutcome {
    // Vortex's list of tools is not Mod Organizer's (ADR 0064).
    if options.by_hand {
        return ActionOutcome::new(ActionStatus::ByHand);
    }
    in_vortex(options, |link, timeout| {
        tracing::info!(
            add,
            "asking Vortex to change Mod Mallet's place among its tools"
        );
        link.mallet_tool(options.vortex_game(), add, timeout)
    })
}

/// An action for a mod manager that takes no requests (ADR 0064). Nothing
/// in the manager's files is touched: the user makes the change there.
/// Only a patch is written, into Mod Mallet's own folder, so that the user
/// has an archive to install; its path is the outcome's detail.
fn by_hand(action: &Action, options: &ManagerOptions) -> ActionOutcome {
    tracing::info!("an action is left to the user: the mod manager takes no requests");
    let Action::HideObjects { patch } = action else {
        return ActionOutcome::new(ActionStatus::ByHand);
    };
    match create_patch(patch, options) {
        Ok(created) => ActionOutcome {
            status: ActionStatus::ByHand,
            detail: Some(created.path.display().to_string()),
        },
        Err(error) => ActionOutcome {
            status: ActionStatus::Failed,
            detail: Some(error.to_string()),
        },
    }
}

/// Hands a request to Vortex through the link, if the link is there.
fn in_vortex(
    options: &ManagerOptions,
    request: impl FnOnce(&Link, Duration) -> Result<link::Reply, LinkError>,
) -> ActionOutcome {
    if !manager_link(options).installed {
        return ActionOutcome::new(ActionStatus::LinkMissing);
    }
    let Some(link_dir) = options.link_dir() else {
        return ActionOutcome::new(ActionStatus::ManagerNotRunning);
    };
    let timeout = options.timeout.unwrap_or(DEFAULT_TIMEOUT);
    outcome_of(request(&Link::new(link_dir), timeout))
}

/// Where the patch with the standard name is written. The folder holds
/// every patch Mod Mallet writes.
pub fn patch_file(options: &ManagerOptions) -> Option<PathBuf> {
    patch_file_named(DEFAULT_PATCH_NAME, options)
}

/// Where the patch named `name` is written. Vortex names the mod after the
/// archive, so patches with different names become different mods.
pub(crate) fn patch_file_named(name: &str, options: &ManagerOptions) -> Option<PathBuf> {
    Some(
        Link::new(options.link_dir()?)
            .patches_dir()
            .join(mallet_game_bethesda::swap::archive_name(name)),
    )
}

/// A patch that has been written and can now be installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedPatch {
    /// The archive.
    pub path: PathBuf,
    /// How many objects it hides.
    pub objects: usize,
    /// How many objects its plugin of moves moves.
    pub moved: usize,
    /// How many navigation meshes its plugin of paths repairs.
    pub repaired: usize,
    /// How many door triangles its plugin of paths re-attaches to the
    /// doors kept where stacked doors are merged (ADR 0088).
    pub relinked: usize,
    /// How many edits of the paths by hand its plugin of paths carries (ADR
    /// 0098).
    pub edited: usize,
    /// How many triangles of the paths its plugin of paths carries along
    /// with the objects it moves (ADR 0096).
    pub carried: usize,
    /// What reading its plugin of paths back showed, one per repair
    /// between mods it was asked for (ADR 0093).
    pub path_proofs: Vec<mallet_core::paths_between::PathProof>,
    /// What reading its plugin of paths back showed, one per repair of
    /// another kind it carries: paths over hidden objects, paths built,
    /// edits by hand and paths carried along with moves.
    pub repair_proofs: Vec<mallet_core::repair_proof::RepairProof>,
    /// Where it decides the same thing as another patch written before, in
    /// another way.
    pub clashes: Vec<mallet_core::patch_clash::PatchClash>,
    /// The file names of the plugins it brings: its plugins of moves and
    /// paths, where it has them.
    pub plugins: Vec<String>,
}

/// Whether a patch would do anything: hide, move or repair.
fn does_something(patch: &Patch) -> bool {
    patch.parts.iter().any(|part| !part.objects.is_empty())
        || patch
            .moves
            .as_ref()
            .is_some_and(|moves| !moves.moves.is_empty())
        || patch
            .repairs
            .as_ref()
            .is_some_and(mallet_core::walkway_repair::PathRepairs::wanted)
}

/// Writes `patch` into Mod Mallet's own folder as one archive, replacing
/// the patch of the same name written before: its parts with an installer
/// that offers them (ADR 0053), its own plugins of moves and paths, and its
/// manifest (ADR 0070). Parts that hide nothing are left out. Nothing is
/// installed: that is [`Action::HideObjects`].
///
/// # Errors
///
/// If there is nothing to hide, move or repair, the setup is needed for
/// moves or paths and not known, or a plugin or the archive cannot be
/// written.
#[allow(clippy::too_many_lines)]
pub fn create_patch(patch: &Patch, options: &ManagerOptions) -> Result<CreatedPatch, EngineError> {
    let mut patch = patch.clone();
    patch.parts.retain(|part| !part.objects.is_empty());
    if patch.name.trim().is_empty() {
        DEFAULT_PATCH_NAME.clone_into(&mut patch.name);
    }
    if !does_something(&patch) {
        return Err(EngineError::NothingToHide);
    }
    let objects = patch.objects();
    let built = built_patch(&patch, options)?;
    let BuiltPatch {
        patch,
        plugins,
        moved,
        repaired,
        relinked,
        edited,
        carried,
        path_proofs,
        repair_proofs,
    } = built.as_ref().clone();
    if objects.is_empty() && plugins.is_empty() {
        return Err(EngineError::NothingToHide);
    }
    let archive = patch_file_named(&patch.name, options).ok_or(EngineError::ManagerNotFound)?;
    crate::create_folder_of(&archive)?;
    crate::patch_progress::report(PatchPhase::Archive, 0, 0);
    let clashes = crate::patch_clashes::clashes_beside(&patch, &archive);
    for clash in &clashes {
        tracing::info!(other = clash.patch, kind = ?clash.kind, record = clash.record, "patch clashes with another");
    }
    crate::patch::write_zip(&archive, &crate::patch::patch_files(&patch, &plugins))
        .map_err(EngineError::not_written(&archive))?;
    tracing::info!(
        path = %archive.display(),
        parts = patch.parts.len(),
        objects = objects.len(),
        moved,
        repaired,
        relinked,
        edited,
        carried,
        "patch written"
    );
    Ok(CreatedPatch {
        path: archive,
        objects: objects.len(),
        moved,
        repaired,
        relinked,
        edited,
        carried,
        path_proofs,
        repair_proofs,
        clashes,
        plugins: plugins.iter().map(|(name, _)| name.clone()).collect(),
    })
}

/// What building the plugins of a patch gave: the patch as it was built
/// (what stands on a moved object goes along with it), its plugins, how
/// much they carry and what reading them back showed.
#[derive(Debug, Clone)]
struct BuiltPatch {
    patch: Patch,
    plugins: Vec<(String, Vec<u8>)>,
    moved: usize,
    repaired: usize,
    relinked: usize,
    edited: usize,
    carried: usize,
    path_proofs: Vec<mallet_core::paths_between::PathProof>,
    repair_proofs: Vec<mallet_core::repair_proof::RepairProof>,
}

/// The last patch built, with what it was built from: the same patch over
/// the same setup is not built again within [`BUILT_KEPT_FOR`].
struct KeptBuild {
    patch: Patch,
    scan: crate::ScanOptions,
    fingerprint: String,
    at: std::time::Instant,
    built: std::sync::Arc<BuiltPatch>,
}

/// How long a patch built is reused for the same patch and setup. A run
/// that writes a patch and then installs it asks for it twice within
/// minutes; what Mod Mallet reads cannot change unnoticed for much longer
/// than that.
const BUILT_KEPT_FOR: Duration = Duration::from_mins(10);

/// One patch is built at a time: a second request for the same patch waits
/// for the first and then reuses it, instead of building it beside it.
static BUILDING: std::sync::Mutex<Vec<KeptBuild>> = std::sync::Mutex::new(Vec::new());

/// How many builds are kept: the patch the user works on and a few others.
const BUILDS_KEPT: usize = 4;

/// The plugins of `patch`, built and read back, or the last such build if
/// it was made from the same patch over the same setup (what
/// [`crate::recheck::paths_fingerprint`] looks at) a short while ago. Only
/// a patch that moves or repairs paths takes long; one that only hides
/// objects is made at once and not kept. A failure is never kept.
fn built_patch(
    patch: &Patch,
    options: &ManagerOptions,
) -> Result<std::sync::Arc<BuiltPatch>, EngineError> {
    let heavy = patch
        .moves
        .as_ref()
        .is_some_and(|moves| !moves.moves.is_empty())
        || patch
            .repairs
            .as_ref()
            .is_some_and(mallet_core::walkway_repair::PathRepairs::wanted);
    if !heavy {
        return build_plugins(patch.clone(), options).map(std::sync::Arc::new);
    }
    let scan = options.setup.as_ref().ok_or(EngineError::SetupUnknown)?;
    // A request waits its turn; a build that panicked left nothing kept.
    let mut kept = BUILDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let fingerprint = crate::recheck::paths_fingerprint(scan);
    if let Some(known) = kept.iter().find(|known| {
        known.at.elapsed() < BUILT_KEPT_FOR
            && known.fingerprint == fingerprint
            && known.patch == *patch
            && known.scan == *scan
    }) {
        tracing::info!(
            age_ms = known.at.elapsed().as_millis(),
            "patch built before reused: same patch over the same setup"
        );
        return Ok(known.built.clone());
    }
    let started = std::time::Instant::now();
    let built = std::sync::Arc::new(build_plugins(patch.clone(), options)?);
    tracing::info!(
        elapsed_ms = started.elapsed().as_millis(),
        "patch built and read back"
    );
    kept.retain(|known| known.at.elapsed() < BUILT_KEPT_FOR);
    if kept.len() >= BUILDS_KEPT {
        kept.remove(0);
    }
    kept.push(KeptBuild {
        patch: patch.clone(),
        scan: scan.clone(),
        fingerprint,
        at: std::time::Instant::now(),
        built: built.clone(),
    });
    Ok(built)
}

/// Builds the plugins of moves and paths of `patch` and reads the paths
/// back.
#[allow(clippy::too_many_lines)]
fn build_plugins(mut patch: Patch, options: &ManagerOptions) -> Result<BuiltPatch, EngineError> {
    let mut plugins = Vec::new();
    let mut moved = 0;
    // The moves the plugin of moves makes, with where they lie: their
    // paths are carried along in the plugin of paths (ADR 0096).
    let mut carried_moves: Vec<(ObjectMove, MovedAt)> = Vec::new();
    if let Some(mut wanted) = patch.moves.clone().filter(|moves| !moves.moves.is_empty()) {
        let scan = options.setup.as_ref().ok_or(EngineError::SetupUnknown)?;
        crate::patch_progress::report(PatchPhase::Moves, 0, wanted.moves.len());
        let mut built = crate::moves::moves_plugin(scan, &wanted)?;
        // What stands on a moved object and has no move of its own goes
        // with it: a move made before that was the rule left the places to
        // sit and the characters of a boat's deck behind.
        let along = left_behind(scan, &wanted.moves, &made_moves(&wanted, &built));
        if !along.is_empty() {
            wanted.moves.extend(along);
            built = crate::moves::moves_plugin(scan, &wanted)?;
            patch.moves = Some(wanted.clone());
        }
        moved = built.moved.len();
        carried_moves = made_moves(&wanted, &built);
        if let Some(bytes) = built.bytes {
            plugins.push((swap::moves_plugin_name(&patch.name), bytes));
        }
    }
    let mut repaired = 0;
    let mut relinked = 0;
    let mut edited = 0;
    let mut carried = 0;
    let mut path_proofs = Vec::new();
    let mut repair_proofs = Vec::new();
    let mut repairs = patch.repairs.clone().unwrap_or_default();
    if repairs.wanted() || !carried_moves.is_empty() {
        let scan = options.setup.as_ref().ok_or(EngineError::SetupUnknown)?;
        let own = swap::paths_plugin_name(&patch.name);
        let (
            crate::paths::BuiltPaths {
                plugin: built,
                refused,
                relinked: made,
                not_relinked,
                edited: edits_made,
                not_edited,
                carried: moved_paths,
                planned: _,
                origins: _,
                records: _,
                unread: _,
            },
            proofs,
            others,
        ) = proved_paths(scan, &mut repairs, &own, &carried_moves)?;
        path_proofs = proofs;
        repair_proofs = others;
        relinked = made.len();
        edited = edits_made.len();
        for refused in &not_edited {
            tracing::info!(id = refused.id, reason = ?refused.reason, "edit of the paths not made");
        }
        carried = moved_paths
            .iter()
            .map(|paths| usize::try_from(paths.carried).unwrap_or(usize::MAX))
            .sum();
        for relink in &not_relinked {
            tracing::info!(
                navmesh = %crate::walkways::record_id(&relink.navmesh),
                triangle = relink.triangle,
                "door path not re-attached"
            );
        }
        repaired = built.repaired.len();
        for refused in &refused {
            tracing::info!(navmesh = refused.navmesh, reason = ?refused.reason, "path not repaired");
        }
        if let Some(bytes) = built.bytes {
            plugins.push((own, bytes));
        }
    }
    Ok(BuiltPatch {
        patch,
        plugins,
        moved,
        repaired,
        relinked,
        edited,
        carried,
        path_proofs,
        repair_proofs,
    })
}

/// Builds the plugin of paths, named `own`, for `repairs` and `moved`, and
/// reads the repairs it carries back: those between mods (ADR 0093) and
/// those of every other kind (ADR 0118, 0098, 0096, 0051). A repair
/// between mods, a build or an edit whose meshes read back otherwise than
/// planned is taken out of `repairs` and the plugin built again without it,
/// so that only what reads back as planned is installed; the paths over
/// hidden objects and those carried along with moves are part of the
/// patch's meaning and are reported, not left out. Returns the plugin and
/// what the read-back showed, for the repairs between mods and for the
/// others.
#[allow(clippy::too_many_lines)]
fn proved_paths(
    scan: &crate::ScanOptions,
    repairs: &mut mallet_core::walkway_repair::PathRepairs,
    own: &str,
    moved: &[(ObjectMove, MovedAt)],
) -> Result<
    (
        crate::paths::BuiltPaths,
        Vec<mallet_core::paths_between::PathProof>,
        Vec<mallet_core::repair_proof::RepairProof>,
    ),
    EngineError,
> {
    use mallet_core::repair_proof::RepairKind;
    let asked = repairs.between.clone();
    // The places of "Mallet your world" taken out, each with its reason.
    let mut dropped: Vec<mallet_core::walkway_repair::RefusedPath> = Vec::new();
    loop {
        crate::patch_progress::report(PatchPhase::Paths, 0, repair_count(repairs));
        let mut built = crate::paths::paths_plugin(scan, repairs, own, moved)?;
        let (proofs, mut others) = match &built.plugin.bytes {
            // The two read-backs read the same plugin on their own and
            // share nothing: side by side they take as long as the longer.
            Some(bytes) => std::thread::scope(|scope| {
                let between = scope.spawn(|| {
                    if asked.is_empty() {
                        Vec::new()
                    } else {
                        crate::paths_proof::read_back(scan, own, bytes, &built.planned, &asked)
                    }
                });
                let others = crate::paths_proof::read_back_repairs(scan, own, bytes, &built);
                // A read-back that ended in a panic proved nothing.
                let between = between
                    .join()
                    .unwrap_or_else(|_| crate::paths_proof::unread_all(&built.planned, &asked));
                (between, others)
            }),
            None => (Vec::new(), Vec::new()),
        };
        // A place that could not be read is told, never passed over.
        others.extend(
            built
                .unread
                .iter()
                .map(|place| crate::paths_proof::unread_place(place)),
        );
        let differ: Vec<&mallet_core::paths_between::PathProof> =
            proofs.iter().filter(|proof| left_out(proof)).collect();
        let off: Vec<&mallet_core::repair_proof::RepairProof> = others
            .iter()
            .filter(|proof| proof.written > 0 && !proof.as_planned)
            .collect();
        for proof in &off {
            tracing::warn!(
                kind = ?proof.kind,
                key = proof.key,
                "repair of paths reads back otherwise than planned"
            );
        }
        // Builds and edits stand alone and can be left out; the others
        // are reported.
        let drop_builds: Vec<&str> = off
            .iter()
            .filter(|proof| matches!(proof.kind, RepairKind::Build | RepairKind::Relay))
            .map(|proof| proof.key.as_str())
            .collect();
        let drop_edits: Vec<&str> = off
            .iter()
            .filter(|proof| proof.kind == RepairKind::Edit)
            .map(|proof| proof.key.as_str())
            .collect();
        // A place of "Mallet your world" stands only if it reads back as
        // planned and the paths still reach everything they reached.
        let drop_world: Vec<&str> = others
            .iter()
            .filter(|proof| proof.kind == RepairKind::World && proof.written > 0)
            .filter(|proof| !proof.reach_kept())
            .map(|proof| proof.key.as_str())
            .collect();
        if differ.is_empty()
            && drop_builds.is_empty()
            && drop_edits.is_empty()
            && drop_world.is_empty()
        {
            built.refused.append(&mut dropped);
            return Ok((built, proofs, others));
        }
        for proof in &differ {
            tracing::warn!(
                navmesh = proof.navmesh,
                as_planned = proof.as_planned,
                reach_checked = proof.reach_checked,
                "repair of paths not read back as planned or its places not compared; left out"
            );
        }
        let before = repair_count(repairs);
        repairs.between.retain(|choice| {
            !differ
                .iter()
                .any(|proof| proof.navmesh == choice.navmesh && proof.loser == choice.loser)
        });
        repairs
            .builds
            .retain(|build| !drop_builds.contains(&build.key().as_str()));
        repairs
            .edits
            .retain(|edit| !drop_edits.contains(&edit.id.as_str()));
        for proof in others
            .iter()
            .filter(|proof| drop_world.contains(&proof.key.as_str()))
        {
            let reason = world_drop_reason(proof);
            dropped.push(mallet_core::walkway_repair::RefusedPath {
                navmesh: proof.key.clone(),
                reason: mallet_core::walkway_repair::PathRefusal::Between { reason },
            });
        }
        repairs.world.retain(|choice| {
            !drop_world.contains(&mallet_core::paths_world::place_key(&choice.location).as_str())
        });
        // Every pass must take something out, or the next one is the same:
        // a proof that names nothing of the repairs would repeat for ever.
        ensure_progress(before, repair_count(repairs))?;
    }
}

/// Whether a repair between mods the plugin carries is taken out of it
/// again: it reads back otherwise than planned, or the places characters
/// walk to could not be compared with and without it. Nothing is installed
/// whose effect on those places was never looked at.
fn left_out(proof: &mallet_core::paths_between::PathProof) -> bool {
    proof.written && !(proof.as_planned && proof.reach_checked)
}

/// Fails if a pass of [`proved_paths`] left as many repairs as it started
/// with: the next pass would be the same, for ever.
fn ensure_progress(before: usize, after: usize) -> Result<(), EngineError> {
    if after >= before {
        return Err(EngineError::PathsNotWritten(
            "the read-back of the repairs names nothing that can be left out".to_owned(),
        ));
    }
    Ok(())
}

/// How many repairs `repairs` holds, for seeing that a pass took one out.
fn repair_count(repairs: &mallet_core::walkway_repair::PathRepairs) -> usize {
    repairs.between.len() + repairs.builds.len() + repairs.edits.len() + repairs.world.len()
}

/// The moves of `moves` that `built` makes, with where each lies, for the
/// plugin of paths to carry their paths along (ADR 0096); those it does not
/// make are logged.
fn made_moves(
    moves: &mallet_core::moves::Moves,
    built: &mallet_game_bethesda::moves::MovesPlugin,
) -> Vec<(ObjectMove, MovedAt)> {
    for refused in &built.refused {
        tracing::info!(
            plugin = refused.object.plugin,
            local_id = format!("{:06X}", refused.object.local_id),
            reason = ?refused.reason,
            "object not moved"
        );
    }
    built
        .moved
        .iter()
        .zip(&built.places)
        .filter_map(|(object, at)| {
            let each = moves.moves.iter().find(|each| &each.object == object)?;
            // A version taken back alone carries no paths: they are told
            // about, not moved (ADR 0117).
            let moves_it = each.offset != [0, 0, 0] || each.turn % 360 != 0;
            moves_it.then(|| (each.clone(), at.clone()))
        })
        .collect()
}

/// The moves of what stands on the objects `made` moves outside and has no
/// move of its own among `every` move of the patch
/// ([`crate::separation::carried_moves`]), place by place.
fn left_behind(
    scan: &crate::ScanOptions,
    every: &[ObjectMove],
    made: &[(ObjectMove, MovedAt)],
) -> Vec<ObjectMove> {
    let mut by_place: std::collections::BTreeMap<String, Vec<ObjectMove>> =
        std::collections::BTreeMap::new();
    for (each, at) in made {
        if let (false, Some(place)) = (at.interior, at.place.as_ref()) {
            by_place
                .entry(place.clone())
                .or_default()
                .push(each.clone());
        }
    }
    let mut along: Vec<ObjectMove> = Vec::new();
    for (place, moves) in by_place {
        for each in crate::separation::carried_moves(scan, &place, &moves) {
            let known = every.iter().any(|known| known.object == each.object)
                || along.iter().any(|known| known.object == each.object);
            if !known {
                along.push(each);
            }
        }
    }
    along
}

/// The file name of the report written next to the patch.
const PATCH_REPORT: &str = "Mod Mallet Patch - report.txt";

/// Writes `text`, the report of what the patch hides and why, into Mod
/// Mallet's own folder next to the patch, replacing the one written before
/// (ADR 0050). Nothing else is touched.
///
/// # Errors
///
/// If Mod Mallet's folder is not known, or the file cannot be written.
pub fn save_patch_report(text: &str, options: &ManagerOptions) -> Result<PathBuf, EngineError> {
    let path = patch_file(options)
        .ok_or(EngineError::ManagerNotFound)?
        .with_file_name(PATCH_REPORT);
    crate::create_folder_of(&path)?;
    std::fs::write(&path, text).map_err(EngineError::not_written(&path))?;
    tracing::info!(path = %path.display(), "patch report written");
    Ok(path)
}

/// Writes `patch`, with its plugins and manifest, and asks Vortex to
/// install it as a mod of its own (ADR 0070).
fn hide_objects(patch: &Patch, options: &ManagerOptions) -> ActionOutcome {
    let hides = patch.parts.iter().any(|part| !part.objects.is_empty());
    let swaps = mallet_game_bethesda::Game::from_id(options.vortex_game())
        .is_some_and(mallet_game_bethesda::Game::has_object_swapper);
    if hides && !swaps {
        return ActionOutcome {
            status: ActionStatus::Failed,
            detail: Some(EngineError::NoObjectSwapper.to_string()),
        };
    }
    if !does_something(patch) {
        return ActionOutcome {
            status: ActionStatus::Failed,
            detail: Some(EngineError::NothingToHide.to_string()),
        };
    }
    let state = manager_link(options);
    if !state.installed {
        return ActionOutcome::new(ActionStatus::LinkMissing);
    }
    let Some(link_dir) = options.link_dir() else {
        return ActionOutcome::new(ActionStatus::ManagerNotRunning);
    };
    // A patch of swap files only is a mod of its own, not a plugin: the
    // setup is not scanned again for it (ADR 0120).
    let announced = (patch.moves.is_none() && patch.repairs.is_none())
        .then_some(crate::recheck::Announced::PatchInstalled);
    if let Some(announced) = announced {
        crate::recheck::announce_changes(announced);
    }
    let created = match create_patch(patch, options) {
        Ok(created) => created,
        Err(error) => {
            tracing::warn!(%error, "patch not written");
            if let Some(announced) = announced {
                crate::recheck::finish_announced(announced, false);
            }
            return ActionOutcome {
                status: ActionStatus::Failed,
                detail: Some(error.to_string()),
            };
        }
    };
    let timeout = options.timeout.unwrap_or(DEFAULT_TIMEOUT);
    // A link of 0.12.0 or later switches the patch on once it is installed
    // (ADR 0116); an older one only installs it, and the patch page offers
    // to switch it on.
    let switches_on = running_extension(options)
        .is_some_and(|running| link::at_least(&running, link::HOUSEKEEPING_SINCE));
    let plugins: Vec<&str> = created.plugins.iter().map(String::as_str).collect();
    tracing::info!(
        archive = %created.path.display(),
        switches_on,
        "asking Vortex to install the patch"
    );
    crate::patch_progress::report(PatchPhase::Asking, 0, 0);
    let outcome = outcome_of(Link::new(link_dir).install_archive_observed(
        options.vortex_game(),
        &created.path,
        switches_on.then_some(plugins.as_slice()),
        timeout,
        &|| crate::patch_progress::report(PatchPhase::Installing, 0, 0),
    ));
    if let Some(announced) = announced {
        crate::recheck::finish_announced(announced, took_effect(outcome.status));
    }
    outcome
}

fn reinstall_in_vortex(
    mod_id: &str,
    tick: &[OptionToTick],
    untick: &[OptionToTick],
    options: &ManagerOptions,
) -> ActionOutcome {
    // An extension older than the options need takes the request and
    // ignores them: the installer would open with an option ticked that
    // is to be left out, and the step would count as handed on. Such a
    // request is not sent; the user updates the extension first.
    let running = options
        .link_dir()
        .and_then(|dir| Link::new(dir).running_extension());
    if let Some(running) = running
        .as_deref()
        .filter(|running| !link::reinstall_understood(running, tick, untick))
    {
        tracing::warn!(
            mod_id,
            running,
            options = tick.len(),
            left_out = untick.len(),
            "not asking Vortex to reinstall: its extension would ignore the options"
        );
        return ActionOutcome {
            status: ActionStatus::Unsupported,
            detail: Some(running.to_owned()),
        };
    }
    let state = manager_link(options);
    if !state.installed {
        return ActionOutcome::new(ActionStatus::LinkMissing);
    }
    let Some(link_dir) = options.link_dir() else {
        return ActionOutcome::new(ActionStatus::ManagerNotRunning);
    };
    let timeout = options.timeout.unwrap_or(DEFAULT_TIMEOUT);
    tracing::info!(
        mod_id,
        options = tick.len(),
        left_out = untick.len(),
        "asking Vortex to reinstall a mod"
    );
    outcome_of(Link::new(link_dir).reinstall_mod(
        options.vortex_game(),
        mod_id,
        tick,
        untick,
        timeout,
    ))
}

/// What a reply of the extension means.
fn outcome_of(reply: Result<link::Reply, LinkError>) -> ActionOutcome {
    match &reply {
        Ok(reply) => tracing::info!(
            code = %reply.code,
            detail = reply.detail.as_deref().unwrap_or(""),
            "Vortex answered"
        ),
        Err(error) => tracing::warn!(%error, "Vortex did not answer"),
    }
    match reply {
        Ok(reply) => ActionOutcome {
            status: match reply.code.as_str() {
                "started" => ActionStatus::Started,
                "installing" => ActionStatus::Installing,
                "applied" => ActionStatus::Applied,
                "deploying" => ActionStatus::Deploying,
                "unknown-mod" => ActionStatus::UnknownMod,
                "archive-missing" => ActionStatus::ArchiveMissing,
                "wrong-game" => ActionStatus::WrongGame,
                "unsupported" => ActionStatus::Unsupported,
                // The extension only calls a request expired that this
                // side has already given up on.
                "expired" => ActionStatus::NoAnswer,
                _ => ActionStatus::Failed,
            },
            detail: reply.detail,
        },
        Err(LinkError::NotRunning) => ActionOutcome::new(ActionStatus::ManagerNotRunning),
        Err(LinkError::NoAnswer) => ActionOutcome::new(ActionStatus::NoAnswer),
        Err(LinkError::ExtensionTooOld) => ActionOutcome::new(ActionStatus::Unsupported),
        Err(error) => ActionOutcome {
            status: ActionStatus::Failed,
            detail: Some(error.to_string()),
        },
    }
}

/// Why a place of "Mallet your world" was taken out after its read-back:
/// it would cost places they reach today, it reads back otherwise than
/// planned, or the places could not be looked at.
fn world_drop_reason(
    proof: &mallet_core::repair_proof::RepairProof,
) -> mallet_core::paths_between::PathFixRefusal {
    use mallet_core::paths_between::PathFixRefusal;
    if !proof.lost.is_empty() {
        PathFixRefusal::WouldLose {
            count: u32::try_from(proof.lost.len()).unwrap_or(u32::MAX),
        }
    } else if !proof.as_planned {
        PathFixRefusal::SetupChanged
    } else {
        PathFixRefusal::NotRead
    }
}

#[cfg(test)]
mod world_drop_tests {
    use super::*;
    use mallet_core::paths_between::PathFixRefusal;
    use mallet_core::repair_proof::{RepairKind, RepairProof};

    #[test]
    fn a_pass_that_takes_nothing_out_stops_the_loop() {
        assert!(ensure_progress(3, 2).is_ok());
        assert!(ensure_progress(1, 0).is_ok());
        assert!(matches!(
            ensure_progress(3, 3),
            Err(EngineError::PathsNotWritten(_))
        ));
        assert!(ensure_progress(3, 4).is_err());
        assert!(ensure_progress(0, 0).is_err());
    }

    #[test]
    fn repairs_are_counted_over_every_kind() {
        let mut repairs = mallet_core::walkway_repair::PathRepairs::default();
        assert_eq!(repair_count(&repairs), 0);
        repairs.edits.push(mallet_core::path_edits::PathEdit {
            id: "e".to_owned(),
            order: 1,
            location: mallet_core::paths_between::PathLocation::Interior {
                cell: "SyntheticCell".to_owned(),
            },
            tool: mallet_core::path_edits::PathTool::Block {
                triangles: Vec::new(),
            },
        });
        assert_eq!(repair_count(&repairs), 1);
    }

    #[test]
    fn a_repair_between_mods_stays_only_if_as_planned_and_compared() {
        let proof = |written: bool, as_planned: bool, reach_checked: bool| {
            mallet_core::paths_between::PathProof {
                navmesh: "made.esp:000800".to_owned(),
                location: mallet_core::paths_between::PathLocation::Interior {
                    cell: "SyntheticCell".to_owned(),
                },
                loser: "Made.esp".to_owned(),
                written,
                as_planned,
                restored: Vec::new(),
                still_lost: Vec::new(),
                newly_lost: 0,
                reach_checked,
            }
        };
        assert!(!left_out(&proof(true, true, true)));
        // Reads back otherwise, or could not be read back at all.
        assert!(left_out(&proof(true, false, true)));
        assert!(left_out(&proof(true, false, false)));
        // As planned, but no mod's version to compare the places with.
        assert!(left_out(&proof(true, true, false)));
        // Not in the plugin: nothing to take out.
        assert!(!left_out(&proof(false, false, false)));
    }

    fn proof(as_planned: bool, reach_checked: bool, lost: &[&str]) -> RepairProof {
        RepairProof {
            kind: RepairKind::World,
            key: "tamriel 1,2".to_owned(),
            meshes: 1,
            written: 1,
            as_planned,
            reach_checked,
            lost: lost.iter().map(|each| (*each).to_owned()).collect(),
        }
    }

    #[test]
    fn a_dropped_place_always_has_a_reason() {
        assert_eq!(
            world_drop_reason(&proof(true, true, &["a", "b"])),
            PathFixRefusal::WouldLose { count: 2 }
        );
        assert_eq!(
            world_drop_reason(&proof(false, true, &[])),
            PathFixRefusal::SetupChanged
        );
        assert_eq!(
            world_drop_reason(&proof(true, false, &[])),
            PathFixRefusal::NotRead
        );
    }
}
