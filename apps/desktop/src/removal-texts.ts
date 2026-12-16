// The texts of what removing or switching off a mod leaves behind: the
// group "After removing ‹mod›" on the task page, the chain shown before a
// mod is switched off, and the focused view of a mod's dependencies, in
// every language of the app.

import { useSession } from "./Actions";
import type { WayOut } from "./dependencies";
import type { Lang } from "./i18n";

/** What the removal chain says. */
export interface RemovalTexts {
  /** The heading of the options a reinstall leaves out. */
  leaveOutTitle: string;
  /** The heading of a group: what went. */
  title: (gone: string) => string;
  /** What the group is, under its heading. */
  intro: (steps: number) => string;
  /** The button that takes every step at once. */
  handleAll: (steps: number) => string;
  /** The question before taking every step. */
  confirmAll: (gone: string) => string;
  /** The note that reinstalls open one installer after another. */
  reinstallNote: string;
  /** Yes to the question. */
  confirmYes: (steps: number) => string;
  /** No to the question. */
  cancel: string;
  /** The button of one step. */
  doIt: string;
  /** A step is handed to the mod manager. */
  handed: string;
  /** What a step covers: plugins. */
  plugins: (names: string) => string;
  /** What a step covers: installer options. */
  options: (names: string) => string;
  /** The way back: the mod that went, switched on again. */
  bringBack: (gone: string) => string;
  /** The way back: its page, to install it again. */
  getAgain: (gone: string) => string;
  /** The heading of the chain before switching a mod off. */
  chainTitle: (mod: string, plugins: number) => string;
  /** The way out for one mod of the chain. */
  way: Record<WayOut, (mod: string, options: string) => string>;
  /** The end of the chain: nothing is done before it. */
  chainNote: string;
  /** Switch off all the same, after the chain. */
  switchOffAnyway: (mod: string) => string;
  /** The tag of a plugin that is not loaded because its mod was removed or switched off. */
  removed: string;
  /** The tag of a plugin that is not loaded and that no mod the mod manager knows has. */
  missingTag: string;
  /** Where a plugin that is not loaded is: switched off with a mod. */
  offWith: (mod: string) => string;
  /** A plugin that is not loaded and that no mod has. */
  notInstalled: string;
  /** The focused view: picking a mod. */
  focusSearch: string;
  /** The focused view: nothing picked yet. */
  focusHint: string;
  /** The focused view: masters that are missing, as a list to pick from. */
  missingTitle: string;
  /** How many plugins need a missing master. */
  neededByCount: (count: number) => string;
  /** The first level of a side. */
  direct: string;
  /** The second level, under an entry of the first. */
  through: (label: string) => string;
  /** The button that shows the whole load order as arcs. */
  wholeOrder: string;
  /** The button that goes back to the focused view. */
  focused: string;
  /** Nothing on a side. */
  nothing: string;
  /** The mods offered in the list, by how many. */
  modsCount: (count: number) => string;
}

const en: RemovalTexts = {
  leaveOutTitle: "Unticked for you in the installer",
  title: (gone) => `After removing ${gone}`,
  intro: (steps) =>
    `Patches made for it stayed behind. Mod Mallet recommends ${steps === 1 ? "one step" : `${steps} steps`}, one for each mod; nothing changes until you choose.`,
  handleAll: (steps) => (steps === 1 ? "Take this step" : `Take all ${steps} steps`),
  confirmAll: (gone) =>
    `Mod Mallet asks your mod manager for each of these steps, so that nothing made for ${gone} stays in the game:`,
  reinstallNote:
    "Each reinstall opens that mod's installer in Vortex with the patch unticked; go through them one after another.",
  confirmYes: (steps) => (steps === 1 ? "Yes, do it" : `Yes, do all ${steps}`),
  cancel: "Cancel",
  doIt: "Do this",
  handed: "Handed to your mod manager",
  plugins: (names) => `Plugins: ${names}`,
  options: (names) => `Installer options: ${names}`,
  bringBack: (gone) => `Switch ${gone} back on`,
  getAgain: (gone) => `Get ${gone} again`,
  chainTitle: (mod, plugins) =>
    `Without ${mod}, ${plugins === 1 ? "1 plugin of another mod loses" : `${plugins} plugins of other mods lose`} a master and would stop the game from starting. What Mod Mallet will then recommend:`,
  way: {
    reinstall: (mod, options) =>
      `${mod}: reinstall it without ${options === "" ? "the patch" : options}; its installer leaves the patch out.`,
    "patch-mod": (mod) => `${mod}: only a patch for it, switch it off too.`,
    plugin: (mod) => `${mod}: switch off only the plugins named here.`,
  },
  chainNote:
    "Nothing of this happens now. After the next scan the overview groups these steps under “After removing” in “Next up”.",
  switchOffAnyway: (mod) => `Switch ${mod} off`,
  removed: "removed",
  missingTag: "missing",
  offWith: (mod) => `switched off with ${mod}`,
  notInstalled: "not installed",
  focusSearch: "Find a mod or plugin",
  focusHint:
    "Pick a mod to see what its plugins need and what needs them, two steps each way. The whole load order is behind the button beside the search.",
  missingTitle: "Needed, but not loaded",
  neededByCount: (count) => (count === 1 ? "1 plugin needs it" : `${count} plugins need it`),
  direct: "directly",
  through: (label) => `through ${label}`,
  wholeOrder: "Whole load order",
  focused: "One mod at a time",
  nothing: "Nothing",
  modsCount: (count) => (count === 1 ? "1 mod" : `${count} mods`),
};

const de: RemovalTexts = {
  leaveOutTitle: "Im Installer für dich abgewählt",
  title: (gone) => `Nach dem Entfernen von ${gone}`,
  intro: (steps) =>
    `Patches dafür sind geblieben. Mod Mallet empfiehlt ${steps === 1 ? "einen Schritt" : `${steps} Schritte`}, einen je Mod; nichts ändert sich, bevor du wählst.`,
  handleAll: (steps) =>
    steps === 1 ? "Diesen Schritt ausführen" : `Alle ${steps} Schritte ausführen`,
  confirmAll: (gone) =>
    `Mod Mallet bittet deinen Mod-Manager um jeden dieser Schritte, damit nichts, was für ${gone} gedacht war, im Spiel bleibt:`,
  reinstallNote:
    "Jede Neuinstallation öffnet den Installer der Mod in Vortex mit abgewähltem Patch; geh sie nacheinander durch.",
  confirmYes: (steps) => (steps === 1 ? "Ja, ausführen" : `Ja, alle ${steps} ausführen`),
  cancel: "Abbrechen",
  doIt: "Ausführen",
  handed: "An deinen Mod-Manager übergeben",
  plugins: (names) => `Plugins: ${names}`,
  options: (names) => `Installer-Optionen: ${names}`,
  bringBack: (gone) => `${gone} wieder einschalten`,
  getAgain: (gone) => `${gone} wieder holen`,
  chainTitle: (mod, plugins) =>
    `Ohne ${mod} ${plugins === 1 ? "verliert 1 Plugin einer anderen Mod" : `verlieren ${plugins} Plugins anderer Mods`} einen Master, und das Spiel würde nicht mehr starten. Was Mod Mallet dann empfiehlt:`,
  way: {
    reinstall: (mod, options) =>
      `${mod}: ohne ${options === "" ? "den Patch" : options} neu installieren; ihr Installer lässt den Patch weg.`,
    "patch-mod": (mod) => `${mod}: nur ein Patch dafür, ebenfalls abschalten.`,
    plugin: (mod) => `${mod}: nur die hier genannten Plugins abschalten.`,
  },
  chainNote:
    "Nichts davon geschieht jetzt. Nach der nächsten Prüfung fasst die Übersicht diese Schritte unter „Nach dem Entfernen“ bei „Als Nächstes“ zusammen.",
  switchOffAnyway: (mod) => `${mod} abschalten`,
  removed: "entfernt",
  missingTag: "fehlt",
  offWith: (mod) => `mit ${mod} abgeschaltet`,
  notInstalled: "nicht installiert",
  focusSearch: "Mod oder Plugin suchen",
  focusHint:
    "Wähle eine Mod, um zu sehen, was ihre Plugins brauchen und welche Plugins sie brauchen, je zwei Schritte weit. Die ganze Ladereihenfolge liegt hinter dem Knopf daneben.",
  missingTitle: "Gebraucht, aber nicht geladen",
  neededByCount: (count) => (count === 1 ? "1 Plugin braucht es" : `${count} Plugins brauchen es`),
  direct: "direkt",
  through: (label) => `über ${label}`,
  wholeOrder: "Ganze Ladereihenfolge",
  focused: "Eine Mod nach der anderen",
  nothing: "Nichts",
  modsCount: (count) => (count === 1 ? "1 Mod" : `${count} Mods`),
};

/** The texts in every language. */
export const removalTexts: Record<Lang, RemovalTexts> = { en, de };

/** The texts in the language of the window. */
export function useRemovalTexts(): RemovalTexts {
  return removalTexts[useSession().lang];
}
