//! Runs a Mod Mallet scan.
//!
//! The engine is the one place where the stages meet (ADR 0004):
//!
//! 1. **Ingest.** Adapters read the game's and the mod manager's files and
//!    turn them into [`Facts`].
//! 2. **Analyse.** The analyses derive findings from the facts.
//! 3. **Report.** The findings become a [`ScanReport`], which is cached.
//!
//! The command line and the desktop app are thin shells around the functions
//! here, so both always behave the same.
//!
//! A scan only reads. Nothing in the game, the mods or the mod manager is
//! changed (ADR 0005). Changes are requested from the mod manager with
//! [`run_action`], and only when the user asks for them.

mod actions;
mod anchors;
mod area;
mod area_paths;
mod benchmark_picture;
mod carry;
mod catalogue;
mod compare;
mod dashboard;
mod diagnostics;
mod door_merges;
mod game_rewrite;
mod installers;
#[cfg(test)]
mod joints_probe;
mod knowledge;
mod lod;
mod logging;
mod managers;
mod mesh;
mod moves;
mod navmesh_benchmark;
mod patch;
mod patch_archive;
mod patch_clashes;
mod patch_progress;
mod path_build;
mod path_edits;
mod path_relay;
mod path_world;
mod paths;
mod paths_between;
mod paths_proof;
mod placed;
mod png;
mod preview;
mod raster;
mod reach;
mod recheck;
mod relay_proposal;
mod relay_through;
mod routes;
mod script_owners;
mod separation;
mod settings;
mod share;
mod staging;
mod swim_reach;
mod switched_off;
mod thumbnail;
mod toolbox;
mod unreal;
mod versions;
mod walkways;
pub mod world;
mod world_module;

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use mallet_analysis::Context;
use mallet_core::facts::navmeshes::NearHidden;
use mallet_core::facts::{ExtenderReport, InstallerFacts};
use mallet_core::{
    Facts, GameInfo, GamePath, InstalledPatch, LocationOrigin, LocationRole, ModInfo, ModSource,
    NoCache, NoModSource, Progress, ScanLocation, ScanReport, ScanStep, TextCache, report,
};
use mallet_game_bethesda::ingest::VirtualData;
use mallet_game_bethesda::walkways::{Reading, read_each_with_destinations};
use mallet_game_bethesda::{Game, crash_logs, ingest, locate, skse_log};
use mallet_source_vortex::{VortexDeployment, VortexError};
use mallet_store::{Store, StoreError};

pub use actions::{
    CreatedPatch, ManagerLink, ManagerOptions, create_patch, install_manager_link, manager_link,
    patch_file, run_action, run_actions, save_patch_report, set_mallet_tool,
};
pub use anchors::{object_anchors, object_anchors_answer};
pub use area::{
    area_land, area_mesh, area_objects, area_texture, game_icon, interior_cells, interior_objects,
    world_land,
};
pub use area_paths::area_paths;
pub use carry::moved_walkways;
pub use catalogue::{catalogue, catalogue_cached, reread_catalogue};
pub use compare::compare_files;
pub use dashboard::announce_app;
pub use diagnostics::{Diagnostics, LoggedProblem, clear_cache, diagnostics, extension_log_dir};
pub use door_merges::door_merge;
pub use lod::{lod_mesh, lod_texture, lod_tiles};
pub use logging::{LOG_FILE, PREVIOUS_LOG_FILE, default_log_dir, start_logging};
pub use managers::ModManager;
pub use mesh::mesh_view;
pub use navmesh_benchmark::{
    BenchmarkPlace, BenchmarkTimings, benchmark_timing_report, navmesh_benchmark,
    navmesh_benchmark_runs, navmesh_benchmark_timed,
};
pub use patch_archive::load_patch;
pub use patch_clashes::patch_clashes;
pub use patch_progress::{PatchSink, set_patch_progress_sink};
pub use path_build::path_build;
pub use path_edits::{path_doors, path_edit};
pub use path_world::{world_buried_around, world_check, world_check_in, world_provenance};
pub use paths_between::{path_fix, safe_path_repairs, safe_path_repairs_kept};
pub use placed::{model_places, search_files, search_objects};
pub use preview::file_preview;
pub use reach::{
    door_reach, spots_reach, spots_reach_after, walkway_reach, walkway_reach_after,
    walkway_repair_reach,
};
pub use recheck::{
    Announced, announce_changes, begin_look, finish_announced, keep_text, kept_text, poll_changes,
    rebase_changes, recheck,
};
pub use relay_proposal::{
    CONFLICT_REACH, conflict_points, relay_build, relay_build_around, relay_proposal,
};
pub use routes::area_routes;
pub use separation::{
    carried_by_boats, carried_moves, separation_proposals, ship_parts, spots_reach_relaid,
};
pub use settings::{
    Settings, default_settings_path, known_games, load_settings, planned_locations, save_settings,
    select_game, setup_changed_since, setup_fingerprint, steam_achievements, update_settings,
};
pub use share::{
    SharedFile, machine_shortener, save_shared_report, share_report, share_report_with,
    shared_report_dir,
};
pub use switched_off::data_file;
pub use thumbnail::mesh_thumbnails;
pub use toolbox::{game_art, restart_manager, toolbox};
pub use versions::{asset_versions, asset_view};
pub use walkways::{NavmeshRecord, hidden_walkways, repaired_navmeshes, walkway_repair};
pub use world_module::{ProgressSink, StartError, WorldModule, world_changed, world_estimate};

/// Where to look. Every field that is `None` is detected automatically.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanOptions {
    /// The game to look at, by its identifier (`skyrimse`, `fallout4`,
    /// ...). Skyrim Special Edition if `None`.
    pub game: Option<String>,
    /// The directory the game is installed in.
    pub game_dir: Option<PathBuf>,
    /// The directory in which the game keeps `plugins.txt`, the list of
    /// active plugins.
    pub local_dir: Option<PathBuf>,
    /// The script extender's log file.
    pub extender_log: Option<PathBuf>,
    /// The Vortex deployment manifest of the game's `Data` directory.
    pub deployment_manifest: Option<PathBuf>,
    /// The backup of Vortex's state, which lists the installed mods and
    /// the options chosen in their installers.
    pub manager_state: Option<PathBuf>,
    /// The copy of Vortex's state that the Mod Mallet link keeps up to
    /// date. It is used instead of the backup when it is the newer of the
    /// two. Detected automatically only if `manager_state` is, too.
    pub manager_live_state: Option<PathBuf>,
    /// The directory in which the mod manager keeps downloaded archives.
    pub downloads_dir: Option<PathBuf>,
    /// The folder in which the mod manager keeps every mod's files, of
    /// which only the names are read. Taken from the deployment manifest
    /// if `None`.
    pub staging_dir: Option<PathBuf>,
    /// The 7-Zip program used to look into mod archives.
    pub unpacker: Option<PathBuf>,
    /// The LOOT masterlist, whose rules about plugins are checked.
    /// Detected automatically only if `manager_state` is, too.
    pub masterlist: Option<PathBuf>,
    /// The mod manager that looks after the game. The places above that
    /// belong to Vortex are not read for Mod Organizer (ADR 0064).
    pub manager: ModManager,
    /// Pairs of doors the user merged into one by hand, which the scan
    /// groups as it groups stacked doors (ADR 0067). Not read from the
    /// setup: the desktop app keeps them with the user's settings.
    pub door_merges: Vec<[mallet_core::ObjectRef; 2]>,
}

impl ScanOptions {
    /// The game these options are about.
    ///
    /// # Errors
    ///
    /// If the game's identifier is not one Mod Mallet knows.
    pub(crate) fn game(&self) -> Result<Game, EngineError> {
        match &self.game {
            None => Ok(Game::default()),
            Some(id) => Game::from_id(id).ok_or_else(|| EngineError::UnknownGame(id.clone())),
        }
    }

    /// The identifier of the game these options are about, as the mod
    /// manager knows it.
    pub(crate) fn game_id(&self) -> &str {
        self.game.as_deref().unwrap_or_else(|| Game::default().id())
    }

    /// The game's directory: the one named, or the one found on this
    /// machine, and how it came to be known. `None` for an unknown game or
    /// one that is not found.
    ///
    /// It is the folder whose `Data` folder the checks read: for Oblivion
    /// Remastered the old game's folder below the installation (ADR 0065).
    pub(crate) fn located_game_dir(&self) -> Option<(PathBuf, LocationOrigin)> {
        let game = self.game();
        if let Some(given) = &self.game_dir {
            return Some((
                game.map_or_else(|_| given.clone(), |game| locate::data_root(game, given)),
                LocationOrigin::Given,
            ));
        }
        let game = game.ok()?;
        let (dir, origin) = locate::game_dir(game)?;
        Some((locate::data_root(game, &dir), origin))
    }

    /// The game these options are about and its directory, as
    /// [`ScanOptions::located_game_dir`] finds it; `None` for an unknown
    /// game or one that is not found. What the looks at single places
    /// start from.
    pub(crate) fn known_game(&self) -> Option<(Game, PathBuf)> {
        let game = self.game().ok()?;
        let (game_dir, _) = self.located_game_dir()?;
        Some((game, game_dir))
    }
}

/// Why a scan could not be completed.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The game's directory is unknown.
    #[error(
        "the game directory could not be found automatically; pass it explicitly (--game-dir on the command line)"
    )]
    GameNotFound,
    /// A game was named that Mod Mallet does not know.
    #[error("Mod Mallet does not know the game `{0}`")]
    UnknownGame(String),
    /// A patch was asked for in a game Base Object Swapper does not run in.
    #[error("patches hide objects through Base Object Swapper, which this game does not have")]
    NoObjectSwapper,
    /// The mod manager's data directory could not be found.
    #[error("Vortex's data directory could not be found; is Vortex installed for this user?")]
    ManagerNotFound,
    /// A targeted re-check was asked for, but no scan of this setup has
    /// been made in this run of the program to build it on.
    #[error("there is no earlier scan of this setup to read parts of again")]
    NothingToRecheck,
    /// A targeted re-check found other plugins active than the last scan
    /// read: only a scan in full reads what they bring.
    #[error("the active plugins are not the ones of the last scan, so the setup is read in full")]
    PluginsChanged,
    /// The game's directory was given but does not exist.
    #[error("the game directory `{}` does not exist", .0.display())]
    GameDirMissing(PathBuf),
    /// A file exists but could not be read.
    #[error("`{}` could not be read: {source}", .path.display())]
    Read {
        /// The file that could not be read.
        path: PathBuf,
        /// What the system reported.
        source: std::io::Error,
    },
    /// The settings file exists but does not hold settings.
    #[error("the settings file `{}` is not valid: {reason}", .path.display())]
    Settings {
        /// The settings file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// The settings could not be written.
    #[error("the settings could not be written to `{}`: {source}", .path.display())]
    WriteSettings {
        /// The settings file.
        path: PathBuf,
        /// What the system reported.
        source: std::io::Error,
    },
    /// The cache directory could not be created.
    #[error("the cache directory `{}` could not be created: {source}", .path.display())]
    CreateCacheDir {
        /// The directory that could not be created.
        path: PathBuf,
        /// What the system reported.
        source: std::io::Error,
    },
    /// A file of Mod Mallet's own could not be written.
    #[error("`{}` could not be written: {source}", .path.display())]
    Write {
        /// The file or folder that could not be written.
        path: PathBuf,
        /// What the system reported.
        source: std::io::Error,
    },
    /// The mod manager could not be restarted.
    #[error("Vortex could not be restarted: {0}")]
    Restart(String),
    /// A patch was asked for that would hide nothing.
    #[error("no objects were chosen to hide")]
    NothingToHide,
    /// The plugin that moves objects could not be made.
    #[error("the plugin that moves the objects could not be made: {0}")]
    MovesNotWritten(String),
    /// The plugin of repaired paths could not be made.
    #[error("the plugin of repaired paths could not be made: {0}")]
    PathsNotWritten(String),
    /// An action needs to read the setup, but where it is was not given.
    #[error("the game's setup is not known here")]
    SetupUnknown,
    /// An archive picked as a patch could not be opened.
    #[error("the archive could not be opened: {0}")]
    ArchiveUnreadable(String),
    /// An archive picked as a patch holds no patch of Mod Mallet.
    #[error("the archive holds no patch of Mod Mallet")]
    NotAPatch,
    /// A report could not be made fit for sharing, or not be saved.
    #[error("the report could not be shared: {0}")]
    Share(String),
    /// A patch's manifest is in a format this Mod Mallet does not know.
    #[error("the patch was made by a newer Mod Mallet (manifest format {0}); update Mod Mallet")]
    ManifestFormat(u32),
    /// The mod manager's records could not be used.
    #[error(transparent)]
    Vortex(#[from] VortexError),
    /// The cache could not be used.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl EngineError {
    /// Turns what the system reported when `path`, a file or folder of Mod
    /// Mallet's own, could not be written into [`EngineError::Write`].
    pub(crate) fn not_written(path: &Path) -> impl FnOnce(std::io::Error) -> Self + '_ {
        move |source| Self::Write {
            path: path.to_path_buf(),
            source,
        }
    }
}

/// Creates the folder `path` lies in, if it has one, for a file of Mod
/// Mallet's own.
///
/// # Errors
///
/// [`EngineError::Write`], naming the folder, if it cannot be created.
pub(crate) fn create_folder_of(path: &Path) -> Result<(), EngineError> {
    match path.parent() {
        Some(dir) => std::fs::create_dir_all(dir).map_err(EngineError::not_written(dir)),
        None => Ok(()),
    }
}

/// Forgets everything read from the setup for the 3D views and their tools
/// (the plugins, the files, the landscape textures, the level of detail, the
/// pointers between records, the paths and ways read), so that the next ask
/// reads the setup as it now is. Every scan does this first.
pub fn forget_setup_reads() {
    area::forget();
    placed::forget();
    lod::forget();
    anchors::forget();
    area_paths::forget();
    routes::forget();
    separation::forget();
    path_build::forget();
}

/// Examines the setup described by `options` and reports what is wrong.
///
/// Everything is read again each time. What the scan found out is kept in
/// memory for [`recheck`] (see the `recheck` module); [`scan_and_store`] is
/// faster from the second scan on.
pub fn scan(options: &ScanOptions) -> Result<ScanReport, EngineError> {
    scan_with(options, None, &Progress::none())
}

/// Like [`scan`], and tells `progress` which step it is in and how far it is.
pub fn scan_with_progress(
    options: &ScanOptions,
    progress: &Progress<'_>,
) -> Result<ScanReport, EngineError> {
    scan_with(options, None, progress)
}

#[allow(clippy::too_many_lines)]
fn scan_with(
    options: &ScanOptions,
    store: Option<&Store>,
    progress: &Progress<'_>,
) -> Result<ScanReport, EngineError> {
    // What the 3D views and their tools kept is read anew from the setup
    // as it is now: a plugin switched on, a changed load order, new level
    // of detail.
    forget_setup_reads();
    // What this report will be from: a change while the scan runs is
    // noticed afterwards.
    recheck::begin_look(options);
    progress.step(ScanStep::Library);
    let retained_key = recheck::key_of(options);
    let game = options.game()?;
    let (game_dir, game_dir_origin) = options
        .located_game_dir()
        .ok_or(EngineError::GameNotFound)?;
    if !game_dir.is_dir() {
        return Err(EngineError::GameDirMissing(game_dir));
    }
    tracing::info!(game = game.id(), game_dir = %game_dir.display(), "scanning");
    let mut locations = vec![ScanLocation {
        role: LocationRole::GameDir,
        path: game_dir.display().to_string(),
        origin: game_dir_origin,
        found: true,
    }];

    // Mod Organizer leaves the mods in their folders and keeps the list of
    // plugins in its profile: it is read first, so that the game's data
    // directory is read as the game sees it (ADR 0064).
    let manager = managers::ScanManager::read(options, game, &mut locations);
    let virtual_data = manager.virtual_data();
    let effective = manager.scan_options(options);
    let options = effective.as_ref().unwrap_or(options);

    let started = Instant::now();
    let mut facts = gather_cached(
        options,
        game,
        &game_dir,
        &virtual_data,
        store,
        &mut locations,
        progress,
    )?;
    facts.knowledge = knowledge::read(options, game, &game_dir, &facts.plugins, &mut locations);
    // The doors the user merged by hand are grouped like stacked ones, and
    // the doors are kept for merging more by hand without a scan.
    facts.doors.by_hand = door_merges::pairs(&options.door_merges);
    if let Some(store) = store {
        door_merges::keep(store, &facts);
    }
    progress.step(ScanStep::Mods);
    facts.unreadable.extend(manager.unreadable());
    let (mods, installers, mod_infos) =
        manager.into_parts(options, &game_dir, store, &mut locations)?;
    apply_manager_facts(
        &mut facts,
        game,
        &game_dir,
        options.local_dir.as_deref(),
        mods.as_ref(),
        installers,
    );
    // The versions as the files tell them now, and what changed since the
    // last stored scan (ADR 0079).
    facts.versions = read_versions(game, &game_dir, &virtual_data);
    facts.versions.newer_versions = mod_infos
        .iter()
        .filter_map(|info| Some((info.mod_ref.id.clone(), info.newer_version.clone()?)))
        .collect();
    let snapshot = mallet_analysis::versions::snapshot(&facts);
    let previous = store.and_then(|store| {
        store
            .load_scan_without_findings()
            .map_err(|error| tracing::info!(%error, "the last report is not compared"))
            .ok()
            .flatten()
    });
    facts.versions.changes =
        mallet_analysis::versions::changes(previous.as_ref(), &snapshot, &mod_infos, now());
    tracing::info!(
        plugins = facts.plugins.len(),
        archives = facts.archives.len(),
        mesh_overrides = facts.mesh_overrides.len(),
        loose_files = facts.loose_files.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read the setup"
    );

    // The objects Mod Mallet's patch hides, and the paths over them
    // (ADR 0051).
    let installed_patch = game
        .has_object_swapper()
        .then(|| installed_patch(&game_dir, &virtual_data, mods.as_ref()))
        .flatten();
    facts.hidden_objects = walkways::hidden_by(installed_patch.as_ref());

    // Where objects of two mods meet by their boxes, their models decide
    // (ADR 0039). Only those models are read, and those of the hidden
    // objects.
    progress.step(ScanStep::Models);
    let started = Instant::now();
    // What is to be read, worked out side by side, each from the facts as
    // they are: the models of objects that may collide, those of objects
    // mods placed without paths (ADR 0118), the cells around the objects
    // the patch hides and their models, around the meshes mods replace for
    // each other (ADR 0097) and around those Mod Mallet repairs.
    let (wanted, between_plan, repaired_plan, hidden_around) = std::thread::scope(|scope| {
        let facts = &facts;
        let models = scope.spawn(|| {
            let mut wanted =
                mallet_analysis::objects::models_to_check(&Context::new(facts, mods.as_ref()));
            if game.reads_walkways() {
                wanted.extend(mallet_analysis::paths_unlaid::models_to_read(facts));
            }
            wanted
        });
        let hidden = scope.spawn(|| {
            let mut models = std::collections::BTreeSet::new();
            let around = walkways::near_hidden_places(facts, &mut models);
            (models, around)
        });
        let between = scope.spawn(|| paths_between::plan_between(game, facts));
        let repaired = paths_between::plan_repaired(game, facts);
        let mut wanted = joined(models.join());
        let (hidden_models, hidden_around) = joined(hidden.join());
        wanted.extend(hidden_models);
        (wanted, joined(between.join()), repaired, hidden_around)
    });
    // The paths around those places are read in one pass over the plugins,
    // at the same time as the models.
    let readings: Vec<Reading<'_>> = hidden_around
        .iter()
        .map(|around| Reading {
            around,
            paths_plugins: true,
        })
        .chain(between_plan.iter().map(|plan| Reading {
            around: plan.around(),
            paths_plugins: false,
        }))
        .chain(repaired_plan.iter().map(|plan| Reading {
            around: plan.around(),
            paths_plugins: true,
        }))
        .collect();
    let (models, paths) = std::thread::scope(|scope| {
        let paths = scope.spawn(|| {
            let started = Instant::now();
            let read = if readings.is_empty() {
                Vec::new()
            } else {
                read_each_with_destinations(
                    game,
                    &game_dir,
                    options.local_dir.as_deref(),
                    &readings,
                )
            };
            (read, started.elapsed())
        });
        let models = mallet_game_bethesda::models::read_models_with(
            game,
            &game_dir,
            options.local_dir.as_deref(),
            &wanted,
            progress,
        );
        let paths = joined(paths.join());
        (models, paths)
    });
    facts.models = models;
    tracing::info!(
        wanted = wanted.len(),
        read = facts.models.meshes.len(),
        with_collision = facts.models.with_collision(),
        elapsed_ms = started.elapsed().as_millis(),
        "read the models of objects that may collide"
    );
    let (read, took) = paths;
    // The readings come back one per reading asked, in order; anything else
    // cannot be matched to its place and is not used, and is reported.
    let read = match matched_readings(readings.len(), read) {
        Ok(read) => read,
        Err(unreadable) => {
            facts.unreadable.push(unreadable);
            Vec::new()
        }
    };
    let mut read = read.into_iter();
    (facts.navmeshes.near_hidden, facts.navmeshes.destinations) = match hidden_around {
        Some(_) => {
            let (near, destinations) = read.next().unwrap_or_default();
            walkways::near_hidden_read(&facts, &near, &destinations, took);
            (near, destinations)
        }
        None => (NearHidden::default(), Vec::new()),
    };
    // The paths around the meshes mods replace for each other, to tell
    // where characters lose something (ADR 0097).
    facts.navmeshes.between = between_plan
        .as_ref()
        .and_then(|plan| Some(paths_between::between_read(game, plan, read.next()?, took)));
    // Mod Mallet's own repairs of those meshes, read with its plugins of
    // paths, to tell whether each holds.
    facts.navmeshes.repaired = repaired_plan
        .as_ref()
        .and_then(|plan| Some(paths_between::repaired_read(game, plan, read.next()?, took)));

    progress.step(ScanStep::Checking);
    // The plugins that come with the game, which no mod manager deploys.
    let shipped = mallet_game_bethesda::locate::shipped_plugins(game, &game_dir);
    facts.game_plugins = facts
        .plugins
        .iter()
        .filter(|plugin| {
            game.is_official(&plugin.name)
                || shipped
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(&plugin.name))
        })
        .map(|plugin| plugin.name.to_lowercase())
        .collect();
    let Analysed {
        findings,
        by_analysis,
        version_changes,
        map,
        duels,
        path_conflicts,
        path_stacks,
        unlaid_paths,
        door_merges_refused,
        load_order,
        missing_masters,
        trouble,
    } = analyse(game, &game_dir, &facts, mods.as_ref(), &mod_infos);

    let unreal_paks = unreal::paks(game, &game_dir, &mod_infos);
    let extender = facts.extender.as_ref();
    let report = ScanReport {
        schema_version: report::SCHEMA_VERSION,
        scanned_at: now(),
        game: GameInfo {
            id: game.id().to_owned(),
            name: game.name().to_owned(),
            version: snapshot.game.clone(),
            extender_version: snapshot.extender.clone(),
            unreal_visuals: !game.draws_its_data(),
            lacks: game.lacks(),
        },
        // The plugins read from their files, or else those the log names.
        extender_plugins_checked: match read_plugins(&facts) {
            0 => extender.map_or(0, |report| count(report.plugins.len())),
            read => read,
        },
        plugins_checked: count(facts.plugins.len()),
        archives_checked: count(facts.archives.len()),
        installers_checked: count(facts.installers.len()),
        meshes_checked: count(facts.mesh_overrides.len()),
        locations,
        findings,
        mods: mod_infos,
        map,
        object_swapper: object_swapper_installed(game, &game_dir, &virtual_data),
        installed_patch,
        duels,
        unreal_paks,
        switched_off_plugins: facts.switched_off_plugins.clone(),
        manager: Some(options.manager.id().to_owned()),
        load_order,
        versions: snapshot,
        version_changes,
        path_conflicts,
        path_stacks,
        unlaid_paths,
        door_merges_refused,
        missing_masters,
        trouble,
    };
    recheck::retain(retained_key, &report, facts, by_analysis);
    Ok(report)
}

/// What the mod manager's answers add to the facts: the installers, the
/// plugins of mods that are switched off, and whether the game rewrote the
/// list of plugins at its last start (ADR 0089). A full scan and the
/// targeted re-check of the manager's records both do this (ADR 0120).
fn apply_manager_facts(
    facts: &mut Facts,
    game: Game,
    game_dir: &Path,
    local_dir: Option<&Path>,
    mods: &dyn ModSource,
    installers: Vec<InstallerFacts>,
) {
    facts.installers = installers;
    facts.switched_off_plugins = switched_off::plugins(game, game_dir, &facts.plugins, mods);
    facts.game_rewrite = game_rewrite::read(
        game,
        game_dir,
        local_dir,
        &facts.plugins,
        mods,
        &facts.switched_off_plugins,
    );
}

/// The result of a thread that was waited for; a thread that panicked
/// panics again here, as if its work had been done in place.
fn joined<T>(result: std::thread::Result<T>) -> T {
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// What the analyses made of a setup's facts: the findings and the parts
/// of the report that follow from them.
pub(crate) struct Analysed {
    pub(crate) findings: Vec<mallet_core::Finding>,
    /// The findings by the analysis that found them.
    pub(crate) by_analysis: Vec<(String, Vec<mallet_core::Finding>)>,
    pub(crate) version_changes: Option<mallet_core::VersionChanges>,
    pub(crate) map: mallet_core::report::WorldMap,
    pub(crate) duels: Vec<mallet_core::duel::ModDuel>,
    pub(crate) path_conflicts: Vec<mallet_core::paths_between::PathConflict>,
    pub(crate) path_stacks: Vec<mallet_core::paths_between::PathStack>,
    pub(crate) unlaid_paths: Vec<mallet_core::path_build::UnlaidPaths>,
    pub(crate) door_merges_refused: Vec<mallet_core::RefusedDoorMerge>,
    pub(crate) load_order: Vec<mallet_core::LoadedPlugin>,
    pub(crate) missing_masters: Vec<mallet_core::MissingMaster>,
    /// The trouble each mod makes and the pairs that meet at many places.
    pub(crate) trouble: mallet_core::TroubleReport,
}

/// Runs every analysis over `facts` and derives what the report says from
/// the findings. A full scan and the targeted re-check of what the mod
/// manager keeps both end here (ADR 0120).
pub(crate) fn analyse(
    game: Game,
    game_dir: &Path,
    facts: &Facts,
    mods: &dyn ModSource,
    mod_infos: &[ModInfo],
) -> Analysed {
    let started = Instant::now();
    let context = Context::new(facts, mods);
    let by_analysis: Vec<(String, Vec<mallet_core::Finding>)> =
        mallet_analysis::run_each(&context, None)
            .into_iter()
            .map(|(id, list)| (id.to_owned(), list))
            .collect();
    let findings =
        mallet_analysis::in_report_order(by_analysis.iter().map(|(_, list)| list.clone()));
    let version_changes = facts
        .versions
        .changes
        .clone()
        .map(|changes| mallet_analysis::versions::with_unfit(changes, &findings));
    let map = mallet_analysis::map::world_map(&context);
    let duels = script_owners::duels(&findings, &context, game_dir);
    let mut path_conflicts = mallet_analysis::navmeshes::conflicts(&context);
    // Mod Mallet repairs paths only in the games it writes plugins for: no
    // "Can be repaired" anywhere else.
    if mallet_game_bethesda::moves::plugin_format(game).is_none() {
        for conflict in &mut path_conflicts {
            conflict.repairable = false;
        }
    }
    let trouble = mallet_analysis::assessment::assess(&context, &map, &path_conflicts, &duels);
    let path_stacks = mallet_analysis::paths_stacked::stacks(&context);
    let unlaid_paths = mallet_analysis::paths_unlaid::unlaid(&context);
    let door_merges_refused = mallet_analysis::doors::refused_merges(&context);
    let shipped = mallet_game_bethesda::locate::shipped_plugins(game, game_dir);
    let load_order = mallet_analysis::dependencies::load_order(&context, &|plugin| {
        mallet_game_bethesda::ingest::origin(game, &shipped, plugin)
    });
    let missing_masters = missing_masters(&context, mod_infos);
    tracing::info!(
        findings = findings.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "analysed the setup"
    );

    Analysed {
        findings,
        by_analysis,
        version_changes,
        map,
        duels,
        path_conflicts,
        path_stacks,
        unlaid_paths,
        door_merges_refused,
        load_order,
        missing_masters,
        trouble,
    }
}

/// The masters active plugins need that are not active, for the report:
/// each with the switched-off mod that has it and the page to get it from,
/// the mod's own page first, else the one LOOT names.
fn missing_masters(context: &Context<'_>, mods: &[ModInfo]) -> Vec<mallet_core::MissingMaster> {
    context
        .removal()
        .missing
        .iter()
        .map(|missing| {
            let source = missing.sources.first().cloned();
            let page = source
                .as_ref()
                .and_then(|source| mods.iter().find(|info| info.mod_ref == *source))
                .and_then(|info| info.page.clone())
                .or_else(|| missing.page.clone());
            mallet_core::MissingMaster {
                plugin: missing.plugin.clone(),
                file_there: missing.file_there,
                source,
                page,
                dependents: missing.dependents.clone(),
            }
        })
        .collect()
}

/// The versions of the game, its script extender and the extender's
/// plugins, from their files as they are now (ADR 0079). The plugins are
/// looked for where the game sees them: in the folders a mod manager lays
/// over the data directory first, then in the data directory.
fn read_versions(
    game: Game,
    game_dir: &Path,
    virtual_data: &VirtualData,
) -> mallet_core::facts::VersionFacts {
    let started = Instant::now();
    let install = locate::install_dir(game, game_dir);
    let dirs = locate::extender_plugin_dirs(game, &install, &virtual_data.folders);
    let versions = mallet_game_bethesda::versions::read(game, &install, &dirs);
    tracing::info!(
        game = ?versions.game.map(|version| version.to_string()),
        extender = ?versions
            .extender
            .as_ref()
            .and_then(|extender| extender.version)
            .map(|version| version.to_string()),
        plugins = versions.native_plugins.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read the versions of the game and its script extender's plugins"
    );
    versions
}

/// Whether Base Object Swapper is in the game's data directory, or in a
/// folder a mod manager lays over it (ADR 0064). The same lookup as the
/// Toolbox's, so the two never disagree.
fn object_swapper_installed(game: Game, game_dir: &Path, virtual_data: &VirtualData) -> bool {
    game.has_object_swapper() && locate::object_swapper(game_dir, &virtual_data.folders).is_some()
}

/// Swap files larger than this are not read: a part of a patch is a few
/// kilobytes.
const MAX_SWAP_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// The patches Mod Mallet wrote, here or elsewhere, as the game sees them
/// now: the swap files in the data directory that describe themselves as
/// parts of a patch (ADR 0053), and the one file of patches written before
/// patches had parts. Each patch with the parts that are installed and the
/// mod it came with. Under Mod Organizer the swap files lie in the mods'
/// folders of `virtual_data`, and the copy in the first folder that has
/// one is the one the game reads (ADR 0064). Only reads.
fn installed_patch(
    game_dir: &Path,
    virtual_data: &VirtualData,
    mods: &dyn ModSource,
) -> Option<InstalledPatch> {
    use mallet_game_bethesda::swap;

    let data = locate::data_dir(game_dir);
    let swap_files = |dir: &Path| -> Vec<(String, PathBuf)> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .metadata()
                    .is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_SWAP_FILE_BYTES)
            })
            .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
            .filter(|(name, _)| swap::is_swap_file(name))
            .collect()
    };
    if !data.is_dir() {
        tracing::warn!(data = %data.display(), "data directory not listed");
        return None;
    }
    // The first folder that has a file wins; the data directory comes last.
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for dir in virtual_data.folders.iter().chain(std::iter::once(&data)) {
        for (name, path) in swap_files(dir) {
            if !files
                .iter()
                .any(|(known, _)| known.eq_ignore_ascii_case(&name))
            {
                files.push((name, path));
            }
        }
    }
    files.sort_by_key(|(name, _)| name.to_lowercase());

    let mut patches: Vec<mallet_core::PatchInGame> = Vec::new();
    for (name, path) in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let patch = if let Some(part) = swap::read_part(&text) {
            part
        } else if name.eq_ignore_ascii_case(swap::SWAP_FILE) {
            old_patch(&text)
        } else {
            continue;
        };
        let provider = || mods.provider_of(&GamePath::new(&format!("data/{name}")));
        match patches
            .iter_mut()
            .find(|known| known.patch.name == patch.name)
        {
            Some(known) => known.patch.parts.extend(patch.parts),
            None => patches.push(mallet_core::PatchInGame {
                provider: provider(),
                patch,
            }),
        }
    }
    let first = patches.first()?;
    let provider = first.provider.clone();
    let objects: std::collections::BTreeSet<mallet_core::ObjectRef> = patches
        .iter()
        .flat_map(|known| known.patch.objects())
        .collect();
    tracing::info!(
        patches = patches.len(),
        parts = patches
            .iter()
            .map(|known| known.patch.parts.len())
            .sum::<usize>(),
        objects = objects.len(),
        "found Mod Mallet's patches in the game"
    );
    Some(InstalledPatch {
        objects: objects.into_iter().collect(),
        provider,
        patches,
    })
}

/// A patch written before patches had parts, from its one swap file: one
/// part per plugin, against none.
fn old_patch(text: &str) -> mallet_core::Patch {
    let mut parts: Vec<mallet_core::PatchPart> = Vec::new();
    for object in mallet_game_bethesda::swap::hidden_objects(text) {
        match parts.iter_mut().find(|part| part.plugin == object.plugin) {
            Some(part) => part.objects.push(object),
            None => parts.push(mallet_core::PatchPart {
                plugin: object.plugin.clone(),
                against: None,
                objects: vec![object],
            }),
        }
    }
    mallet_core::Patch {
        name: mallet_core::DEFAULT_PATCH_NAME.to_owned(),
        author: None,
        version: None,
        parts,
        ..mallet_core::Patch::default()
    }
}

/// Pixels per cell of the map's picture.
const MAP_PIXELS_PER_CELL: u32 = 8;

/// A picture of `world` from above, from the terrain LOD textures the game
/// uses, in its archives or loose, or `None` if the worldspace has none.
/// Only reads.
pub fn map_image(options: &ScanOptions, world: &str) -> Option<mallet_core::MapImage> {
    if !options.game().ok()?.has_terrain_lod_pictures() {
        return None;
    }
    let started = Instant::now();
    let library = lod::library(options, world)?;
    let image = mallet_game_bethesda::lod::world_image_in(&library, MAP_PIXELS_PER_CELL)?;
    let png = png::encode_rgba(image.width(), image.height(), &image.rgb, &image.alpha)
        .map_err(|error| tracing::warn!(%error, "map picture not encoded"))
        .ok()?;
    tracing::info!(
        world,
        width = image.width(),
        height = image.height(),
        bytes = png.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "drew the map's picture"
    );
    Some(mallet_core::MapImage {
        world: world.to_owned(),
        west: image.west,
        south: image.south,
        columns: image.columns,
        rows: image.rows,
        image: format!(
            "data:image/png;base64,{}",
            mallet_core::encoding::base64(&png)
        ),
    })
}

/// Runs a scan with the cache at `cache_path`: what is expensive to read
/// and has not changed is taken from the cache, and the result is
/// remembered for [`last_report`]. Each game has a cache of its own next
/// to `cache_path`.
pub fn scan_and_store(options: &ScanOptions, cache_path: &Path) -> Result<ScanReport, EngineError> {
    scan_and_store_with_progress(options, cache_path, &Progress::none())
}

/// Like [`scan_and_store`], and tells `progress` which step it is in and how
/// far it is.
pub fn scan_and_store_with_progress(
    options: &ScanOptions,
    cache_path: &Path,
    progress: &Progress<'_>,
) -> Result<ScanReport, EngineError> {
    let mut store = open_store(&game_cache_path(cache_path, options.game()?))?;
    let report = scan_with(options, Some(&store), progress)?;
    progress.step(ScanStep::Saving);
    store.save_scan(&report)?;
    Ok(report)
}

/// The result of the last stored scan of the game `options` are about, or
/// `None` if there is none.
pub fn last_report(
    options: &ScanOptions,
    cache_path: &Path,
) -> Result<Option<ScanReport>, EngineError> {
    let cache_path = game_cache_path(cache_path, options.game()?);
    if !cache_path.exists() {
        return Ok(None);
    }
    match open_store(&cache_path)?.load_scan() {
        // The store is a cache (ADR 0006): a report another version of Mod
        // Mallet kept, which this one cannot read, is as good as none.
        Err(StoreError::Corrupt(error)) => {
            tracing::info!(%error, "the last report cannot be read; it is left for the next scan");
            Ok(None)
        }
        other => Ok(other?),
    }
}

/// The cache of `game`, next to `cache_path`. Skyrim Special Edition, the
/// first game, keeps the file as it is named; every other game has one
/// with its identifier added (`cache-fallout4.sqlite`).
fn game_cache_path(cache_path: &Path, game: Game) -> PathBuf {
    if game == Game::SkyrimSe {
        return cache_path.to_path_buf();
    }
    let stem = cache_path
        .file_stem()
        .map_or_else(|| "cache".into(), |stem| stem.to_string_lossy());
    let name = match cache_path.extension() {
        Some(extension) => format!("{stem}-{}.{}", game.id(), extension.to_string_lossy()),
        None => format!("{stem}-{}", game.id()),
    };
    cache_path.with_file_name(name)
}

/// Where the cache lives unless the caller chooses another place.
///
/// `None` if the system does not tell where applications may keep local
/// data.
pub fn default_cache_path() -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("mod-mallet")
            .join("cache.sqlite"),
    )
}

pub(crate) fn open_store(cache_path: &Path) -> Result<Store, EngineError> {
    if let Some(directory) = cache_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
    {
        std::fs::create_dir_all(directory).map_err(|source| EngineError::CreateCacheDir {
            path: directory.to_path_buf(),
            source,
        })?;
    }
    Ok(Store::open(cache_path)?)
}

/// [`gather_facts`] with the cache in `store`, if there is one.
fn gather_cached(
    options: &ScanOptions,
    game: Game,
    game_dir: &Path,
    virtual_data: &VirtualData,
    store: Option<&Store>,
    locations: &mut Vec<ScanLocation>,
    progress: &Progress<'_>,
) -> Result<Facts, EngineError> {
    match store {
        // Reading the setup writes thousands of small cache entries.
        Some(store) => store.batched(|| {
            gather_facts(
                options,
                game,
                game_dir,
                virtual_data,
                store,
                locations,
                progress,
            )
        })?,
        None => gather_facts(
            options,
            game,
            game_dir,
            virtual_data,
            &NoCache,
            locations,
            progress,
        ),
    }
}

/// Where the script extender's log is, and how that was found out.
fn extender_log_path(
    options: &ScanOptions,
    game: Game,
    game_dir: &Path,
) -> Option<(PathBuf, LocationOrigin)> {
    match &options.extender_log {
        Some(given) => Some((given.clone(), LocationOrigin::Given)),
        None => {
            locate::extender_log(game, Some(game_dir)).map(|path| (path, LocationOrigin::Standard))
        }
    }
}

/// What the script extender's log says now, for a re-check: the same as a
/// scan reads, from the one file.
pub(crate) fn read_extender(
    options: &ScanOptions,
    game: Game,
    game_dir: &Path,
    virtual_data: &VirtualData,
) -> Result<Option<mallet_core::facts::ExtenderReport>, EngineError> {
    let Some((path, _)) = extender_log_path(options, game, game_dir) else {
        return Ok(None);
    };
    Ok(read_if_exists(&path)?.map(|text| {
        without_removed_plugins(skse_log::parse(game, &text), game, game_dir, virtual_data)
    }))
}

fn gather_facts(
    options: &ScanOptions,
    game: Game,
    game_dir: &Path,
    virtual_data: &VirtualData,
    cache: &dyn TextCache,
    locations: &mut Vec<ScanLocation>,
    progress: &Progress<'_>,
) -> Result<Facts, EngineError> {
    let log_path = extender_log_path(options, game, game_dir);
    // Crash loggers write next to the script extender's log.
    let extender_dir = log_path
        .as_ref()
        .and_then(|(path, _)| path.parent())
        .map(Path::to_path_buf);
    let extender = match log_path {
        Some((path, origin)) => {
            let text = read_if_exists(&path)?;
            locations.push(ScanLocation {
                role: LocationRole::ExtenderLog,
                path: path.display().to_string(),
                origin,
                found: text.is_some(),
            });
            text.map(|text| {
                without_removed_plugins(skse_log::parse(game, &text), game, game_dir, virtual_data)
            })
        }
        None => None,
    };
    if extender.is_none() {
        tracing::info!("no script extender log found");
    }

    let mut facts = Facts {
        extender,
        crashes: read_crash_logs(game, extender_dir.as_deref(), game_dir, locations),
        ..Facts::default()
    };
    // Without a load order there is nothing to say about plugins and
    // archives. The scan still reports what it can, and says what it could
    // not look at.
    match ingest::read_setup_in(
        game,
        game_dir,
        options.local_dir.as_deref(),
        virtual_data,
        cache,
        progress,
    ) {
        Ok(setup) => {
            locations.push(ScanLocation {
                role: LocationRole::PluginList,
                path: setup.plugin_list.display().to_string(),
                // Mod Organizer's list lies in its profile.
                origin: if !virtual_data.folders.is_empty() {
                    LocationOrigin::ManagerSettings
                } else if options.local_dir.is_some() {
                    LocationOrigin::Given
                } else {
                    LocationOrigin::Standard
                },
                found: setup.plugin_list.is_file(),
            });
            facts.loose_files = setup.loose_files;
            facts.archives = setup.archives;
            facts.plugins = setup.plugins;
            facts.unreadable = setup.unreadable;
            facts.mesh_overrides = setup.mesh_overrides;
            facts.foreign_meshes = setup.foreign_meshes;
            facts.mesh_textures = setup.mesh_textures;
            facts.objects = setup.objects;
            if facts.objects.unresolved_game_objects > 0 {
                tracing::warn!(
                    count = facts.objects.unresolved_game_objects,
                    "changes to objects of the game were left out: its own version was not found"
                );
            }
            facts.terrain = setup.terrain;
            facts.markers = setup.markers;
            facts.navmeshes = setup.navmeshes;
            facts.doors = setup.doors;
            tracing::info!(
                placed = facts.objects.placed.len(),
                bases = facts.objects.bases.len(),
                "read placed objects"
            );
            let changed = facts
                .navmeshes
                .changes
                .iter()
                .flat_map(|plugin| &plugin.navmeshes);
            let (with_doors, without): (Vec<_>, Vec<_>) =
                changed.partition(|navmesh| navmesh.doors.is_some());
            tracing::info!(
                changed = with_doors.len() + without.len(),
                unreadable = without.len(),
                "read navigation meshes that mods change"
            );
        }
        Err(error) => {
            tracing::warn!(%error, "the installation could not be read");
            facts.load_order_problem = Some(error.to_string());
        }
    }
    Ok(facts)
}

/// What is learned from the mod manager: which mod each file belongs to,
/// the mods' installers, and what is known about each mod.
type ManagerParts = (Box<dyn ModSource>, Vec<InstallerFacts>, Vec<ModInfo>);

fn load_mod_source(
    options: &ScanOptions,
    game_dir: &Path,
    store: Option<&Store>,
    locations: &mut Vec<ScanLocation>,
) -> Result<ManagerParts, EngineError> {
    let (manifest_path, origin) = match &options.deployment_manifest {
        Some(given) => (given.clone(), LocationOrigin::Given),
        None => (
            mallet_source_vortex::data_manifest_path_for(game_dir, options.game_id()),
            LocationOrigin::Standard,
        ),
    };
    let manifest = read_if_exists(&manifest_path)?;
    locations.push(ScanLocation {
        role: LocationRole::DeploymentManifest,
        path: manifest_path.display().to_string(),
        origin,
        found: manifest.is_some(),
    });
    let Some(manifest) = manifest else {
        tracing::info!("no Vortex deployment found; files will not be attributed to mods");
        // Vortex's state still names the mods and says which are on; no
        // file is attributed to one, as nothing was deployed.
        let manager = installers::read(options, &VortexDeployment::default(), store, locations)?;
        if manager.mods.is_empty() {
            return Ok((Box::new(NoModSource), Vec::new(), Vec::new()));
        }
        return Ok((
            Box::new(VortexDeployment::default().with_names(manager.names)),
            manager.installers,
            manager.mods,
        ));
    };
    let deployment = match VortexDeployment::parse(&manifest, &game_dir.to_string_lossy()) {
        // The manifest lies in the data folder it describes, but names
        // another: the game was moved since Vortex last deployed. Its files
        // are where the manifest lies (ADR 0065).
        Err(VortexError::TargetOutsideGame { target, .. })
            if origin == LocationOrigin::Standard =>
        {
            tracing::warn!(
                %target,
                "the deployment names another folder; read where it lies"
            );
            VortexDeployment::parse_at(&manifest, mallet_game_bethesda::DATA_DIR)?
        }
        other => other?,
    };
    let deployment = staging::read(options, deployment, store, locations);
    tracing::info!(
        files = deployment.file_count(),
        mods = deployment.mod_count(),
        "read Vortex deployment"
    );
    let manager = installers::read(options, &deployment, store, locations)?;
    let switched_off: Vec<String> = manager
        .mods
        .iter()
        .filter(|info| !info.enabled)
        .map(|info| info.mod_ref.id.clone())
        .collect();
    let deployment = staging::read_switched_off(options, deployment, &switched_off, store);
    Ok((
        Box::new(deployment.with_names(manager.names)),
        manager.installers,
        manager.mods,
    ))
}

/// Leaves out the plugins of the extender's log that are no longer in the
/// game. The log describes the last start of the game; a plugin removed
/// since, by switching its mod off for example, will not be tried again,
/// and reporting it would ask the user to fix what they already fixed.
fn without_removed_plugins(
    report: ExtenderReport,
    game: Game,
    game_dir: &Path,
    virtual_data: &VirtualData,
) -> ExtenderReport {
    // Without the game's data folder there is nothing to compare with; the
    // scan reports that on its own.
    if !locate::data_dir(game_dir).is_dir() {
        return report;
    }
    // The plugin folder lies below the installation, which for Oblivion
    // Remastered is not the folder the checks read (ADR 0065); Mod
    // Organizer shows the game the plugins in the mods' folders too. Each
    // in every spelling it has on disk.
    let install = locate::install_dir(game, game_dir);
    let there: Vec<String> = locate::extender_plugin_dirs(game, &install, &virtual_data.folders)
        .iter()
        .flat_map(|dir| file_names(dir))
        .collect();
    keep_plugins_there(report, &there)
}

/// The names of the files directly in `dir`; none where it cannot be
/// listed.
fn file_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

/// Leaves out the plugins of `report` whose file is not among `there`, the
/// names of the files in the extender's plugin folders. A name matches
/// whatever its case: the log names a plugin as the game opened it, which
/// on Linux need not be how it is spelt on disk.
fn keep_plugins_there(mut report: ExtenderReport, there: &[String]) -> ExtenderReport {
    report.plugins.retain(|plugin| {
        let present = there
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&plugin.file_name));
        if !present {
            tracing::info!(
                plugin = %plugin.file_name,
                "left out: named in the extender's log, but no longer in the game"
            );
        }
        present
    });
    report
}

/// Reads the recent reports of the crash loggers, which write next to the
/// script extender's log in `extender_dir` and below `game_dir`, and notes
/// each of their folders that exists among the places looked at.
fn read_crash_logs(
    game: Game,
    extender_dir: Option<&Path>,
    game_dir: &Path,
    locations: &mut Vec<ScanLocation>,
) -> mallet_core::facts::CrashFacts {
    let folders = crash_logs::folders(extender_dir, game_dir);
    for (folder, _) in folders.iter().filter(|(folder, _)| folder.is_dir()) {
        locations.push(ScanLocation {
            role: LocationRole::CrashLogs,
            path: folder.display().to_string(),
            origin: LocationOrigin::Standard,
            found: true,
        });
    }
    let mut crashes = crash_logs::read(&folders, std::time::SystemTime::now());
    // A crash in a program file of a mod is mapped to its mod where the
    // game's extender keeps its plugins, which is not the same in every
    // game.
    let extender = game.script_extender();
    crashes.plugin_dir = Some(GamePath::new(extender.plugin_dir));
    crashes.extender_library = Some(extender.library_prefix()).filter(|prefix| !prefix.is_empty());
    tracing::info!(
        reports = crashes.logs.len(),
        days = crashes.window_days,
        "read crash reports"
    );
    crashes
}

/// Reads a text file. A file that does not exist is `None`, not an error:
/// a setup without a script extender or without Vortex is a valid setup.
///
/// Bytes that are not valid UTF-8 are replaced, because logs and manifests
/// written on Windows may contain file names in a legacy encoding.
fn read_if_exists(path: &Path) -> Result<Option<String>, EngineError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(EngineError::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// How many DLLs of the script extender's plugin folder were read as
/// plugins from their files (ADR 0079).
pub(crate) fn read_plugins(facts: &Facts) -> u32 {
    use mallet_core::facts::versions::PluginDeclaration;
    count(
        facts
            .versions
            .native_plugins
            .iter()
            .filter(|plugin| {
                matches!(
                    plugin.declaration,
                    PluginDeclaration::VersionData(_)
                        | PluginDeclaration::QueryOnly
                        | PluginDeclaration::Library
                )
            })
            .count(),
    )
}

/// The readings of the paths around places, if they came back one per
/// reading asked, in order; any other number cannot be matched to its place
/// and is reported as unreadable instead of being used.
fn matched_readings<T>(
    asked: usize,
    read: Vec<T>,
) -> Result<Vec<T>, mallet_core::facts::UnreadableFile> {
    if read.len() == asked {
        return Ok(read);
    }
    tracing::error!(
        asked,
        answered = read.len(),
        "the paths around places came back in another number than asked for: not used"
    );
    Err(mallet_core::facts::UnreadableFile {
        path: mallet_core::GamePath::new("navmeshes"),
        reason: "the paths around some places could not be matched to what was asked for"
            .to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use mallet_core::GamePath;
    use mallet_core::facts::{ExtenderPlugin, ExtenderPluginStatus, ExtenderReport};

    use super::{keep_plugins_there, matched_readings};

    #[test]
    fn readings_that_do_not_match_what_was_asked_are_reported_not_used() {
        assert_eq!(matched_readings(2, vec![1, 2]).ok(), Some(vec![1, 2]));
        assert_eq!(matched_readings(0, Vec::<u8>::new()).ok(), Some(Vec::new()));
        for read in [vec![1], vec![1, 2, 3], Vec::new()] {
            let unreadable = matched_readings(2, read).unwrap_err();
            assert_eq!(unreadable.path, GamePath::new("navmeshes"));
        }
    }

    #[test]
    fn a_plugin_spelt_otherwise_on_disk_is_still_in_the_game() {
        // On Linux `Foo.DLL` is not found by joining `foo.dll`; the
        // names decide, whatever their case.
        let report = ExtenderReport {
            extender_version: None,
            game_version: None,
            plugin_dir: GamePath::new("data/skse/plugins"),
            plugins: ["foo.dll", "gone.dll"]
                .into_iter()
                .map(|name| ExtenderPlugin {
                    file_name: name.to_owned(),
                    status: ExtenderPluginStatus::Loaded,
                })
                .collect(),
        };
        let kept = keep_plugins_there(report, &["Foo.DLL".to_owned(), "other.dll".to_owned()]);
        let names: Vec<&str> = kept
            .plugins
            .iter()
            .map(|plugin| plugin.file_name.as_str())
            .collect();
        assert_eq!(names, ["foo.dll"]);
    }
}
