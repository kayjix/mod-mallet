//! Game-neutral domain model of Mod Mallet.
//!
//! Everything else in the workspace speaks in the types defined here:
//!
//! * [`Facts`] are what the ingest stage learned about a setup.
//! * A [`Finding`] is one problem an analysis derived from those facts.
//! * A [`ScanReport`] is the result handed to the command line and the
//!   desktop app.
//! * An [`Action`] is something that can be done about a finding, by the
//!   tool that owns the change.
//! * [`ModSource`] is the seam behind which a mod manager lives.
//!
//! This crate holds no code that reads a game's files or a mod manager's data, and it performs no file,
//! process or network access (ADR 0004 and ADR 0010). Keeping it that way
//! is what lets adapters for further games and managers be added later
//! without touching the analyses.

pub mod action;
pub mod action_places;
pub mod anchors;
pub mod area_paths;
pub mod cache;
pub mod catalogue;
pub mod compare;
pub mod doors;
pub mod duel;
pub mod encoding;
pub mod facts;
pub mod finding;
pub mod games;
pub mod grid;
pub mod kinds;
pub mod managers;
pub mod mesh;
pub mod mods;
pub mod moves;
pub mod navmesh_quality;
pub mod patch;
pub mod patch_clash;
pub mod path;
pub mod path_build;
pub mod path_edits;
pub mod paths_between;
pub mod paths_world;
pub mod placed;
pub mod world_module;

pub mod preferences;
pub mod progress;
pub mod reach;
pub mod recheck;
pub mod repair_proof;
pub mod report;
pub mod routes;
pub mod separation;
pub mod share;
pub mod steam;
pub mod toolbox;
pub mod trouble;
pub mod unreal;
pub mod versions;
pub mod walkway_repair;

pub use action::{Action, ActionOutcome, ActionStatus, ObjectRef, OptionToTick};
pub use cache::{NoCache, TextCache};
pub use doors::{
    DoorDestination, DoorGroup, DoorMerge, DoorPreview, DoorRefusal, RecordChange,
    RefusedDoorMerge, StackedDoor,
};
pub use facts::Facts;
pub use finding::{ArgValue, Confidence, Finding, FindingId, Party, Severity, Subject};
pub use kinds::KindInfo;
pub use managers::{KnownInstance, KnownManager, ManagerChoice};
pub use mods::{ModRef, ModSource, NoModSource, SwitchedOffPlugin};
pub use patch::{
    BookPatch, DEFAULT_PATCH_NAME, HiddenHow, HiddenWith, LoadedPatch, PATCH_MANIFEST_FILE,
    PATCH_MANIFEST_FORMAT, PairRule, Patch, PatchBook, PatchInGame, PatchManifest, PatchPart,
    PatchWritten, PlaceCheck, RunDecision, RunRequest, RunRule, RunUnticked, StepRun, WrittenMod,
};
pub use path::GamePath;
pub use preferences::{PatchPreferences, PreferenceAnswer, PreferenceAnswerKind, PreferenceRule};
pub use progress::{PatchPhase, PatchProgress, Progress, ScanProgress, ScanStep};
pub use recheck::{ChangeSource, RecheckPart, RecheckPlan, WatchPoll};
pub use report::{
    FilePreview, GameChoice, GameInfo, GameLack, GameSupport, HealthVerdict, InstalledPatch,
    KnownGame, LastHealth, LoadedPlugin, LocationOrigin, LocationRole, MapBounds, MapCell,
    MapImage, MapMarker, MapPassage, MapSpot, MapTerrain, MapWorld, MissingMaster, ModInfo,
    PassageGameObject, PassageSeverity, PlaceKind, PlaceOrigin, PreviewVersion, ScanLocation,
    ScanReport, SpotKind, SpotLocation, SpotPart, TakenBack, WorldMap, WorldOrigin,
};
pub use share::{Placeholder, SharedReport, Shortener};
pub use steam::{SteamAchievements, SteamAchievementsStatus};
pub use toolbox::{Tool, ToolGroup, ToolNeed, ToolReason, ToolState};
pub use trouble::{
    Hotspot, ModTrouble, PairTrouble, TroubleGrade, TroublePartner, TroubleReason, TroubleReport,
};
pub use unreal::{PakFolder, UnrealPak};
pub use versions::{
    ModStep, PluginStep, PluginVersion, VersionChanges, VersionSnapshot, VersionStep,
};
