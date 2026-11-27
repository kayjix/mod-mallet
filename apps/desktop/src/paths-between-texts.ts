// Texts of the page of paths between mods (ADR 0093): kept apart from
// `i18n.ts`, as every page of that plan does.

import type { Lang } from "./i18n";

/** Why a mesh is not repaired, by the reason's type (`PathFixRefusal`). */
type Reasons = Record<
  | "unsupported-game"
  | "not-read"
  | "nothing-lost"
  | "independent"
  | "no-base"
  | "winner-changed"
  | "links-would-break"
  | "repaired-over-hidden"
  | "not-copied",
  string
>;

export interface PathsBetweenTexts {
  /** The page in the sidebar. */
  nav: string;
  /** How many places are listed, and how many wait for a decision. */
  status: (count: number, open: number) => string;
  /** Nothing to show. */
  empty: string;
  /** The list, for a screen reader. */
  listLabel: string;
  /** Who wins over whom, in a row of the list. */
  wins: (winner: string, losers: string[]) => string;
  /** Doors cut off, as a chip. */
  doorsCut: (count: number) => string;
  /** The decision, as a chip. */
  chosenRepair: string;
  chosenLeave: string;
  open: string;
  /** What the game does now. */
  now: (winner: string, losers: string[]) => string;
  /** The doors cut off now. */
  nowDoors: (count: number, loser: string) => string;
  /** While the engine checks. */
  checking: string;
  failed: string;
  /** Pick a place in the list. */
  pick: string;
  /** The repair that would be made. */
  takeBack: (loser: string, winner: string) => string;
  keptOut: (count: number, winner: string) => string;
  doors: (count: number, loser: string, winner: string) => string;
  /** The colours of the view. */
  legendRemoved: (winner: string) => string;
  legendAdded: (loser: string) => string;
  legendDoors: string;
  /** What happens to the doors with the repair. */
  doorThrough: (name: string) => string;
  doorStill: (name: string) => string;
  /** A door without a name. */
  aDoor: string;
  /** A name in quotation marks. */
  quoted: (name: string) => string;
  /** A place characters walked to that the loser's paths no longer reach. */
  gone: (what: string, loser: string) => string;
  /** Nothing else changes for the places around. */
  nothingElse: string;
  /** Why not. */
  refused: string;
  reasons: Reasons;
  /** What to do instead, where Mod Mallet does not repair it. */
  byHand: string;
  /** Several mods changed it independently. */
  independent: (losers: string[]) => string;
  /** Links that would break. */
  links: (count: number) => string;
  /** The buttons. */
  repair: string;
  leave: string;
  undecide: string;
  /** Said once decided. */
  decidedRepair: string;
  decidedLeave: string;
  /** Where in the game. */
  inGame: string;
  /** A finding's way to this page. */
  openFromTask: string;
}

const en: PathsBetweenTexts = {
  nav: "Paths",
  status: (count, open) =>
    `${count === 1 ? "1 place" : `${count} places`} · ${open === 0 ? "all decided" : `${open} to decide`}`,
  empty: "No mod undoes the paths of another here. Characters walk where the mods meant them to.",
  listLabel: "Places where one mod undoes the paths of another",
  wins: (winner, losers) => `${winner} undoes ${list(losers)}`,
  doorsCut: (count) => (count === 1 ? "1 door cut off" : `${count} doors cut off`),
  chosenRepair: "Repair chosen",
  chosenLeave: "Left as it is",
  open: "Open",
  now: (winner, losers) =>
    `The game uses ${winner}’s paths here, which were made without ${list(losers)}. What ${list(losers)} changed about where characters walk is gone.`,
  nowDoors: (count, loser) =>
    count === 1
      ? `Characters can no longer use 1 door ${loser} added. Only you can still open it.`
      : `Characters can no longer use ${count} doors ${loser} added. Only you can still open them.`,
  checking: "Mod Mallet checks whether this can be repaired safely…",
  failed: "This place could not be read.",
  pick: "Pick a place on the left to see what is wrong there.",
  takeBack: (loser, winner) =>
    `Repair: bring back ${loser}’s paths. ${winner} only carries the game’s paths here, unchanged, so nothing of ${winner} is lost.`,
  keptOut: (count, winner) =>
    count === 1
      ? `1 door ${winner} took out of the paths stays out.`
      : `${count} doors ${winner} took out of the paths stay out.`,
  doors: (count, loser, winner) =>
    count === 1
      ? `Repair: connect 1 door of ${loser} to ${winner}’s paths again. Nothing else changes.`
      : `Repair: connect ${count} doors of ${loser} to ${winner}’s paths again. Nothing else changes.`,
  legendRemoved: (winner) => `red: ${winner}’s paths the repair takes away`,
  legendAdded: (loser) => `green: ${loser}’s paths it brings back`,
  legendDoors: "green: where characters step through the door",
  doorThrough: (name) => `Characters reach the door ${name} again and walk through it.`,
  doorStill: (name) => `Characters still do not use the door ${name}.`,
  aDoor: "without a name",
  quoted: (name) => `“${name}”`,
  gone: (what, loser) =>
    `${capital(what)} is no longer on the paths: ${loser} took the paths there away, probably for something it built.`,
  nothingElse: "Characters still reach every other place they go to nearby.",
  refused: "Mod Mallet does not repair this place.",
  reasons: {
    "unsupported-game": "Mod Mallet writes plugins only for Skyrim Special Edition and Enderal.",
    "not-read": "The paths of this place could not be read.",
    "nothing-lost":
      "Nothing is lost here: the paths the game uses already have what the other mod changed.",
    independent: "Several mods changed these paths without each other.",
    "no-base": "Mod Mallet found no version of these paths that both mods were made from.",
    "winner-changed":
      "Both mods changed these paths, each in its own way. Joining them means deciding what stands where, which needs someone who looks at it.",
    "links-would-break":
      "The other mod’s paths would no longer join the paths of the places around.",
    "repaired-over-hidden":
      "Your patch already repairs these paths around something it hides; that repair is kept.",
    "not-copied": "The place cannot be copied into a plugin.",
  },
  byHand:
    "Look for a patch that makes the two mods work together on their pages, or fix the paths in the Creation Kit (the Toolbox has it): open the place, join both mods’ paths and finalize them.",
  independent: (losers) => `They are: ${list(losers)}.`,
  links: (count) =>
    count === 1
      ? "1 join to the paths around would break."
      : `${count} joins to the paths around would break.`,
  repair: "Repair",
  leave: "Leave as it is",
  undecide: "Decide again",
  decidedRepair:
    "Chosen: the patch you are editing brings these paths back when it is written and installed.",
  decidedLeave: "Chosen: left as the game has it.",
  inGame: "To see it in the game, open the console with ~ and enter:",
  openFromTask: "Look at the paths",
};

const de: PathsBetweenTexts = {
  nav: "Wege",
  status: (count, open) =>
    `${count === 1 ? "1 Ort" : `${count} Orte`} · ${open === 0 ? "alles entschieden" : `${open} zu entscheiden`}`,
  empty:
    "Keine Mod macht hier die Wege einer anderen rückgängig. Figuren gehen, wo die Mods es wollen.",
  listLabel: "Orte, an denen eine Mod die Wege einer anderen rückgängig macht",
  wins: (winner, losers) => `${winner} macht ${list(losers, "und")} rückgängig`,
  doorsCut: (count) => (count === 1 ? "1 Tür abgeschnitten" : `${count} Türen abgeschnitten`),
  chosenRepair: "Reparatur gewählt",
  chosenLeave: "So gelassen",
  open: "Offen",
  now: (winner, losers) =>
    `Das Spiel nutzt hier die Wege von ${winner}, die ohne ${list(losers, "und")} gemacht wurden. Was ${list(losers, "und")} daran geändert hat, wo Figuren gehen, ist weg.`,
  nowDoors: (count, loser) =>
    count === 1
      ? `Figuren können 1 Tür, die ${loser} hinzufügt, nicht mehr benutzen. Nur du kannst sie noch öffnen.`
      : `Figuren können ${count} Türen, die ${loser} hinzufügt, nicht mehr benutzen. Nur du kannst sie noch öffnen.`,
  checking: "Mod Mallet prüft, ob sich das sicher reparieren lässt …",
  failed: "Dieser Ort ließ sich nicht lesen.",
  pick: "Wähle links einen Ort, um zu sehen, was dort nicht stimmt.",
  takeBack: (loser, winner) =>
    `Reparatur: die Wege von ${loser} zurückholen. ${winner} bringt hier nur die Wege des Spiels mit, unverändert, deshalb geht von ${winner} nichts verloren.`,
  keptOut: (count, winner) =>
    count === 1
      ? `1 Tür, die ${winner} aus den Wegen genommen hat, bleibt draußen.`
      : `${count} Türen, die ${winner} aus den Wegen genommen hat, bleiben draußen.`,
  doors: (count, loser, winner) =>
    count === 1
      ? `Reparatur: 1 Tür von ${loser} wieder an die Wege von ${winner} anschließen. Sonst ändert sich nichts.`
      : `Reparatur: ${count} Türen von ${loser} wieder an die Wege von ${winner} anschließen. Sonst ändert sich nichts.`,
  legendRemoved: (winner) => `rot: Wege von ${winner}, die die Reparatur wegnimmt`,
  legendAdded: (loser) => `grün: Wege von ${loser}, die sie zurückholt`,
  legendDoors: "grün: wo Figuren durch die Tür gehen",
  doorThrough: (name) => `Figuren erreichen die Tür ${name} wieder und gehen hindurch.`,
  doorStill: (name) => `Figuren benutzen die Tür ${name} weiterhin nicht.`,
  aDoor: "ohne Namen",
  quoted: (name) => `„${name}“`,
  gone: (what, loser) =>
    `${capital(what)} liegt nicht mehr auf den Wegen: ${loser} hat die Wege dort weggenommen, wohl für etwas, das es dort baut.`,
  nothingElse: "Figuren erreichen weiter alle anderen Orte in der Nähe, zu denen sie gehen.",
  refused: "Mod Mallet repariert diesen Ort nicht.",
  reasons: {
    "unsupported-game": "Mod Mallet schreibt Plugins nur für Skyrim Special Edition und Enderal.",
    "not-read": "Die Wege dieses Orts ließen sich nicht lesen.",
    "nothing-lost":
      "Hier geht nichts verloren: Die Wege, die das Spiel nutzt, haben schon, was die andere Mod geändert hat.",
    independent: "Mehrere Mods haben diese Wege ohne einander geändert.",
    "no-base": "Mod Mallet hat keine Fassung dieser Wege gefunden, von der beide Mods ausgehen.",
    "winner-changed":
      "Beide Mods haben diese Wege geändert, jede auf ihre Art. Sie zusammenzuführen heißt zu entscheiden, was wo steht, und dafür muss jemand hinsehen.",
    "links-would-break":
      "Die Wege der anderen Mod würden nicht mehr an die Wege der Orte ringsum anschließen.",
    "repaired-over-hidden":
      "Dein Patch repariert diese Wege schon um etwas, das er versteckt; diese Reparatur bleibt.",
    "not-copied": "Der Ort lässt sich nicht in ein Plugin übernehmen.",
  },
  byHand:
    "Such auf den Seiten der beiden Mods nach einem Patch, der sie zusammen arbeiten lässt, oder repariere die Wege im Creation Kit (es steht im Werkzeugkasten): Ort öffnen, die Wege beider Mods verbinden und fertigstellen.",
  independent: (losers) => `Es sind: ${list(losers, "und")}.`,
  links: (count) =>
    count === 1
      ? "1 Anschluss an die Wege ringsum ginge verloren."
      : `${count} Anschlüsse an die Wege ringsum gingen verloren.`,
  repair: "Reparieren",
  leave: "So lassen",
  undecide: "Neu entscheiden",
  decidedRepair:
    "Gewählt: Der Patch, den du bearbeitest, holt diese Wege zurück, wenn er geschrieben und installiert wird.",
  decidedLeave: "Gewählt: so gelassen, wie das Spiel es hat.",
  inGame: "Um es im Spiel zu sehen, öffne die Konsole mit ^ und gib ein:",
  openFromTask: "Wege ansehen",
};

/** Names as a list in words: "A", "A and B", "A, B and C". */
function list(names: string[], and = "and"): string {
  if (names.length <= 1) {
    return names[0] ?? "";
  }
  return `${names.slice(0, -1).join(", ")} ${and} ${names.at(-1) ?? ""}`;
}

/** The first letter in capitals. */
function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export const pathsBetweenTexts: Record<Lang, PathsBetweenTexts> = { en, de };
