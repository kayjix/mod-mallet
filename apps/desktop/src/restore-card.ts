// What the card says about bringing an object of the game back (ADR 0117,
// 3d-interaction book, "Rules of the restore panel"). Pure, so that a script
// can test it: the readable names, the gist line, the count of objects
// touched, the two choices, and which way the game's version of a model was
// decided.

import type { AreaObject } from "./generated/area-objects";

/** The file name of a model without its folders; the whole text where it has none. */
export function fileName(model: string): string {
  return model.split(/[\\/]/).pop() ?? model;
}

/**
 * A model's file name as words a person can read: the folders and the
 * extension go, underscores and camel case split ("bridge01.nif" reads
 * "bridge 01"). Empty where the model is empty.
 */
export function readableModel(model: string): string {
  const base = fileName(model).replace(/\.[a-z0-9]{1,4}$/i, "");
  return base
    .replace(/[_\-.]+/g, " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/([A-Za-z])(\d)/g, "$1 $2")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

/** A plugin as a mod's name reads: without its extension. */
export function modOfPlugin(plugin: string): string {
  return plugin.replace(/\.(esp|esm|esl)$/i, "");
}

/** One object in the details of the panel: what a person reads, and what it is in the view. */
export interface RestoreEntry {
  id: AreaObject["id"];
  /** The model's file name, else the object's own name: never an editor id where a file exists. */
  name: string;
  /** The mod it belongs to. */
  mod: string;
  /** Where it stands, to light it in the view where the view does not hold it. */
  at: readonly number[];
}

/** An object as an entry of the details. */
export function entryOf(object: AreaObject): RestoreEntry {
  return {
    id: object.id,
    name: object.model !== "" ? fileName(object.model) : (object.name ?? "?"),
    mod: modOfPlugin(object.plugin),
    at: object.position,
  };
}

/** What a put-back does, as the panel names it. */
export interface RestoreGist {
  /** Whether the mod swapped the object's model, or only moved or switched it. */
  kind: "swapped" | "moved";
  /** The game's model, as words. */
  game: string;
  /** The mod's model, as words. */
  mod: string;
  /** The mod's name. */
  modName: string;
}

const sameModel = (a: string, b: string) => fileName(a).toLowerCase() === fileName(b).toLowerCase();

/** The gist of putting `object` back to `gameModel`; null where the game has no model to name. */
export function gistOf(object: AreaObject, gameModel: string): RestoreGist | null {
  const game = readableModel(gameModel);
  if (game === "") {
    return null;
  }
  return {
    kind: object.model === "" || sameModel(object.model, gameModel) ? "moved" : "swapped",
    game,
    mod: readableModel(object.model),
    modName: modOfPlugin(object.plugin),
  };
}

/** The objects a put-back touches, each once: what comes back and what of the mod goes. */
export function touchedEntries(
  back: readonly AreaObject[],
  hide: readonly AreaObject[],
): { back: RestoreEntry[]; hide: RestoreEntry[]; count: number } {
  const seen = new Set<string>();
  const take = (objects: readonly AreaObject[]) => {
    const out: RestoreEntry[] = [];
    for (const object of objects) {
      const key = `${object.id.plugin.toLowerCase()}|${object.id.localId}`;
      if (!seen.has(key)) {
        seen.add(key);
        out.push(entryOf(object));
      }
    }
    return out;
  };
  const backEntries = take(back);
  const hideEntries = take(hide);
  return { back: backEntries, hide: hideEntries, count: backEntries.length + hideEntries.length };
}

/** The wand levels the panel offers, the default first: with what stands on it, then the object alone. */
export const RESTORE_CHOICES: readonly [2, 1] = [2, 1];

/** Which of the two choices the wand's level stands for; null where it is a wider level the toolbar set. */
export function choiceOfLevel(level: number): 1 | 2 | null {
  return level === 1 ? 1 : level === 2 ? 2 : null;
}

/** How the game's version of a model came to be the one in use. */
export type VersionDecision = "user" | "load-order" | "open" | "only" | "unknown";

/**
 * Who decided which version of a model the game shows: you (a remembered
 * choice for the model, or every duel over its files decided), the load order
 * (several versions and no decision asked), or still open (a duel over its
 * files nobody decided), or unknown where no version is fully in the game
 * (`inGameKnown` false). `duels` holds for each duel over the model's files
 * whether it is decided.
 */
export function versionDecision(
  versions: number,
  chosenHere: boolean,
  duels: readonly { decided: boolean }[],
  inGameKnown = true,
): VersionDecision {
  if (!inGameKnown) {
    return "unknown";
  }
  if (chosenHere) {
    return "user";
  }
  if (duels.some((duel) => !duel.decided)) {
    return "open";
  }
  if (duels.length > 0) {
    return "user";
  }
  return versions > 1 ? "load-order" : "only";
}
