//! The result of a scan.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Finding, FindingId, ModRef, ObjectRef};

/// Version of the [`ScanReport`] contract.
///
/// Raise it whenever a field is removed or changes meaning, so consumers
/// such as the desktop app or a mod manager extension can tell (ADR 0012).
pub const SCHEMA_VERSION: u32 = 1;

/// The game a scan looked at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GameInfo {
    /// Identifier of the game adapter, for example `skyrimse`.
    pub id: String,
    /// The game's name.
    pub name: String,
    /// The game's version, if it could be determined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The script extender's version, if one is installed and has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extender_version: Option<String>,
    /// Whether the game draws its world with Unreal Engine from assets of
    /// its own (Oblivion Remastered), so that the meshes and textures in
    /// its data folder, and views of them, say nothing about what is seen
    /// (ADR 0065).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unreal_visuals: bool,
    /// The parts of Mod Mallet that do not apply to this game, so that the
    /// window can say why instead of showing them empty (ADR 0078).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lacks: Vec<GameLack>,
}

/// A part of Mod Mallet that does not apply to a game.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum GameLack {
    /// The catalogue: it knows the item records of the Skyrim games only.
    Catalogue,
    /// Mod Mallet's patches: they are read by Base Object Swapper, which
    /// the game does not have.
    Patches,
    /// The plugins Mod Mallet writes, of moves, paths and doors: written
    /// for Skyrim Special Edition's format only.
    WrittenPlugins,
    /// The paths characters walk, and what can still be reached: the game
    /// keeps them in a form Mod Mallet does not read, path grids in
    /// Oblivion and an older layout of navigation meshes in Fallout 3 and
    /// New Vegas.
    Walkways,
}

/// What a place the scan looked at is for.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum LocationRole {
    /// The directory the game is installed in.
    GameDir,
    /// The game's list of active plugins.
    PluginList,
    /// The log of the script extender.
    ExtenderLog,
    /// The mod manager's saved state: installed mods and installer choices.
    ManagerState,
    /// The directory the mod manager keeps downloaded mod archives in.
    Downloads,
    /// The program used to look into mod archives.
    Unpacker,
    /// The mod manager's record of the files it deployed.
    DeploymentManifest,
    /// The list of community-maintained rules about plugins, the LOOT
    /// masterlist.
    Masterlist,
    /// A folder crash loggers write their reports to.
    CrashLogs,
    /// The folder the mod manager keeps every installed mod's files in,
    /// deployed or not. Only the names of the files are read.
    ModStaging,
    /// The instance of a mod manager that keeps its settings in a folder
    /// of their own, Mod Organizer 2: its settings, the profile in use and
    /// what it knows about each mod (ADR 0064).
    ManagerInstance,
    /// The folder of a mod manager that leaves the files in each mod's
    /// folder, Mod Organizer 2. The game sees them there, so the files the
    /// game would read are read there (ADR 0064).
    ManagerMods,
}

/// How Mod Mallet came to look at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LocationOrigin {
    /// The user named it.
    Given,
    /// It was read from the entry the game's launcher writes into the
    /// Windows registry.
    Registry,
    /// It is the place where the game or the mod manager always puts this
    /// file.
    Standard,
    /// It was found in one of Steam's game libraries.
    Steam,
    /// It was read from the entry GOG Galaxy writes into the Windows
    /// registry.
    Gog,
    /// It is named in the mod manager's record of the files it deployed.
    Manager,
    /// It is named in the mod manager's own settings.
    ManagerSettings,
}

/// How far Mod Mallet can look at a setup of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum GameSupport {
    /// Every check Mod Mallet has runs for this game.
    Full,
    /// The load order, files, archives, plugins, placed objects, the map
    /// and the toolbox are read; checks that need more knowledge of the
    /// game, such as the kinds of its map's places, are still missing.
    Basic,
}

/// The games Mod Mallet knows, and which of them the user looks at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GameChoice {
    /// The identifier of the game the user looks at.
    pub active: String,
    /// Every game Mod Mallet knows, in the order they are offered.
    pub games: Vec<KnownGame>,
}

/// A game Mod Mallet knows, and where it is on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct KnownGame {
    /// Identifier of the game, the same the mod manager uses, for example
    /// `skyrimse`.
    pub id: String,
    /// The game's name.
    pub name: String,
    /// How far Mod Mallet can look at a setup of this game.
    pub support: GameSupport,
    /// The directory the game is installed in, if it was found or named.
    pub dir: Option<String>,
    /// How the directory was found.
    pub origin: Option<LocationOrigin>,
    /// The short name of the game's script extender, such as `SKSE`.
    pub script_extender: String,
    /// How healthy its setup was when the user last looked at it, so that
    /// every game scanned shows its score, not only the one in use (ADR
    /// 0048). `None` while it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_health: Option<LastHealth>,
}

/// The health of a game's setup as the window last weighed it (ADR 0045),
/// kept with the game's settings. The window weighs it from the last scan
/// and the decisions; the engine only keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LastHealth {
    /// The score, from 0 to 100.
    pub score: u8,
    /// The verdict in one word.
    pub verdict: HealthVerdict,
    /// When the scan it was weighed from was made, in seconds since 1970.
    pub scanned_at: u64,
}

/// What a setup is like, in one word (ADR 0045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HealthVerdict {
    /// It plays well.
    Good,
    /// It plays, but will look wrong in places.
    Suffers,
    /// It is likely to crash.
    Crashes,
}

/// A place the scan looked at, so that nobody has to wonder what was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScanLocation {
    /// What the place is for.
    pub role: LocationRole,
    /// The path on this machine.
    pub path: String,
    /// How Mod Mallet came to look there.
    pub origin: LocationOrigin,
    /// Whether something was there to read.
    pub found: bool,
}

/// Everything one scan found.
///
/// This is the contract between the engine and whatever shows the result.
/// Its JSON form is described by `schemas/scan-report.schema.json`, which is
/// generated from this type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    /// Version of this contract, see [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// When the scan ran, in seconds since 1970-01-01 UTC.
    pub scanned_at: u64,
    /// The game that was scanned.
    pub game: GameInfo,
    /// How many script extender plugins were examined.
    pub extender_plugins_checked: u32,
    /// How many active plugins were read.
    #[serde(default)]
    pub plugins_checked: u32,
    /// How many archives were read.
    #[serde(default)]
    pub archives_checked: u32,
    /// How many mod installers were read.
    #[serde(default)]
    pub installers_checked: u32,
    /// How many replacement meshes were compared with the mesh they
    /// replace.
    #[serde(default)]
    pub meshes_checked: u32,
    /// The places the scan looked at. Mod Mallet does not search the disk:
    /// it reads these places and what lies below the game directory.
    #[serde(default)]
    pub locations: Vec<ScanLocation>,
    /// The findings, most severe first.
    pub findings: Vec<Finding>,
    /// What the mod manager knows about the installed mods.
    #[serde(default)]
    pub mods: Vec<ModInfo>,
    /// Where mods place objects, and where they collide.
    #[serde(default)]
    pub map: WorldMap,
    /// Whether Base Object Swapper is installed, the script extender plugin
    /// that hides objects for Mod Mallet.
    #[serde(default)]
    pub object_swapper: bool,
    /// The patch Mod Mallet wrote earlier, as it is in the game now, if
    /// there is one.
    #[serde(default)]
    pub installed_patch: Option<InstalledPatch>,
    /// The findings about two mods, gathered pair by pair.
    #[serde(default)]
    pub duels: Vec<crate::duel::ModDuel>,
    /// The mods for the game's Unreal Engine side, for a game drawn with
    /// it (ADR 0065).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreal_paks: Vec<crate::UnrealPak>,
    /// The plugins of mods the mod manager keeps switched off, whose
    /// collisions and decisions wait until the mod is on again (ADR 0061).
    #[serde(default)]
    pub switched_off_plugins: Vec<crate::SwitchedOffPlugin>,
    /// The mod manager the scan was set to read, by its identifier
    /// (`vortex`, `mo2`). Actions are worded for it. `None` in older reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manager: Option<String>,
    /// The active plugins in the order the game loads them, each with the
    /// plugins it needs (ADR 0068).
    #[serde(default)]
    pub load_order: Vec<LoadedPlugin>,
    /// The versions this scan saw, for the next scan to compare with
    /// (ADR 0079).
    #[serde(default)]
    pub versions: crate::VersionSnapshot,
    /// What changed in the versions since an earlier scan, and what of it
    /// no longer fits (ADR 0079).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_changes: Option<crate::VersionChanges>,
    /// The navigation meshes behind the findings about paths between mods,
    /// one by one, for the page that repairs them (ADR 0093).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path_conflicts: Vec<crate::paths_between::PathConflict>,
    /// The places where two plugins laid paths over each other, behind
    /// the finding `navmeshes.paths-stacked`, for the page of paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path_stacks: Vec<crate::paths_between::PathStack>,
    /// The places where a mod placed objects without paths, behind the
    /// finding `navmeshes.objects-without-paths`, for the page of paths
    /// (ADR 0118).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlaid_paths: Vec<crate::path_build::UnlaidPaths>,
    /// The pairs of doors merged by hand that can no longer be merged,
    /// behind the finding `doors.merge-refused`, for the window to take
    /// them apart.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub door_merges_refused: Vec<crate::RefusedDoorMerge>,
    /// The plugins that active plugins need but that are not loaded, each
    /// with the mod that has it and the plugins that need it: what is left
    /// behind when a mod is removed or switched off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_masters: Vec<MissingMaster>,
    /// The trouble each mod makes and the pairs that meet at many places
    /// (ADR 0120).
    #[serde(default, skip_serializing_if = "crate::TroubleReport::is_empty")]
    pub trouble: crate::TroubleReport,
}

/// A plugin that active plugins need and the game does not load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissingMaster {
    /// The plugin, as the first plugin that needs it names it.
    pub plugin: String,
    /// Whether its file is in the data directory all the same, only not
    /// active.
    pub file_there: bool,
    /// The mod the mod manager keeps switched off that has it, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ModRef>,
    /// Where to get the mod: its page as the mod manager knows it, else the
    /// page LOOT names for the plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// The active plugins that need it, in load order.
    pub dependents: Vec<String>,
}

/// An active plugin, at its place in the load order, and the plugins it
/// needs to be loaded before it, its masters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadedPlugin {
    /// The plugin's file name in the spelling of the load order.
    pub name: String,
    /// Whether it comes with the game, with the Creation Club content the
    /// game loads on its own, or with a mod.
    pub origin: WorldOrigin,
    /// File names of the plugins it needs, as it names them. One that is
    /// not in the load order is not loaded.
    pub masters: Vec<String>,
    /// The mod it comes from, if the mod manager knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<ModRef>,
    /// The option of its mod's installer that put it into the game, as
    /// `step › group › option`, where the installer is known. A patch
    /// installed this way is left out by running the installer again
    /// without the option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<String>,
    /// The tool that made it from the whole load order, such as DynDOLOD,
    /// where its name says so; such a plugin stays after Mod Mallet's own
    /// (ADR 0116).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_by: Option<String>,
}

/// Every version of one file that the setup has, as pictures for the
/// window: the copies in archives first, the one the game uses last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FilePreview {
    /// The file, below the data directory.
    pub path: String,
    /// Its versions, the one the game uses last.
    pub versions: Vec<PreviewVersion>,
}

/// One version of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PreviewVersion {
    /// The archive it is in, or `None` for a loose file.
    pub archive: Option<String>,
    /// The mod it comes from, if the mod manager knows.
    pub provider: Option<ModRef>,
    /// The picture, a PNG as a `data:` address, if the file could be shown.
    pub image: Option<String>,
    /// Whether it is the game's own copy, from an archive the game itself
    /// brings: what a mod leaves in place where it has none.
    #[serde(default)]
    pub original: bool,
}

/// A picture of a worldspace from above, made from the terrain textures in
/// the user's own game, for drawing the map on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapImage {
    /// The worldspace.
    pub world: String,
    /// The westmost cell column it shows.
    pub west: i32,
    /// The southmost cell row it shows.
    pub south: i32,
    /// How many cell columns it shows.
    pub columns: u32,
    /// How many cell rows it shows.
    pub rows: u32,
    /// The picture, a PNG as a `data:` address. Its top row is the north.
    pub image: String,
}

/// The patches of Mod Mallet that are in the game: the objects they hide,
/// and each patch with its parts and the mod that brought it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPatch {
    /// The objects they hide, each once.
    pub objects: Vec<ObjectRef>,
    /// The mod the first patch belongs to, if the mod manager knows it.
    pub provider: Option<ModRef>,
    /// Each patch by its name, with the parts that are installed
    /// (ADR 0053).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patches: Vec<crate::PatchInGame>,
}

/// What a mod manager knows about one installed mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    /// The mod.
    #[serde(rename = "mod")]
    pub mod_ref: ModRef,
    /// Whether the mod is enabled in the profile in use.
    pub enabled: bool,
    /// The installed version, as the mod's author numbers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The newest version the mod manager knows of, if it is another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer_version: Option<String>,
    /// Who made the mod.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// The page the mod was downloaded from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// Where mods place objects in the world, cell by cell, and where objects
/// of two mods collide.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorldMap {
    /// The mods (or plugins, where no mod is known) that place objects.
    /// Cells refer to them by their position in this list.
    pub owners: Vec<String>,
    /// The worldspaces in which mods place objects outside: first the one
    /// with the most cells where several mods meet, then by objects.
    pub worlds: Vec<MapWorld>,
    /// Every collision that a finding reports.
    pub spots: Vec<MapSpot>,
    /// Where two mods build the same thing twice, each passage to be
    /// decided as a whole (ADR 0072): the most serious first.
    #[serde(default)]
    pub passages: Vec<MapPassage>,
}

/// One worldspace on the map.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapWorld {
    /// The worldspace's internal name, as the game's console knows it.
    pub name: String,
    /// What to call it: the name the game shows, or else the internal
    /// name made readable.
    #[serde(default)]
    pub title: String,
    /// Whether it comes with the game, with its Creation Club content or
    /// with a mod.
    #[serde(default)]
    pub origin: WorldOrigin,
    /// For a world of a mod or of the Creation Club: the mod, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_name: Option<String>,
    /// The worldspaces drawn on this one's map, by internal name: the
    /// smaller worlds that use its land, such as a city inside its walls.
    /// Their objects, places and spots are drawn here.
    #[serde(default)]
    pub children: Vec<String>,
    /// The cells the world spans (west, south, east, north), from the
    /// world's own bounds or else its land.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<MapBounds>,
    /// How many cells have land.
    #[serde(default)]
    pub land_cells: u32,
    /// Whether it is a small world: flagged so by the game, or with little
    /// land, and without a collision spot.
    #[serde(default)]
    pub small: bool,
    /// Whether it is the game's main world, which the map opens on.
    #[serde(default)]
    pub main: bool,
    /// The cells in which mods place objects.
    pub cells: Vec<MapCell>,
    /// The shape of the land, where it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<MapTerrain>,
    /// The places of the world map: the game's own and those mods add,
    /// change or remove.
    #[serde(default)]
    pub markers: Vec<MapMarker>,
}

/// Where a worldspace comes from.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum WorldOrigin {
    /// The game itself or its DLC.
    #[default]
    Game,
    /// Creation Club content the game lists as its own.
    CreationClub,
    /// A mod.
    Mod,
}

/// A rectangle of cells, edges included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapBounds {
    /// The westernmost column.
    pub west: i32,
    /// The southernmost row.
    pub south: i32,
    /// The easternmost column.
    pub east: i32,
    /// The northernmost row.
    pub north: i32,
}

/// A place of the world map, such as a town or a cave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapMarker {
    /// The name the game's map shows.
    pub name: String,
    /// What kind of place it is.
    pub kind: PlaceKind,
    /// Where it is now, in game units: east, north and height.
    pub position: [i32; 3],
    /// Whose place it is.
    pub origin: PlaceOrigin,
    /// The mod that added, changed or removed it, as a position in
    /// [`WorldMap::owners`]. Absent for the game's own places.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<u32>,
    /// Where the game puts it, if a mod moved it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<[i32; 3]>,
    /// What the game calls it, if a mod renamed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed_from: Option<String>,
    /// The command of the game's console that takes the player there.
    pub console: String,
}

/// Whose a place of the world map is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceOrigin {
    /// The game's own, unchanged.
    Game,
    /// Added by a mod.
    Added,
    /// The game's own, moved, renamed or made another kind by a mod.
    Changed,
    /// The game's own or another mod's, removed by a mod.
    Removed,
}

/// The kinds of places of the world map, grouped as the game's map shows
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceKind {
    /// A city, the seat of a hold, or a hold's palace.
    City,
    /// A town.
    Town,
    /// A small settlement.
    Settlement,
    /// A castle, a hold's keep or another stronghold of a lord.
    Castle,
    /// A cave.
    Cave,
    /// A camp, often of bandits.
    Camp,
    /// A fort.
    Fort,
    /// A Nordic ruin or barrow.
    NordicRuin,
    /// A Dwemer ruin.
    DwemerRuin,
    /// A shipwreck.
    Shipwreck,
    /// A grove.
    Grove,
    /// A landmark, such as a standing stone or a temple.
    Landmark,
    /// A dragon lair or a word wall on a peak.
    DragonLair,
    /// A farm.
    Farm,
    /// A wood mill.
    WoodMill,
    /// A mine.
    Mine,
    /// A camp of the Imperial Legion.
    ImperialCamp,
    /// A camp of the Stormcloaks.
    StormcloakCamp,
    /// A standing stone.
    Doomstone,
    /// A wheat mill.
    WheatMill,
    /// A smelter.
    Smelter,
    /// A stable.
    Stable,
    /// An Imperial watchtower.
    ImperialTower,
    /// A clearing.
    Clearing,
    /// A mountain pass.
    Pass,
    /// An altar or shrine to the Divines.
    Shrine,
    /// A lighthouse.
    Lighthouse,
    /// An Orc stronghold.
    OrcStronghold,
    /// A giant camp.
    GiantCamp,
    /// A shack.
    Shack,
    /// A Nordic tower.
    NordicTower,
    /// A Nordic dwelling.
    NordicDwelling,
    /// Docks.
    Docks,
    /// A shrine of a Daedric Prince.
    DaedricShrine,
    /// A passage to another land, such as the boat to Solstheim.
    Passage,
    /// A vault of Vault-Tec (the Fallout games).
    Vault,
    /// The ruins of a town or of city blocks (the Fallout games).
    Ruin,
    /// A factory or another industrial site.
    Factory,
    /// A station of the subway or the railway.
    Station,
    /// A building of offices, homes, a school, a hospital or the like (the
    /// Fallout games).
    Building,
    /// An Ayleid ruin (Oblivion).
    AyleidRuin,
    /// A gate to Oblivion (Oblivion).
    OblivionGate,
    /// An inn, a tavern or stables.
    Inn,
    /// A marker without a kind of its own.
    Other,
}

/// The shape of the land of a worldspace, as a small height image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapTerrain {
    /// The westmost cell column the image covers.
    pub west: i32,
    /// The southmost cell row the image covers.
    pub south: i32,
    /// How many cells wide the image is.
    pub columns: u32,
    /// How many cells high the image is.
    pub rows: u32,
    /// How many samples each cell has along each side.
    pub samples: u32,
    /// Two bytes per sample (little endian), written in Base64: rows from
    /// north to south, samples from west to east. 0 means nothing is known
    /// there; 1 to 65535 is the height of the ground, or of the water
    /// surface where water covers it, from [`MapTerrain::lowest`] to
    /// [`MapTerrain::highest`].
    pub heights: String,
    /// One byte per sample, in the order of the heights, written in Base64:
    /// 1 where water covers the ground, 0 elsewhere. Empty in reports of
    /// versions that did not keep it.
    #[serde(default)]
    pub water: String,
    /// The lowest height, of ground or water, in game units.
    pub lowest: i32,
    /// The highest height, of ground or water, in game units.
    pub highest: i32,
}

/// One cell of a worldspace: 4096 game units, about 58 metres, square.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapCell {
    /// The cell's column; east is larger.
    pub x: i32,
    /// The cell's row; north is larger.
    pub y: i32,
    /// How many objects mods place in the cell.
    pub objects: u32,
    /// Which mods place them, as positions in [`WorldMap::owners`].
    pub owners: Vec<u32>,
}

/// Where a collision of two mods' objects is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapSpot {
    /// The finding that reports the collision.
    pub finding: FindingId,
    /// Where it is.
    pub location: SpotLocation,
    /// The objects involved, by their internal names.
    pub objects: String,
    /// The objects involved, one by one.
    #[serde(default)]
    pub parts: Vec<SpotPart>,
    /// The command of the game's console that takes the player there.
    pub console: String,
    /// The point between the objects involved, in game units: east, north
    /// and height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[i32; 3]>,
    /// What kind of collision it is.
    #[serde(default)]
    pub kind: SpotKind,
    /// How far the two models reach into each other, in game units, where
    /// their meshes were compared; `None` where only their boxes were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    /// For a spot of stacked doors: the doors, where each leads, and how
    /// to merge them (ADR 0067).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doors: Option<crate::DoorGroup>,
}

/// What kind of collision a spot is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SpotKind {
    /// The same object placed twice in almost the same spot.
    Duplicate,
    /// Two objects standing largely inside each other.
    #[default]
    Overlap,
    /// Two objects whose models touch or cut a little into each other.
    Touch,
    /// Doors standing on almost the same spot, which lead to the same
    /// place or to different ones (ADR 0067).
    Door,
}

/// One object of a collision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpotPart {
    /// The object: its record, under the plugin that placed it first. For
    /// an object of the game that a mod changed, that is the game's
    /// plugin; hiding and naming the object go by this.
    pub object: ObjectRef,
    /// The plugin the part counts as, by file name: the one that placed
    /// it or, for an object of the game that a mod moved or swapped, that
    /// mod's plugin. The spot's and the passage's sides go by this.
    pub plugin: String,
    /// The internal name of what it is.
    pub name: String,
    /// Whether it can be hidden without harm: nothing refers to it from
    /// elsewhere, and the distant view is not built around it.
    pub hideable: bool,
    /// Whether hiding this one rather than the other is suggested: of two
    /// copies, the one from the plugin that places fewer objects.
    pub suggested: bool,
}

/// A passage: where two mods build the same thing twice, their parts
/// close to and inside each other, as far as both reach (ADR 0072). The
/// user keeps one mod's version of the whole passage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MapPassage {
    /// The two plugins, by file name as the spots name them, in an order
    /// that does not depend on the load order.
    pub plugins: [String; 2],
    /// Where it is.
    pub location: SpotLocation,
    /// The command of the game's console that takes the player there.
    pub console: String,
    /// The point in its middle, in game units: east, north and height.
    pub centre: [i32; 3],
    /// The corner of the box around all its parts with the smallest
    /// coordinates, in game units.
    pub min: [i32; 3],
    /// The corner of that box with the largest coordinates.
    pub max: [i32; 3],
    /// Each plugin's parts in the passage, in the order of
    /// [`MapPassage::plugins`].
    pub parts: [Vec<SpotPart>; 2],
    /// How many collision spots lie in it.
    pub spots: u32,
    /// How many parts of the one have a twin of the other: the same model
    /// within a few centimetres.
    pub duplicates: u32,
    /// How much of each side's room lies inside the other side's parts, in
    /// thousandths.
    pub inside: [u32; 2],
    /// The room each side's parts take, by the boxes of their models as
    /// placed, in litres.
    pub volumes: [u64; 2],
    /// How serious it is.
    pub severity: PassageSeverity,
    /// The objects of the game in or under the passage that either side
    /// changed, with the version of each that keeping a side, or the
    /// game's version, takes back (ADR 0117).
    #[serde(default)]
    pub game: Vec<PassageGameObject>,
}

/// An object of the game in or under a passage that either side, or what
/// builds on it, changed: switched off, deleted, moved or swapped for
/// another base object (ADR 0117).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PassageGameObject {
    /// The record, under the game's plugin as the load order spells it.
    pub object: ObjectRef,
    /// The internal name of what the game shows there now, or, where it is
    /// switched off, of what the game has.
    pub name: String,
    /// The plugin whose version the game uses, by file name.
    pub winner: String,
    /// Where it stands now, in game units; `None` where it is switched off
    /// or deleted.
    pub now: Option<[i32; 3]>,
    /// Whether each side, in the order of [`MapPassage::plugins`], changed
    /// it.
    pub changed: [bool; 2],
    /// Whether each side's parts stand on it, are set into it or hang from
    /// it, as the game would have it without the other side.
    pub relied_on: [bool; 2],
    /// Whether it stands, as the game has it now, a quarter or more inside
    /// each side's parts or they inside it: in the way of that side's
    /// version.
    #[serde(default)]
    pub in_the_way: [bool; 2],
    /// The version keeping each side's version takes back: the one the game
    /// would use without the other side. `None` where that is the version
    /// the game uses already.
    pub keep: [Option<TakenBack>; 2],
    /// The version keeping the game's takes back: the one the game would
    /// use without either side. `None` where that is the version the game
    /// uses already.
    pub original: Option<TakenBack>,
}

/// A version of an object of the game that a decision takes back: the
/// plugin whose version it is, and how that version places the object, so
/// that the views can draw it and the plugin of moves can find it (ADR
/// 0117).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TakenBack {
    /// The plugin whose version it is, by file name.
    pub plugin: String,
    /// The internal name of its base object.
    pub name: String,
    /// The model of its base object, below the data directory, where it
    /// has one.
    pub model: Option<String>,
    /// Whether that version switches the object off or deletes it.
    pub off: bool,
    /// Where it stands, in game units.
    pub position: [i32; 3],
    /// How it is turned about the x, y and z axes, in thousandths of a
    /// radian.
    pub rotation: [i32; 3],
    /// Its size relative to the base object, in thousandths.
    pub scale: i32,
}

/// How serious a passage is, the most serious first.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum PassageSeverity {
    /// The same models twice in the same place: the game loads both.
    Doubled,
    /// Parts standing largely inside each other.
    Inside,
    /// Parts crossing each other.
    Crossing,
}

/// Where a spot is: outside in a worldspace, or in a closed space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum SpotLocation {
    /// Outside.
    Exterior {
        /// The worldspace's internal name.
        world: String,
        /// The cell's column.
        x: i32,
        /// The cell's row.
        y: i32,
    },
    /// In a closed space such as a house or a cave.
    Interior {
        /// The cell's internal name.
        cell: String,
    },
}
