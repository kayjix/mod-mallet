// A stand-in for the Rust side when the frontend runs in a plain browser.
//
// The report is made up. It is typed with the generated types, so it stops
// compiling when the real report changes shape. This file is only loaded in
// development and is not part of a release build.

import type { Api } from "../api";
import { base64Of } from "../base64";
import type { ActionPlace, AreaObject, AreaObjects } from "../generated/area-objects";
import type { AreaNavmesh, AreaPaths } from "../generated/area-paths";
import type { AreaRoutes } from "../generated/area-routes";
import type { AssetVersion, AssetVersions } from "../generated/asset-versions";
import type { Catalogue, CatalogueItem } from "../generated/catalogue";
import type { FileHit } from "../generated/file-hit";
import type { GameChoice, KnownGame, LastHealth } from "../generated/game-choice";
import type { LodMesh } from "../generated/lod-mesh";
import type { MeshThumbnail } from "../generated/mesh-thumbnail";
import type { MeshView } from "../generated/mesh-view";
import type { AnchorOther, ObjectAnchors } from "../generated/object-anchors";
import type { ObjectHit } from "../generated/object-hit";
import type { PatchBook } from "../generated/patch-book";
import type { PathDoors } from "../generated/path-doors";
import type { PathEdit, PathEditCheck } from "../generated/path-edit-check";
import type { PathFixCheck } from "../generated/path-fix-check";
import type { PatchPreferences } from "../generated/preferences";
import type { RenderedOutcome } from "../generated/rendered-outcome";
import type { RenderedPlaces } from "../generated/rendered-places";
import type {
  Action,
  Finding,
  LoadedPlugin,
  MapCell,
  MapMarker,
  MapPassage,
  MapSpot,
  MapTerrain,
  MapWorld,
  ModInfo,
  ObjectMove,
  ObjectRef,
  RenderedFinding,
  RenderedReport,
} from "../generated/rendered-report";
import type { RenderedTool, RenderedToolbox, Tool } from "../generated/rendered-toolbox";
import type { SafePathRepairs } from "../generated/safe-path-repairs";
import type { PatchClash, PathProof, RepairProof } from "../generated/written-patch";
import type { Lang } from "../i18n";
import { conflictPoints } from "./conflict-points";
import { bigCatalogue, SAMPLE_BIG_CATALOGUE } from "./sample-big-catalogue";
import { sampleBookOf } from "./sample-book";
import { heavyMesh, heavyObjects, heavyTexture, SAMPLE_HEAVY } from "./sample-heavy";
import {
  houseBox,
  SAMPLE_LOD,
  sampleHouses,
  sampleLodMesh,
  sampleLodTexture,
  sampleLodTiles,
} from "./sample-lod";
import { manyFindings, SAMPLE_MANY } from "./sample-many";
import { onSamplePatchProgress, simulateInstall, simulateWriting } from "./sample-patch";
import { onSampleScanProgress, simulateScan } from "./sample-scan";
import { sealedBook } from "./sample-seal";
import {
  onSampleWorldProgress,
  sampleWorldAround,
  sampleWorldCancel,
  sampleWorldCheck,
  sampleWorldEstimate,
  sampleWorldPause,
  sampleWorldResults,
  sampleWorldResume,
  sampleWorldStart,
} from "./sample-world";

type Two = Record<Lang, string>;
const two = (en: string, de: string): Two => ({ en, de });

/** A made-up finding in both languages. */
interface Sample {
  kind: string;
  severity: Finding["severity"];
  confidence: Finding["confidence"];
  /** What makes this finding different from others of its kind. */
  key: string;
  mod?: string;
  title: Two;
  headline: Two;
  summary: Two;
  direct?: boolean;
  args?: Finding["args"];
  /** The actions, where a sample needs its own. */
  actions?: (lang: Lang) => RenderedFinding["actions"];
}

const KIND = {
  extender: two(
    "Script extender plugin does not support this game version",
    "Script-Extender-Plugin passt nicht zur Spielversion",
  ),
  master: two(
    "A plugin builds on a plugin that is not installed",
    "Ein Plugin baut auf einem Plugin auf, das nicht installiert ist",
  ),
  installer: two(
    "Recommended installer options are not installed",
    "Empfohlene Installer-Optionen sind nicht installiert",
  ),
  faces: two(
    "Characters with dark or mismatched faces",
    "Charaktere mit dunklen oder unpassenden Gesichtern",
  ),
  meshes: two(
    "A texture mod does not reach replaced meshes",
    "Textur-Mod erreicht ersetzte Modelle nicht",
  ),
  loose: two(
    "Loose files cover files in another mod's archive",
    "Lose Dateien überdecken Dateien im Archiv einer anderen Mod",
  ),
};

const installer = (mod: string, count: number, where: string): Sample => ({
  kind: "installer.options-now-recommended",
  severity: "warning",
  confidence: "likely",
  key: mod,
  mod,
  title: KIND.installer,
  headline: two(
    `${mod}: ${count} recommended ${count === 1 ? "option is" : "options are"} not installed`,
    `${mod}: ${count} empfohlene ${count === 1 ? "Option fehlt" : "Optionen fehlen"}`,
  ),
  summary: two(
    `The installer of ${mod} would now tick ${count} options that were not chosen when the mod was installed: ${where}. Each is given as step › group › option.`,
    `Der Installer von ${mod} würde jetzt ${count} Optionen ankreuzen, die bei der Installation nicht gewählt wurden: ${where}. Angegeben ist jeweils Schritt › Gruppe › Option.`,
  ),
  direct: true,
});

const faces = (plugin: string, count: number): Sample => ({
  kind: "npcs.face-mismatch",
  severity: "warning",
  confidence: "likely",
  key: plugin,
  mod: plugin.replace(".esp", ""),
  title: KIND.faces,
  headline: two(
    `${plugin} changes ${count} faces made for Face Overhaul.esp`,
    `${plugin} verändert ${count} Gesichter, die für Face Overhaul.esp gemacht sind`,
  ),
  summary: two(
    `${plugin} is loaded after Face Overhaul.esp and describes different faces for ${count} characters than the face files in use.`,
    `${plugin} wird nach Face Overhaul.esp geladen und beschreibt für ${count} Charaktere andere Gesichter als die verwendeten Gesichtsdateien.`,
  ),
});

const overlap = (first: string, second: string, count: number): Sample => ({
  kind: "objects.overlapping",
  severity: "warning",
  confidence: "hint",
  key: `${first}+${second}`,
  title: two(
    "Objects of two mods stand inside each other",
    "Objekte zweier Mods stehen ineinander",
  ),
  headline: two(
    `${first} and ${second}: ${count} objects stand inside another`,
    `${first} und ${second}: ${count} Objekte stehen in einem anderen`,
  ),
  summary: two(
    `${first} and ${second} each place objects of similar size in the same spot.`,
    `${first} und ${second} stellen jeweils Objekte ähnlicher Größe an dieselbe Stelle.`,
  ),
  args: { first, second, count },
});

const covers = (winner: string, loser: string, count: number): Sample => ({
  kind: "assets.loose-over-archive",
  severity: "info",
  confidence: "certain",
  key: `${winner}/${loser}`,
  mod: winner,
  title: KIND.loose,
  headline: two(
    `${winner} covers ${count} files of ${loser}`,
    `${winner} überdeckt ${count} Dateien von ${loser}`,
  ),
  summary: two(
    `Loose files of ${winner} replace ${count} files in the archive of ${loser}.`,
    `Lose Dateien von ${winner} ersetzen ${count} Dateien im Archiv von ${loser}.`,
  ),
  args: { count, winnerMod: winner, archiveMod: loser },
});

const samples: Sample[] = [
  {
    kind: "extender.plugin-incompatible",
    severity: "error",
    confidence: "certain",
    key: "old.dll",
    mod: "Old Mod",
    title: KIND.extender,
    headline: two(
      "Old.dll does not support game version 1.7.104",
      "Old.dll passt nicht zur Spielversion 1.7.104",
    ),
    summary: two(
      "Old.dll was switched off because it was not built for game version 1.7.104.",
      "Old.dll wurde abgeschaltet, weil es nicht für die Spielversion 1.7.104 gebaut ist.",
    ),
  },
  {
    kind: "plugins.master-missing",
    severity: "error",
    confidence: "certain",
    key: "patch.esp",
    mod: "Patch Hub",
    title: KIND.master,
    headline: two(
      "City - Dungeons Patch.esp: 1 plugin it needs is missing",
      "City - Dungeons Patch.esp: 1 benötigtes Plugin fehlt",
    ),
    summary: two(
      "City - Dungeons Patch.esp builds on a plugin that is not installed: Dungeons.esp.",
      "City - Dungeons Patch.esp baut auf einem Plugin auf, das nicht installiert ist: Dungeons.esp.",
    ),
  },
  ...openTownGone(),
  installer("Patch Hub", 2, "Patches › Cities › City Overhaul, Patches › Dungeons › Dungeons"),
  installer("Water Mod", 1, "Compatibility › Lands › New Lands"),
  faces("College.esp", 16),
  faces("Cut Content.esp", 34),
  faces("Temple.esp", 4),
  overlap("Old Town", "Texture Pack", 3),
  overlap("Busy Streets.esp", "Old Town", 4),
  {
    kind: "plugins.switched-off-but-loaded",
    severity: "warning",
    confidence: "certain",
    key: "Busy Streets.esp",
    title: two(
      "A mod you switched off is still in the game",
      "Eine Mod, die du ausgeschaltet hast, ist noch im Spiel",
    ),
    headline: two(
      "Busy Streets is switched off, but the game still loads Busy Streets.esp",
      "Busy Streets ist ausgeschaltet, aber das Spiel lädt Busy Streets.esp trotzdem",
    ),
    summary: two(
      "Busy Streets is switched off in your mod manager, but the game still loads Busy Streets.esp. Copies of its files are still in the game's Data folder: Busy Streets.bsa, Busy Streets.esp.",
      "Busy Streets ist in deinem Mod-Manager ausgeschaltet, aber das Spiel lädt Busy Streets.esp trotzdem. Kopien ihrer Dateien liegen noch im Data-Ordner des Spiels: Busy Streets.bsa, Busy Streets.esp.",
    ),
    args: {
      plugin: "Busy Streets.esp",
      mod: "Busy Streets",
      deployed: 0,
      fileCount: 2,
      files: "Busy Streets.bsa, Busy Streets.esp",
      fileList: "Busy Streets.bsa\nBusy Streets.esp",
      dependentCount: 1,
      dependents: "Water Mod - Busy Streets Patch.esp",
      dependentPlugins: "Water Mod - Busy Streets Patch.esp",
      dependentModIds: "Water Mod",
    },
  },
  {
    kind: "meshes.retexture-bypassed",
    severity: "warning",
    confidence: "likely",
    key: "textures/meshes",
    mod: "Texture Pack",
    title: KIND.meshes,
    headline: two(
      "Texture Pack does not reach 12 meshes of Mesh Improvements",
      "Texture Pack erreicht 12 Modelle von Mesh Improvements nicht",
    ),
    summary: two(
      "Texture Pack replaces textures that 12 meshes of Mesh Improvements no longer use.",
      "Texture Pack ersetzt Texturen, die von 12 Modellen aus Mesh Improvements nicht mehr verwendet werden.",
    ),
  },
  {
    kind: "meshes.texture-missing",
    severity: "warning",
    confidence: "hint",
    key: "Old Town",
    mod: "Old Town",
    title: two(
      "Meshes of a mod use textures that are not in the game",
      "Modelle einer Mod verwenden Texturen, die im Spiel fehlen",
    ),
    headline: two("3 textures missing for 2 meshes", "3 Texturen fehlen für 2 Modelle"),
    summary: two(
      "2 meshes of this mod use 3 textures for their colour or surface that no mod and no archive in your game provides: data/textures/town/gate.dds, data/textures/town/wall.dds, data/textures/town/wall_n.dds. 2 of them are in Mesh Improvements, installed but switched off.",
      "2 Modelle dieser Mod verwenden für Farbe oder Oberfläche 3 Texturen, die keine Mod und kein Archiv in deinem Spiel mitbringt: data/textures/town/gate.dds, data/textures/town/wall.dds, data/textures/town/wall_n.dds. 2 davon liegen in Mesh Improvements, installiert, aber ausgeschaltet.",
    ),
    args: {
      meshes: 2,
      count: 3,
      list: [
        "data/textures/town/gate.dds\tdata/meshes/town/gate.nif",
        "data/textures/town/wall.dds\tdata/meshes/town/gate.nif, data/meshes/town/wall.nif",
        "data/textures/town/wall_n.dds\tdata/meshes/town/wall.nif",
      ].join("\n"),
      offCount: 2,
      offMods: "Mesh Improvements",
    },
  },
  covers("Texture Pack", "Old Town", 120),
  covers("Texture Pack", "Castle Mod", 14),
  covers("Mesh Improvements", "Old Town", 31),
  covers("Grass Mod", "Landscape Mod", 8),
  covers("Tree Mod", "Landscape Mod", 3),
  covers("Rock Mod", "Landscape Mod", 44),
  {
    kind: "objects.duplicated",
    severity: "warning",
    confidence: "likely",
    key: "Old Town+Water Mod",
    title: two(
      "Two mods place the same object twice",
      "Zwei Mods stellen dasselbe Objekt doppelt hin",
    ),
    headline: two(
      "Old Town and Water Mod: 2 objects stand twice",
      "Old Town und Water Mod: 2 Objekte stehen doppelt",
    ),
    summary: two(
      "Old Town and Water Mod place the same objects at almost the same spot.",
      "Old Town und Water Mod stellen dieselben Objekte fast an dieselbe Stelle.",
    ),
    args: { first: "Old Town", second: "Water Mod", count: 2 },
  },
  {
    kind: "doors.stacked",
    severity: "warning",
    confidence: "likely",
    key: "Old Town+Water Mod",
    title: two(
      "Doors of two mods stand on top of each other",
      "Türen zweier Mods stehen übereinander",
    ),
    headline: two(
      "Old Town and Water Mod: 1 door stands on top of another",
      "Old Town und Water Mod: 1 Tür steht auf einer anderen",
    ),
    summary: two(
      "Old Town and Water Mod each put a door at the same spot.",
      "Old Town und Water Mod setzen jeweils eine Tür an dieselbe Stelle.",
    ),
    args: { first: "Old Town", second: "Water Mod", count: 1 },
  },
  {
    kind: "navmeshes.paths-broken",
    severity: "warning",
    confidence: "likely",
    key: "Old Town.esp/Patch Hub.esp",
    mod: "Old Town",
    title: two(
      "Characters can no longer get to places of a mod",
      "Figuren kommen nicht mehr zu Orten einer Mod",
    ),
    headline: two(
      "Old Town.esp breaks 3 places of Patch Hub.esp",
      "Old Town.esp macht 3 Orte von Patch Hub.esp unerreichbar",
    ),
    summary: two(
      "With Old Town.esp's paths, characters no longer get to 3 doors, beds or places they got to with Patch Hub.esp's.",
      "Mit den Wegen von Old Town.esp kommen Figuren nicht mehr zu 3 Türen, Betten oder Orten, zu denen sie mit denen von Patch Hub.esp kamen.",
    ),
    args: { winner: "Old Town", loser: "Patch Hub", count: 3, places: "OldTownInn, Tamriel 6,1" },
  },
  {
    kind: "navmeshes.paths-stacked",
    severity: "warning",
    confidence: "likely",
    key: "Busy Streets.esp/Old Town.esp",
    mod: "Busy Streets",
    title: two("Two mods laid paths over each other", "Zwei Mods haben Wege übereinander gelegt"),
    headline: two(
      "Busy Streets.esp and Old Town.esp laid paths over each other in 1 place",
      "Busy Streets.esp und Old Town.esp haben Wege übereinander gelegt, an 1 Ort",
    ),
    summary: two(
      "Busy Streets.esp and Old Town.esp each lay paths of their own in the same spots, on the same floor, without joining them (1 place).",
      "Busy Streets.esp und Old Town.esp legen beide eigene Wege an dieselben Stellen, auf demselben Boden, ohne sie zu verbinden (1 Ort).",
    ),
    args: {
      first: "Busy Streets.esp",
      second: "Old Town.esp",
      game: "no",
      count: 1,
      places: "Tamriel 6,1",
    },
  },
  {
    kind: "navmeshes.objects-without-paths",
    severity: "warning",
    confidence: "likely",
    key: "Busy Streets.esp",
    mod: "Busy Streets",
    title: two(
      "A mod placed things where characters walk, without paths for them",
      "Eine Mod hat Dinge dorthin gestellt, wo Figuren gehen, ohne Wege dafür",
    ),
    headline: two(
      "Busy Streets.esp placed things on the paths characters walk in 1 place",
      "Busy Streets.esp hat Dinge auf die Wege der Figuren gestellt, an 1 Ort",
    ),
    summary: two(
      "Busy Streets.esp placed 2 buildings, walls or platforms without changing the paths characters walk there.",
      "Busy Streets.esp hat 2 Gebäude, Mauern oder Plattformen aufgestellt, ohne die Wege der Figuren dort zu ändern.",
    ),
    args: { plugin: "Busy Streets.esp", count: 1, objects: 2, metres: 12, places: "Tamriel 6,1" },
  },
  {
    kind: "plugins.loot-warning",
    severity: "warning",
    confidence: "hint",
    key: "Water Mod.esp",
    mod: "Water Mod",
    title: two("LOOT warns about a plugin", "LOOT warnt vor einem Plugin"),
    headline: two("LOOT: Water Mod.esp has 1 warning", "LOOT: Water Mod.esp hat 1 Warnung"),
    summary: two(
      "LOOT says: a newer version of this plugin is available.",
      "LOOT sagt: Es gibt eine neuere Version dieses Plugins.",
    ),
    args: { plugin: "Water Mod", count: 1, messages: "" },
  },
  {
    kind: "mods.mostly-overridden",
    severity: "info",
    confidence: "likely",
    key: "Old Town",
    mod: "Old Town",
    title: two(
      "A mod is mostly covered by others",
      "Eine Mod wird größtenteils von anderen überdeckt",
    ),
    headline: two(
      "Old Town: 151 of its 170 files are covered by other mods",
      "Old Town: 151 ihrer 170 Dateien werden von anderen Mods überdeckt",
    ),
    summary: two(
      "Most of what Old Town brings is replaced by Texture Pack and Mesh Improvements. Perhaps it is not needed any more.",
      "Das meiste, was Old Town mitbringt, ersetzen Texture Pack und Mesh Improvements. Vielleicht braucht es sie nicht mehr.",
    ),
    args: { mod: "Old Town", count: 151, total: 170 },
  },
  {
    kind: "mods.collides-widely",
    severity: "info",
    confidence: "likely",
    key: "Water Mod",
    mod: "Water Mod",
    title: two(
      "A mod collides with many places of other mods",
      "Eine Mod kollidiert an vielen Stellen mit anderen",
    ),
    headline: two(
      "Suggestion: Water Mod collides with other mods in 2 places",
      "Vorschlag: Water Mod kollidiert an 2 Stellen mit anderen Mods",
    ),
    summary: two(
      "14 of the 17 objects Water Mod puts into the world stand in or against objects of Old Town.",
      "14 der 17 Objekte, die Water Mod in die Welt stellt, stehen in oder an Objekten von Old Town.",
    ),
    args: {
      mod: "Water Mod",
      count: 24,
      clearCount: 4,
      objects: 14,
      total: 17,
      interiors: 0,
      modCount: 1,
      dependentCount: 2,
      dependentModCount: 2,
      dependents:
        "Cut Content Patches (Cut Content - Water Patch.esp), Patch Hub (Water Mod - Old Town Patch.esp)",
      dependentPlugins: "Water Mod - Old Town Patch.esp\nCut Content - Water Patch.esp",
      dependentModIds: "Patch Hub\nCut Content Patches",
      assetCount: 3,
      assetUsers: "Old Town (3)",
    },
  },
];

function render(sample: Sample, lang: Lang): RenderedFinding {
  const provider =
    sample.mod === undefined ? undefined : { source: "vortex", id: sample.mod, name: sample.mod };
  const de = lang === "de";
  return {
    finding: {
      id: `${sample.kind}:${sample.key}`,
      kind: sample.kind,
      severity: sample.severity,
      confidence: sample.confidence,
      subject: { type: "setup" },
      args: sample.args ?? {},
      provider,
      previews:
        sample.kind === "npcs.face-mismatch"
          ? [
              "data/meshes/actors/character/facegendata/facegeom/skyrim.esm/00013ba1.nif",
              "data/textures/actors/character/facegendata/facetint/skyrim.esm/00013ba1.dds",
            ]
          : [],
    },
    title: sample.title[lang],
    headline: sample.headline[lang],
    summary: sample.summary[lang],
    explanation: de
      ? "Hier steht in ein paar Sätzen, was dahintersteckt und warum es etwas ausmacht. Der Text kommt für jede Befundart aus der Rust-Seite."
      : "A few sentences on what is behind this and why it matters. The text comes from the Rust side for each kind of finding.",
    remedy: de
      ? "Hier steht, was du dagegen tun kannst, Schritt für Schritt."
      : "What you can do about it, step by step.",
    severityLabel: {
      error: de ? "Fehler" : "Error",
      warning: de ? "Warnung" : "Warning",
      info: de ? "Hinweis" : "Note",
    }[sample.severity],
    confidenceLabel: {
      certain: de ? "sicher" : "certain",
      likely: de ? "wahrscheinlich" : "likely",
      hint: de ? "Vermutung" : "a guess",
    }[sample.confidence],
    actions: sample.actions
      ? sample.actions(lang)
      : sample.kind === "npcs.face-mismatch"
        ? [
            {
              action: { type: "load-after", plugin: "Face Overhaul.esp", after: sample.key },
              label: de ? "Face Overhaul.esp gewinnen lassen" : "Let Face Overhaul.esp win",
              description: de
                ? `Vortex bekommt eine Regel, Face Overhaul.esp nach ${sample.key} zu laden, und sortiert deine Plugins neu.`
                : `Vortex gets a rule to load Face Overhaul.esp after ${sample.key} and sorts your plugins again.`,
              guide: [],
            },
          ]
        : sample.kind === "meshes.texture-missing"
          ? [
              {
                action: {
                  type: "enable-mod",
                  mod: { source: "vortex", id: "Mesh Improvements", name: "Mesh Improvements" },
                },
                label: de ? "Mesh Improvements einschalten" : "Switch on Mesh Improvements",
                description: de
                  ? "Vortex schaltet Mesh Improvements im verwendeten Profil ein und bittet ums Bereitstellen."
                  : "Vortex switches Mesh Improvements on in the profile you use, and asks to deploy.",
                guide: [],
              },
            ]
          : sample.kind === "plugins.switched-off-but-loaded"
            ? [
                {
                  action: {
                    type: "disable-plugins",
                    plugins: ["Busy Streets.esp", "Water Mod - Busy Streets Patch.esp"],
                  },
                  label: de ? "Busy Streets.esp ausschalten" : "Switch off Busy Streets.esp",
                  description: "",
                  guide: [],
                },
              ]
            : sample.kind === "mods.collides-widely" && provider !== undefined
              ? [
                  {
                    action: { type: "disable-mod", mod: provider },
                    label: de ? "In Vortex ausschalten" : "Switch it off in Vortex",
                    description: "",
                    guide: [],
                  },
                ]
              : sample.direct && provider !== undefined
                ? [
                    {
                      action: { type: "reinstall-mod", mod: provider },
                      label: de ? "In Vortex neu installieren" : "Reinstall in Vortex",
                      description: de
                        ? `Vortex öffnet den Installer von ${provider.name} erneut, mit deiner früheren Auswahl vorbelegt.`
                        : `Vortex opens the installer of ${provider.name} again, with your earlier choices filled in.`,
                      guide: [
                        {
                          tick: {
                            page: 5,
                            pages: 7,
                            step: "Additional Patches A-M",
                            group: "Towns",
                            option: "City Overhaul",
                            description: de
                              ? "Patch für City Overhaul. Nur ankreuzen, wenn City Overhaul installiert ist."
                              : "Patch for City Overhaul. Only tick if City Overhaul is installed.",
                          },
                          pageLabel: de ? "Seite 5 von 7" : "Page 5 of 7",
                        },
                      ],
                    },
                  ]
                : [],
  };
}

function places(lang: Lang, confirmed: boolean, manager = "vortex"): RenderedPlaces {
  const de = lang === "de";
  const standard = de ? "am üblichen Ort" : "at its standard place";
  return {
    confirmed,
    places: [
      {
        location: {
          role: "game-dir",
          path: "C:\\Games\\Skyrim Special Edition",
          origin: "registry",
          found: true,
        },
        roleLabel: de ? "Spielordner" : "Game directory",
        originLabel: de
          ? "aus dem Eintrag, den der Launcher des Spiels in die Windows-Registry schreibt"
          : "from the entry the game's launcher writes into the Windows registry",
      },
      {
        location: {
          role: "plugin-list",
          path: "C:\\Users\\you\\AppData\\Local\\Skyrim Special Edition\\Plugins.txt",
          origin: "standard",
          found: true,
        },
        roleLabel: de ? "Liste der aktiven Plugins" : "List of active plugins",
        originLabel: standard,
      },
      {
        location: {
          role: "extender-log",
          path: "C:\\Users\\you\\Documents\\My Games\\Skyrim Special Edition\\SKSE\\skse64.log",
          origin: "standard",
          found: false,
        },
        roleLabel: de ? "Protokoll des Script Extenders" : "Script extender's log",
        originLabel: standard,
      },
      {
        location: { role: "unpacker", path: "", origin: "standard", found: false },
        roleLabel: de
          ? "Programm zum Hineinsehen in Mod-Archive"
          : "Program for looking into mod archives",
        originLabel: standard,
      },
      ...(manager === "mo2"
        ? [
            {
              location: {
                role: "manager-instance" as const,
                path: "C:\\Users\\you\\AppData\\Local\\ModOrganizer\\Skyrim SE",
                origin: "standard" as const,
                found: true,
              },
              roleLabel: de
                ? "Mod Organizers Instanz (seine Einstellungen, das verwendete Profil und was er über jede Mod weiß)"
                : "Mod Organizer's instance (its settings, the profile in use and what it knows about each mod)",
              originLabel: standard,
            },
          ]
        : []),
    ],
    managers: {
      active: manager,
      chosen: confirmed,
      managers: [
        { id: "vortex", name: "Vortex", found: true, link: true, instances: [] },
        {
          id: "mo2",
          name: "Mod Organizer 2",
          found: true,
          link: false,
          instances: [
            {
              name: "Skyrim SE",
              path: "C:\\Users\\you\\AppData\\Local\\ModOrganizer\\Skyrim SE",
              portable: false,
            },
          ],
        },
      ],
    },
  };
}

// Each made-up scan a second after the one before, as real scans are apart.
let scansSoFar = 0;

function report(lang: Lang): RenderedReport {
  return {
    locale: lang,
    scannedAt: 1794695581 + scansSoFar,
    game: {
      id: "skyrimse",
      name: "Skyrim Special Edition",
      version: "1.7.104",
      extenderVersion: "2.3.1",
    },
    extenderPluginsChecked: 3,
    pluginsChecked: 12,
    archivesChecked: 7,
    installersChecked: 4,
    meshesChecked: 120,
    locations: places(lang, true).places.filter(({ location }) => location.path !== ""),
    findings: [
      ...samples.map((sample) => render(sample, lang)),
      ...(SAMPLE_MANY ? manyFindings(lang) : []),
    ],
    mods: sampleMods,
    map: sampleMap(),
    objectSwapper: true,
    // Two of the three suggested objects, and one whose collision is gone.
    duels: sampleDuels(lang),
    loadOrder: sampleLoadOrder(),
    missingMasters: [
      {
        plugin: "Open Town.esp",
        fileThere: false,
        source: OPEN_TOWN,
        page: "https://www.nexusmods.com/skyrimspecialedition/mods/1/",
        dependents: ["Hub - Open Town patch.esp", "Market Stalls - Open Town.esp"],
      },
      {
        plugin: "Dungeons.esp",
        fileThere: false,
        dependents: ["City - Dungeons Patch.esp"],
      },
    ],
    // Steam updated the game since the scan the day before (ADR 0079).
    versionChanges: {
      since: 1794609181,
      noticed: 1794695581,
      game: { from: "1.6.1170", to: "1.7.104" },
      plugins: [{ file: "Fixes.dll", from: "1.2.0.0", to: "1.3.0.0" }],
      unfit: ["Old.dll"],
    },
    installedPatch: {
      objects: [
        { plugin: "Gone Mod.esp", localId: 0x10 },
        { plugin: "Texture Pack.esp", localId: 0x942 },
        { plugin: "Texture Pack.esp", localId: 0x952 },
      ],
      provider: { source: "vortex", id: "Mod Mallet Patch", name: "Mod Mallet Patch" },
    },
    // Paths between mods (ADR 0093, 0097), made up: two places broken
    // (one repairable, one needing a patch), one changed but working, one
    // repaired by Mod Mallet.
    pathConflicts: [
      {
        navmesh: "skyrim.esm:00a1b3",
        place: "Tamriel 6,1",
        location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
        winner: "Old Town.esp",
        losers: ["Patch Hub.esp"],
        doorsCutOff: 1,
        finding: "navmeshes.paths-broken:Old Town.esp/Patch Hub.esp",
        state: {
          type: "broken",
          loser: "Patch Hub.esp",
          lost: [
            {
              how: "door-unused",
              destination: {
                object: { plugin: "Patch Hub.esp", localId: 0x812 },
                kind: "door",
                name: "Patch Hub Smithy",
                position: [26900, 6200, 0],
              },
            },
            {
              how: "gone",
              destination: {
                object: { plugin: "Patch Hub.esp", localId: 0x813 },
                kind: "furniture",
                name: "CommonChair01",
                position: [27050, 6300, 0],
              },
            },
          ],
        },
        repairable: true,
      },
      {
        navmesh: "skyrim.esm:00a1b4",
        place: "OldTownInn",
        location: { type: "interior", cell: "OldTownInn" },
        winner: "Old Town.esp",
        losers: ["Patch Hub.esp"],
        doorsCutOff: 0,
        finding: "navmeshes.paths-broken:Old Town.esp/Patch Hub.esp",
        state: {
          type: "broken",
          loser: "Patch Hub.esp",
          lost: [
            {
              how: "cut-off",
              destination: {
                object: { plugin: "Patch Hub.esp", localId: 0x820 },
                kind: "furniture",
                name: "NobleBedSingle01",
                position: [120, -340, 0],
              },
            },
            {
              how: "cut-off",
              destination: {
                object: { plugin: "Patch Hub.esp", localId: 0x821 },
                kind: "furniture",
                name: "NobleBedSingle01",
                position: [180, -340, 0],
              },
            },
          ],
        },
        repairable: true,
      },
      {
        navmesh: "skyrim.esm:00a1b5",
        place: "Tamriel 7,1",
        location: { type: "exterior", world: "Tamriel", x: 7, y: 1 },
        winner: "Old Town.esp",
        losers: ["Patch Hub.esp"],
        doorsCutOff: 0,
        finding: "navmeshes.changes-undone:Old Town.esp/Busy Streets.esp",
        state: { type: "works" },
        repairable: false,
      },
      {
        navmesh: "skyrim.esm:00a1b6",
        place: "Tamriel 5,1",
        location: { type: "exterior", world: "Tamriel", x: 5, y: 1 },
        winner: "Old Town.esp",
        losers: ["Patch Hub.esp"],
        doorsCutOff: 0,
        finding: "navmeshes.changes-undone:Old Town.esp/Busy Streets.esp",
        state: {
          type: "repaired",
          plugin: "Mod Mallet Patch - Mod Mallet Paths.esp",
          checked: true,
          lost: [],
        },
        repairable: false,
      },
    ],
    // Paths two mods laid over each other, made up: a square of each mod's
    // own paths on the same street.
    pathStacks: [
      {
        place: "Tamriel 6,1",
        location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
        first: "Busy Streets.esp",
        second: "Old Town.esp",
        game: false,
        navmeshes: ["busy streets.esp:000801", "old town.esp:000901"],
        squareMetres: 33,
        firstTriangles: [
          [
            [26_800, 5_000, 0],
            [27_200, 5_000, 0],
            [27_200, 5_400, 0],
          ],
          [
            [26_800, 5_000, 0],
            [27_200, 5_400, 0],
            [26_800, 5_400, 0],
          ],
        ],
        secondTriangles: [
          [
            [26_900, 5_100, 10],
            [27_300, 5_100, 10],
            [27_300, 5_500, 10],
          ],
          [
            [26_900, 5_100, 10],
            [27_300, 5_500, 10],
            [26_900, 5_500, 10],
          ],
        ],
        finding: "navmeshes.paths-stacked:Busy Streets.esp/Old Town.esp",
      },
    ],
    // A wall a mod placed across a street without paths, made up (ADR 0118).
    unlaidPaths: [
      {
        place: "Tamriel 6,1",
        location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
        plugin: "Busy Streets.esp",
        objects: [
          { plugin: "busy streets.esp", localId: 0x820 },
          { plugin: "busy streets.esp", localId: 0x821 },
        ],
        blocked: 2,
        blockedSquareMetres: 12,
        groundSquareMetres: 0,
        triangles: [
          [
            [27_400, 5_000, 0],
            [27_700, 5_000, 0],
            [27_700, 5_300, 0],
          ],
          [
            [27_400, 5_000, 0],
            [27_700, 5_300, 0],
            [27_400, 5_300, 0],
          ],
        ],
        finding: "navmeshes.objects-without-paths:Busy Streets.esp",
      },
    ],
    // Switched off in Vortex; the decisions about it wait (ADR 0061).
    switchedOffPlugins: [
      {
        plugin: "Gone Mod.esp",
        mod: { source: "vortex", id: "Gone Mod", name: "Gone Mod" },
        loaded: false,
      },
      {
        plugin: "Busy Streets.esp",
        mod: { source: "vortex", id: "Busy Streets", name: "Busy Streets" },
        loaded: true,
        leftBehind: ["Busy Streets.bsa", "Busy Streets.esp"],
      },
    ],
  };
}

const modInfo = (name: string, version: string, extra: Partial<ModInfo> = {}): ModInfo => ({
  mod: { source: "vortex", id: name, name },
  enabled: true,
  version,
  author: "Someone",
  page: "https://www.nexusmods.com/skyrimspecialedition/mods/1",
  ...extra,
});

const sampleMods: ModInfo[] = [
  modInfo("Old Mod", "1.0", { newerVersion: "1.2" }),
  modInfo("Patch Hub", "3.1"),
  modInfo("Water Mod", "2.21"),
  modInfo("Old Town", "4.0"),
  modInfo("Texture Pack", "1.5"),
  modInfo("Mesh Improvements", "2.0", { enabled: false }),
  modInfo("Gone Mod", "1.1", { enabled: false }),
  modInfo("Busy Streets", "3.2", { enabled: false }),
  modInfo("Open Town", "2.4", { enabled: false }),
  modInfo("Market Stalls", "1.3"),
];

const OPEN_TOWN = { source: "vortex", id: "Open Town", name: "Open Town" };
const PATCH_HUB = { source: "vortex", id: "Patch Hub", name: "Patch Hub" };

/** The reinstall of Patch Hub that leaves out its patch for Open Town. */
function hubWithoutOpenTown(lang: Lang): RenderedFinding["actions"][number] {
  const de = lang === "de";
  const tick = {
    page: 2,
    pages: 4,
    step: "Patches",
    group: "Cities",
    option: "Open Town",
    index: 3,
    description: de ? "Patch für Open Town." : "Patch for Open Town.",
  };
  return {
    action: { type: "reinstall-mod", mod: PATCH_HUB, untick: [tick] },
    label: de
      ? "Patch Hub ohne den Patch neu installieren"
      : "Reinstall Patch Hub without the patch",
    description: de
      ? "Vortex öffnet den Installer von Patch Hub erneut mit deiner früheren Auswahl, die hier aufgeführte Option abgewählt."
      : "Vortex opens the installer of Patch Hub again with your earlier choices, the option listed here unticked.",
    guide: [],
    leaveOut: [{ tick, pageLabel: de ? "Seite 2 von 4" : "Page 2 of 4" }],
  };
}

/** What switching Open Town off left behind (the removal chain). */
function openTownGone(): Sample[] {
  const back = (lang: Lang) => ({
    action: { type: "enable-mod" as const, mod: OPEN_TOWN },
    label: lang === "de" ? "Open Town einschalten" : "Switch on Open Town",
    description: "",
    guide: [],
  });
  return [
    {
      kind: "plugins.master-missing",
      severity: "error",
      confidence: "certain",
      key: "hub-open-town.esp",
      mod: "Patch Hub",
      title: KIND.master,
      headline: two(
        "Hub - Open Town patch.esp: 1 plugin it needs is missing",
        "Hub - Open Town patch.esp: 1 benötigtes Plugin fehlt",
      ),
      summary: two(
        "Hub - Open Town patch.esp builds on a plugin that is not installed: Open Town.esp. It came with an option of the installer of Patch Hub (Patches › Cities › Open Town). Reinstalling Patch Hub without that option leaves it out and keeps your other choices.",
        "Hub - Open Town patch.esp baut auf einem Plugin auf, das nicht installiert ist: Open Town.esp. Es kam mit einer Option des Installers von Patch Hub (Patches › Cities › Open Town). Wird Patch Hub ohne diese Option neu installiert, fällt es weg, und deine übrigen Entscheidungen bleiben.",
      ),
      args: {
        plugin: "Hub - Open Town patch.esp",
        wayOut: "reinstall",
        wayOutMod: "Patch Hub",
        gone: "Open Town",
        masterMods: "Open Town",
      },
      actions: (lang) => [
        hubWithoutOpenTown(lang),
        back(lang),
        {
          action: { type: "disable-mod", mod: PATCH_HUB },
          label: lang === "de" ? "Patch Hub deaktivieren" : "Disable Patch Hub",
          description: "",
          guide: [],
        },
      ],
    },
    {
      kind: "plugins.master-missing",
      severity: "error",
      confidence: "certain",
      key: "market-open-town.esp",
      mod: "Market Stalls",
      title: KIND.master,
      headline: two(
        "Market Stalls - Open Town.esp: 1 plugin it needs is missing",
        "Market Stalls - Open Town.esp: 1 benötigtes Plugin fehlt",
      ),
      summary: two(
        "Market Stalls - Open Town.esp builds on a plugin that is not installed: Open Town.esp. Switching off only this plugin keeps the rest of its mod.",
        "Market Stalls - Open Town.esp baut auf einem Plugin auf, das nicht installiert ist: Open Town.esp. Schaltest du nur dieses Plugin ab, bleibt der Rest seiner Mod.",
      ),
      args: {
        plugin: "Market Stalls - Open Town.esp",
        wayOut: "plugin",
        gone: "Open Town",
        masterMods: "Open Town",
      },
      actions: (lang) => [
        {
          action: { type: "disable-plugins", plugins: ["Market Stalls - Open Town.esp"] },
          label:
            lang === "de"
              ? "Market Stalls - Open Town.esp ausschalten"
              : "Switch off Market Stalls - Open Town.esp",
          description: "",
          guide: [],
        },
        back(lang),
      ],
    },
    {
      kind: "installer.options-no-longer-fit",
      severity: "warning",
      confidence: "likely",
      key: "patch-hub-unfit",
      mod: "Patch Hub",
      title: two("Installer options no longer fit", "Installer-Optionen passen nicht mehr"),
      headline: two(
        "Patch Hub: 1 installer option no longer fits",
        "Patch Hub: 1 Installer-Option passt nicht mehr",
      ),
      summary: two(
        "1 option chosen in the installer of Patch Hub no longer fits: Patches › Cities › Open Town. It was made for Open Town.esp, which is not active. Reinstalling Patch Hub leaves them out and keeps your other choices.",
        "1 im Installer von Patch Hub gewählte Option passt nicht mehr: Patches › Cities › Open Town. Sie war für Open Town.esp gedacht, das nicht aktiv ist. Eine Neuinstallation von Patch Hub lässt sie weg und behält deine übrigen Entscheidungen.",
      ),
      args: {
        mod: "Patch Hub",
        plugins: "Hub - Open Town patch.esp",
        gone: "Open Town",
      },
      actions: (lang) => [hubWithoutOpenTown(lang)],
    },
  ];
}

/** Made-up land: hills around a lake, a sea in the north. */
function sampleTerrain(): MapTerrain {
  const [west, south, columns, rows, samples] = [-28, -23, 57, 47, 8];
  const [lowest, highest] = [-200, 9000];
  const width = columns * samples;
  const height = rows * samples;
  let heights = "";
  let water = "";
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const north = 1 - y / height;
      const hills = Math.sin(x / 18) * Math.cos(y / 22) + Math.sin((x + y) / 46);
      const lake = Math.hypot(x - width * 0.6, y - height * 0.55) < 28;
      // The sea lies at the lowest height, the lake a little higher.
      const ground = Math.max(0, Math.min(1, 0.45 + hills * 0.25));
      const share = north > 0.86 ? 0 : lake ? 0.3 : ground;
      const value = Math.round(1 + share * 65534);
      heights += String.fromCharCode(value & 255, value >> 8);
      water += String.fromCharCode(north > 0.86 || lake ? 1 : 0);
    }
  }
  return {
    west,
    south,
    columns,
    rows,
    samples,
    heights: btoa(heights),
    water: btoa(water),
    lowest,
    highest,
  };
}

/** A made-up world without objects of mods, for the picker's groups. */
function sampleWorld(
  name: string,
  title: string,
  origin: MapWorld["origin"],
  originName: string | null,
  small: boolean,
  terrain: MapTerrain | null,
): MapWorld {
  return {
    name,
    title,
    origin,
    originName,
    small,
    main: false,
    children: [],
    landCells: terrain === null ? 12 : terrain.columns * terrain.rows,
    bounds:
      terrain === null
        ? null
        : {
            west: terrain.west,
            south: terrain.south,
            east: terrain.west + terrain.columns - 1,
            north: terrain.south + terrain.rows - 1,
          },
    cells: [],
    terrain,
    markers: [],
  };
}

/** A made-up worldspace: a town where two mods meet, and land around it. */
function sampleMap(): RenderedReport["map"] {
  const cells: MapCell[] = [];
  for (let x = -20; x <= 20; x++) {
    for (let y = -15; y <= 15; y++) {
      const distance = Math.hypot(x - 4, y - 2);
      if (distance > 14 && (x * 7 + y * 3) % 5 !== 0) {
        continue;
      }
      const owners = distance < 3 ? [0, 1, 2] : distance < 6 ? [0, 1] : [(x + y + 40) % 3];
      cells.push({ x, y, objects: Math.round(200 / (1 + distance)), owners });
    }
  }
  const spot = (x: number, y: number, objects: string): MapSpot => ({
    finding: "objects.overlapping:Old Town+Texture Pack",
    location: { type: "exterior", world: "Tamriel", x, y },
    objects,
    console: `cow Tamriel ${x} ${y}`,
    parts: [
      {
        object: { plugin: "Old Town.esp", localId: 0x800 + x * 16 + y },
        plugin: "Old Town.esp",
        name: objects.split(" / ")[0] ?? objects,
        hideable: true,
        suggested: false,
      },
      {
        object: { plugin: "Texture Pack.esp", localId: 0x900 + x * 16 + y },
        plugin: "Texture Pack.esp",
        name: objects.split(" / ")[1] ?? objects,
        hideable: true,
        suggested: true,
      },
    ],
  });
  const terrain = sampleTerrain();
  const at = (x: number, y: number, dx = 0.5, dy = 0.5): [number, number, number] => [
    Math.round((x + dx) * 4096),
    Math.round((y + dy) * 4096),
    sampleHeight(terrain, x + dx, y + dy),
  ];
  const placed = (
    [x, y, dx, dy]: [number, number, number?, number?],
    spotted: MapSpot,
  ): MapSpot => ({ ...spotted, position: at(x, y, dx, dy) });
  const duplicate = (x: number, y: number, objects: string, id: number): MapSpot => ({
    finding: "objects.duplicated:Old Town+Water Mod",
    kind: "duplicate",
    location: { type: "exterior", world: "Tamriel", x, y },
    objects,
    console: `cow Tamriel ${x} ${y}`,
    parts: [
      {
        object: { plugin: "Old Town.esp", localId: id },
        plugin: "Old Town.esp",
        name: objects,
        hideable: true,
        suggested: true,
      },
      {
        object: { plugin: "Water Mod.esp", localId: id + 1 },
        plugin: "Water Mod.esp",
        name: objects,
        hideable: true,
        suggested: false,
      },
    ],
  });
  const pierSpot = (
    x: number,
    y: number,
    old: number,
    water: number,
    objects: string,
  ): MapSpot => ({
    finding: "objects.duplicated:Old Town+Water Mod",
    kind: "duplicate",
    location: { type: "exterior", world: "Tamriel", x, y },
    objects,
    console: `cow Tamriel ${x} ${y}`,
    parts: [
      {
        object: { plugin: "Old Town.esp", localId: old },
        plugin: "Old Town.esp",
        name: "Plank",
        hideable: true,
        suggested: false,
      },
      {
        object: { plugin: "Water Mod.esp", localId: water },
        plugin: "Water Mod.esp",
        name: water === 0x6103 ? "Pier" : "Plank",
        hideable: true,
        suggested: true,
      },
    ],
  });
  // Two doors on top of each other (ADR 0067): the mod's door 6 cm in
  // front of the town's, leading into the same house but not back.
  const doors = (x: number, y: number): MapSpot => {
    const town = { plugin: "Old Town.esp", localId: 0xc10 };
    const water = { plugin: "Water Mod.esp", localId: 0xc20 };
    const inside = { plugin: "Old Town.esp", localId: 0xc11 };
    const house = { location: { type: "interior" as const, cell: "OldTownInn" }, door: inside };
    return {
      finding: "doors.stacked:Old Town+Water Mod",
      kind: "door",
      location: { type: "exterior", world: "Tamriel", x, y },
      objects: "InnDoor01 / WaterInnDoor",
      console: `cow Tamriel ${x} ${y}`,
      parts: [
        { object: town, plugin: town.plugin, name: "InnDoor01", hideable: true, suggested: false },
        {
          object: water,
          plugin: water.plugin,
          name: "WaterInnDoor",
          hideable: true,
          suggested: true,
        },
      ],
      doors: {
        flicker: false,
        doors: [
          {
            object: town,
            plugin: "Old Town.esp",
            name: "InnDoor01",
            leadsTo: house,
            leadsBack: true,
            walkable: true,
            otherSideWalkable: true,
            references: 3,
            front: false,
            offset: 0,
            suggested: true,
          },
          {
            object: water,
            plugin: "Water Mod.esp",
            name: "WaterInnDoor",
            broken: true,
            leadsBack: false,
            walkable: false,
            otherSideWalkable: true,
            references: 0,
            front: true,
            offset: 4,
            suggested: false,
          },
        ],
        plans: [
          { keep: town, hide: [water], changes: [], lost: [], across: inside },
          {
            keep: water,
            hide: [town],
            changes: [
              {
                type: "teleport",
                door: water,
                at: [x * 4096 + 2048, y * 4096 + 2040, 0],
                plugin: "Water Mod.esp",
                to: inside,
                arrival: [0, 100, 0],
                facing: [0, 0, 3142],
              },
              {
                type: "teleport",
                door: inside,
                at: [0, 0, 0],
                cell: "OldTownInn",
                plugin: "Old Town.esp",
                from: town,
                to: water,
                arrival: [x * 4096 + 2048, y * 4096 + 1900, 0],
              },
              {
                type: "navmesh-door",
                navmesh: { plugin: "Skyrim.esm", localId: 0x1234 },
                plugin: "Old Town.esp",
                triangle: 12,
                from: town,
                to: water,
              },
            ],
            lost: [],
          },
        ],
      },
    };
  };
  // Inside the inn: Water Mod's door stands in Old Town's, leading out to
  // its own door, which leads nowhere.
  const innDoors = (): MapSpot => {
    const town = { plugin: "Old Town.esp", localId: 0xc10 };
    const water = { plugin: "Water Mod.esp", localId: 0xc20 };
    const inside = { plugin: "Old Town.esp", localId: 0xc11 };
    const waterInside = { plugin: "Water Mod.esp", localId: 0xc21 };
    const street = { type: "exterior" as const, world: "Tamriel", x: 5, y: 3 };
    return {
      finding: "doors.stacked:Old Town+Water Mod",
      kind: "door",
      location: { type: "interior", cell: "OldTownInn" },
      objects: "InnDoor01 / WaterInnDoor",
      console: "coc OldTownInn",
      position: [0, 0, 0],
      parts: [
        {
          object: inside,
          plugin: inside.plugin,
          name: "InnDoor01",
          hideable: true,
          suggested: false,
        },
        {
          object: waterInside,
          plugin: waterInside.plugin,
          name: "WaterInnDoor",
          hideable: true,
          suggested: true,
        },
      ],
      doors: {
        flicker: true,
        doors: [
          {
            object: inside,
            plugin: "Old Town.esp",
            name: "InnDoor01",
            leadsTo: { location: street, door: town },
            leadsBack: true,
            walkable: true,
            otherSideWalkable: true,
            references: 2,
            front: false,
            position: [0, 0, 0],
            offset: 0,
            suggested: true,
          },
          {
            object: waterInside,
            plugin: "Water Mod.esp",
            name: "WaterInnDoor",
            leadsTo: { location: street, door: water },
            leadsBack: false,
            walkable: false,
            otherSideWalkable: false,
            references: 0,
            front: false,
            position: [0, 1, 0],
            offset: 1,
            suggested: false,
          },
        ],
        plans: [
          { keep: inside, hide: [waterInside], changes: [], lost: [], across: town },
          {
            keep: waterInside,
            hide: [inside],
            changes: [
              {
                type: "teleport",
                door: town,
                at: [5 * 4096 + 2048, 3 * 4096 + 2048, 0],
                plugin: "Old Town.esp",
                from: inside,
                to: waterInside,
              },
            ],
            lost: [],
            across: water,
          },
        ],
      },
    };
  };
  return {
    owners: ["Old Town", "Texture Pack", "Water Mod"],
    worlds: [
      {
        name: "Tamriel",
        title: "Skyrim",
        origin: "game",
        main: true,
        // A city drawn on the main world's map.
        children: ["WhiterunWorld"],
        bounds: {
          west: terrain.west,
          south: terrain.south,
          east: terrain.west + terrain.columns - 1,
          north: terrain.south + terrain.rows - 1,
        },
        landCells: terrain.columns * terrain.rows,
        small: false,
        cells,
        terrain,
        markers: sampleMarkers(at),
      },
      // A world of the game's DLC, one of a mod, and a small one.
      sampleWorld("DLC2SolstheimWorld", "Solstheim", "game", null, false, sampleTerrain()),
      sampleWorld("Falskaar", "Falskaar", "mod", "Falskaar", false, sampleTerrain()),
      sampleWorld("BloatedMansGrottoWorld", "Bloated Man's Grotto", "game", null, true, null),
    ],
    spots: [
      placed([4, 2, 0.3, 0.6], spot(4, 2, "TownHouse / Tower")),
      placed([4, 2, 0.7, 0.4], spot(4, 2, "Well / Cart")),
      placed([5, 2, 0.2, 0.2], spot(5, 2, "Fence / Stall")),
      placed([3, 3, 0.8, 0.5], spot(3, 3, "Tree / Roof")),
      placed([6, 1, 0.4, 0.4], duplicate(6, 1, "Dock / Dock", 0xa10)),
      placed([6, 1, 0.6, 0.7], duplicate(6, 1, "Boat / Boat", 0xa20)),
      // A third spot of the dock passage: the water mod's long pier, which the game
      // ties in (a careful part), against an old plank, and a spot of its cart that
      // the user may hide by hand (package C1, rules R1 to R3).
      placed([6, 1, 0.8, 0.3], pierSpot(6, 1, 0x5001, 0x6103, "Plank / Pier")),
      placed([6, 1, 0.2, 0.8], pierSpot(6, 1, 0x5002, 0x6003, "Plank / Plank")),
      placed([7, 2, 0.5, 0.5], duplicate(7, 2, "Bridge / Lantern post", 0xb12)),
      placed([8, 2, 0.5, 0.5], duplicate(8, 2, "UpperShelf02 / Divider", 0xb20)),
      placed([5, 3, 0.5, 0.5], doors(5, 3)),
      // The inn's doors inside, the other side of the same way (ADR 0067).
      innDoors(),
      // On Solstheim, and inside houses and caves.
      placed([2, 2, 0.5, 0.5], {
        ...spot(2, 2, "Bone / Skull"),
        location: { type: "exterior", world: "DLC2SolstheimWorld", x: 2, y: 2 },
      }),
      ...[
        "SightlessPit03",
        "WindhelmPalaceoftheKings",
        "RiftenRatway01",
        "OldTownInn",
        "DarkBrotherhoodSanctuary",
        "SolitudeBluePalace",
        "MarkarthWarrens",
        "WinterholdCollegeArchMageQuarters",
      ].map((cell, index) => ({
        ...spot(10 + index, 10, "Chair / Table"),
        location: { type: "interior" as const, cell },
      })),
    ],
    // The docks of Old Town and Water Mod, built twice (ADR 0072): the two
    // docks with their pillars, but not Water Mod's long pier beyond.
    passages: [samplePassage(at(6, 1))],
  };
}

/** The docks of the sample's duplicates as one passage, as the scan would find it. */
function samplePassage(centre: [number, number, number]): MapPassage {
  const part = (plugin: string, localId: number, name: string) => ({
    object: { plugin, localId },
    plugin,
    name,
    hideable: true,
    suggested: false,
  });
  const dock = (plugin: string, seed: number, also: number, first: number) => [
    ...[-4, -3, -2, -1, 0, 1, 2, 3, 4].map((index) =>
      part(
        plugin,
        index === 0 ? seed : index === 2 ? also : first + index + 4,
        index === 0 ? "Dock" : index === 2 ? "Boat" : "Plank",
      ),
    ),
    ...[-4, -2, 0, 2, 4].map((index) => part(plugin, first + 20 + index + 4, "Pillar")),
  ];
  const [x, y, z] = centre;
  return {
    plugins: ["Old Town.esp", "Water Mod.esp"],
    location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
    console: "cow Tamriel 6 1",
    centre,
    min: [x - 360, y - 80, z],
    max: [x + 400, y + 80, z + 120],
    parts: [
      dock("Old Town.esp", 0xa10, 0xa20, 0x5000),
      [...dock("Water Mod.esp", 0xa11, 0xa21, 0x6000), part("Water Mod.esp", 0x6103, "Pier")],
    ],
    spots: 4,
    duplicates: 12,
    inside: [870, 820],
    volumes: [4200, 4500],
    severity: "doubled",
    // The game's stone wall under the docks, which the water mod switched
    // off and the old town's planks stood on (ADR 0117).
    game: [
      {
        object: { plugin: "Skyrim.esm", localId: 0x0a0b0c },
        name: "StoneDockWall",
        winner: "Water Mod.esp",
        now: null,
        changed: [false, true],
        reliedOn: [true, false],
        keep: [
          {
            plugin: "Skyrim.esm",
            name: "StoneDockWall",
            model: "meshes/architecture/stonedockwall.nif",
            off: false,
            position: [x, y - 60, z - 40],
            rotation: [0, 0, 0],
            scale: 1000,
          },
          null,
        ],
        original: {
          plugin: "Skyrim.esm",
          name: "StoneDockWall",
          model: "meshes/architecture/stonedockwall.nif",
          off: false,
          position: [x, y - 60, z - 40],
          rotation: [0, 0, 0],
          scale: 1000,
        },
      },
    ],
  };
}

/** The height of the made-up land at a point, in game units. */
function sampleHeight(terrain: MapTerrain, x: number, y: number) {
  const binary = atob(terrain.heights);
  const width = terrain.columns * terrain.samples;
  const column = Math.floor((x - terrain.west) * terrain.samples);
  const row = Math.floor((terrain.south + terrain.rows - y) * terrain.samples);
  const at = (row * width + column) * 2;
  const value = binary.charCodeAt(at) | (binary.charCodeAt(at + 1) << 8) || 1;
  return Math.round(terrain.lowest + ((value - 1) / 65534) * (terrain.highest - terrain.lowest));
}

/** Made-up places: the game's own, and some that mods add, change or remove. */
function sampleMarkers(
  at: (x: number, y: number, dx?: number, dy?: number) => [number, number, number],
): MapMarker[] {
  const place = (
    name: string,
    kind: MapMarker["kind"],
    [x, y]: [number, number],
    extra: Partial<MapMarker> = {},
  ): MapMarker => ({
    name,
    kind,
    position: at(x, y),
    origin: "game",
    console: `cow Tamriel ${x} ${y}`,
    ...extra,
  });
  return [
    place("Aldmoor", "city", [-14, 8]),
    place("Brenwick", "city", [16, -10]),
    place("Highmere", "city", [-6, -14]),
    place("Kettleford", "town", [3, 1], {
      origin: "changed",
      owner: 0,
      movedFrom: at(1, 0),
    }),
    place("Saltreach", "town", [20, 9]),
    place("Dunwold", "settlement", [-20, -4]),
    place("Greyhollow Cave", "cave", [8, 6]),
    place("Frostfang Cave", "cave", [-10, 14]),
    place("Ironvein Mine", "mine", [12, 3]),
    place("Fort Tallow", "fort", [-2, 9]),
    place("Fort Ember", "fort", [22, -3], {
      origin: "removed",
      owner: 2,
    }),
    place("Old Barrow", "nordic-ruin", [-17, -11]),
    place("Brasswork Halls", "dwemer-ruin", [18, 14]),
    place("Ashen Lair", "dragon-lair", [-24, 12]),
    place("Moss Grove", "grove", [6, -8]),
    place("The Watcher Stone", "doomstone", [-8, 2]),
    place("Pinecrest Farm", "farm", [5, 4], { origin: "added", owner: 0 }),
    place("Old Town Mill", "wood-mill", [6, 1], { origin: "added", owner: 0 }),
    place("Kettleford Docks", "docks", [2, 4], {
      origin: "changed",
      owner: 0,
      renamedFrom: "Kettle Pier",
    }),
    place("Lakeside Shrine", "shrine", [9, -1], { origin: "added", owner: 2 }),
    place("Bandit Hideout", "camp", [-12, -2]),
    place("Giants' Rest", "giant-camp", [14, -16]),
    place("North Light", "lighthouse", [0, 18]),
  ];
}

/** A made-up toolbox: most things in place, one library outdated. */
function toolbox(lang: Lang): RenderedToolbox {
  const de = lang === "de";
  // `?vortex=stopped` in the address shows the sidebar with Vortex closed.
  const asked = new URLSearchParams(window.location.search).get("vortex");
  const vortexState: Tool["state"] = asked === "stopped" || asked === "missing" ? asked : "ready";
  const tool = (
    id: string,
    name: string,
    need: Tool["need"],
    state: Tool["state"],
    purpose: Two,
    extra: Partial<Tool> = {},
  ): RenderedTool => ({
    tool: { id, need, state, version: null, path: null, page: null, ...extra },
    name,
    purpose: purpose[lang],
    stateLabel: {
      ready: de ? "Bereit" : "Ready",
      missing: de ? "Fehlt" : "Missing",
      outdated: de ? "Braucht ein Update" : "Needs an update",
      stopped: de ? "Läuft nicht" : "Not running",
    }[state],
    needLabel: {
      required: de ? "Nötig" : "Required",
      recommended: de ? "Empfohlen" : "Recommended",
      optional: "Optional",
    }[need],
    providedLabel:
      extra.providedBy === "vortex" ? (de ? "In Vortex eingebaut" : "Built into Vortex") : null,
  });
  const tools = [
    tool(
      "vortex",
      "Vortex",
      "recommended",
      vortexState,
      two("The mod manager.", "Der Mod-Manager."),
      {
        group: "mod-manager",
        path: "C:\\Program Files\\Vortex\\Vortex.exe",
      },
    ),
    tool(
      "mallet-link",
      de ? "Mod-Mallet-Verbindung in Vortex" : "Mod Mallet link in Vortex",
      "recommended",
      linkInstalled ? "ready" : "missing",
      two("A small Vortex extension.", "Eine kleine Vortex-Erweiterung."),
      { version: "0.4.2", group: "manager-link" },
    ),
    tool(
      "skse",
      "Skyrim Script Extender (SKSE)",
      "required",
      "ready",
      two(
        "Lets mods add program code to the game.",
        "Erlaubt Mods, dem Spiel Programmcode hinzuzufügen.",
      ),
      { version: "→ 1.7.104", page: "https://skse.silverlock.org/" },
    ),
    tool(
      "address-library",
      "Address Library for SKSE Plugins",
      "recommended",
      "outdated",
      two("Tells SKSE plugins where things are.", "Sagt SKSE-Plugins, wo was liegt."),
      { page: "https://www.nexusmods.com/skyrimspecialedition/mods/32444" },
    ),
    tool(
      "vc-runtime",
      "Microsoft Visual C++ Redistributable",
      "required",
      "ready",
      two("A Windows component.", "Ein Windows-Baustein."),
      { version: "14.51.36247.00" },
    ),
    tool(
      "loot",
      "LOOT",
      "recommended",
      "ready",
      two(
        "Sorts plugins and keeps a list of known problems with them.",
        "Sortiert Plugins und führt eine Liste bekannter Probleme mit ihnen.",
      ),
      {
        group: "helper",
        version: "2026-11-17",
        path: "C:\\Users\\Example\\AppData\\Roaming\\Vortex\\skyrimse\\masterlist\\masterlist.yaml",
        providedBy: "vortex",
      },
    ),
    tool(
      "seven-zip",
      "7-Zip",
      "recommended",
      "ready",
      two("Opens mod archives.", "Öffnet Mod-Archive."),
      {
        group: "helper",
        path: "C:\\Program Files\\Vortex\\resources\\app.asar.unpacked\\node_modules\\7z-bin\\win32\\7z.exe",
      },
    ),
    tool(
      "base-object-swapper",
      "Base Object Swapper",
      "optional",
      "ready",
      two(
        "Swaps objects while the game runs; Mod Mallet's patches use it.",
        "Tauscht Objekte, während das Spiel läuft; die Patches von Mod Mallet nutzen es.",
      ),
    ),
    tool(
      "creation-kit",
      "Creation Kit",
      "optional",
      "missing",
      two(
        "Bethesda's editor: for repairing navigation meshes, looking at a place with its lighting, and making mods of your own. Not needed to play or to use Mod Mallet.",
        "Bethesdas Editor: um Navigationsnetze zu reparieren, einen Ort mit seinem Licht anzusehen und eigene Mods zu bauen. Zum Spielen und für Mod Mallet nicht nötig.",
      ),
      { group: "helper", page: "https://store.steampowered.com/app/1946180/" },
    ),
    tool(
      "xedit",
      "SSEEdit (Create or Patch)",
      "optional",
      "ready",
      two(
        "Looks inside plugins and can repair them.",
        "Schaut in Plugins hinein und kann sie reparieren.",
      ),
      { group: "mod-tool", label: "SSEEdit (Create or Patch)", path: "D:\\Tools\\SSEEdit.exe" },
    ),
    tool(
      "xedit-clean",
      "SSEEditQuickAutoClean (Clean Dirty Mods)",
      "optional",
      "missing",
      two(
        "Cleans a plugin of leftovers that can crash the game.",
        "Säubert ein Plugin von Überresten, die das Spiel abstürzen lassen können.",
      ),
      { group: "mod-tool", path: "D:\\Tools\\SSEEditQuickAutoClean.exe" },
    ),
  ];
  return {
    tools,
    attention: tools.filter((t) => t.tool.state !== "ready" && t.tool.need !== "optional").length,
  };
}

/** Made-up duels: faces, objects, and other files. */
function sampleDuels(lang: Lang): RenderedReport["duels"] {
  const de = lang === "de";
  const side = (name: string, plugins: string[]) => ({
    mod: { source: "vortex", id: name, name },
    name,
    plugins,
  });
  return [
    {
      duel: {
        id: "duel:mod:vortex:Cut Content|mod:vortex:Face Overhaul",
        sides: [
          side("Cut Content", ["Cut Content.esp"]),
          side("Face Overhaul", ["Face Overhaul.esp"]),
        ],
        topics: [{ topic: "faces", count: 34, winning: 0 }],
        findings: ["npcs.face-mismatch:Cut Content.esp"],
        files: [
          {
            path: "meshes/actors/character/facegendata/facegeom/cut content.esp/00012345.nif",
            topic: "faces",
            object: "Lydia",
            objectKind: null,
          },
          {
            path: "textures/actors/character/facegendata/facetint/cut content.esp/00012345.dds",
            topic: "faces",
            object: "Lydia",
            objectKind: null,
          },
        ],
        suggestion: { side: 1, reason: "specialist", topic: "faces" },
        resolutions: [
          {
            side: 1,
            finding: "npcs.face-mismatch:Cut Content.esp",
            action: { type: "load-after", plugin: "Face Overhaul.esp", after: "Cut Content.esp" },
          },
        ],
      },
      topicLabels: [de ? "34 Gesichter" : "34 faces"],
      suggestion: de
        ? "Bei Face Overhaul dreht sich fast alles um Gesichter, bei Cut Content sind sie nur ein kleiner Teil. Der Spezialist kann sein Thema meist besser."
        : "Face Overhaul is about faces above all, for Cut Content they are a small part. The specialist usually does its own thing better.",
    },
    {
      duel: {
        id: "duel:mod:vortex:Old Town|mod:vortex:Texture Pack",
        sides: [side("Old Town", ["Old Town.esp"]), side("Texture Pack", ["Texture Pack.esp"])],
        topics: [
          { topic: "objects", count: 3, winning: null },
          { topic: "meshes", count: 1, winning: null },
        ],
        findings: ["objects.overlapping:Old Town+Texture Pack"],
        files: [
          {
            path: "meshes/clutter/barrel01.nif",
            topic: "objects",
            object: "Barrel",
            objectKind: "container",
          },
          {
            path: "meshes/architecture/whiterun/wrhouse01.nif",
            topic: "objects",
            object: "Breezehome",
            objectKind: "static",
          },
          {
            path: "textures/architecture/whiterun/wrwoodplank01.dds",
            topic: "objects",
            object: null,
            objectKind: null,
          },
          {
            path: "meshes/actors/character/character assets/skeleton.nif",
            topic: "meshes",
            object: null,
            objectKind: null,
          },
        ],
        suggestion: null,
        resolutions: [],
      },
      topicLabels: [de ? "3 Objekte" : "3 objects"],
      suggestion: null,
    },
    // Other files: a script, a menu and settings that differ, and two
    // files two house mods share byte for byte.
    {
      duel: {
        id: "duel:mod:vortex:Better Menus|mod:vortex:Quest Fixes",
        sides: [side("Better Menus", []), side("Quest Fixes", [])],
        topics: [{ topic: "files", count: 3, winning: 1 }],
        findings: ["assets.archive-over-archive:Better Menus+Quest Fixes"],
        files: [
          { path: "scripts/samplequestscript.pex", topic: "files", object: null, objectKind: null },
          { path: "interface/quest_journal.swf", topic: "files", object: null, objectKind: null },
          {
            path: "skse/plugins/samplemenus.json",
            topic: "files",
            object: null,
            objectKind: null,
          },
        ],
        suggestion: null,
        resolutions: [],
      },
      topicLabels: [de ? "3 andere Dateien" : "3 other files"],
      suggestion: null,
    },
    {
      duel: {
        id: "duel:mod:vortex:Hall House|mod:vortex:Inn House",
        sides: [side("Hall House", []), side("Inn House", [])],
        topics: [{ topic: "files", count: 2, winning: 0 }],
        findings: ["assets.archive-over-archive:Hall House+Inn House"],
        files: [
          { path: "scripts/sharedtoggle.pex", topic: "files", object: null, objectKind: null },
          {
            path: "scripts/source/sharedmarker.txt",
            topic: "files",
            object: null,
            objectKind: null,
          },
        ],
        suggestion: null,
        resolutions: [],
      },
      topicLabels: [de ? "2 andere Dateien" : "2 other files"],
      suggestion: null,
    },
  ];
}

/** A few bones of a standing figure, standing in for a skeleton: nothing to draw but lines. */
function sampleSkeleton(path: string): MeshView {
  const joints: Record<string, [number, number, number]> = {
    root: [0, 0, 0],
    pelvis: [0, 0, 60],
    spine: [0, 0, 90],
    neck: [0, 0, 115],
    head: [0, 0, 128],
    leftHand: [-30, 0, 80],
    rightHand: [30, 0, 80],
    leftFoot: [-10, 0, 2],
    rightFoot: [10, 0, 2],
  };
  const bones: [string, string][] = [
    ["root", "pelvis"],
    ["pelvis", "spine"],
    ["spine", "neck"],
    ["neck", "head"],
    ["neck", "leftHand"],
    ["neck", "rightHand"],
    ["pelvis", "leftFoot"],
    ["pelvis", "rightFoot"],
  ];
  const points = bones.flatMap(([from, to]) => [
    ...(joints[from] ?? [0, 0, 0]),
    ...(joints[to] ?? [0, 0, 0]),
  ]);
  return {
    path,
    archive: null,
    tint: null,
    shapes: [],
    bones: base64Of(new Float32Array(points)),
  };
}

/** A cube, standing in for a mesh; a skeleton for a path that names one. */
function sampleCube(path: string, colour = "#b07a4a"): MeshView {
  if (path.endsWith("skeleton.nif")) {
    return sampleSkeleton(path);
  }
  const corners = [
    [-1, -1, -1],
    [1, -1, -1],
    [1, 1, -1],
    [-1, 1, -1],
    [-1, -1, 1],
    [1, -1, 1],
    [1, 1, 1],
    [-1, 1, 1],
  ];
  const faces = [
    [0, 1, 2, 3],
    [4, 7, 6, 5],
    [0, 4, 5, 1],
    [1, 5, 6, 2],
    [2, 6, 7, 3],
    [3, 7, 4, 0],
  ];
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];
  for (const face of faces) {
    const start = positions.length / 3;
    for (const [corner, uv] of face.map((corner, index) => [corner, index] as const)) {
      positions.push(...(corners[corner] ?? [0, 0, 0]).map((value) => value * 30));
      uvs.push(uv === 1 || uv === 2 ? 1 : 0, uv >= 2 ? 1 : 0);
    }
    indices.push(start, start + 1, start + 2, start, start + 2, start + 3);
  }
  return {
    path,
    archive: null,
    tint: null,
    shapes: [
      {
        positions: base64Of(new Float32Array(positions)),
        uvs: base64Of(new Float32Array(uvs)),
        indices: base64Of(new Uint32Array(indices)),
        texture: samplePicture(colour),
        tinted: false,
      },
    ],
  };
}

/** A small picture of one colour, standing in for a texture. */
function samplePicture(colour: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><rect width="128" height="128" fill="${colour}"/><circle cx="64" cy="56" r="30" fill="#00000022"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/**
 * Made-up ties for an object, by its number: nothing, a link from a gate
 * that is gone, or a door to the other side.
 */
function sampleAnchors(object: ObjectRef): ObjectAnchors {
  const other = (name: string, localId: number, state: AnchorOther["state"]): AnchorOther => ({
    plugin: object.plugin,
    localId,
    recordType: "REFR",
    name,
    state,
  });
  switch (object.localId % 3) {
    case 1:
      return {
        object,
        verdict: "careful",
        reasons: [
          { kind: "linked-ref", other: other("WRGate01", 0x801, "gone"), keyword: null },
          { kind: "persistent", other: null, keyword: null },
        ],
      };
    case 2:
      return {
        object,
        verdict: "locked",
        reasons: [
          { kind: "teleport-door", other: other("WRDoor01", 0x802, "present"), keyword: null },
          { kind: "persistent", other: null, keyword: null },
        ],
      };
    default:
      return { object, verdict: "free", reasons: [] };
  }
}

/** The heavy scene's models and textures arrive quickly, so that measuring does not wait long. */
function soon<T>(value: T): Promise<T> {
  return new Promise((resolve) => setTimeout(() => resolve(value), 30));
}

/** Results arrive a little later, as they do from the real backend. */
function later<T>(value: T, delay = 400): Promise<T> {
  return new Promise((resolve) => setTimeout(() => resolve(value), delay));
}

/**
 * A small picture for a sample mesh: a cube in the version's colour, or
 * for a skeleton and for effects the reason there is none.
 */
function sampleThumbnail(path: string, colour = "#b07a4a"): Pick<MeshThumbnail, "image" | "gap"> {
  if (path.endsWith("skeleton.nif")) {
    return { image: null, gap: "skeleton" };
  }
  if (path.includes("/effects/")) {
    return { image: null, gap: "effects" };
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path d="M50 12 86 30v40L50 88 14 70V30z" fill="${colour}"/><path d="M50 12 86 30 50 48 14 30z" fill="#fff" fill-opacity=".35"/><path d="M50 48v40L14 70V30z" fill="#000" fill-opacity=".25"/></svg>`;
  return { image: `data:image/svg+xml,${encodeURIComponent(svg)}`, gap: null };
}

// The made-up machine: nothing is agreed to and the link is missing until
// the buttons are pressed.
let confirmed = false;
let sampleManager = "vortex";
let linkInstalled = false;
// Whether Vortex runs the installed link; until it restarts it runs an
// old one, which ignores the installer options to leave out.
let linkLoaded = false;
const ignoredIds = new Set<string>();
let decided: Record<string, number> = {};
let ranked: string[] = [];
/** The pairs of doors merged by hand (ADR 0067). */
let doorPairs: [ObjectRef, ObjectRef][] = [];
// The user's patches, as the settings keep them (ADR 0070): a first one with
// a few results of the check list for the game (`sample-book.ts`).
let book: PatchBook | null = sampleBookOf();
let preferences: PatchPreferences | null = null;
// A decision made while Gone Mod was on; it waits while the mod is off.
let chosen: Record<string, string | null> | null = {
  "objects.overlapping:pair:file:data/gone mod.esp+file:data/old town.esp": "Gone Mod.esp",
};

/** The game the sample looks at. */
let activeGame = "skyrimse";

/** The health each game had when last looked at; Fallout 4 was scanned a while ago. */
const lastHealth: Record<string, LastHealth> = {
  fallout4: { score: 83, verdict: "suffers", scannedAt: 1_763_500_000 },
};

/** The games of the sample: two installed, the others not. */
function sampleGames(): GameChoice {
  const game = (
    id: string,
    name: string,
    scriptExtender: string,
    dir: string | null,
  ): KnownGame => ({
    id,
    name,
    support: id === "skyrimse" ? "full" : "basic",
    dir,
    origin: dir === null ? null : "steam",
    scriptExtender,
    lastHealth: lastHealth[id] ?? null,
  });
  return {
    active: activeGame,
    games: [
      game("skyrimse", "Skyrim Special Edition", "SKSE", "D:SteamSkyrim Special Edition"),
      game("skyrimvr", "Skyrim VR", "SKSEVR", null),
      game("skyrim", "Skyrim (2011)", "SKSE", null),
      game("fallout4", "Fallout 4", "F4SE", "D:SteamFallout 4"),
      game("fallout4vr", "Fallout 4 VR", "F4SEVR", null),
      game("falloutnv", "Fallout: New Vegas", "xNVSE", null),
      game("fallout3", "Fallout 3", "FOSE", null),
      game("oblivion", "Oblivion", "OBSE", null),
      game("oblivionremastered", "Oblivion Remastered", "OBSE64", null),
    ],
  };
}

const SAMPLE_OBJECTS: ObjectHit[] = [
  {
    editorId: "WRTorchHolder01",
    name: "Torch Holder",
    model: "meshes/architecture/whiterun/holder.nif",
    plugin: "Skyrim.esm",
    count: 12,
    placeCount: 2,
    places: [
      { place: { type: "interior", cell: "WhiterunBreezehome" }, count: 7 },
      { place: { type: "exterior", world: "Tamriel", x: 6, y: -2 }, count: 5 },
    ],
  },
  {
    editorId: "RockCliff03",
    name: null,
    model: "meshes/landscape/rock03.nif",
    plugin: "Skyrim.esm",
    count: 3,
    placeCount: 1,
    places: [{ place: { type: "exterior", world: "Tamriel", x: 6, y: -2 }, count: 3 }],
  },
];

const SAMPLE_FILES: FileHit[] = [
  { path: "meshes/landscape/rock03.nif" },
  { path: "textures/landscape/rock03.dds", modId: "rocks-mod" },
];
export const sampleApi: Api = {
  // A scan takes a while and reports its steps, as a real one does.
  scan: async (lang) => {
    await simulateScan();
    scansSoFar += 1;
    const scanned = report(lang);
    if (book !== null) {
      book = sealedBook(book, scanned, ignoredIds);
    }
    return scanned;
  },
  onScanProgress: onSampleScanProgress,
  onPatchProgress: onSamplePatchProgress,
  lastReport: () => later(null),
  runAction: async (action, lang) => {
    if (action.type === "hide-objects") {
      await simulateInstall();
    }
    return later(sampleOutcome(action, lang));
  },
  runActions: (actions, deploy, lang) =>
    later([
      ...actions.map((action) => sampleOutcome(action, lang)),
      ...(deploy && linkInstalled && actions.some((action) => action.type === "file-overrides")
        ? [sampleOutcome({ type: "deploy" }, lang)]
        : []),
    ]),
  managerLink: (lang) =>
    later({
      installed: linkInstalled,
      running: linkInstalled,
      restartNeeded: linkInstalled && !linkLoaded,
      message: "",
      explanation:
        lang === "de"
          ? "Mod Mallet verändert deine Mods nicht selbst. Damit Vortex das übernehmen kann, legt Mod Mallet eine kleine Erweiterung in Vortex' Plugin-Ordner."
          : "Mod Mallet does not change your mods itself. So that Vortex can do it, Mod Mallet puts a small extension into Vortex's plugin folder.",
    }),
  installManagerLink: (lang) => {
    linkInstalled = true;
    return later(
      lang === "de"
        ? "Die Erweiterung wurde installiert. Starte Vortex neu, damit sie geladen wird."
        : "The extension was installed. Restart Vortex to load it.",
    );
  },
  setVortexTool: (_add, lang) =>
    later({
      outcome: { status: "applied" as const },
      message:
        lang === "de" ? "Vortex hat die Änderung vorgenommen." : "Vortex has made the change.",
    }),
  places: (lang) => later(places(lang, confirmed, sampleManager)),
  placesForManager: (manager, _instance, lang) => later(places(lang, confirmed, manager)),
  confirmPlaces: (_named, manager, lang) => {
    confirmed = true;
    sampleManager = manager ?? sampleManager;
    return later(places(lang, confirmed, sampleManager));
  },
  // No dialog in a plain browser: a made-up path shows how a pick fills the field.
  pickPlace: (kind) =>
    later(kind === "folder" ? "D:\\Games\\Picked Folder" : "D:\\Games\\picked-file.txt"),
  ignored: () => later([...ignoredIds]),
  setIgnored: (id, aside) => {
    if (aside) {
      ignoredIds.add(id);
    } else {
      ignoredIds.delete(id);
    }
    return later([...ignoredIds]);
  },
  setupFingerprint: () => later("unchanged"),
  watchPoll: () => later({ type: "idle" }),
  watchRebase: () => later(undefined),
  recheck: () => Promise.reject(new Error("no earlier scan in the sample")),
  keptGet: () => later(null),
  keptPut: () => later(undefined),
  setupChangedSince: () => later(false),
  openPage: async () => {},
  createPatch: async (patch) => {
    await simulateWriting();
    return later({
      path: "C:\\Users\\you\\AppData\\Local\\mod-mallet\\patches\\Mod Mallet Patch.zip",
      pathProofs: sampleProofs(patch),
      repairProofs: sampleRepairProofs(patch),
      clashes: sampleClashes(patch),
    });
  },
  patchClashes: (patch) => later(sampleClashes(patch)),
  savePatchReport: () =>
    later("C:\\Users\\you\\AppData\\Local\\mod-mallet\\patches\\Mod Mallet Patch - report.txt"),
  openFolder: async () => {},
  showDataFile: async () => {},
  toolbox: (lang) => later(toolbox(lang)),
  restartManager: () => {
    linkLoaded = linkInstalled;
    return later(undefined);
  },
  // The sample has no pictures; the page shows its placeholder.
  gameArt: () => later(null),
  meshView: (path) => later(sampleCube(path)),
  meshThumbnails: (requests) =>
    later(
      requests.map(({ path, version }) => ({
        path,
        version: version ?? null,
        ...sampleThumbnail(path, version == null ? undefined : SAMPLE_COLOURS[version]),
      })),
      // Slower than other answers, so the shimmer can be seen.
      600,
    ),
  catalogue: () =>
    later(SAMPLE_BIG_CATALOGUE ? bigCatalogue(sampleCatalogue()) : sampleCatalogue()),
  assetVersions: (models) => later(withChoices(sampleVersions(models))),
  assetView: (path, version) => later(sampleCube(path, SAMPLE_COLOURS[version] ?? "#8a8a8a")),
  assetChoices: () => later({ ...assetChoices }),
  setAssetChoice: (id, version, files) => {
    if (version === null) {
      delete assetChoices[id];
      delete assetChoiceFiles[id];
    } else {
      assetChoices[id] = version;
      if (files !== undefined) {
        assetChoiceFiles[id] = files;
      }
    }
    return later({ ...assetChoices });
  },
  assetChoiceFiles: () => later({ ...assetChoiceFiles }),
  // Up close, made-up bridges at every collision spot; no level of detail.
  areaObjects: (world, x, y, radius) => later(sampleArea(world, x, y, radius)),
  areaLand: () => later(null),
  worldLand: () => later(null),
  // The inn is drawn with made-up objects, so that its three floors of paths can be looked at.
  interiorObjects: (cell) => later(cell === "OldTownInn" ? sampleArea(cell, 0, 0, 2048) : null),
  interiorCells: () =>
    later(["OldTownInn", "WhiterunBreezehome", "WhiterunDragonsreach", "RiftenRatway01"]),
  // Made-up placed objects, files and uses, so that the search and the asset pages have something to show.
  searchObjects: (query) =>
    later(
      SAMPLE_OBJECTS.filter((hit) =>
        query
          .toLowerCase()
          .split(/\s+/u)
          .filter((word) => word !== "")
          .every((word) => `${hit.editorId} ${hit.name ?? ""}`.toLowerCase().includes(word)),
      ),
    ),
  searchFiles: (query) =>
    later(
      SAMPLE_FILES.filter((hit) =>
        query
          .toLowerCase()
          .split(/\s+/u)
          .filter((word) => word !== "")
          .every((word) => hit.path.includes(word)),
      ),
    ),
  modelPlaces: (models) => {
    const wanted = models.map((model) => model.toLowerCase().replaceAll("\\", "/"));
    const hits = SAMPLE_OBJECTS.filter((hit) => wanted.includes(hit.model));
    return later({
      placeCount: hits.reduce((sum, hit) => sum + hit.placeCount, 0),
      places: hits.flatMap((hit) => hit.places),
    });
  },
  gameIcon: () => later(null),
  areaMesh: (name) => {
    const heavy = SAMPLE_HEAVY ? heavyMesh(name) : null;
    return heavy !== null ? soon(heavy) : later(sampleBox(name));
  },
  areaTexture: (path) => (SAMPLE_HEAVY ? soon(heavyTexture(path)) : later(null)),
  objectAnchors: (_world, objects) => later(objects.map(sampleAnchors)),
  objectAnchorsAnswer: (_world, objects) => later({ anchors: objects.map(sampleAnchors) }),
  // The paths around the point (made up): the game's, a band Water Mod
  // changed, a few pieces Mod Mallet repaired, and the planks of the dock.
  areaRoutes: (worldOrCell, x, y, _radius, hidden, _repaired, moves) =>
    Promise.resolve(
      sampleRoutesMoved(sampleAreaRoutes(worldOrCell, x, y, hidden), [
        ...(moves ?? []),
        ...sampleCarriedMoves(moves ?? []),
      ]),
    ),
  carriedMoves: (_world, moves) => later(sampleCarriedMoves(moves)),
  areaPaths: (worldOrCell, x, y, _radius, hidden) => {
    lastSamplePaths = sampleAreaPaths(worldOrCell, x, y, hidden);
    return later(lastSamplePaths);
  },
  // In the sample, a path of the game runs over the first object to hide.
  // Characters walk on the planks of Water Mod's dock at the docks (made
  // up): hiding them would leave them on thin air.
  // Cutting those paths out would leave the dock's far end cut off.
  hiddenWalkways: (worldOrCell, _x, _y, objects) => {
    const walkways = objects
      .filter(
        (object) =>
          object.plugin === "Water Mod.esp" &&
          (object.localId === 0xa11 ||
            object.localId === 0xa21 ||
            (object.localId >= 0x6000 && object.localId <= 0x6008)),
      )
      .map((object) => ({
        object,
        navmesh: "skyrim.esm:00A1B2",
        plugin: "Skyrim.esm",
        used: true,
        cell: `${worldOrCell} 6,1`,
        triangles: 6,
      }));
    const cutOff =
      walkways.length > 0
        ? [
            {
              cell: `${worldOrCell} 6,1`,
              centre: [25_100, 5_300, -120] as [number, number, number],
              squareMetres: 18,
              doors: [],
            },
          ]
        : [];
    return later({
      place: worldOrCell,
      found: objects,
      walkways,
      repair: {
        triangles: walkways.length * 6,
        safe: cutOff.length === 0,
        cutOff,
        lostDoors: [],
      },
    });
  },
  // Hiding the same planks cuts off a bench on the dock's far end, and
  // the way between the two ends of the dock goes round (made up).
  walkwayReach: (worldOrCell, _x, _y, objects) => {
    const hides = objects.some(
      (object) =>
        object.plugin === "Water Mod.esp" &&
        (object.localId === 0xa11 ||
          object.localId === 0xa21 ||
          (object.localId >= 0x6000 && object.localId <= 0x6008)),
    );
    const cell = `${worldOrCell} 6,1`;
    const place = (localId: number, name: string, position: [number, number, number]) => ({
      object: { plugin: "Skyrim.esm", localId },
      kind: "furniture" as const,
      name,
      position,
      cell,
    });
    return later({
      place: worldOrCell,
      after: "cut" as const,
      checked: hides ? 6 : 0,
      changes: hides
        ? [
            {
              outcome: "gone" as const,
              destination: {
                ...place(0x6201, "RailLeanMarker", [24_730, 5_120, -60]),
                object: { plugin: "Water Mod.esp", localId: 0x6201 },
                plugin: "Water Mod.esp",
              },
            },
            {
              outcome: "gone" as const,
              destination: {
                ...place(0x6202, "WallLeanMarker", [24_420, 5_150, -60]),
                object: { plugin: "Water Mod.esp", localId: 0x6202 },
                plugin: "Water Mod.esp",
              },
            },
            {
              outcome: "cut-off" as const,
              destination: place(0xb01, "Bench", [25_100, 5_300, -120]),
              before: {
                metres: 14,
                points: [
                  [24_400, 5_200, -120],
                  [24_800, 5_250, -120],
                  [25_100, 5_300, -120],
                ] as [number, number, number][],
              },
            },
            {
              outcome: "longer" as const,
              destination: place(0xb02, "Chair", [24_300, 4_900, -100]),
              from: { ...place(0xb03, "Crate", [24_900, 4_700, -110]), kind: "used" as const },
              before: {
                metres: 9,
                points: [
                  [24_900, 4_700, -110],
                  [24_600, 4_800, -105],
                  [24_300, 4_900, -100],
                ] as [number, number, number][],
              },
              after: {
                metres: 31,
                points: [
                  [24_900, 4_700, -110],
                  [25_000, 4_200, -110],
                  [24_500, 4_000, -105],
                  [24_100, 4_400, -100],
                  [24_300, 4_900, -100],
                ] as [number, number, number][],
              },
            },
          ]
        : [],
    });
  },
  // Two doors merged by hand (made up): side by side, leading into the
  // same room, unless they are the same door.
  doorMerge: (a, b) => {
    if (a.plugin === b.plugin && a.localId === b.localId) {
      return later({ refused: "same" as const });
    }
    const door = (object: ObjectRef, index: number) => ({
      object,
      plugin: object.plugin,
      name: index === 0 ? "HouseDoor01" : "HouseDoorNew",
      leadsTo: { location: { type: "interior" as const, cell: "OldTownHouse" } },
      leadsBack: index === 0,
      walkable: index === 0,
      otherSideWalkable: true,
      references: index === 0 ? 2 : 0,
      front: index === 1,
      position: [index * 30, 0, 0] as [number, number, number],
      offset: index * 30,
      suggested: index === 0,
    });
    const plan = (keep: ObjectRef, hide: ObjectRef) => ({
      keep,
      hide: [hide],
      changes: [
        {
          type: "teleport" as const,
          door: { plugin: "Old Town.esp", localId: 0xd01 },
          at: [0, 0, 0] as [number, number, number],
          cell: "OldTownHouse",
          plugin: "Old Town.esp",
          from: hide,
          to: keep,
        },
      ],
      lost: [],
    });
    return later({
      spot: {
        finding: "",
        kind: "door" as const,
        location: { type: "exterior" as const, world: "Tamriel", x: 4, y: 2 },
        objects: "HouseDoor01 / HouseDoorNew",
        console: "cow Tamriel 4 2",
        parts: [],
        doors: {
          doors: [door(a, 0), door(b, 1)],
          plans: [plan(a, b), plan(b, a)],
          flicker: false,
          byHand: true,
        },
      },
    });
  },
  doorMerges: () => Promise.resolve(doorPairs),
  setDoorMerge: (a, b, merged) => {
    const same = (x: ObjectRef, y: ObjectRef) => x.plugin === y.plugin && x.localId === y.localId;
    doorPairs = doorPairs.filter(
      ([x, y]) => !((same(x, a) && same(y, b)) || (same(x, b) && same(y, a))),
    );
    if (merged) {
      doorPairs.push([a, b]);
    }
    return Promise.resolve(doorPairs);
  },
  // The kept door of a merge is reached and walked through (made up).
  doorReach: (worldOrCell, _x, _y, _hidden, keep, changes) => {
    const relinked = changes.filter((change) => change.type === "navmesh-door").length;
    return Promise.resolve({
      place: worldOrCell,
      door: keep,
      relinked,
      triangles: Math.max(relinked, 1),
      reached: true,
      through: true,
      known: true,
    });
  },
  // Paths built for things placed without paths (made up, ADR 0118): the
  // two squares the wall stands in taken out, four strips laid beside it.
  pathBuild: async (build) => {
    type Corner = [number, number, number];
    const strip = (x: number): [Corner, Corner, Corner][] => [
      [
        [x, 5_000, 0],
        [x + 120, 5_000, 0],
        [x + 120, 5_300, 0],
      ],
      [
        [x, 5_000, 0],
        [x + 120, 5_300, 0],
        [x, 5_300, 0],
      ],
    ];
    return {
      build,
      takenOut: 2,
      laid: 4,
      laidSquareMetres: 15,
      joined: 2,
      newMeshes: 1,
      quality: { tier: "good", coverage: 92, clearance: 94, of: 2, reached: 2, lost: 0 },
      navmeshes: ["skyrim.esm:000801"],
      reached: [],
      lost: [],
      removedTriangles: [
        [
          [27_400, 5_000, 0],
          [27_700, 5_000, 0],
          [27_700, 5_300, 0],
        ],
        [
          [27_400, 5_000, 0],
          [27_700, 5_300, 0],
          [27_400, 5_300, 0],
        ],
      ],
      addedTriangles: [...strip(27_400), ...strip(27_580)],
    };
  },
  // Paths between mods (made up, ADR 0093): the first taken back, the
  // second with its door re-attached, the third refused.
  pathFix: (navmesh, location) => {
    const [cx, cy] =
      location.type === "exterior"
        ? [(location.x + 0.5) * 4096, (location.y + 0.5) * 4096]
        : [0, 0];
    type Corner = [number, number, number];
    const square = (x: number, y: number, z: number): [Corner, Corner, Corner][] => [
      [
        [x - 150, y - 150, z],
        [x + 150, y - 150, z],
        [x + 150, y + 150, z],
      ],
      [
        [x - 150, y - 150, z],
        [x + 150, y + 150, z],
        [x - 150, y + 150, z],
      ],
    ];
    const door = { plugin: "Patch Hub.esp", localId: 0x812 };
    if (navmesh.endsWith("b3")) {
      return later({
        navmesh,
        winner: "Old Town.esp",
        fix: { type: "take-back" as const, loser: "Patch Hub.esp", doorsKeptOut: [] },
        removed: square(cx, cy, 0),
        added: [...square(cx + 300, cy, 0), ...square(cx + 300, cy + 300, 0)],
        doors: [{ door, name: "Patch Hub Smithy", through: true, swimming: false }],
        // A place reached only by swimming once the repair is made.
        reach: [
          {
            outcome: "cut-off" as const,
            swimming: true,
            destination: {
              kind: "furniture" as const,
              name: "Boat house bench",
              object: { plugin: "Patch Hub.esp", localId: 0x813 },
              position: [cx + 500, cy + 200, -40] as [number, number, number],
              cell: "Tamriel",
            },
          },
        ],
      });
    }
    // The inn's upper floor, grafted: the winner changed the ground
    // floor itself, so only what lies where it has no paths comes back.
    if (navmesh.endsWith("b4")) {
      return later({
        navmesh,
        winner: "Old Town.esp",
        fix: {
          type: "graft" as const,
          loser: "Patch Hub.esp",
          triangles: 6,
          doors: [],
          neighbours: 0,
          leftOut: 12,
          restored: 2,
        },
        removed: square(cx + 150, cy - 340, 0).slice(0, 1),
        added: [
          ...square(cx + 150, cy - 340, 0),
          ...square(cx + 150, cy - 340, 160),
          ...square(cx + 150, cy - 40, 160).slice(0, 1),
        ],
        doors: [],
        reach: [],
      });
    }
    return later({
      navmesh,
      winner: "Old Town.esp",
      fix: { type: "refused" as const, reason: { type: "winner-changed" as const } },
      removed: [],
      added: [],
      doors: [],
      reach: [],
    });
  },
  // Every broken place checked as `pathFix` checks one, and the safe
  // repairs among them (made up as `pathFix` is).
  safePathRepairs: async (conflicts) => {
    const checks: PathFixCheck[] = [];
    const offers: SafePathRepairs["offers"] = [];
    for (const conflict of conflicts) {
      const check = await sampleApi.pathFix(conflict.navmesh, conflict.location);
      if (check === null) {
        continue;
      }
      const lost = conflict.state?.type === "broken" ? conflict.state.lost : [];
      const fix = check.fix;
      const restores = fix.type === "refused" ? [] : lost.slice(0, Math.max(1, lost.length - 1));
      const full = { ...check, restores, stillLost: lost.slice(restores.length), writes: [] };
      checks.push(full);
      if (fix.type !== "refused") {
        offers.push({
          kind: fix.type,
          places: [
            { navmesh: conflict.navmesh, place: conflict.place, location: conflict.location },
          ],
          safety: { type: "safe" },
          restores,
          stillLost: full.stillLost,
          writes: [conflict.navmesh],
          decision: {
            key: `pathfix:${conflict.navmesh.toLowerCase()}`,
            value: JSON.stringify({
              navmesh: conflict.navmesh,
              location: conflict.location,
              loser: fix.loser,
            }),
          },
        });
      }
    }
    return later({ checks, offers });
  },
  // Edits of the paths by hand (made up, ADR 0098), on the paths last read.
  pathEdit: (edit) => later(sampleEdit(edit)),
  // Two doors near the paths last read (made up): one no path leads through.
  relayConflictPoints: async (location, conflicts, stacks, around) =>
    conflictPoints(location, conflicts, stacks, around),
  pathDoors: () => later(sampleDoors()),
  worldEstimate: (request) => later(sampleWorldEstimate(request)),
  worldStart: (request) => sampleWorldStart(request),
  worldPause: async () => sampleWorldPause(),
  worldResume: async () => sampleWorldResume(),
  worldCancel: async () => sampleWorldCancel(),
  worldResults: async () => sampleWorldResults(),
  onWorldProgress: onSampleWorldProgress,
  worldPlace: async (key) => {
    const found = sampleWorldResults().places.find((place) => place.key === key);
    return found === undefined ? null : sampleWorldCheck(found.location);
  },
  worldCheck: async (location) => sampleWorldCheck(location),
  worldBuriedAround: async (location) => sampleWorldAround(location),
  worldChanged: async () => 0,
  // The repair of the dock's paths (made up): two pieces on the planks
  // taken out, four laid on the bed of the water below.
  walkwayRepair: (worldOrCell, x, y, objects) => {
    const walked = objects.some((object) => object.plugin === "Water Mod.esp");
    const [cx, cy] = [x ?? 25_000, y ?? 5_200];
    const deck = -60;
    const bed = -220;
    return later({
      place: worldOrCell,
      navmeshes: walked
        ? [
            {
              navmesh: "skyrim.esm:00A1B2",
              plugin: "Skyrim.esm",
              cell: `${worldOrCell} 6,1`,
              removed: [
                [
                  [cx - 200, cy - 100, deck],
                  [cx + 200, cy - 100, deck],
                  [cx + 200, cy + 100, deck],
                ],
                [
                  [cx - 200, cy - 100, deck],
                  [cx + 200, cy + 100, deck],
                  [cx - 200, cy + 100, deck],
                ],
              ],
              added: [
                [
                  [cx - 260, cy - 160, bed],
                  [cx, cy - 160, bed],
                  [cx, cy, bed],
                ],
                [
                  [cx, cy - 160, bed],
                  [cx + 260, cy - 160, bed],
                  [cx, cy, bed],
                ],
                [
                  [cx - 260, cy - 160, bed],
                  [cx, cy, bed],
                  [cx - 260, cy + 160, bed],
                ],
                [
                  [cx + 260, cy - 160, bed],
                  [cx + 260, cy + 160, bed],
                  [cx, cy, bed],
                ],
              ],
              water: 4,
              writable: true,
            },
          ]
        : [],
      areasLaid: walked ? 1 : 0,
      bareObjects: 0,
      lostDoors: [],
    });
  },
  // A move (made up): the planks of the water mod carry two pieces of path
  // along; moved far, their edge to the bank stays open and the dock's
  // door is no longer reached.
  // A made-up answer: the second side goes a few metres east, or west, or
  // turned, whatever the objects are.
  separationProposals: (worldOrCell, _x, _y, sides) => {
    const [first = [], second = []] = sides;
    const moving = second.map((object) => ({
      object,
      from: [0, 0, 0] as [number, number, number],
      headingFrom: 0,
    }));
    const variant = (
      kind: "nearest" | "left" | "right" | "turned",
      offset: [number, number, number],
      turn: number,
      score: number,
    ) => ({
      kind,
      score,
      distance: Math.round(Math.hypot(offset[0], offset[1])),
      turn,
      notes: kind === "turned" ? (["uneven-ground"] as "uneven-ground"[]) : [],
      moves: moving.map(({ object, from, headingFrom }) => ({
        object,
        from,
        offset,
        turn,
        headingFrom,
        headingTo: (headingFrom + turn + 360) % 360,
      })),
      paths: null,
    });
    return later({
      place: worldOrCell,
      groups: [first, second].map((objects) => ({
        plugin: objects[0]?.plugin.toLowerCase() ?? "",
        objects,
        ground: "water" as const,
        touching: 1,
        anchored: 0,
        extent: 700,
      })),
      moving: 1,
      none: null,
      tried: { total: 1159, ground: 300, objects: 400, ways: 20 },
      variants: [
        variant("nearest", [420, 0, 0], 0, 92),
        variant("left", [0, 560, 0], 0, 81),
        variant("turned", [300, 300, 0], 45, 66),
      ],
    });
  },
  movedWalkways: (worldOrCell, _x, _y, moves) => {
    const planks = moves.filter((each) => each.object.plugin === "Water Mod.esp");
    const far = planks.some((each) => Math.hypot(each.offset[0], each.offset[1]) > 72);
    return later({
      place: worldOrCell,
      carrying: planks.length > 0 ? 1 : 0,
      carried: planks.length > 0 ? 2 : 0,
      joined: planks.length > 0 && !far ? 1 : 0,
      open: far ? 1 : 0,
      blocked: moves.length > 0 ? 1 : 0,
      laid: far ? 4 : 0,
      doorsFollowed: 0,
      doorsLeft: [],
      lostDoors: [],
      navmeshes: [],
      reach: {
        place: worldOrCell,
        after: "moved" as const,
        checked: moves.length > 0 ? 6 : 0,
        changes: far
          ? [
              {
                outcome: "cut-off" as const,
                destination: {
                  object: { plugin: "Water Mod.esp", localId: 0xa30 },
                  plugin: "Water Mod.esp",
                  kind: "door" as const,
                  name: "Boathouse door",
                  position: [25_050, 5_250, -60] as [number, number, number],
                  cell: `${worldOrCell} 6,1`,
                },
              },
            ]
          : [],
      },
    });
  },
  // After the repair (made up): the bench is reached again over the bed of
  // the water; the dock's door is lost with its planks.
  walkwayRepairReach: (worldOrCell, _x, _y, objects) => {
    const walked = objects.some((object) => object.plugin === "Water Mod.esp");
    return later({
      place: worldOrCell,
      after: "repaired" as const,
      checked: walked ? 6 : 0,
      changes: walked
        ? [
            {
              outcome: "gone" as const,
              destination: {
                object: { plugin: "Water Mod.esp", localId: 0xa30 },
                plugin: "Water Mod.esp",
                kind: "door" as const,
                name: "Boathouse door",
                position: [25_050, 5_250, -60] as [number, number, number],
                cell: `${worldOrCell} 6,1`,
              },
            },
          ]
        : [],
    });
  },
  // Places on the planks lose their ground once the planks are hidden; the
  // bank below is reached (made up).
  spotsReach: (worldOrCell, _x, _y, spots, hidden) =>
    later({
      place: worldOrCell,
      spots: spots.map(({ object, at }) => {
        const onPlanks = object.plugin === "Water Mod.esp" && hidden.length > 0;
        return {
          object,
          at,
          state: onPlanks ? ("off-paths" as const) : ("reached" as const),
          metresOff: onPlanks ? 4 : 0,
          ground: [at[0], at[1] - 180, at[2] - 60] as [number, number, number],
        };
      }),
    }),
  // A place a move takes along stands where the move puts it, and is reached
  // there once a region is laid anew around it (made up).
  spotsReachAfter: (worldOrCell, _x, _y, spots, _hidden, moves, builds) => {
    const all = [...moves, ...sampleCarriedMoves(moves)];
    return later({
      place: worldOrCell,
      spots: spots.map(({ object, at }) => {
        const move = all.find(
          (each) =>
            each.object.plugin.toLowerCase() === object.plugin.toLowerCase() &&
            each.object.localId === object.localId,
        );
        const now: [number, number, number] =
          move === undefined
            ? at
            : [at[0] + move.offset[0], at[1] + move.offset[1], at[2] + move.offset[2]];
        return {
          object,
          at: now,
          state:
            move !== undefined && builds.length > 0 ? ("reached" as const) : ("cut-off" as const),
          metresOff: 0,
          ground: null,
        };
      }),
    });
  },
  // On the paths laid anew every place is reached but those of the water mod
  // (made up).
  spotsReachRelaid: (world, _build, spots) =>
    later({
      place: world,
      spots: spots.map(({ object, at }) => {
        const out = object.plugin === "Water Mod.esp";
        return {
          object,
          at,
          state: out ? ("cut-off" as const) : ("reached" as const),
          metresOff: out ? 4 : 0,
          ground: [at[0], at[1] - 180, at[2] - 60] as [number, number, number],
        };
      }),
    }),
  // With `?lod` in the address, a made-up level of detail around the docks.
  lodTiles: (world) => later({ world, tiles: SAMPLE_LOD ? sampleLodTiles() : [] }),
  lodMesh: (_world, _level, x, y, objects) =>
    later(SAMPLE_LOD ? sampleLodMesh(sampleTerrain(), x, y, objects) : null),
  lodTexture: (_world, path) => later(SAMPLE_LOD ? sampleLodTexture(path) : null),
  ranking: () => later([...ranked]),
  setRanking: (next) => {
    ranked = [...next];
    return later([...ranked]);
  },
  patchChoices: () => later(chosen === null ? null : { ...chosen }),
  setPatchChoices: (choices) => {
    chosen = { ...choices };
    return later(undefined);
  },
  patchBook: () => later(book === null ? null : structuredClone(book)),
  setPatchBook: (next) => {
    book = structuredClone(next);
    return later(undefined);
  },
  preferences: () => later(preferences === null ? null : structuredClone(preferences)),
  setPreferences: (next) => {
    preferences = structuredClone(next);
    return later(undefined);
  },
  // The sample reads every archive as a small patch by someone else.
  loadPatchArchive: (name) =>
    later({
      archive: name,
      manifest: {
        format: 1,
        name: name.replace(/\.[^.]+$/, ""),
        author: "A modder",
        version: "1.0",
        decisions: { "object:Lux Via.esp|4660": "Lux Via.esp" },
        plugins: ["Lux Via.esp"],
        mods: ["Lux Via"],
      },
      patch: { name: name.replace(/\.[^.]+$/, ""), parts: [] },
    }),
  decisions: () => later({ ...decided }),
  setDecision: (id, side) => {
    const next = { ...decided };
    if (side === null) {
      delete next[id];
    } else {
      next[id] = side;
    }
    decided = next;
    return later({ ...decided });
  },
  games: () => later(sampleGames()),
  selectGame: (game) => {
    activeGame = game;
    return later(sampleGames());
  },
  setLastHealth: (health) => {
    lastHealth[activeGame] = health;
    return later(undefined);
  },
  // The sample has no terrain textures; the map draws its height relief.
  mapImage: () => later(null),
  // Two versions of every file: the game's, and a mod's that wins.
  filePreview: (path) =>
    later({
      path,
      versions: [
        {
          archive: "Skyrim - Textures1.bsa",
          provider: null,
          original: true,
          image: samplePicture("#8a6f5a"),
        },
        {
          archive: null,
          provider: {
            source: "vortex",
            id: path.includes("whiterun") ? "Texture Pack" : "Face Overhaul",
            name: path.includes("whiterun") ? "Texture Pack" : "Face Overhaul",
          },
          image: samplePicture("#c9a48c"),
        },
      ],
    }),
  // Every other file in the game's archive and in both mods' archives: the
  // two mods' copies the same for files named `shared`, different else.
  compareFiles: (paths, mods) =>
    later(
      paths.map((path) => {
        const [first = "First Mod", second = "Second Mod"] = mods;
        const shared = path.includes("shared");
        const text = (who: string) =>
          path.endsWith(".json")
            ? `{\n  "enabled": true,\n  "radius": ${who === first ? 4096 : 8192},\n  "fadeIn": 1.5\n}\n`
            : null;
        const script = (who: string) =>
          path.endsWith(".pex")
            ? {
                name: "SampleScript",
                hasDebugInfo: true,
                functions: [
                  { state: "", name: "OnInit", kind: "plain" as const, fingerprint: "3:a" },
                  {
                    state: "",
                    name: "OnActivate",
                    kind: "plain" as const,
                    fingerprint: who === first || shared ? "5:b" : "7:c",
                  },
                  ...(who === second && !shared
                    ? [
                        {
                          state: "Busy",
                          name: "OnUpdate",
                          kind: "plain" as const,
                          fingerprint: "2:d",
                        },
                      ]
                    : []),
                ],
              }
            : null;
        const version = (who: string, archive: string, sameAs: number | null) => ({
          archive,
          staged: false,
          provider: { source: "vortex", id: who, name: who },
          size: who === first || shared ? 1246 : 1530,
          modified: 1_700_000_000,
          sameAs,
          text: text(shared ? first : who),
          image: null,
          script: script(who),
        });
        return {
          path,
          versions: [
            {
              archive: "Skyrim - Misc.bsa",
              staged: false,
              provider: null,
              original: true,
              size: 1100,
              modified: 1_225_494_000,
              sameAs: null,
              text: null,
              image: null,
              script: null,
            },
            version(first, `${first}.bsa`, null),
            version(second, `${second}.bsa`, shared ? 1 : null),
          ],
        };
      }),
    ),
  steamAchievements: () =>
    later({
      status: "read",
      total: 75,
      earned: 74,
      missing: ["Dragonslayer"],
    }),
  diagnostics: () =>
    later({
      appVersion: "0.8.1",
      os: "windows x86_64",
      appLog: Array.from(
        { length: 80 },
        (_, n) =>
          `2026-12-17T10:${String(n % 60).padStart(2, "0")}:00.000Z  INFO re-checked the setup findings=${n}`,
      ).concat([
        "2026-12-17T10:59:30.000Z  WARN the catalogue could not be kept in the cache",
        "2026-12-17T10:59:40.000Z ERROR Vortex answered code=not-allowed detail=missing: C:\\Users\\you\\AppData\\x\\Some Mod.zip",
      ]),
      extensionLog: ['2026-12-17T10:59:31.456Z info request {"id":"1a1e","action":"deploy"}'],
      problems: [
        {
          source: "app",
          level: "warn",
          time: "2026-12-17T10:59:30.000Z",
          text: "the catalogue could not be kept in the cache",
        },
        {
          source: "app",
          level: "error",
          time: "2026-12-17T10:59:40.000Z",
          text: "Vortex answered code=not-allowed detail=missing: C:\\Users\\you\\AppData\\x\\Some Mod.zip",
        },
      ],
      extensionInstalled: "0.13.1",
      extensionRunning: "0.13.1",
      cacheBytes: 3_500_000,
      cacheAgeSecs: 7200,
    }),
  clearCache: () => later(3_500_000),
  rereadCatalogue: () => later(1234),
  testLink: () => later({ installed: true, running: true, restartNeeded: false }),
  openLinkFolder: async () => {},
  logFile: () => later("C:\\Users\\you\\AppData\\Local\\mod-mallet\\logs\\mod-mallet.log"),
  sharedReport: (lang) =>
    later({
      text:
        lang === "de"
          ? "# Mod-Mallet-Bericht\n\nSkyrim Special Edition 1.6.1170\n\n## Gelesene Orte\n\n- Spielordner: `<game>`\n- Liste der aktiven Plugins: `%LOCALAPPDATA%\\Skyrim Special Edition\\plugins.txt`\n"
          : "# Mod Mallet report\n\nSkyrim Special Edition 1.6.1170\n\n## Places read\n\n- Game directory: `<game>`\n- List of active plugins: `%LOCALAPPDATA%\\Skyrim Special Edition\\plugins.txt`\n",
      removed:
        lang === "de"
          ? "Dein Benutzername, der Name deines Computers und die Ordner deines Benutzerkontos und deines Setups sind durch Platzhalter wie %USERPROFILE% und <game> ersetzt; Mods, Plugins und Befunde sind unverändert."
          : "Your user name, your computer's name and the folders of your user account and your setup are replaced by placeholders such as %USERPROFILE% and <game>; mods, plugins and findings are unchanged.",
    }),
  saveSharedReport: (_lang, format) =>
    later(
      `C:\\Users\\you\\AppData\\Local\\mod-mallet\\shared\\mod-mallet-report-skyrimse.${format}`,
    ),
};

// ---- objects up close ------------------------------------------------------------

/** The half sizes of the made-up models up close, in game units. */
const SAMPLE_MODELS: Record<string, [number, number, number]> = {
  "sample\\plank.nif": [40, 14, 4],
  "sample\\pillar.nif": [6, 6, 30],
  "sample\\barrel.nif": [16, 16, 22],
  "sample\\rock.nif": [45, 35, 25],
  "landscape\\trees\\sampletree.nif": [20, 20, 120],
  "sample\\cup.nif": [5, 5, 6],
  "sample\\shelf.nif": [40, 12, 30],
  "sample\\book.nif": [4, 6, 8],
  "sample\\post.nif": [5, 5, 85],
  "sample\\roof.nif": [115, 115, 8],
  "sample\\bench.nif": [40, 12, 12],
  "sample\\signpost.nif": [4, 4, 50],
  "sample\\pole.nif": [3, 3, 110],
  "sample\\woodbridge01.nif": [90, 20, 5],
  "sample\\bridge01.nif": [90, 20, 8],
};

/**
 * What stands around a point up close: at every collision spot of the
 * sample, two bridges of planks on pillars, one of Old Town and one of
 * Texture Pack, built into each other; a barrel of Old Town a little
 * away that belongs to neither bridge; and rocks of the game.
 */
function sampleArea(world: string, cx: number, cy: number, radius: number): AreaObjects {
  const cellX = Math.floor(cx / 4096);
  const cellY = Math.floor(cy / 4096);
  const ground = sampleHeight(sampleTerrain(), cx / 4096, cy / 4096);
  const objects: AreaObject[] = [];
  const place = (
    plugin: string,
    localId: number,
    model: string,
    position: [number, number, number],
    turn: number,
    name: string,
  ) =>
    objects.push({
      id: { plugin, localId },
      plugin,
      model,
      name,
      position,
      rotation: [0, 0, turn],
      scale: 1,
    });
  const bridge = (
    plugin: string,
    seed: number,
    first: number,
    turn: number,
    lift: number,
    also: number | null = null,
  ) => {
    const along: [number, number] = [Math.cos(turn), -Math.sin(turn)];
    for (let index = -4; index <= 4; index++) {
      const at: [number, number, number] = [
        cx + along[0] * index * 76,
        cy + along[1] * index * 76,
        ground + 60 + lift,
      ];
      const id = index === 0 ? seed : index === 2 && also !== null ? also : first + index + 4;
      place(plugin, id, "sample\\plank.nif", at, turn, "Plank");
      if (index % 2 === 0) {
        place(
          plugin,
          first + 20 + index + 4,
          "sample\\pillar.nif",
          [at[0], at[1], ground + 26 + lift],
          0,
          "Pillar",
        );
      }
    }
  };
  // A shelf of Old Town against a divider of Water Mod, with three books on
  // the shelf's top: one Old Town placed, one of the game that Old Town
  // moved there (its version wins), and one of Patch Hub. Hiding the shelf
  // takes the first two along; the third is another mod's.
  if (cellX === 8 && cellY === 2) {
    place("Old Town.esp", 0xb20, "sample\\shelf.nif", [cx, cy, ground + 30], 0, "UpperShelf02");
    place("Water Mod.esp", 0xb21, "sample\\pillar.nif", [cx + 46, cy, ground + 30], 0, "Divider");
    place("Old Town.esp", 0xb22, "sample\\book.nif", [cx - 20, cy, ground + 68], 0, "Book");
    objects.push({
      id: { plugin: "Skyrim.esm", localId: 0xb23 },
      plugin: "Old Town.esp",
      model: "sample\\book.nif",
      name: "Iron",
      position: [cx, cy, ground + 68],
      rotation: [0, 0, 0],
      scale: 1,
      // The game had it on the floor beside the shelf (ADR 0117).
      game: {
        plugin: "Skyrim.esm",
        swapped: false,
        moved: true,
        position: [cx - 160, cy, ground],
        rotation: [0, 0, 0],
        scale: 1,
      },
    });
    place("Patch Hub.esp", 0xb24, "sample\\book.nif", [cx + 20, cy, ground + 68], 0, "Book");
    // A bridge of the game that a mod swapped for a wooden one, with two
    // pillars of Old Town standing on it (E2: the card of a swapped object).
    objects.push({
      id: { plugin: "Skyrim.esm", localId: 0x3afae },
      plugin: "Old Town.esp",
      model: "sample\\woodbridge01.nif",
      name: "OldTownWoodBridge01",
      position: [cx, cy + 260, ground + 8],
      rotation: [0, 0, 0],
      scale: 1,
      game: {
        plugin: "Skyrim.esm",
        swapped: true,
        moved: false,
        model: "sample\\bridge01.nif",
        position: [cx, cy + 260, ground + 8],
        rotation: [0, 0, 0],
        scale: 1,
      },
    });
    place(
      "Old Town.esp",
      0xb25,
      "sample\\pillar.nif",
      [cx - 50, cy + 260, ground + 44],
      0,
      "Pillar",
    );
    place(
      "Old Town.esp",
      0xb26,
      "sample\\pillar.nif",
      [cx + 50, cy + 260, ground + 44],
      0,
      "Pillar",
    );
    return { world, centre: [cx, cy], radius, objects };
  }
  // The docks of the sample's duplicates: Old Town and Water Mod place the same.
  const docks = cellX === 6 && cellY === 1;
  const lantern = cellX === 7 && cellY === 2;
  bridge(
    "Old Town.esp",
    docks ? 0xa10 : lantern ? 0xb12 : 0x800 + cellX * 16 + cellY,
    0x5000,
    0,
    0,
    docks ? 0xa20 : null,
  );
  if (docks) {
    bridge("Water Mod.esp", 0xa11, 0x6000, 0.08, 1, 0xa21);
    // The water mod's pier, which the game ties in (the passage keeps it standing).
    place(
      "Water Mod.esp",
      0x6103,
      "sample\\pillar.nif",
      [cx + 200, cy + 90, ground + 40],
      0,
      "Pier",
    );
    // A third mod built on the docks too: two crates and a pillar of Patch Hub.
    place(
      "Patch Hub.esp",
      0x8001,
      "sample\\barrel.nif",
      [cx + 40, cy + 60, ground + 86],
      0,
      "Crate",
    );
    place(
      "Patch Hub.esp",
      0x8002,
      "sample\\barrel.nif",
      [cx - 90, cy + 70, ground + 86],
      0,
      "Crate",
    );
    place(
      "Patch Hub.esp",
      0x8003,
      "sample\\pillar.nif",
      [cx + 152, cy - 40, ground + 26],
      0,
      "Post",
    );
    // A long pier of Water Mod that touches its dock and runs on far beyond
    // the spot, as a town's walls run on from its gate.
    for (let index = 1; index <= 40; index++) {
      place(
        "Water Mod.esp",
        0x6100 + index,
        "sample\\plank.nif",
        [
          cx + (4 + index) * 76 * Math.cos(0.08),
          cy - (4 + index) * 76 * Math.sin(0.08),
          ground + 61,
        ],
        0.08,
        "Pier",
      );
    }
  } else if (lantern) {
    // A whole bridge of Old Town against a single lantern post of Water
    // Mod: a clear case for the suggestion by size.
    place(
      "Water Mod.esp",
      0xb13,
      "sample\\pillar.nif",
      [cx + 30, cy + 10, ground + 40],
      0,
      "Lantern post",
    );
    // A pavilion of Old Town nearby: a roof on four posts, a bench with a cup
    // on it a step away, around a signpost of the game, and a banner pole of
    // Water Mod through its roof. The magic wand at "this structure"
    // takes a post's roof and the other posts along, not the pole; at level
    // 1 the bench takes its cup (ADR 0055).
    const [px, py] = [cx, cy + 340];
    const corners: [number, number][] = [
      [-90, -90],
      [90, -90],
      [90, 90],
      [-90, 90],
    ];
    corners.forEach(([dx, dy], index) => {
      place(
        "Old Town.esp",
        0xb30 + index,
        "sample\\post.nif",
        [px + dx, py + dy, ground + 85],
        0,
        "Pavilion post",
      );
    });
    place("Old Town.esp", 0xb34, "sample\\roof.nif", [px, py, ground + 178], 0, "Pavilion roof");
    place("Old Town.esp", 0xb35, "sample\\bench.nif", [px + 200, py, ground + 12], 0, "Bench");
    place("Old Town.esp", 0xb38, "sample\\cup.nif", [px + 210, py, ground + 30], 0, "Cup");
    place("Skyrim.esm", 0xb36, "sample\\signpost.nif", [px, py, ground + 50], 0, "Signpost");
    place(
      "Water Mod.esp",
      0xb37,
      "sample\\pole.nif",
      [px + 60, py + 40, ground + 110],
      0,
      "Banner pole",
    );
  } else {
    bridge("Texture Pack.esp", 0x900 + cellX * 16 + cellY, 0x6000, 0.55, 3);
  }
  place(
    "Old Town.esp",
    0x5100,
    "sample\\barrel.nif",
    [cx - 260, cy + 240, ground + 22],
    0,
    "Barrel",
  );
  // A tree of Old Town whose crown touches its bridge, and a cup on a
  // plank: they touch the bridge but are no part of it.
  place(
    "Old Town.esp",
    0x5101,
    "landscape\\trees\\sampletree.nif",
    [cx - 152, cy + 30, ground + 100],
    0,
    "Tree",
  );
  place("Old Town.esp", 0x5102, "sample\\cup.nif", [cx + 76, cy, ground + 70], 0, "Cup");
  for (let index = 0; index < 6; index++) {
    const angle = (index / 6) * Math.PI * 2;
    place(
      "Skyrim.esm",
      0x7000 + index,
      "sample\\rock.nif",
      [cx + Math.cos(angle) * 520, cy + Math.sin(angle) * 520, ground + 20],
      angle,
      "Rock",
    );
  }
  // On the docks, two places to lean on Water Mod's planks, and a bench of
  // the game on the bank (ADR 0069).
  const action = (
    plugin: string,
    localId: number,
    kind: ActionPlace["kind"],
    base: string,
    position: [number, number, number],
    drawn: boolean,
  ): ActionPlace => ({
    object: { plugin, localId },
    plugin,
    kind,
    idleMarker: false,
    drawn,
    base,
    position,
    rotation: [0, 0, 1.6],
  });
  const actions: ActionPlace[] = docks
    ? [
        action(
          "Water Mod.esp",
          0x6201,
          "lean",
          "RailLeanMarker",
          [cx + 2 * 76, cy - 12, ground + 61],
          false,
        ),
        action(
          "Water Mod.esp",
          0x6202,
          "lean",
          "WallLeanMarker",
          [cx - 2 * 76, cy + 12, ground + 61],
          false,
        ),
        action("Skyrim.esm", 0xb01, "sit", "BenchMarker", [cx - 300, cy - 200, ground], false),
      ]
    : [];
  if (SAMPLE_LOD) {
    objects.push(...sampleHouses(sampleTerrain(), cx, cy, radius));
  }
  if (SAMPLE_HEAVY) {
    objects.push(...heavyObjects(cx, cy, ground));
  }
  return { world, centre: [cx, cy], radius, objects, actions };
}

/**
 * What stands on moved objects in the sample: the two places to lean on
 * Water Mod's planks go with a plank that is moved, by its move, unless
 * they have a move of their own.
 */
function sampleCarriedMoves(moves: ObjectMove[]): ObjectMove[] {
  const key = (object: ObjectRef) => `${object.plugin.toLowerCase()}|${object.localId}`;
  const own = new Set(moves.map((move) => key(move.object)));
  const plank = moves.find(
    (move) => move.object.plugin.toLowerCase() === "water mod.esp" && move.object.localId < 0x6200,
  );
  if (plank === undefined) {
    return [];
  }
  return [0x6201, 0x6202]
    .map((localId) => ({ plugin: "Water Mod.esp", localId }))
    .filter((object) => !own.has(key(object)))
    .map((object) => ({
      object,
      cell: null,
      from: plank.from,
      offset: plank.offset,
      turn: plank.turn,
    }));
}

/** The sample's ways with the stops that were moved standing where their move puts them. */
function sampleRoutesMoved(routes: AreaRoutes | null, moves: ObjectMove[]): AreaRoutes | null {
  if (routes === null || moves.length === 0) {
    return routes;
  }
  const key = (object: ObjectRef) => `${object.plugin.toLowerCase()}|${object.localId}`;
  const by = new Map(moves.map((move) => [key(move.object), move.offset]));
  const moved = (index: number) =>
    by.get(key(routes.stops[index]?.object ?? { plugin: "", localId: -1 }));
  return {
    ...routes,
    changed: true,
    stops: routes.stops.map((stop, index) => {
      const offset = moved(index);
      return offset === undefined
        ? stop
        : {
            ...stop,
            position: [
              stop.position[0] + (offset[0] ?? 0),
              stop.position[1] + (offset[1] ?? 0),
              stop.position[2] + (offset[2] ?? 0),
            ] as [number, number, number],
          };
    }),
    routes: routes.routes.map((route) => {
      const offset = moved(route.to);
      if (offset === undefined) {
        return route;
      }
      // The last point of the way goes with the place it leads to.
      const lines = route.lines.map((line, at) =>
        at === route.lines.length - 1
          ? line.map((point, index) =>
              index === line.length - 1
                ? ([
                    point[0] + (offset[0] ?? 0),
                    point[1] + (offset[1] ?? 0),
                    point[2] + (offset[2] ?? 0),
                  ] as [number, number, number])
                : point,
            )
          : line,
      );
      return { ...route, lines };
    }),
  };
}

/** A box of the made-up models, as the backend sends a model up close. */
function sampleBox(name: string): LodMesh | null {
  const half = SAMPLE_MODELS[name] ?? houseBox(name);
  if (half === undefined) {
    return null;
  }
  const positions: number[] = [];
  const indices: number[] = [];
  const corners = (face: number[][]) => {
    const start = positions.length / 3;
    for (const corner of face) {
      positions.push(...corner.map((value, axis) => value * (half[axis] ?? 1)));
    }
    indices.push(start, start + 1, start + 2, start, start + 2, start + 3);
  };
  corners([
    [-1, -1, -1],
    [-1, 1, -1],
    [1, 1, -1],
    [1, -1, -1],
  ]);
  corners([
    [-1, -1, 1],
    [1, -1, 1],
    [1, 1, 1],
    [-1, 1, 1],
  ]);
  corners([
    [-1, -1, -1],
    [1, -1, -1],
    [1, -1, 1],
    [-1, -1, 1],
  ]);
  corners([
    [1, -1, -1],
    [1, 1, -1],
    [1, 1, 1],
    [1, -1, 1],
  ]);
  corners([
    [1, 1, -1],
    [-1, 1, -1],
    [-1, 1, 1],
    [1, 1, 1],
  ]);
  corners([
    [-1, 1, -1],
    [-1, -1, -1],
    [-1, -1, 1],
    [-1, 1, 1],
  ]);
  return {
    shapes: [
      {
        positions: base64Of(new Float32Array(positions)),
        indices: base64Of(new Uint32Array(indices)),
        uvs: "",
        texture: null,
        alphaTest: false,
      },
    ],
  };
}

/** A made-up catalogue: some things of the game, of the Creation Club and of mods. */
function sampleCatalogue(): Catalogue {
  const item = (
    id: string,
    category: CatalogueItem["category"],
    name: string,
    model: string,
    extra: Partial<CatalogueItem> = {},
  ): CatalogueItem => ({
    id,
    category,
    name,
    editorId: name.replace(/[^A-Za-z]/g, ""),
    plugin: id.split("/")[0] ?? "skyrim.esm",
    models: [`meshes/${model}.nif`],
    ...extra,
  });
  const items: CatalogueItem[] = [
    item("skyrim.esm/00013989", "sword", "Steel Sword", "weapons/steel/steelsword", {
      material: "Steel",
      changedBy: ["better blades.esp"],
      variants: 24,
    }),
    item("skyrim.esm/00013983", "greatsword", "Steel Greatsword", "weapons/steel/steelgreatsword", {
      material: "Steel",
    }),
    item("skyrim.esm/0001397e", "dagger", "Iron Dagger", "weapons/iron/irondagger", {
      material: "Iron",
    }),
    item("skyrim.esm/0001359d", "bow", "Hunting Bow", "weapons/longbow/longbow", {
      material: "Wood",
    }),
    item("skyrim.esm/00013952", "body", "Steel Armor", "armor/steel/cuirass_go", {
      material: "Steel",
      models: ["meshes/armor/steel/cuirass_go.nif", "meshes/armor/steel/m/cuirass_1.nif"],
      variants: 12,
    }),
    item("skyrim.esm/00013954", "head", "Steel Helmet", "armor/steel/helmet_go", {
      material: "Steel",
    }),
    item("skyrim.esm/00013951", "feet", "Steel Boots", "armor/steel/boots_go", {
      material: "Steel",
    }),
    item("skyrim.esm/00013953", "hands", "Steel Gauntlets", "armor/steel/gauntlets_go", {
      material: "Steel",
    }),
    item("skyrim.esm/00013955", "shield", "Steel Shield", "armor/steel/shield", {
      material: "Steel",
    }),
    item(
      "skyrim.esm/0001b3a1",
      "body",
      "Whiterun Guard's Armor",
      "armor/whiterunguard/cuirass_go",
      {
        material: "Imperial",
      },
    ),
    item("skyrim.esm/0001b3a3", "head", "Guard's Helmet", "armor/guard/helmet_go", {
      material: "Iron",
      changedBy: ["better blades.esp", "guard variety.esp"],
    }),
    item("skyrim.esm/0001b3a4", "feet", "Guard's Boots", "armor/guard/boots_go"),
    item("skyrim.esm/0001b3a5", "hands", "Guard's Gauntlets", "armor/guard/gauntlets_go"),
    item("skyrim.esm/0001b3a2", "shield", "Whiterun Guard's Shield", "armor/whiterunguard/shield", {
      material: "Iron",
    }),
    item("skyrim.esm/0001b3a6", "jewellery", "Gold Ring", "clothes/ring/goldring"),
    item("skyrim.esm/0002c3a1", "potion", "Potion of Healing", "clutter/potions/healthpotion"),
    item("skyrim.esm/0002c3a2", "book", "The Lusty Argonian Maid", "clutter/books/book01"),
    item("skyrim.esm/0002c3a3", "misc", "Tankard", "clutter/tankard01"),
    item("skyrim.esm/0002c3a4", "container", "Chest", "clutter/containers/chest01"),
    item("skyrim.esm/0002c3a5", "furniture", "Chair", "furniture/chair01"),
    item(
      "skyrim.esm/000a2c94",
      "character",
      "Lydia",
      "actors/character/facegendata/facegeom/skyrim.esm/000a2c94",
      {
        race: "Nord",
        outfit: "skyrim.esm/0001b3b0",
      },
    ),
    item(
      "skyrim.esm/0001414d",
      "character",
      "Ulfric Stormcloak",
      "actors/character/facegendata/facegeom/skyrim.esm/0001414d",
      {
        race: "Nord",
        changedBy: ["face overhaul.esp"],
      },
    ),
    item("ccbgssse001-fish.esm/00000d70", "misc", "Fishing Rod", "clutter/fishing/rod", {
      plugin: "ccbgssse001-fish.esm",
    }),
    item("laser blades.esp/00000801", "sword", "Laser Blade", "laserblades/blade", {
      material: "Plasma",
    }),
    item("laser blades.esp/00000802", "greatsword", "Laser Greatblade", "laserblades/greatblade", {
      material: "Plasma",
    }),
    item("guard variety.esp/00000901", "head", "Whiterun Guard's Hood", "guardvariety/hood", {
      material: "Leather",
    }),
  ];
  return {
    items: items.sort((a, b) => (a.name ?? "").localeCompare(b.name ?? "")),
    outfits: [
      {
        id: "skyrim.esm/0001b3b0",
        editorId: "GuardWhiterunOutfit",
        plugin: "skyrim.esm",
        worn: [
          "skyrim.esm/0001b3a1",
          "skyrim.esm/0001b3a3",
          "guard variety.esp/00000901",
          "skyrim.esm/0001b3a4",
          "skyrim.esm/0001b3a5",
          "skyrim.esm/0001b3a2",
        ],
        weapons: ["skyrim.esm/00013989", "skyrim.esm/0001359d"],
        characters: 48,
      },
      {
        id: "skyrim.esm/0001b3b1",
        editorId: "ArmorSteelOutfit",
        plugin: "skyrim.esm",
        worn: [
          "skyrim.esm/00013952",
          "skyrim.esm/00013954",
          "skyrim.esm/00013951",
          "skyrim.esm/00013953",
        ],
        weapons: ["skyrim.esm/00013983"],
        characters: 7,
      },
    ],
    sources: [
      { plugin: "skyrim.esm", origin: "game" },
      { plugin: "ccbgssse001-fish.esm", origin: "creationClub" },
      { plugin: "better blades.esp", origin: "mod", mod: sampleModRef("Better Blades") },
      { plugin: "guard variety.esp", origin: "mod", mod: sampleModRef("Guard Variety") },
      { plugin: "face overhaul.esp", origin: "mod", mod: sampleModRef("Face Overhaul") },
      { plugin: "laser blades.esp", origin: "mod", mod: sampleModRef("Laser Blades") },
    ],
  };
}

/** A mod of the sample, as the mod manager names it. */
function sampleModRef(name: string) {
  return { source: "vortex", id: `${name}-1234-1-0`, name };
}

/** The colour each version of the sample paints its cube in. */
const SAMPLE_COLOURS: Record<string, string> = {
  game: "#9a9a9a",
  "mod:Better Blades-1234-1-0": "#c9a227",
  "mod:Guard Variety-1234-1-0": "#5b8bd6",
  "mod:Face Overhaul-1234-1-0": "#d27c5a",
  "mod:Sharp Steel-1234-1-0": "#5ac08a",
  "mod:Rusty Steel-1234-1-0": "#a0522d",
  "mod:Shiny Steel-1234-1-0": "#e0e0ff",
  "mod:Blood Stains-1234-1-0": "#8b1a1a",
  "archive:ccbgssse001-fish.bsa": "#3fa7a7",
};

/** The versions of things put into the game in the sample, by thing. */
const assetChoices: Record<string, string> = {};
const assetChoiceFiles: Record<string, string[]> = {};

/** What the made-up Vortex answers to an action. */
function sampleOutcome(action: Action, lang: Lang): RenderedOutcome {
  if (action.type === "reinstall-mod" && (action.untick ?? []).length > 0 && !linkLoaded) {
    return {
      outcome: { status: "unsupported", detail: "0.9.0" },
      message:
        lang === "de"
          ? "Die Erweiterung, die in Vortex läuft, ist für diese Anfrage zu alt, deshalb ist nichts geschehen. Aktualisiere die Erweiterung und starte Vortex neu, dann versuche es noch einmal."
          : "The extension Vortex is running is too old for this request, so nothing was done. Update the extension and restart Vortex, then try again.",
    };
  }
  if (linkInstalled && action.type === "deploy") {
    return {
      outcome: { status: "deploying" },
      message:
        lang === "de"
          ? "Vortex stellt bereit. Mod Mallet prüft erneut, sobald sich der Ordner des Spiels geändert hat."
          : "Vortex is deploying. Mod Mallet scans again once the game's folder has changed.",
    };
  }
  return linkInstalled && action.type === "file-overrides"
    ? {
        outcome: { status: "applied" as const },
        message:
          lang === "de"
            ? "Vortex hat die Dateien umgestellt und stellt neu bereit."
            : "Vortex has switched the files and is deploying.",
      }
    : linkInstalled
      ? {
          outcome: { status: "started" as const },
          message:
            lang === "de"
              ? "Vortex hat den Installer geöffnet. Mach dort weiter und scanne danach erneut."
              : "Vortex has opened the installer. Continue there, and scan again when you are done.",
        }
      : {
          outcome: { status: "link-missing" as const },
          message:
            lang === "de"
              ? "Dafür braucht es eine kleine Erweiterung in Vortex, die noch nicht installiert ist."
              : "This needs a small extension in Vortex, which is not installed yet.",
        };
}

/** The versions with what would put each into the game, and the way back. */
function withChoices(versions: AssetVersions): AssetVersions {
  const loose = versions.versions.flatMap((version) =>
    version.source.type === "mod" ? [version.source.mod] : [],
  );
  return {
    ...versions,
    reset:
      loose.length === 0 ? null : { type: "file-overrides", files: versions.files, provide: loose },
    versions: versions.versions.map((version) => ({
      ...version,
      choice:
        version.shown.length === version.files.length
          ? null
          : {
              type: "file-overrides",
              files: version.files,
              leaveOut: loose.filter(
                (mod) => version.source.type !== "mod" || mod.id !== version.source.mod.id,
              ),
              provide: version.source.type === "mod" ? [version.source.mod] : [],
            },
    })),
  };
}

/** Made-up versions of a thing: the steel sword has many, others one or two. */
function sampleVersions(models: string[]): AssetVersions {
  const model = models[0] ?? "meshes/unknown.nif";
  const texture = model.replace(/^meshes\//, "textures/").replace(/\.nif$/, ".dds");
  const files = [...models, texture];
  const mod = (name: string, own: string[], shown: string[] = []): AssetVersion => ({
    id: `mod:${name}-1234-1-0`,
    source: { type: "mod", mod: sampleModRef(name) },
    files: own,
    shown,
  });
  const game = (shown: string[]): AssetVersion => ({
    id: "game",
    source: { type: "game" },
    files,
    shown,
  });
  if (model.includes("steelsword")) {
    return {
      files,
      versions: [
        mod("Better Blades", [texture], [texture]),
        game(models),
        mod("Sharp Steel", files),
        mod("Rusty Steel", [texture]),
        mod("Shiny Steel", [texture]),
        mod("Blood Stains", [texture]),
      ],
    };
  }
  if (model.includes("guard") || model.includes("facegeom")) {
    return {
      files,
      versions: [
        mod(model.includes("guard") ? "Guard Variety" : "Face Overhaul", files, files),
        game([]),
      ],
    };
  }
  if (model.includes("fishing")) {
    return {
      files,
      versions: [
        {
          id: "archive:ccbgssse001-fish.bsa",
          source: { type: "archive", name: "ccbgssse001-fish.bsa" },
          files,
          shown: files,
        },
      ],
    };
  }
  return { files, versions: [game(files)] };
}

/** A made-up load order: the game, its Creation Club content, then mods and their patches. */
function sampleLoadOrder(): LoadedPlugin[] {
  const game = ["Skyrim.esm", "Update.esm", "Dawnguard.esm", "HearthFires.esm", "Dragonborn.esm"];
  const order: LoadedPlugin[] = game.map((name, index) => ({
    name,
    origin: "game",
    masters: index === 0 ? [] : ["Skyrim.esm"],
  }));
  for (const name of [
    "ccBGSSSE001-Fish.esm",
    "ccQDRSSE001-SurvivalMode.esl",
    "ccBGSSSE037-Curios.esl",
    "ccBGSSSE025-AdvDSGS.esm",
    "_ResourcePack.esl",
  ]) {
    order.push({
      name,
      origin: "creationClub",
      masters: name.startsWith("_") ? [] : ["Skyrim.esm", "Update.esm"],
    });
  }
  const vanilla = [
    "Skyrim.esm",
    "Update.esm",
    "Dawnguard.esm",
    "HearthFires.esm",
    "Dragonborn.esm",
  ];
  const add = (name: string, mod: string, masters: string[]) =>
    order.push({
      name,
      origin: "mod",
      masters,
      provider: { source: "vortex", id: mod, name: mod },
    });
  add("Unofficial Patch.esp", "Unofficial Patch", [...vanilla, "ccBGSSSE001-Fish.esm"]);
  add("Lighting Base.esm", "Lighting", ["Skyrim.esm", "Update.esm"]);
  add("Lighting - Resources.esm", "Lighting Resources", ["Skyrim.esm", "Lighting Base.esm"]);
  add("Old Mod.esp", "Old Mod", ["Skyrim.esm", "Update.esm"]);
  add("Old Town.esp", "Old Town", ["Skyrim.esm", "Update.esm", "Dawnguard.esm"]);
  add("Water Mod.esp", "Water Mod", [
    "Skyrim.esm",
    "Update.esm",
    "Dawnguard.esm",
    "Dragonborn.esm",
  ]);
  add("Water Mod - Rivers.esp", "Water Mod", ["Skyrim.esm", "Water Mod.esp"]);
  add("Cut Content.esp", "Cut Content", ["Skyrim.esm", "Update.esm", "Unofficial Patch.esp"]);
  add("Texture Pack.esp", "Texture Pack", ["Skyrim.esm"]);
  for (const place of ["Riverwood", "Whiterun", "Solitude", "Markarth", "Riften", "Windhelm"]) {
    add(`Lighting - ${place}.esp`, "Lighting", [
      "Skyrim.esm",
      "Lighting Base.esm",
      "Lighting - Resources.esm",
    ]);
  }
  add("Cut Content - Old Town Patch.esp", "Patch Hub", [
    "Skyrim.esm",
    "Cut Content.esp",
    "Old Town.esp",
  ]);
  add("Cut Content - Lighting Patch.esp", "Patch Hub", ["Cut Content.esp", "Lighting Base.esm"]);
  add("Old Town - Lighting Patch.esp", "Patch Hub", ["Old Town.esp", "Lighting - Whiterun.esp"]);
  add("Water Mod - Old Town Patch.esp", "Patch Hub", ["Water Mod.esp", "Old Town.esp"]);
  add("City - Dungeons Patch.esp", "Patch Hub", ["Skyrim.esm", "Old Town.esp", "Dungeons.esp"]);
  add("Cut Content - Water Patch.esp", "Cut Content Patches", [
    "Cut Content.esp",
    "Water Mod - Rivers.esp",
  ]);
  add("Face Overhaul.esp", "Face Overhaul", ["Skyrim.esm", "Update.esm", "Cut Content.esp"]);
  // Open Town is switched off; what was made for it stayed (the removal chain).
  add("Hub - Open Town patch.esp", "Patch Hub", ["Skyrim.esm", "Open Town.esp"]);
  add("Market Stalls.esp", "Market Stalls", ["Skyrim.esm"]);
  add("Market Stalls - Open Town.esp", "Market Stalls", ["Market Stalls.esp", "Open Town.esp"]);
  for (const plugin of order) {
    if (plugin.name === "Hub - Open Town patch.esp") {
      plugin.option = "Patches › Cities › Open Town";
    }
  }
  return order;
}

/**
 * Made-up paths around a point (ADR 0071): a net of squares of the game,
 * a band Water Mod changed, two pieces the repair laid and one it took
 * out, and the pieces over Water Mod's planks when they are to be hidden.
 */
function sampleAreaPaths(
  world: string,
  x: number | null,
  y: number | null,
  hidden: { plugin: string; localId: number }[],
): AreaPaths {
  const [cx, cy] = [x ?? 0, y ?? 0];
  const ground = x === null ? 0 : sampleHeight(sampleTerrain(), cx / 4096, cy / 4096);
  const side = 12;
  const step = 256;
  const vertices: number[] = [];
  for (let row = 0; row <= side; row++) {
    for (let column = 0; column <= side; column++) {
      vertices.push(
        Math.round(cx + (column - side / 2) * step),
        Math.round(cy + (row - side / 2) * step),
        Math.round(ground),
      );
    }
  }
  const triangles: number[] = [];
  const madeBy: number[] = [];
  for (let row = 0; row < side; row++) {
    for (let column = 0; column < side; column++) {
      const a = row * (side + 1) + column;
      triangles.push(a, a + 1, a + side + 2, a, a + side + 2, a + side + 1);
      const maker = row === 4 || row === 5 ? 1 : row === 6 && column < 2 ? 2 : 0;
      madeBy.push(maker, maker);
    }
  }
  const middle = (number: number): [number, number, number] => {
    const at: [number, number, number] = [0, 0, 0];
    for (let corner = 0; corner < 3; corner++) {
      const vertex = triangles[number * 3 + corner] ?? 0;
      for (let axis = 0; axis < 3; axis++) {
        at[axis] = (at[axis] ?? 0) + (vertices[vertex * 3 + axis] ?? 0) / 3;
      }
    }
    return at.map(Math.round) as [number, number, number];
  };
  const navmesh: AreaNavmesh = {
    navmesh: "skyrim.esm:00A1B2",
    cell: x === null ? world : `${world} ${Math.floor(cx / 4096)},${Math.floor(cy / 4096)}`,
    versions: [0, 1, 2],
    vertices,
    triangles,
    madeBy,
    takenOut: [2 * (6 * side + 3)],
    gone: 24,
    doors: [middle(2 * (8 * side + 6))],
    links: Array.from({ length: side }, (_, column) => middle(2 * column)),
  };
  const planks = hidden.filter(
    (object) =>
      object.plugin === "Water Mod.esp" &&
      (object.localId === 0xa11 ||
        object.localId === 0xa21 ||
        (object.localId >= 0x6000 && object.localId <= 0x6008)),
  );
  return {
    place: world,
    cells: x === null ? [] : [[Math.floor(cx / 4096), Math.floor(cy / 4096)]],
    makers: [
      { plugin: "Skyrim.esm", kind: "game" },
      { plugin: "Water Mod.esp", kind: "mod" },
      { plugin: "Mod Mallet - Paths.esp", kind: "repair" },
      { plugin: "Old Bridges.esp", kind: "mod" },
    ],
    // An interior has three floors, stacked one above the other, so that the
    // view's choice of floor has something to choose from.
    navmeshes:
      x === null
        ? [0, 384, 768].map((lift, floor) =>
            floor === 0
              ? navmesh
              : {
                  ...navmesh,
                  navmesh: `skyrim.esm:00A1B${floor}`,
                  vertices: vertices.map((value, at) => (at % 3 === 2 ? value + lift : value)),
                  takenOut: [],
                  gone: 0,
                  doors: [],
                  links: [],
                },
          )
        : [navmesh],
    overHidden: planks.slice(0, 1).map((object) => ({
      object,
      navmesh: navmesh.navmesh,
      triangles: [2 * (8 * side + 8), 2 * (8 * side + 8) + 1, 2 * (8 * side + 9)],
    })),
  };
}

/**
 * Made-up ways around a point (ADR 0106): between two doors, to a bed, two
 * seats and a forge, and a patrol of three markers; hiding Water Mod's
 * planks breaks one, makes one longer and opens a new one.
 */
function sampleAreaRoutes(
  world: string,
  x: number | null,
  y: number | null,
  hidden: { plugin: string; localId: number }[],
): AreaRoutes {
  const [cx, cy] = [x ?? 0, y ?? 0];
  const ground = x === null ? 0 : sampleHeight(sampleTerrain(), cx / 4096, cy / 4096);
  const at = (dx: number, dy: number): [number, number, number] => [
    Math.round(cx + dx),
    Math.round(cy + dy),
    Math.round(ground),
  ];
  const line = (...points: [number, number][]) => [points.map(([dx, dy]) => at(dx, dy))];
  const planks = hidden.some(
    (object) => object.plugin === "Water Mod.esp" && object.localId === 0xa11,
  );
  const stop = (
    localId: number,
    kind: AreaRoutes["stops"][number]["kind"],
    name: string,
    dx: number,
    dy: number,
  ) => ({
    object: { plugin: "Skyrim.esm", localId },
    kind,
    name,
    position: at(dx, dy),
  });
  return {
    place: world,
    stops: [
      stop(0xd01, "door", "Stables", -1200, -900),
      stop(0xd02, "door", "Meadery", 1300, 1000),
      stop(0xd03, "sleep", "Bedroll", -900, 700),
      stop(0xd04, "sit", "Bench", -300, -1100),
      stop(0xd05, "work", "Chopping block", 900, -700),
      stop(0xd06, "marker", "PatrolMarker", -600, 1200),
      stop(0xd07, "marker", "PatrolMarker", 400, 1300),
      stop(0xd08, "marker", "PatrolMarker", 1200, 300),
      stop(0xd09, "sit", "Stool", 200, 300),
    ],
    routes: [
      {
        kind: "between",
        from: 0,
        to: 1,
        state: planks ? "longer" : "same",
        metres: 46,
        afterMetres: planks ? 88 : null,
        lines: line([-1200, -900], [-400, -200], [600, 400], [1300, 1000]),
        after: planks ? line([-1200, -900], [-1300, 600], [-200, 1500], [1300, 1000]) : null,
      },
      {
        kind: "to-place",
        from: 0,
        to: 2,
        state: "same",
        metres: 24,
        afterMetres: null,
        lines: line([-1200, -900], [-1150, 0], [-900, 700]),
        after: null,
      },
      {
        kind: "to-place",
        from: 0,
        to: 3,
        state: "same",
        metres: 13,
        afterMetres: null,
        lines: line([-1200, -900], [-700, -1100], [-300, -1100]),
        after: null,
      },
      {
        kind: "to-place",
        from: 1,
        to: 4,
        state: planks ? "broken" : "same",
        metres: 25,
        afterMetres: null,
        lines: line([1300, 1000], [1250, 100], [900, -700]),
        after: null,
      },
      ...(planks
        ? [
            {
              kind: "to-place" as const,
              from: 0,
              to: 8,
              state: "new" as const,
              metres: 27,
              afterMetres: null,
              lines: [],
              after: line([-1200, -900], [-500, -300], [200, 300]),
            },
          ]
        : []),
      {
        kind: "patrol",
        from: 5,
        to: 6,
        state: "same",
        metres: 15,
        afterMetres: null,
        lines: line([-600, 1200], [400, 1300]),
        after: null,
      },
      {
        kind: "patrol",
        from: 6,
        to: 7,
        state: "same",
        metres: 18,
        afterMetres: null,
        lines: line([400, 1300], [1200, 300]),
        after: null,
      },
    ],
    leftOut: 0,
    changed: planks,
  };
}

/** The paths the sample read last, which the made-up edits work on. */
let lastSamplePaths: AreaPaths | null = null;

type SampleCorner = [number, number, number];
type SampleTriangle = [SampleCorner, SampleCorner, SampleCorner];

/** A corner of the sample's paths by mesh and number. */
function sampleVertex(navmesh: string, vertex: number): SampleCorner | null {
  const mesh = lastSamplePaths?.navmeshes.find((one) => one.navmesh === navmesh);
  const x = mesh?.vertices[vertex * 3];
  const y = mesh?.vertices[vertex * 3 + 1];
  const z = mesh?.vertices[vertex * 3 + 2];
  return x === undefined || y === undefined || z === undefined ? null : [x, y, z];
}

function sampleTriangle(navmesh: string, triangle: number): SampleTriangle | null {
  const mesh = lastSamplePaths?.navmeshes.find((one) => one.navmesh === navmesh);
  const corners = [0, 1, 2].map((at) =>
    sampleVertex(navmesh, mesh?.triangles[triangle * 3 + at] ?? -1),
  );
  const [a, b, c] = corners;
  return a == null || b == null || c == null ? null : [a, b, c];
}

function sampleEdge(edge: {
  navmesh: string;
  triangle: number;
  edge: number;
}): [SampleCorner, SampleCorner] | null {
  const corners = sampleTriangle(edge.navmesh, edge.triangle);
  const from = corners?.[edge.edge];
  const to = corners?.[(edge.edge + 1) % 3];
  return from === undefined || to === undefined ? null : [from, to];
}

/** What a made-up edit does: taken out what is picked, a strip between two edges, a door on its triangle. */
function sampleEdit(edit: PathEdit): PathEditCheck {
  const check: PathEditCheck = {
    edit,
    refused: null,
    navmeshes: ["skyrim.esm:00A1B2"],
    removed: [],
    added: [],
    doorTriangles: [],
    doors: [],
    lost: [],
    gained: [],
    earlierRefused: [],
  };
  const sampleDoor = (lost: boolean) => ({
    outcome: "cut-off" as const,
    destination: {
      object: { plugin: "Old Bridges.esp", localId: 0x812 },
      plugin: "Old Bridges.esp",
      kind: "door" as const,
      name: "Bridge keeper's door",
      position: [0, 0, 0] as SampleCorner,
      cell: null,
    },
    before: lost ? { metres: 12, points: [] } : null,
    after: lost ? null : { metres: 12, points: [] },
  });
  const tool = edit.tool;
  if (tool.type === "block") {
    if (tool.triangles.length > 12) {
      return { ...check, refused: { type: "too-large", size: tool.triangles.length, most: 12 } };
    }
    check.removed = tool.triangles.flatMap((one) => {
      const corners = sampleTriangle(one.navmesh, one.triangle);
      return corners === null ? [] : [corners];
    });
    check.lost = [{ ...sampleDoor(true), outcome: "longer" }];
  } else if (tool.type === "connect") {
    const from = sampleEdge(tool.from);
    if (from === null) {
      return { ...check, refused: { type: "edge-not-open" } };
    }
    if (tool.to.type === "edge") {
      const to = sampleEdge(tool.to.edge);
      if (to === null) {
        return { ...check, refused: { type: "edge-not-open" } };
      }
      check.added = [
        [from[1], from[0], to[1]],
        [from[1], to[1], to[0]],
      ];
    } else {
      const strip: SampleTriangle = [
        from[1],
        from[0],
        [from[0][0] + 150, from[0][1] + 150, from[0][2]],
      ];
      check.added = [strip];
      check.doorTriangles = [strip];
      check.doors = [
        { door: tool.to.door, name: "Bridge keeper's door", before: false, after: true },
      ];
    }
    check.gained = [sampleDoor(false)];
  } else if (tool.type === "fill") {
    const [first, ...rest] = tool.outline;
    check.added =
      first === undefined
        ? []
        : rest.slice(0, -1).map((corner, index) => [first, corner, rest[index + 1] ?? corner]);
  } else {
    const picked = tool.triangle ?? { navmesh: "skyrim.esm:00A1B2", triangle: 0 };
    const corners = sampleTriangle(picked.navmesh, picked.triangle);
    check.doorTriangles = corners === null ? [] : [corners];
    check.doors = [{ door: tool.door, name: "Bridge keeper's door", before: false, after: true }];
    check.gained = [sampleDoor(false)];
  }
  return check;
}

/** Two doors near the paths last read: one characters walk through, one no path leads to. */
function sampleDoors(): PathDoors {
  const mesh = lastSamplePaths?.navmeshes[0];
  const at = (index: number): SampleCorner => [
    mesh?.vertices[index * 3] ?? 0,
    mesh?.vertices[index * 3 + 1] ?? 0,
    mesh?.vertices[index * 3 + 2] ?? 0,
  ];
  return {
    doors: [
      {
        door: { plugin: "Old Bridges.esp", localId: 0x812 },
        name: "Bridge keeper's door",
        position: at(40),
        connected: false,
      },
      {
        door: { plugin: "Skyrim.esm", localId: 0x1f00 },
        name: "Farmhouse door",
        position: at(20),
        connected: true,
      },
    ],
  };
}

/** What reading a sample patch's plugin of paths back shows (made up): every repair proven. */
/** What reading back the repairs of other kinds shows: one place proven, one not. */
function sampleRepairProofs(patch: Parameters<Api["createPatch"]>[0]): RepairProof[] {
  return (patch.repairs?.places ?? []).slice(0, 2).map((place, index) => ({
    kind: "over-hidden",
    key: place.place,
    meshes: 2,
    written: index === 0 ? 2 : 1,
    asPlanned: index === 0,
    reachChecked: true,
    lost: index === 0 ? [] : ["A door"],
  }));
}

/**
 * Where another of the user's patches (made up) decides differently: the
 * first decisions of the patch, so that the clash line shows in the sample.
 */
function sampleClashes(patch: Parameters<Api["createPatch"]>[0]): PatchClash[] {
  const keys = Object.keys(patch.manifest?.decisions ?? {}).filter(
    (key) => !key.startsWith("pin:"),
  );
  return keys.slice(0, 2).map((key, index) => ({
    patch: "Solitude Harbour Tweaks",
    kind: index === 0 ? "same-key" : "hidden-and-moved",
    record: key,
  }));
}

function sampleProofs(patch: Parameters<Api["createPatch"]>[0]): PathProof[] {
  const conflicts = report("en").pathConflicts ?? [];
  return (patch.repairs?.between ?? []).map((choice) => {
    const conflict = conflicts.find((known) => known.navmesh === choice.navmesh);
    const lost = conflict?.state?.type === "broken" ? conflict.state.lost : [];
    return {
      navmesh: choice.navmesh,
      location: choice.location,
      loser: choice.loser,
      written: true,
      asPlanned: true,
      restored: lost.slice(0, Math.max(1, lost.length - 1)),
      stillLost: lost.slice(Math.max(1, lost.length - 1)),
      newlyLost: 0,
    };
  });
}
