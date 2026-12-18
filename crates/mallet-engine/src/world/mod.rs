//! The parallel tile engine of "Mallet your world" (ADR 0124).
//!
//! It judges the navigation meshes of many cells at once and only reads:
//! nothing here writes into a game, a mod or a mod manager. The pieces:
//!
//! - [`snapshot`]: what one read of the setup holds, cut into cells; shared
//!   by all workers, never changed after the read.
//! - [`detect`]: the detector a run is given, a pure function of one cell;
//!   [`audited`] is the one the app uses.
//! - [`tiles`]: how cells are cut into tiles, and the order tiles are
//!   repaired in.
//! - [`pool`]: workers, the core cap, stop and pause.
//! - [`models`]: model surfaces read once per run and shared.
//! - [`fingerprint`], [`cache`]: what a result depends on, and the two kinds
//!   of file that keep results and fingerprints between runs.
//! - [`run`]: the run itself and its handle; [`changed`]: the cheap check
//!   after a scan; [`setup`]: the reader of the real setup.

pub mod audited;
pub mod cache;
pub mod changed;
pub mod detect;
pub mod fingerprint;
pub mod hash;
pub mod models;
pub mod pool;
pub mod provisional;
pub mod run;
pub mod setup;
pub mod snapshot;
pub mod source;
pub mod tiles;
