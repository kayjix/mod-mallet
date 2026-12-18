//! Mod Mallet's project automation.
//!
//! Everything a contributor or CI runs beyond plain `cargo build` lives here
//! as Rust, so it behaves the same on Windows, Linux and macOS and needs no
//! shell (ADR 0016). Run `cargo xtask --help` for the list of commands.

mod app;
mod architecture;
mod catalogue_timing;
mod ci;
mod commit_msg;
mod fuzz_smoke;
mod generate;
mod reference_places;
mod tools;
mod versions;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Mod Mallet's project automation.
#[derive(Debug, Parser)]
#[command(name = "cargo xtask")]
struct Xtask {
    #[command(subcommand)]
    task: Task,
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Regenerate the files that are derived from the code: JSON schemas,
    /// TypeScript types and the reference pages of the documentation.
    Gen {
        /// Change nothing; fail if a generated file is out of date.
        #[arg(long)]
        check: bool,
    },
    /// Run every check that CI runs.
    Ci {
        /// Leave out the desktop app, which needs a built frontend and, on
        /// Linux, system libraries.
        #[arg(long)]
        skip_desktop: bool,
        /// Fail instead of skipping a check when its tool is not installed.
        #[arg(long)]
        require_tools: bool,
    },
    /// Build the desktop app, frontend included, and start it.
    App {
        /// Build an optimized app; slower to build.
        #[arg(long)]
        release: bool,
        /// Only build; do not start the app.
        #[arg(long)]
        no_run: bool,
    },
    /// Check that a commit message follows the Conventional Commits format.
    CommitMsg {
        /// The file git wrote the message to. Asked from git if omitted,
        /// which the hook relies on: lefthook splits a path with spaces.
        file: Option<PathBuf>,
    },
    /// Build the documentation site into `docs/book`.
    Docs {
        /// Open the site in a browser afterwards.
        #[arg(long)]
        open: bool,
    },
    /// Sum up what the 3D views would draw at a few reference places of
    /// this machine's Skyrim Special Edition setup and compare it with the
    /// baseline kept outside the repository (only reads the setup).
    ReferencePlaces {
        /// The game's folder, if it is not found by itself.
        #[arg(long)]
        game_dir: Option<PathBuf>,
        /// Keep this run as the new baseline.
        #[arg(long)]
        accept: bool,
        /// Leave out the benchmark of the paths the generator builds, which
        /// reads the game's own cells and takes a while.
        #[arg(long)]
        no_navmesh: bool,
        /// How many times the generator is timed at each place of the benchmark;
        /// the times printed are the median of each stage over the runs (the
        /// scores are those of the first run). One run keeps the command fast.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=99))]
        runs: u32,
    },
    /// Time the Assets catalogue on this machine's real setup: the first read
    /// and the read from Mod Mallet's cache. Only reads the setup; build with
    /// `--release`.
    CatalogueTiming {
        /// Delete the cache file of this command first, so that the first read
        /// is a real one. Without it, the cache a run kept is read.
        #[arg(long)]
        fresh: bool,
        /// Use this cache file instead of the one of this command, for example
        /// a copy of the app's own cache (`--fresh` deletes it).
        #[arg(long)]
        cache: Option<PathBuf>,
        /// Write the catalogue that was read as JSON into this file, to
        /// compare two builds. Writes outside the repository only.
        #[arg(long)]
        write_json: Option<PathBuf>,
    },
    /// Feed every reader of untrusted files (plugins, archives, meshes,
    /// navigation meshes, Steam's key-values, installers, textures) damaged
    /// and random input and fail if one panics or hangs. A quick stand-in
    /// for the fuzz targets in `fuzz/`, which need a nightly compiler.
    FuzzSmoke {
        /// How many inputs each reader gets.
        #[arg(long, default_value_t = 20_000)]
        inputs: u32,
        /// The seed of the random numbers; the same seed gives the same
        /// inputs.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Write the starting files as a corpus for `cargo fuzz` into this
        /// folder (one folder per target) and stop.
        #[arg(long)]
        write_seeds: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let root = workspace_root();
    let result = match Xtask::parse().task {
        Task::Gen { check } => generate::run(&root, check),
        Task::Ci {
            skip_desktop,
            require_tools,
        } => ci::run(&root, skip_desktop, require_tools),
        Task::App { release, no_run } => app::run(&root, release, !no_run),
        Task::CommitMsg { file } => commit_msg::run(file),
        Task::Docs { open } => tools::build_docs(&root, open),
        Task::ReferencePlaces {
            game_dir,
            accept,
            no_navmesh,
            runs,
        } => reference_places::run(game_dir, accept, !no_navmesh, runs),
        Task::CatalogueTiming {
            fresh,
            cache,
            write_json,
        } => catalogue_timing::run(fresh, cache, write_json),
        Task::FuzzSmoke {
            inputs,
            seed,
            write_seeds,
        } => fuzz_smoke::run(&root, inputs, seed, write_seeds.as_deref()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// The directory that holds the workspace's `Cargo.toml`.
fn workspace_root() -> PathBuf {
    let xtask_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    xtask_dir.parent().unwrap_or(xtask_dir).to_path_buf()
}
