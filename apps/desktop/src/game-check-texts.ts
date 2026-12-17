// The texts of the check list for the game (package 9.1), in every
// language of the app.

import type { CheckKind } from "./game-check.ts";
import type { Lang } from "./i18n";

/** What the check list says. */
export interface GameCheckTexts {
  title: string;
  /** The line under the title: what the list is for. */
  intro: string;
  /** The summary beside the title, with how far the user is. */
  summary: (total: number, fine: number, notFine: number) => string;
  /** The offer made right after the patch was written. */
  offer: string;
  /** What a kind of change did, in plain words, with how many things it is about. */
  did: (kind: CheckKind, count: number) => string;
  /** What to look for in the game. */
  look: (kind: CheckKind) => string;
  /** A small before and after. */
  before: (kind: CheckKind, count: number) => string;
  after: (kind: CheckKind) => string;
  beforeLabel: string;
  afterLabel: string;
  inGame: string;
  copy: string;
  copyHint: string;
  fine: string;
  notFine: string;
  noteLabel: string;
  notePlaceholder: string;
  save: string;
  /** Said on a card that was confirmed in the game. */
  checkedOn: (date: string) => string;
  /** Said on a row whose result is older than the patch's change there. */
  stale: (date: string) => string;
  notFineHeading: (place: string) => string;
  notFineAt: (date: string) => string;
  takeBack: string;
  takeBackHint: (decisions: number) => string;
  lookAgain: string;
  lookAgainHint: string;
  /** What the patch's decisions at a place cover beyond it. */
  decisionsCount: (count: number) => string;
  showList: string;
  hideList: string;
  nothing: string;
  /** Shown beside a decision that was confirmed in the game. */
  checkedBadge: (date: string) => string;
  /** What a row without a place says: no console command takes the player there. */
  unplacedHint: string;
  /** The overview's line: how many places wait to be looked at in the game. */
  toCheck: (count: number) => string;
  /** The overview's line for a place that was not fine. */
  notFineLine: (place: string) => string;
  /** Opens the list on the patch page. */
  openList: string;
}

const plural = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

const en: GameCheckTexts = {
  title: "Check in the game",
  intro:
    "Nothing a patch writes is proven until you have stood there in the game. Copy a command, press the ~ key in the game to open the console, paste it, and look. Then say whether it was fine.",
  summary: (total, fine, notFine) =>
    `${fine} of ${plural(total, "place", "places")} checked${notFine > 0 ? `, ${notFine} not fine` : ""}`,
  offer: "The patch is written. Take a look in the game and tick what you find.",
  did: (kind, count) => {
    switch (kind) {
      case "hidden":
        return `${plural(count, "object hidden", "objects hidden")} where mods collide`;
      case "doors":
        return `${plural(count, "door", "doors")} merged or hidden where doors were stacked`;
      case "moved":
        return `${plural(count, "object", "objects")} moved a little`;
      case "restored":
        return `${plural(count, "object", "objects")} of the game brought back`;
      case "pathsRepaired":
        return `${plural(count, "path", "paths")} repaired`;
      case "pathsBuilt":
        return `paths built for ${plural(count, "object", "objects")}`;
      case "pathsEdited":
        return `${plural(count, "path edit", "path edits")} by hand`;
      case "doorPaths":
        return `${plural(count, "path", "paths")} re-attached to the door that is kept`;
    }
  },
  look: (kind) => {
    switch (kind) {
      case "hidden":
        return "Nothing flickers or clips any more, and nothing that should be there is missing.";
      case "doors":
        return "Walk a character through the door: it opens once and leads where it should, and back.";
      case "moved":
        return "The object stands clear of what it collided with, and nothing floats or sinks.";
      case "restored":
        return "The game's own object is back, for example the stone bridge, and it looks right.";
      case "pathsRepaired":
        return "Characters can walk across where the objects were hidden: stand in the way and watch someone pass.";
      case "pathsBuilt":
        return "Characters can reach and walk through the new objects; they do not stop at them.";
      case "pathsEdited":
        return "Characters walk the connection you drew, and nobody gets stuck at its ends.";
      case "doorPaths":
        return "A character can reach the kept door and use it.";
    }
  },
  before: (kind, count) => {
    switch (kind) {
      case "hidden":
        return `${plural(count, "object", "objects")} overlapped`;
      case "doors":
        return "Doors stood on top of each other";
      case "moved":
        return "The object clipped or floated";
      case "restored":
        return "A mod had changed the game's object";
      case "pathsRepaired":
        return "Characters stopped at the gap";
      case "pathsBuilt":
        return "No paths there: characters stood still or walked through";
      case "pathsEdited":
        return "A gap in the paths";
      case "doorPaths":
        return "Characters aimed for a door that is gone";
    }
  },
  after: (kind) => {
    switch (kind) {
      case "hidden":
        return "One of them remains";
      case "doors":
        return "One door, one way through";
      case "moved":
        return "It stands where it belongs";
      case "restored":
        return "The game's version is back";
      case "pathsRepaired":
        return "Characters walk through";
      case "pathsBuilt":
        return "Characters find their way";
      case "pathsEdited":
        return "Your connection is walked";
      case "doorPaths":
        return "They use the door that is kept";
    }
  },
  beforeLabel: "Before",
  afterLabel: "After",
  inGame: "In the game:",
  copy: "Copy",
  copyHint: "Copy the console command",
  fine: "Fine",
  notFine: "Not fine",
  noteLabel: "Note",
  notePlaceholder: "What did you see? (optional)",
  save: "Save",
  checkedOn: (date) => `Checked in the game on ${date}`,
  stale: (date) => `Checked on ${date}, but the patch changed here since: look again`,
  notFineHeading: (place) => `Not fine in the game: ${place}`,
  notFineAt: (date) => `Marked on ${date}`,
  takeBack: "Take the change back",
  takeBackHint: (decisions) =>
    `Un-ticks ${plural(decisions, "decision", "decisions")} that make the change here. Write the patch again afterwards.`,
  lookAgain: "Look again",
  lookAgainHint: "Forgets the result, so that you can check this place once more",
  decisionsCount: (count) => plural(count, "decision", "decisions"),
  showList: "Show the list",
  hideList: "Hide the list",
  nothing: "Nothing to look at: the patch changes no place that can be visited.",
  checkedBadge: (date) => `checked in the game on ${date}`,
  unplacedHint:
    "These objects are hidden on their own and are not tied to a place, so no console command takes you there. Look at them in the 3D view of the place they stand in.",
  toCheck: (count) => `${plural(count, "place", "places")} to check in the game`,
  notFineLine: (place) => `Not fine in the game: ${place}`,
  openList: "Open the list",
};

const de: GameCheckTexts = {
  title: "Im Spiel prüfen",
  intro:
    "Nichts, was ein Patch schreibt, ist bewiesen, bis du im Spiel dort gestanden hast. Kopiere einen Befehl, öffne im Spiel mit der Taste ^ oder ~ die Konsole, füge ihn ein und schau hin. Sag dann, ob es gepasst hat.",
  summary: (total, fine, notFine) =>
    `${fine} von ${total} ${total === 1 ? "Ort" : "Orten"} geprüft${notFine > 0 ? `, ${notFine} passt nicht` : ""}`,
  offer: "Der Patch ist geschrieben. Schau im Spiel nach und hake ab, was du findest.",
  did: (kind, count) => {
    switch (kind) {
      case "hidden":
        return `${count === 1 ? "1 Objekt" : `${count} Objekte`} versteckt, wo Mods sich überschneiden`;
      case "doors":
        return `${count === 1 ? "1 Tür" : `${count} Türen`} zusammengelegt oder versteckt, wo Türen übereinander standen`;
      case "moved":
        return `${count === 1 ? "1 Objekt" : `${count} Objekte`} ein Stück verschoben`;
      case "restored":
        return `${count === 1 ? "1 Objekt" : `${count} Objekte`} des Spiels zurückgeholt`;
      case "pathsRepaired":
        return `${count === 1 ? "1 Weg" : `${count} Wege`} repariert`;
      case "pathsBuilt":
        return `Wege für ${count === 1 ? "1 Objekt" : `${count} Objekte`} gebaut`;
      case "pathsEdited":
        return `${count === 1 ? "1 Wegänderung" : `${count} Wegänderungen`} von Hand`;
      case "doorPaths":
        return `${count === 1 ? "1 Weg" : `${count} Wege`} an die behaltene Tür gehängt`;
    }
  },
  look: (kind) => {
    switch (kind) {
      case "hidden":
        return "Nichts flackert oder ragt mehr ineinander, und nichts fehlt, was da sein soll.";
      case "doors":
        return "Lauf mit einer Figur durch die Tür: sie öffnet sich einmal und führt dorthin, wohin sie soll, und zurück.";
      case "moved":
        return "Das Objekt steht frei von dem, womit es kollidierte, und nichts schwebt oder versinkt.";
      case "restored":
        return "Das Objekt des Spiels ist wieder da, zum Beispiel die Steinbrücke, und sieht richtig aus.";
      case "pathsRepaired":
        return "Figuren können dort gehen, wo Objekte versteckt wurden: stell dich in den Weg und sieh, ob jemand vorbeikommt.";
      case "pathsBuilt":
        return "Figuren erreichen die neuen Objekte und gehen hindurch; sie bleiben nicht davor stehen.";
      case "pathsEdited":
        return "Figuren gehen die Verbindung, die du gezogen hast, und niemand bleibt an ihren Enden hängen.";
      case "doorPaths":
        return "Eine Figur erreicht die behaltene Tür und benutzt sie.";
    }
  },
  before: (kind, count) => {
    switch (kind) {
      case "hidden":
        return count === 1 ? "1 Objekt überschnitt sich" : `${count} Objekte überschnitten sich`;
      case "doors":
        return "Türen standen übereinander";
      case "moved":
        return "Das Objekt ragte hinein oder schwebte";
      case "restored":
        return "Eine Mod hatte das Objekt des Spiels verändert";
      case "pathsRepaired":
        return "Figuren blieben an der Lücke stehen";
      case "pathsBuilt":
        return "Keine Wege dort: Figuren standen still oder liefen hindurch";
      case "pathsEdited":
        return "Eine Lücke in den Wegen";
      case "doorPaths":
        return "Figuren steuerten eine Tür an, die es nicht mehr gibt";
    }
  },
  after: (kind) => {
    switch (kind) {
      case "hidden":
        return "Eines davon bleibt";
      case "doors":
        return "Eine Tür, ein Weg hindurch";
      case "moved":
        return "Es steht, wo es hingehört";
      case "restored":
        return "Die Version des Spiels ist zurück";
      case "pathsRepaired":
        return "Figuren gehen hindurch";
      case "pathsBuilt":
        return "Figuren finden ihren Weg";
      case "pathsEdited":
        return "Deine Verbindung wird gegangen";
      case "doorPaths":
        return "Sie benutzen die behaltene Tür";
    }
  },
  beforeLabel: "Vorher",
  afterLabel: "Nachher",
  inGame: "Im Spiel:",
  copy: "Kopieren",
  copyHint: "Den Konsolenbefehl kopieren",
  fine: "Passt",
  notFine: "Passt nicht",
  noteLabel: "Notiz",
  notePlaceholder: "Was hast du gesehen? (optional)",
  save: "Speichern",
  checkedOn: (date) => `Am ${date} im Spiel geprüft`,
  stale: (date) =>
    `Am ${date} geprüft, aber der Patch hat sich hier seitdem geändert: schau noch einmal`,
  notFineHeading: (place) => `Im Spiel passt es nicht: ${place}`,
  notFineAt: (date) => `Am ${date} markiert`,
  takeBack: "Änderung zurücknehmen",
  takeBackHint: (decisions) =>
    `Nimmt bei ${decisions === 1 ? "1 Entscheidung" : `${decisions} Entscheidungen`}, die hier etwas ändern, das Häkchen weg. Schreibe den Patch danach neu.`,
  lookAgain: "Noch einmal ansehen",
  lookAgainHint: "Vergisst das Ergebnis, damit du den Ort noch einmal prüfen kannst",
  decisionsCount: (count) => (count === 1 ? "1 Entscheidung" : `${count} Entscheidungen`),
  showList: "Liste zeigen",
  hideList: "Liste verbergen",
  nothing: "Nichts anzusehen: der Patch ändert keinen Ort, den man besuchen kann.",
  checkedBadge: (date) => `am ${date} im Spiel geprüft`,
  unplacedHint:
    "Diese Objekte sind für sich versteckt und an keinen Ort gebunden, deshalb führt kein Konsolenbefehl dorthin. Sieh sie dir in der 3D-Ansicht des Ortes an, an dem sie stehen.",
  toCheck: (count) => `${count === 1 ? "1 Ort" : `${count} Orte`} im Spiel zu prüfen`,
  notFineLine: (place) => `Im Spiel passt es nicht: ${place}`,
  openList: "Liste öffnen",
};

export const gameCheckTexts: Record<Lang, GameCheckTexts> = { en, de };

/** A day as the user reads it, in the language of the app. */
export function dayOf(at: number, lang: Lang): string {
  return new Date(at).toLocaleDateString(lang === "de" ? "de-DE" : "en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}
