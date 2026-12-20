// Texts of the places on the page of paths where a mod placed things
// without paths (`navmeshes.objects-without-paths`, ADR 0118), and of the
// experimental repair that builds paths there.

import type { PathBuildRefusal } from "./generated/path-build-check";
import type { Lang } from "./i18n";

/** How far a generated result can be trusted (`PathBuildQuality::tier`). */
export type Tier = "good" | "okay" | "experimental";

export interface PathsUnlaidTexts {
  /** What the group is about, in a tooltip. */
  hint: string;
  /** Whose things, in a row of the list. */
  who: (plugin: string) => string;
  /** How much ground is concerned, as a chip. */
  area: (squareMetres: number) => string;
  /** What lies here, why it matters, what can be done. */
  what: (plugin: string, objects: number, blocked: number, ground: number) => string;
  why: string;
  /** The short line of the open card; `what` and `why` are its tooltip. */
  whatShort: (plugin: string, objects: number) => string;
  nextShort: (plugin: string) => string;
  /** The items of the full list. */
  itemObjects: (objects: number) => string;
  itemBlocked: (squareMetres: number) => string;
  itemGround: (squareMetres: number) => string;
  /** Things too large to measure: what they carry is not known. As an item, and short as a chip. */
  itemUnmeasured: (objects: number) => string;
  unmeasured: string;
  nextPatch: (plugin: string) => string;
  nextNothing: string;
  /** The experimental repair. */
  build: string;
  buildHint: string;
  checking: string;
  experimental: string;
  built: (
    takenOut: number,
    laid: number,
    squareMetres: number,
    joined: number,
    newMeshes: number,
  ) => string;
  /** How many new meshes a result makes, in a row of a list. */
  newMeshes: (count: number) => string;
  /** The tier of a result, as a chip, and what it means. */
  tier: Record<Tier, string>;
  tierHint: Record<Tier, string>;
  /** Added to a tier's tooltip where the repair rests on old paths put back. */
  leansOnOld: string;
  reached: (names: string) => string;
  lost: (names: string) => string;
  lostWarning: string;
  keep: string;
  discard: string;
  kept: string;
  undo: string;
  refusal: (reason: PathBuildRefusal) => string;
  /** The colours of the view. */
  legendBlocked: (plugin: string) => string;
  legendRemoved: string;
  legendAdded: string;
}

const en: PathsUnlaidTexts = {
  hint: "Here a mod placed buildings, walls or platforms without changing the paths characters walk: the game's paths run through them, or their floors have none.",
  who: (plugin) => plugin,
  area: (squareMetres) => `${squareMetres} m²`,
  what: (plugin, objects, blocked, ground) =>
    `${plugin} placed ${objects === 1 ? "one thing" : `${objects} things`} here without paths.` +
    (blocked > 0
      ? ` The game's paths run through ${objects === 1 ? "it" : "them"}: about ${blocked} square metres, drawn in red.`
      : "") +
    (ground > 0
      ? ` About ${ground} square metres on ${objects === 1 ? "it" : "them"} could be walked on and have no paths.`
      : ""),
  whatShort: (plugin, objects) =>
    `${plugin} placed ${objects === 1 ? "one thing" : `${objects} things`} without paths`,
  nextShort: (plugin) => `Look for a patch of ${plugin}`,
  itemObjects: (objects) =>
    `${objects === 1 ? "1 thing was" : `${objects} things were`} placed without paths.`,
  itemBlocked: (squareMetres) =>
    `The game’s paths run through them on about ${squareMetres} square metres.`,
  itemGround: (squareMetres) =>
    `About ${squareMetres} square metres of floor on them have no paths.`,
  itemUnmeasured: (objects) =>
    objects === 1
      ? "1 thing is too large to measure: how much floor without paths it carries is not known, and the area given here leaves it out."
      : `${objects} things are too large to measure: how much floor without paths they carry is not known, and the area given here leaves them out.`,
  unmeasured: "not all measured",
  why: "Characters find their way over these paths. Where they run through a wall, characters walk into it or stop in front of it; where a floor has none, nobody steps onto it.",
  nextPatch: (plugin) =>
    `Look on the page of ${plugin} for an update or a patch that adds its paths, and install it. The next scan shows whether it helped.`,
  nextNothing: "Nothing needs doing if characters walk well here.",
  build: "Build paths (experimental)",
  buildHint:
    "Mod Mallet cuts the paths around the mod's things and lays new ones around them and onto their floors, joined to the paths around. Nothing changes until you keep it and write the patch.",
  checking: "Working out the paths…",
  experimental:
    "Experimental: the new paths follow the collision of the models (what stops characters in the game) and have not been tried in the game yet. Look at them in the view before you keep them.",
  built: (takenOut, laid, squareMetres, joined, newMeshes) => {
    const meshes =
      newMeshes === 1
        ? "1 new path mesh, for a cell that had none"
        : `${newMeshes} new path meshes, for cells that had none`;
    if (takenOut === 0 && joined === 0) {
      return `${meshes}: ${laid} pieces of path (about ${squareMetres} m²).`;
    }
    const base = `${takenOut} pieces of path taken out, ${laid} laid anew (about ${squareMetres} m²), joined to the paths around in ${joined} ${joined === 1 ? "place" : "places"}.`;
    return newMeshes > 0 ? `${base} Of the paths laid, ${meshes}.` : base;
  },
  newMeshes: (count) => (count === 1 ? "1 new mesh" : `${count} new meshes`),
  tier: { good: "Good", okay: "Okay", experimental: "Experimental" },
  tierHint: {
    good: "Good: the new paths cover the ground well, keep away from walls, and reach every door and map marker there.",
    okay: "Okay: the new paths cover most of the ground, but not every door or marker is reached. Look at them before you keep them.",
    experimental:
      "Experimental: the new paths do not pass the checks, or nothing shows that characters get onto them. They have not been tried in the game.",
  },
  leansOnOld: "Part of this rests on old paths that were put back where they were.",
  reached: (names) => `Characters then reach: ${names}.`,
  lost: (names) => `Characters then no longer reach: ${names}.`,
  lostWarning:
    "These stood where the mod's things now stand, or were reached only through them. Keep the paths only if that is right.",
  keep: "Keep in the patch",
  discard: "Discard",
  kept: "Kept in the patch, as an experiment. It reaches the game once the patch is written and installed.",
  undo: "Take it back",
  refusal: (reason) => {
    switch (reason.type) {
      case "other-game":
        return "Mod Mallet writes no plugins for this game.";
      case "not-read":
        return "The place, its paths or the mod's things could not be read.";
      case "switched-off":
        return "The game starts with these things switched off; a quest or script brings them in later. Nothing to build for them now.";
      case "nothing-to-do":
        return "The mod's things stand on no paths and carry no ground to lay: nothing to build.";
      case "too-large":
        return "The place is too large to build at once.";
      case "nothing-joins":
        return "Nothing new would join the paths around: characters could not get onto it.";
      case "mesh-taken":
        return "Another repair of the patch already changes these paths.";
      case "not-copied":
        return "The changed paths cannot be copied into the patch's plugin.";
    }
  },
  legendBlocked: (plugin) => `paths through ${plugin}'s things`,
  legendRemoved: "taken out",
  legendAdded: "laid anew",
};

const de: PathsUnlaidTexts = {
  hint: "Hier hat eine Mod Gebäude, Mauern oder Plattformen aufgestellt, ohne die Wege der Figuren zu ändern: Die Wege des Spiels laufen hindurch, oder ihre Böden haben keine.",
  who: (plugin) => plugin,
  area: (squareMetres) => `${squareMetres} m²`,
  what: (plugin, objects, blocked, ground) =>
    `${plugin} hat hier ${objects === 1 ? "ein Ding" : `${objects} Dinge`} ohne Wege aufgestellt.` +
    (blocked > 0
      ? ` Die Wege des Spiels laufen hindurch: etwa ${blocked} Quadratmeter, rot gezeichnet.`
      : "") +
    (ground > 0
      ? ` Auf ${objects === 1 ? "ihm" : "ihnen"} könnte man auf etwa ${ground} Quadratmetern gehen, doch dort gibt es keine Wege.`
      : ""),
  whatShort: (plugin, objects) =>
    `${plugin} hat ${objects === 1 ? "ein Ding" : `${objects} Dinge`} ohne Wege aufgestellt`,
  nextShort: (plugin) => `Such nach einem Patch von ${plugin}`,
  itemObjects: (objects) =>
    `${objects === 1 ? "Ein Ding wurde" : `${objects} Dinge wurden`} ohne Wege aufgestellt.`,
  itemBlocked: (squareMetres) =>
    `Die Wege des Spiels laufen auf etwa ${squareMetres} Quadratmetern hindurch.`,
  itemGround: (squareMetres) =>
    `Auf etwa ${squareMetres} Quadratmetern Boden darauf gibt es keine Wege.`,
  itemUnmeasured: (objects) =>
    objects === 1
      ? "Ein Ding ist zu groß zum Ausmessen: Wie viel Boden ohne Wege darauf liegt, ist nicht bekannt, und die Fläche hier zählt es nicht mit."
      : `${objects} Dinge sind zu groß zum Ausmessen: Wie viel Boden ohne Wege darauf liegt, ist nicht bekannt, und die Fläche hier zählt sie nicht mit.`,
  unmeasured: "nicht alles gemessen",
  why: "Figuren finden ihren Weg über diese Wege. Wo sie durch eine Mauer laufen, laufen Figuren dagegen oder bleiben davor stehen; wo ein Boden keine hat, betritt ihn niemand.",
  nextPatch: (plugin) =>
    `Sieh auf der Seite von ${plugin} nach einem Update oder Patch, der ihre Wege hinzufügt, und installiere ihn. Der nächste Scan zeigt, ob es geholfen hat.`,
  nextNothing: "Laufen die Figuren hier gut, ist nichts zu tun.",
  build: "Wege bauen (Versuch)",
  buildHint:
    "Mod Mallet schneidet die Wege um die Dinge der Mod heraus und legt neue um sie herum und auf ihre Böden, verbunden mit den Wegen ringsum. Nichts ändert sich, bis du es behältst und den Patch schreibst.",
  checking: "Die Wege werden berechnet …",
  experimental:
    "Ein Versuch: Die neuen Wege folgen der Kollision der Modelle (dem, was im Spiel Figuren aufhält) und sind im Spiel noch nicht ausprobiert. Sieh sie dir in der Ansicht an, bevor du sie behältst.",
  built: (takenOut, laid, squareMetres, joined, newMeshes) => {
    const meshes =
      newMeshes === 1
        ? "1 neues Wegenetz, für eine Zelle ohne eigenes"
        : `${newMeshes} neue Wegenetze, für Zellen ohne eigenes`;
    if (takenOut === 0 && joined === 0) {
      return `${meshes}: ${laid} Wegstücke (etwa ${squareMetres} m²).`;
    }
    const base = `${takenOut} Wegstücke herausgenommen, ${laid} neu gelegt (etwa ${squareMetres} m²), an ${joined} ${joined === 1 ? "Stelle" : "Stellen"} mit den Wegen ringsum verbunden.`;
    return newMeshes > 0 ? `${base} Von den gelegten Wegen: ${meshes}.` : base;
  },
  newMeshes: (count) => (count === 1 ? "1 neues Wegenetz" : `${count} neue Wegenetze`),
  tier: { good: "Gut", okay: "Ordentlich", experimental: "Versuch" },
  tierHint: {
    good: "Gut: Die neuen Wege decken den Boden gut ab, halten Abstand zu Wänden und erreichen jede Tür und jede Kartenmarkierung dort.",
    okay: "Ordentlich: Die neuen Wege decken das meiste des Bodens ab, aber nicht jede Tür oder Markierung wird erreicht. Sieh sie dir an, bevor du sie behältst.",
    experimental:
      "Versuch: Die neuen Wege bestehen die Prüfungen nicht, oder nichts zeigt, dass Figuren daraufkommen. Im Spiel sind sie nicht ausprobiert.",
  },
  leansOnOld: "Ein Teil davon beruht auf alten Wegen, die wieder an ihren Platz gesetzt wurden.",
  reached: (names) => `Figuren erreichen dann: ${names}.`,
  lost: (names) => `Figuren erreichen dann nicht mehr: ${names}.`,
  lostWarning:
    "Diese standen dort, wo jetzt die Dinge der Mod stehen, oder waren nur durch sie hindurch erreichbar. Behalte die Wege nur, wenn das stimmt.",
  keep: "Im Patch behalten",
  discard: "Verwerfen",
  kept: "Im Patch behalten, als Versuch. Ins Spiel kommt es, sobald der Patch geschrieben und installiert ist.",
  undo: "Zurücknehmen",
  refusal: (reason) => {
    switch (reason.type) {
      case "other-game":
        return "Für dieses Spiel schreibt Mod Mallet keine Plugins.";
      case "not-read":
        return "Der Ort, seine Wege oder die Dinge der Mod ließen sich nicht lesen.";
      case "switched-off":
        return "Das Spiel beginnt mit diesen Dingen ausgeschaltet; eine Quest oder ein Skript bringt sie später herein. Dafür gibt es jetzt nichts zu bauen.";
      case "nothing-to-do":
        return "Die Dinge der Mod stehen auf keinen Wegen und tragen keinen Boden zum Belegen: nichts zu bauen.";
      case "too-large":
        return "Der Ort ist zu groß, um ihn auf einmal zu bauen.";
      case "nothing-joins":
        return "Nichts Neues schlösse an die Wege ringsum an: Figuren kämen nicht darauf.";
      case "mesh-taken":
        return "Eine andere Reparatur des Patches ändert diese Wege schon.";
      case "not-copied":
        return "Die geänderten Wege lassen sich nicht ins Plugin des Patches kopieren.";
    }
  },
  legendBlocked: (plugin) => `Wege durch die Dinge von ${plugin}`,
  legendRemoved: "herausgenommen",
  legendAdded: "neu gelegt",
};

export const pathsUnlaidTexts: Record<Lang, PathsUnlaidTexts> = { en, de };
