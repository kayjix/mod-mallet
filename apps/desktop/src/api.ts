// The frontend's view of the Rust side.
//
// Each function here corresponds to a command in src-tauri/src/lib.rs. The
// result types are generated from the Rust types, so a change on one side
// that the other does not follow fails the type check.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type { AnchorsAnswer } from "./generated/anchors-answer";
import type { AreaLand } from "./generated/area-land";
import type { AreaObjects } from "./generated/area-objects";
import type { AreaPaths } from "./generated/area-paths";
import type { AreaRoutes } from "./generated/area-routes";
import type { AssetVersions } from "./generated/asset-versions";
import type { Catalogue } from "./generated/catalogue";
import type { DoorPreview } from "./generated/door-preview";
import type { DoorReach } from "./generated/door-reach";
import type { FileComparison } from "./generated/file-comparison";
import type { FileHit } from "./generated/file-hit";
import type { FilePreview } from "./generated/file-preview";
import type { GameChoice, LastHealth } from "./generated/game-choice";
import type { HiddenWalkways } from "./generated/hidden-walkways";
import type { LoadedPatch } from "./generated/loaded-patch";
import type { LodMesh } from "./generated/lod-mesh";
import type { LodTiles } from "./generated/lod-tiles";
import type { MapImage } from "./generated/map-image";
import type { MeshThumbnail } from "./generated/mesh-thumbnail";
import type { MeshThumbnailRequest } from "./generated/mesh-thumbnail-request";
import type { MeshView } from "./generated/mesh-view";
import type { ModelPlaces } from "./generated/model-places";
import type { MovedPaths } from "./generated/moved-paths";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { ObjectHit } from "./generated/object-hit";
import type { PatchBook } from "./generated/patch-book";
import type { PathBuild, PathBuildCheck } from "./generated/path-build-check";
import type { PathDoors } from "./generated/path-doors";
import type { PathEdit, PathEditCheck } from "./generated/path-edit-check";
import type { PathFixCheck } from "./generated/path-fix-check";
import type { PathConflict, PathStack } from "./generated/rendered-report";
import type { SafePathRepairs } from "./generated/safe-path-repairs";
import type { SeparationProposals } from "./generated/separation-proposals";
import type { PatchClash, WrittenPatch } from "./generated/written-patch";

/** Where a navigation mesh between mods lies (ADR 0093). */
type PathLocation = PathConflict["location"];

import type { Diagnostics, LinkState } from "./debug-types";
import type { PatchProgress } from "./generated/patch-progress";
import type { PatchPreferences } from "./generated/preferences";
import type { RenderedLink } from "./generated/rendered-link";
import type { RenderedOutcome } from "./generated/rendered-outcome";
import type { RenderedPlaces, ScanLocation } from "./generated/rendered-places";
import type {
  Action,
  ObjectMove,
  ObjectRef,
  Patch,
  RecordChange,
  RenderedReport,
} from "./generated/rendered-report";
import type { RenderedShare } from "./generated/rendered-share";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import type { ScanProgress } from "./generated/scan-progress";
import type { SpotsReach } from "./generated/spots-reach";
import type { SteamAchievements } from "./generated/steam-achievements";
import type { WalkwayReach } from "./generated/walkway-reach";
import type { WalkwayRepair } from "./generated/walkway-repair";
import type { RecheckPart, WatchPoll } from "./generated/watch-poll";
import type { WorldCheck } from "./generated/world-check";
import type {
  WorldEstimate,
  WorldProgress,
  WorldResults,
  WorldRunRequest,
} from "./generated/world-module";
import type { Lang } from "./i18n";
import type { PlaceKind } from "./place-kinds";

/** The places the user named, by what they are for. */
export type NamedPlaces = Partial<Record<ScanLocation["role"], string>>;

export interface Api {
  /** Examines the setup and returns what is wrong with it. */
  scan(lang: Lang): Promise<RenderedReport>;
  /**
   * Calls `listener` while a scan runs, with the step it is in and how far it
   * is. Returns the function that stops listening.
   */
  onScanProgress(listener: (progress: ScanProgress) => void): () => void;
  /**
   * Calls `listener` while a patch is written and handed to the mod manager,
   * with the phase it is in and how far, where that is counted. Returns the
   * function that stops listening.
   */
  onPatchProgress(listener: (progress: PatchProgress) => void): () => void;
  /** The result of the last scan, or `null` if there is none yet. */
  lastReport(lang: Lang): Promise<RenderedReport | null>;
  /**
   * The last report made fit for sharing (ADR 0091): Markdown text with the
   * private parts of paths replaced, and a sentence saying what was removed.
   * Null if no scan is stored.
   */
  sharedReport(lang: Lang): Promise<RenderedShare | null>;
  /** Saves the shared report as a file of Mod Mallet's own, shows it, and resolves to where it is. */
  saveSharedReport(lang: Lang, format: "md" | "json"): Promise<string>;
  /**
   * Every thing of the setup worth looking at (ADR 0054): weapons, armour,
   * characters and other things, with the outfits they form. The first call
   * for a setup reads every plugin and takes a few seconds. Null if the setup
   * cannot be read.
   */
  catalogue(lang: Lang): Promise<Catalogue | null>;
  /** Every version of a thing of the catalogue: what the game and each mod make it look like. */
  assetVersions(models: string[]): Promise<AssetVersions | null>;
  /** The mesh at `path` as one version of a thing makes it look. */
  assetView(path: string, version: string): Promise<MeshView | null>;
  /** The versions of things the user put into the game, by thing. */
  assetChoices(): Promise<Record<string, string>>;
  /**
   * Remembers the version of a thing put into the game, with the files the
   * choice covered, or forgets it with null.
   */
  setAssetChoice(
    id: string,
    version: string | null,
    files?: string[],
  ): Promise<Record<string, string>>;
  /** The files each choice of a version put into the game, by thing (ADR 0115). */
  assetChoiceFiles(): Promise<Record<string, string[]>>;
  /** Hands an action to the mod manager and says what became of it. */
  runAction(action: Action, lang: Lang): Promise<RenderedOutcome>;
  /**
   * Hands several actions to the mod manager in a row and says what became
   * of each; with `deploy`, the mod manager deploys once at the end, whose
   * outcome comes last (ADR 0115). Stops where the manager cannot be reached.
   */
  runActions(actions: Action[], deploy: boolean, lang: Lang): Promise<RenderedOutcome[]>;
  /** Whether the link to the mod manager is installed and answering. */
  managerLink(lang: Lang): Promise<RenderedLink>;
  /** Installs the link into the mod manager; resolves to a sentence about it. */
  installManagerLink(lang: Lang): Promise<string>;
  /** Asks Vortex to list Mod Mallet among its tools, or to take it off the list. */
  setVortexTool(add: boolean, lang: Lang): Promise<RenderedOutcome>;
  /** The places a scan would read, and whether the user has agreed to them. */
  places(lang: Lang): Promise<RenderedPlaces>;
  /**
   * The places a scan would read with another mod manager, and its instance
   * if one was picked. Nothing is kept until the places are confirmed.
   */
  placesForManager(manager: string, instance: string | null, lang: Lang): Promise<RenderedPlaces>;
  /**
   * Remembers the places the user named, the mod manager they chose (null
   * keeps the one before), and that they agreed to the rest.
   */
  confirmPlaces(named: NamedPlaces, manager: string | null, lang: Lang): Promise<RenderedPlaces>;
  /**
   * Asks the user for a file or a folder in the system's own dialog, opened
   * at `start` if given, with `title` above it. Resolves to the path picked,
   * or null if the dialog was closed. Nothing is read.
   */
  pickPlace(kind: PlaceKind, start: string | null, title: string): Promise<string | null>;
  /** The identities of the findings the user has set aside. */
  ignored(): Promise<string[]>;
  /** Sets a finding aside or brings it back; resolves to all set aside. */
  setIgnored(id: string, ignored: boolean): Promise<string[]>;
  /** A short text that changes whenever the setup changes. */
  setupFingerprint(): Promise<string>;
  /**
   * Whether the setup changed since the last report and has settled, and how
   * much to read again (ADR 0120). Quiet while changes go on.
   */
  watchPoll(): Promise<WatchPoll>;
  /** Takes the setup as it is now as what the report just made is from. */
  watchRebase(): Promise<void>;
  /**
   * Reads parts of the last report again instead of scanning the whole
   * setup. Fails if there is no scan of this run to build on.
   */
  recheck(parts: RecheckPart[], lang: Lang): Promise<RenderedReport>;
  /** What the window kept about the setup, if the setup still looks as it did. */
  keptGet(namespace: string, key: string): Promise<string | null>;
  /** Keeps text about the setup for `keptGet`. */
  keptPut(namespace: string, key: string, value: string): Promise<void>;
  /** Whether the setup changed after `since` (seconds since 1970): while the app was closed. */
  setupChangedSince(since: number): Promise<boolean>;
  /** Opens a mod's page in the browser. */
  openPage(url: string): Promise<void>;
  /**
   * Writes `patch`, with an installer for its parts (ADR 0053); resolves to
   * where it is and what reading its plugin of paths back showed.
   */
  createPatch(patch: Patch): Promise<WrittenPatch>;
  /**
   * Where `patch` decides something differently from another patch of the
   * user's that was written before. Only reads.
   */
  patchClashes(patch: Patch): Promise<PatchClash[]>;
  /** Writes the report of what the patch hides next to it, and returns where it is. */
  savePatchReport(text: string): Promise<string>;
  /** Shows one of Mod Mallet's own folders in the file explorer. */
  openFolder(which: "patches" | "logs"): Promise<void>;
  /** Shows a plugin or an archive in the game's Data folder in the file explorer, selected (ADR 0073). */
  showDataFile(name: string): Promise<void>;
  /** Where the app writes its log. */
  logFile(): Promise<string | null>;
  /** How many of the game's Steam achievements the player has, from Steam's local files (ADR 0123). */
  steamAchievements(): Promise<SteamAchievements>;
  /** The ends of the logs, the last problems, the versions and the cache (debug tab). */
  diagnostics(): Promise<Diagnostics>;
  /** Deletes Mod Mallet's own cache; returns the bytes freed. */
  clearCache(): Promise<number>;
  /** Reads the catalogue afresh; returns how many things it holds, or null without a game. */
  rereadCatalogue(lang: Lang): Promise<number | null>;
  /** Whether the link to Vortex is installed and answers. */
  testLink(): Promise<LinkState>;
  /** Shows the folder of the Vortex extension's log in the file explorer. */
  openLinkFolder(): Promise<void>;
  /** What the setup needs besides its mods, and how each of those stands. */
  toolbox(lang: Lang): Promise<RenderedToolbox>;
  /** Closes Vortex and starts it again. */
  restartManager(): Promise<void>;
  /** The picture of a game as a data address, if the mod manager has one. */
  gameArt(game: string): Promise<string | null>;
  /** A picture of a worldspace from the game's terrain textures, if it has them. */
  mapImage(world: string): Promise<MapImage | null>;
  /** Every version of a file of the setup, as pictures where it is a texture. */
  filePreview(path: string): Promise<FilePreview | null>;
  /**
   * Every version of files other than textures and meshes, compared, in the
   * order of `paths`; `mods` names the mod manager's folders of the mods
   * concerned, whose loose copies kept back are read too.
   */
  compareFiles(paths: string[], mods: string[]): Promise<FileComparison[] | null>;
  /** A version of a mesh, ready to draw; the one in the game unless `version` names another. */
  meshView(path: string, version: number | null): Promise<MeshView | null>;
  /** Small pictures of mesh versions for lists, `side` pixels square, in the order asked. */
  meshThumbnails(requests: MeshThumbnailRequest[], side: number): Promise<MeshThumbnail[]>;
  /** Everything placed within `radius` game units of a point. */
  areaObjects(world: string, x: number, y: number, radius: number): Promise<AreaObjects | null>;
  /** The game's ground of the cells within `radius` game units of a point. */
  areaLand(world: string, x: number, y: number, radius: number): Promise<AreaLand | null>;
  /** The game's ground of every cell of a small world within its bounds, for a world without level of detail. */
  worldLand(
    world: string,
    bounds: { west: number; south: number; east: number; north: number },
  ): Promise<AreaLand | null>;
  /** Everything placed in an interior cell, by its editor ID. */
  interiorObjects(cell: string): Promise<AreaObjects | null>;
  /** The editor IDs of the setup's interior cells, sorted, to find a place by name. */
  interiorCells(): Promise<string[] | null>;
  /** The placed objects whose editor ID or name holds the words of `query`; the first ask reads every plugin of the setup. */
  searchObjects(query: string): Promise<ObjectHit[] | null>;
  /** The files of the setup whose path holds the words of `query`. */
  searchFiles(query: string): Promise<FileHit[] | null>;
  /** The cells where objects use any of `models` (paths below the data directory), the ones with most first. */
  modelPlaces(models: string[]): Promise<ModelPlaces | null>;
  /** A mesh of the setup in its own units, textures named by path. */
  areaMesh(path: string): Promise<LodMesh | null>;
  /** A texture of the setup, no larger than `maxSide`. */
  areaTexture(path: string, maxSide: number): Promise<string | null>;
  /** The game's own icon, read from its program, as a `data:` address (ADR 0117). */
  gameIcon(): Promise<string | null>;
  /**
   * Why the game relies on each placed object, and whether it can be hidden
   * (ADR 0046), in the same order. `worldOrCell` is the worldspace by internal
   * name, or the interior cell. The first call for a setup reads every plugin
   * and takes a few seconds; calling with no objects does only that. Null if
   * the setup cannot be read.
   */
  objectAnchors(worldOrCell: string, objects: ObjectRef[]): Promise<ObjectAnchors[] | null>;
  /**
   * As `objectAnchors`, and where the ties are not known it says why: which
   * plugins could not be read. Read it with `readAnchorsAnswer`.
   */
  objectAnchorsAnswer(worldOrCell: string, objects: ObjectRef[]): Promise<AnchorsAnswer>;
  /**
   * The paths characters walk on that run over `objects`, which are about to
   * be hidden: in the worldspace `worldOrCell` near the point `x`, `y`, or,
   * with `x` and `y` null, in that interior cell. Every plugin's version of
   * each path is given, with whether the game uses it. Null if the setup
   * cannot be read.
   */
  hiddenWalkways(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    objects: ObjectRef[],
  ): Promise<HiddenWalkways | null>;
  /**
   * Whether characters still reach where they go once `objects` are hidden
   * and the paths over them cut out (ADR 0059), asked as `hiddenWalkways`.
   * `null` if the setup cannot be read.
   */
  walkwayReach(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    objects: ObjectRef[],
  ): Promise<WalkwayReach | null>;
  /**
   * Whether characters reach the door `keep`, kept where stacked doors are
   * merged, and walk through it once the patch hides `hidden` and makes the
   * plan's `changes` (ADR 0088). `null` if the setup cannot be read.
   */
  doorReach(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    hidden: ObjectRef[],
    keep: ObjectRef,
    changes: RecordChange[],
  ): Promise<DoorReach | null>;
  /**
   * What merging the doors `a` and `b` into one would mean (ADR 0067): the
   * group they make with a plan per door, or why they cannot be merged.
   * `null` until a scan kept its doors.
   */
  doorMerge(a: ObjectRef, b: ObjectRef): Promise<DoorPreview | null>;
  /** The pairs of doors the user merged by hand; the scan groups them. */
  doorMerges(): Promise<[ObjectRef, ObjectRef][]>;
  /** Keeps a pair of doors as merged by hand, or forgets it; the pairs afterwards. */
  setDoorMerge(a: ObjectRef, b: ObjectRef, merged: boolean): Promise<[ObjectRef, ObjectRef][]>;
  /**
   * What repairing one navigation mesh between mods would do, or why it is
   * not repaired (ADR 0093). `null` if the setup cannot be read.
   */
  pathFix(navmesh: string, location: PathLocation): Promise<PathFixCheck | null>;
  /**
   * Every broken place among `conflicts` checked in full, and the repairs
   * that can be made safely (*Repair all safe*). Only reads.
   */
  safePathRepairs(conflicts: PathConflict[]): Promise<SafePathRepairs>;
  /**
   * What building paths for objects a mod placed without any would do
   * (ADR 0118), checked on the setup as it is; experimental.
   */
  pathBuild(build: PathBuild): Promise<PathBuildCheck | null>;
  /**
   * The points (east, north) of the paths conflicts of a cell near a move
   * that the region laid anew around it takes in; the engine owns the rule.
   */
  relayConflictPoints(
    location: PathBuild["location"],
    conflicts: PathConflict[],
    stacks: PathStack[],
    around: [number, number],
  ): Promise<[number, number][]>;
  /**
   * What an edit of the paths by hand would do after the `earlier` edits
   * of the patch being edited, or why it is refused (ADR 0098); see
   * `path-edits.ts`. `null` if the setup cannot be read.
   */
  pathEdit(edit: PathEdit, earlier: PathEdit[]): Promise<PathEditCheck | null>;
  /** The doors of a place and whether the paths lead through each (ADR 0098). */
  pathDoors(location: PathLocation): Promise<PathDoors | null>;
  /**
   * What a run of "Mallet your world" would cost, from what the user chose,
   * before it starts. Reads nothing.
   */
  worldEstimate(request: WorldRunRequest): Promise<WorldEstimate>;
  /** Starts a run in the background; only on the user's button. Rejects while a run goes on. */
  worldStart(request: WorldRunRequest): Promise<void>;
  /** Makes the run wait before its next cell or place. */
  worldPause(): Promise<void>;
  /** Lets a paused run go on. */
  worldResume(): Promise<void>;
  /** Stops the run; what it found is kept. */
  worldCancel(): Promise<void>;
  /** How far the run is and what it found, place by place. */
  worldResults(): Promise<WorldResults>;
  /** Calls `listener` as the run moves on. Returns the function that stops listening. */
  onWorldProgress(listener: (progress: WorldProgress) => void): () => void;
  /** What the run found at one place, with the triangles to draw; null if it did not look there. */
  worldPlace(key: string): Promise<WorldCheck | null>;
  /**
   * What one place offers: who placed what, what lies buried, what an
   * earlier mod's paths would bring back. Only reads. Null if the setup
   * cannot be read.
   */
  worldCheck(
    location: PathLocation,
    stacks: PathStack[],
    style?: "minimal" | "thorough",
  ): Promise<WorldCheck | null>;
  /**
   * What lies buried in the cells around a place and can be cut out: one
   * check per cell that has something to dissolve, each with the choice
   * that only cuts. Only reads; about a second a cell.
   */
  worldBuriedAround(location: PathLocation): Promise<WorldCheck[]>;
  /** How many places changed since a run looked at them; null where no run is kept. */
  worldChanged(): Promise<number | null>;
  /** What repairing the paths over objects about to be hidden does (ADR 0058). */
  walkwayRepair(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    objects: ObjectRef[],
  ): Promise<WalkwayRepair | null>;
  /**
   * What moving objects by `moves` does to the paths characters walk on
   * (ADR 0096): carried along, cut out where they now stand, laid where
   * they stood, and where characters still go. `null` if the setup cannot
   * be read.
   */
  movedWalkways(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    moves: ObjectMove[],
    hidden: ObjectRef[],
  ): Promise<MovedPaths | null>;
  /**
   * Where the smaller of two groups of objects that stand inside each
   * other could be set down instead: variants of moves with what each does
   * to the paths (map collisions, "Move apart"). `sides` are the parts of
   * the collision on each side. `null` if the setup cannot be read.
   */
  separationProposals(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    sides: ObjectRef[][],
    withPaths: boolean,
  ): Promise<SeparationProposals | null>;
  /**
   * Whether characters reach where they go once the paths over `objects`
   * are repaired (ADR 0058, 0059), asked as `walkwayRepair`.
   */
  walkwayRepairReach(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    objects: ObjectRef[],
  ): Promise<WalkwayReach | null>;
  /**
   * Whether characters can reach `spots`, places where they do something,
   * where they stand or would stand after a move (ADR 0069), with the
   * paths over `hidden` cut out. `null` if the setup cannot be read.
   */
  spotsReach(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    spots: { object: ObjectRef; at: [number, number, number] }[],
    hidden: ObjectRef[],
  ): Promise<SpotsReach | null>;
  /**
   * Whether characters reach `spots` on the paths the region of `build`
   * lays anew (a build with a relay), not on the game's: for the places
   * that went along with a moved group. `null` if it cannot be told.
   */
  spotsReachRelaid(
    world: string,
    build: PathBuild,
    spots: { object: ObjectRef; at: [number, number, number] }[],
  ): Promise<SpotsReach | null>;
  /**
   * Whether characters reach `spots` once the patch is made: each where the
   * moves put it (its own, or that of what it stands on), over the paths the
   * patch leaves (those over `hidden` cut out, carried along with `moves`,
   * laid anew by `builds`). The answer names where each spot then stands.
   * `null` if the setup cannot be read.
   */
  spotsReachAfter(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    spots: { object: ObjectRef; at: [number, number, number] }[],
    hidden: ObjectRef[],
    moves: ObjectMove[],
    builds: PathBuild[],
  ): Promise<SpotsReach | null>;
  /**
   * Where characters walk in the worldspace `worldOrCell` within `radius`
   * game units of `x`, `y`, or, with `x` and `y` null, in that interior cell
   * (ADR 0071): who made each piece of the paths, and where they run over
   * `hidden`. `null` if the setup cannot be read.
   */
  areaPaths(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    radius: number,
    hidden: ObjectRef[],
  ): Promise<AreaPaths | null>;
  /**
   * The ways characters walk between doors, beds, seats, work and linked
   * markers in the area (ADR 0106), and what hiding `hidden` does to them,
   * with the meshes `repaired` names repaired. With `moves`, the places
   * stand where their move puts them (what stands on a moved object goes
   * with it) and the ways lead there over the paths the patch leaves,
   * laid anew where `builds` says so.
   */
  areaRoutes(
    worldOrCell: string,
    x: number | null,
    y: number | null,
    radius: number,
    hidden: ObjectRef[],
    repaired: string[],
    moves?: ObjectMove[],
    builds?: PathBuild[],
  ): Promise<AreaRoutes | null>;
  /**
   * The moves of what stands on the objects `moves` moves in the worldspace
   * `world` and has no move of its own: places to sit or work, markers and
   * characters a move left behind. The patch writes them with its moves;
   * the views draw them. Only reads.
   */
  carriedMoves(world: string, moves: ObjectMove[]): Promise<ObjectMove[]>;
  /** The blocks of the game's level of detail a worldspace has. */
  lodTiles(world: string): Promise<LodTiles>;
  /** The land of a block of level of detail, or with `objects` its objects. */
  lodMesh(
    world: string,
    level: number,
    x: number,
    y: number,
    objects: boolean,
  ): Promise<LodMesh | null>;
  /** A texture of the level of detail, no larger than `maxSide`. */
  lodTexture(world: string, path: string, maxSide: number): Promise<string | null>;
  /** The mods in the order the user likes them, the favourite first. */
  ranking(): Promise<string[]>;
  /** Remembers the order the user likes the mods in. */
  setRanking(ranking: string[]): Promise<string[]>;
  /**
   * What the user chose for the patch that hides objects, by finding, spot
   * or object: the plugin to hide, or null to keep both. Null as a whole
   * while nothing has been chosen.
   */
  patchChoices(): Promise<Record<string, string | null> | null>;
  /** Remembers what the user chose for the patch that hides objects. */
  setPatchChoices(choices: Record<string, string | null>): Promise<void>;
  /** The user's patches for the game in use (ADR 0070); null until made. */
  patchBook(): Promise<PatchBook | null>;
  /** Remembers the user's patches. */
  setPatchBook(book: PatchBook): Promise<void>;
  /** What the user said about preferences between mods (ADR 0086); null until anything. */
  preferences(): Promise<PatchPreferences | null>;
  /** Remembers what the user said about preferences between mods. */
  setPreferences(preferences: PatchPreferences): Promise<void>;
  /** Reads the patch in an archive the user picked; nothing is installed. */
  loadPatchArchive(name: string, bytes: number[]): Promise<LoadedPatch>;
  /** The sides the user picked in duels between mods, by duel. */
  decisions(): Promise<Record<string, number>>;
  /** Remembers the side picked in a duel, or forgets it with null. */
  setDecision(id: string, side: number | null): Promise<Record<string, number>>;
  /** The games Mod Mallet knows, where each is, and which one is looked at. */
  games(): Promise<GameChoice>;
  /** Makes a game the one to look at; each game keeps its own settings. */
  selectGame(game: string): Promise<GameChoice>;
  /**
   * Remembers how healthy the setup of the game in use is, for the list of
   * games while another game is in use (ADR 0048).
   */
  setLastHealth(health: LastHealth): Promise<void>;
}

const tauriApi: Api = {
  scan: (lang) => invoke<RenderedReport>("scan", { lang }),
  onScanProgress: (listener) => {
    const stopped = listen<ScanProgress>("scan-progress", (event) => listener(event.payload));
    return () => {
      void stopped.then((stop) => stop());
    };
  },
  onPatchProgress: (listener) => {
    const stopped = listen<PatchProgress>("patch-progress", (event) => listener(event.payload));
    return () => {
      void stopped.then((stop) => stop());
    };
  },
  lastReport: (lang) => invoke<RenderedReport | null>("last_report", { lang }),
  runAction: (action, lang) => invoke<RenderedOutcome>("run_action", { action, lang }),
  runActions: (actions, deploy, lang) =>
    invoke<RenderedOutcome[]>("run_actions", { actions, deploy, lang }),
  managerLink: (lang) => invoke<RenderedLink>("manager_link", { lang }),
  installManagerLink: (lang) => invoke<string>("install_manager_link", { lang }),
  setVortexTool: (add, lang) => invoke<RenderedOutcome>("set_vortex_tool", { add, lang }),
  places: (lang) => invoke<RenderedPlaces>("places", { lang }),
  placesForManager: (manager, instance, lang) =>
    invoke<RenderedPlaces>("places_for_manager", { manager, instance, lang }),
  confirmPlaces: (named, manager, lang) =>
    invoke<RenderedPlaces>("confirm_places", { named, manager, lang }),
  pickPlace: (kind, start, title) =>
    open({
      directory: kind === "folder",
      multiple: false,
      defaultPath: start ?? undefined,
      title,
    }),
  ignored: () => invoke<string[]>("ignored"),
  setIgnored: (id, ignored) => invoke<string[]>("set_ignored", { id, ignored }),
  setupFingerprint: () => invoke<string>("setup_fingerprint"),
  watchPoll: () => invoke<WatchPoll>("watch_poll"),
  watchRebase: () => invoke<void>("watch_rebase"),
  recheck: (parts, lang) => invoke<RenderedReport>("recheck", { parts, lang }),
  keptGet: (namespace, key) => invoke<string | null>("kept_get", { namespace, key }),
  keptPut: (namespace, key, value) => invoke<void>("kept_put", { namespace, key, value }),
  setupChangedSince: (since) => invoke<boolean>("setup_changed_since", { since }),
  openPage: (url) => invoke<void>("open_page", { url }),
  createPatch: (patch) => invoke<WrittenPatch>("create_patch", { patch }),
  patchClashes: (patch) => invoke<PatchClash[]>("patch_clashes", { patch }),
  savePatchReport: (text) => invoke<string>("save_patch_report", { text }),
  openFolder: (which) => invoke<void>("open_folder", { which }),
  showDataFile: (name) => invoke<void>("show_data_file", { name }),
  logFile: () => invoke<string | null>("log_file"),
  steamAchievements: () => invoke<SteamAchievements>("steam_achievements"),
  sharedReport: (lang) => invoke<RenderedShare | null>("shared_report", { lang }),
  saveSharedReport: (lang, format) => invoke<string>("save_shared_report", { lang, format }),
  diagnostics: () => invoke<Diagnostics>("diagnostics"),
  clearCache: () => invoke<number>("clear_cache"),
  rereadCatalogue: (lang) => invoke<number | null>("reread_catalogue", { lang }),
  testLink: () => invoke<LinkState>("test_link"),
  openLinkFolder: () => invoke<void>("open_link_folder"),
  toolbox: (lang) => invoke<RenderedToolbox>("toolbox", { lang }),
  restartManager: () => invoke<void>("restart_manager"),
  gameArt: (game) => invoke<string | null>("game_art", { game }),
  mapImage: (world) => invoke<MapImage | null>("map_image", { world }),
  filePreview: (path) => invoke<FilePreview | null>("file_preview", { path }),
  compareFiles: (paths, mods) => invoke<FileComparison[] | null>("compare_files", { paths, mods }),
  meshView: (path, version) => invoke<MeshView | null>("mesh_view", { path, version }),
  meshThumbnails: (requests, side) =>
    invoke<MeshThumbnail[]>("mesh_thumbnails", { requests, side }),
  catalogue: (lang) => invoke<Catalogue | null>("catalogue", { lang }),
  assetVersions: (models) => invoke<AssetVersions | null>("asset_versions", { models }),
  assetView: (path, version) => invoke<MeshView | null>("asset_view", { path, version }),
  assetChoices: () => invoke<Record<string, string>>("asset_choices"),
  setAssetChoice: (id, version, files) =>
    invoke<Record<string, string>>("set_asset_choice", { id, version, files: files ?? null }),
  assetChoiceFiles: () => invoke<Record<string, string[]>>("asset_choice_files"),
  areaObjects: (world, x, y, radius) =>
    invoke<AreaObjects | null>("area_objects", { world, x, y, radius }),
  interiorObjects: (cell) => invoke<AreaObjects | null>("interior_objects", { cell }),
  interiorCells: () => invoke<string[] | null>("interior_cells"),
  searchObjects: (query) => invoke<ObjectHit[] | null>("search_objects", { query }),
  searchFiles: (query) => invoke<FileHit[] | null>("search_files", { query }),
  modelPlaces: (models) => invoke<ModelPlaces | null>("model_places", { models }),
  worldLand: (world, { west, south, east, north }) =>
    invoke<AreaLand | null>("world_land", { world, west, south, east, north }),
  areaLand: (world, x, y, radius) => invoke<AreaLand | null>("area_land", { world, x, y, radius }),
  areaMesh: (path) => invoke<LodMesh | null>("area_mesh", { path }),
  areaTexture: (path, maxSide) => invoke<string | null>("area_texture", { path, maxSide }),
  gameIcon: () => invoke<string | null>("game_icon"),
  objectAnchors: (worldOrCell, objects) =>
    invoke<ObjectAnchors[] | null>("object_anchors", { worldOrCell, objects }),
  objectAnchorsAnswer: (worldOrCell, objects) =>
    invoke<AnchorsAnswer>("object_anchors_answer", { worldOrCell, objects }),
  hiddenWalkways: (worldOrCell, x, y, objects) =>
    invoke<HiddenWalkways | null>("hidden_walkways", { worldOrCell, x, y, objects }),
  walkwayReach: (worldOrCell, x, y, objects) =>
    invoke<WalkwayReach | null>("walkway_reach", { worldOrCell, x, y, objects }),
  doorReach: (worldOrCell, x, y, hidden, keep, changes) =>
    invoke<DoorReach | null>("door_reach", { worldOrCell, x, y, hidden, keep, changes }),
  doorMerge: (a, b) => invoke<DoorPreview | null>("door_merge", { a, b }),
  doorMerges: () => invoke<[ObjectRef, ObjectRef][]>("door_merges"),
  setDoorMerge: (a, b, merged) =>
    invoke<[ObjectRef, ObjectRef][]>("set_door_merge", { a, b, merged }),
  pathFix: (navmesh, location) => invoke<PathFixCheck | null>("path_fix", { navmesh, location }),
  safePathRepairs: (conflicts) => invoke<SafePathRepairs>("safe_path_repairs", { conflicts }),
  pathBuild: (build) => invoke<PathBuildCheck | null>("path_build", { build }),
  relayConflictPoints: (location, conflicts, stacks, around) =>
    invoke<[number, number][]>("relay_conflict_points", { location, conflicts, stacks, around }),
  pathEdit: (edit, earlier) => invoke<PathEditCheck | null>("path_edit", { edit, earlier }),
  pathDoors: (location) => invoke<PathDoors | null>("path_doors", { location }),
  worldEstimate: (request) => invoke<WorldEstimate>("world_estimate", { request }),
  worldStart: (request) => invoke<undefined>("world_start", { request }),
  worldPause: () => invoke<undefined>("world_pause"),
  worldResume: () => invoke<undefined>("world_resume"),
  worldCancel: () => invoke<undefined>("world_cancel"),
  worldResults: () => invoke<WorldResults>("world_results"),
  onWorldProgress: (listener) => {
    const stopped = listen<WorldProgress>("world-progress", (event) => listener(event.payload));
    return () => {
      void stopped.then((stop) => stop());
    };
  },
  worldPlace: (key) => invoke<WorldCheck | null>("world_place", { key }),
  worldCheck: (location, stacks, style) =>
    invoke<WorldCheck | null>("world_check", { location, stacks, style: style ?? null }),
  worldBuriedAround: (location) => invoke<WorldCheck[]>("world_buried_around", { location }),
  worldChanged: () => invoke<number | null>("world_changed"),
  walkwayRepair: (worldOrCell, x, y, objects) =>
    invoke<WalkwayRepair | null>("walkway_repair", { worldOrCell, x, y, objects }),
  movedWalkways: (worldOrCell, x, y, moves, hidden) =>
    invoke<MovedPaths | null>("moved_walkways", { worldOrCell, x, y, moves, hidden }),
  separationProposals: (worldOrCell, x, y, sides, withPaths) =>
    invoke<SeparationProposals | null>("separation_proposals", {
      worldOrCell,
      x,
      y,
      sides,
      withPaths,
    }),
  walkwayRepairReach: (worldOrCell, x, y, objects) =>
    invoke<WalkwayReach | null>("walkway_repair_reach", { worldOrCell, x, y, objects }),
  spotsReach: (worldOrCell, x, y, spots, hidden) =>
    invoke<SpotsReach | null>("spots_reach", { worldOrCell, x, y, spots, hidden }),
  spotsReachRelaid: (world, build, spots) =>
    invoke<SpotsReach | null>("spots_reach_relaid", { world, build, spots }),
  spotsReachAfter: (worldOrCell, x, y, spots, hidden, moves, builds) =>
    invoke<SpotsReach | null>("spots_reach_after", {
      worldOrCell,
      x,
      y,
      spots,
      hidden,
      moves,
      builds,
    }),
  areaPaths: (worldOrCell, x, y, radius, hidden) =>
    invoke<AreaPaths | null>("area_paths", { worldOrCell, x, y, radius, hidden }),
  areaRoutes: (worldOrCell, x, y, radius, hidden, repaired, moves, builds) =>
    invoke<AreaRoutes | null>("area_routes", {
      worldOrCell,
      x,
      y,
      radius,
      hidden,
      repaired,
      moves: moves ?? [],
      builds: builds ?? [],
    }),
  carriedMoves: (world, moves) => invoke<ObjectMove[]>("carried_moves", { world, moves }),
  lodTiles: (world) => invoke<LodTiles>("lod_tiles", { world }),
  lodMesh: (world, level, x, y, objects) =>
    invoke<LodMesh | null>("lod_mesh", { world, level, x, y, objects }),
  lodTexture: (world, path, maxSide) =>
    invoke<string | null>("lod_texture", { world, path, maxSide }),
  ranking: () => invoke<string[]>("ranking"),
  setRanking: (ranking) => invoke<string[]>("set_ranking", { ranking }),
  patchChoices: () => invoke<Record<string, string | null> | null>("patch_choices"),
  setPatchChoices: (choices) => invoke<void>("set_patch_choices", { choices }),
  patchBook: () => invoke<PatchBook | null>("patch_book"),
  setPatchBook: (book) => invoke<void>("set_patch_book", { book }),
  preferences: () => invoke<PatchPreferences | null>("preferences"),
  setPreferences: (preferences) => invoke<void>("set_preferences", { preferences }),
  loadPatchArchive: (name, bytes) => invoke<LoadedPatch>("load_patch_archive", { name, bytes }),
  decisions: () => invoke<Record<string, number>>("decisions"),
  setDecision: (id, side) => invoke<Record<string, number>>("set_decision", { id, side }),
  games: () => invoke<GameChoice>("games"),
  selectGame: (game) => invoke<GameChoice>("select_game", { game }),
  setLastHealth: (health) => invoke<void>("set_last_health", { health }),
};

function runsInsideTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

/**
 * The app's backend.
 *
 * Opened in a plain browser with `npm run dev`, the frontend has no Rust
 * side to talk to. It then shows a made-up report, which is enough to work
 * on layout and wording without building the app.
 */
export async function loadApi(): Promise<Api> {
  if (import.meta.env.DEV && !runsInsideTauri()) {
    const { sampleApi } = await import("./dev/sample-api");
    return sampleApi;
  }
  return tauriApi;
}
