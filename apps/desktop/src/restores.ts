// Objects of the game brought back as an earlier version had them (ADR
// 0117).
//
// A mod that swaps the game's stone bridge for a wooden one, or switches
// the game's wall off, changes an object of the game. Another mod's parts
// may stand on the game's version. A decision can take back the version
// the game would use without that mod: kept among the patch's choices
// under its own key prefix, `restore:<plugin>|<localId>`, its value a small
// JSON text naming the plugin whose version comes back, with what the
// views need to draw it (its model and where it stands). The plugin of
// moves writes it (`restore` of a move); Base Object Swapper reads none of
// these keys.

import type { AreaObject, AreaObjects } from "./generated/area-objects";
import type {
  MapPassage,
  ObjectMove,
  ObjectRef,
  PassageGameObject,
  TakenBack,
} from "./generated/rendered-report";
import { matchKey, type PatchChoices } from "./patch.ts";

/** The prefix of a version taken back among the choices. */
const RESTORE = "restore:";

/** One object's earlier version, as kept among the choices. */
export interface Restore {
  /** The plugin whose version comes back, by file name. */
  from: string;
  /** The plugin whose change is taken back (the one the game uses now), by file name. */
  by: string;
  /** What the version places, by its internal name. */
  name: string;
  /** Its model, below the data directory; empty where it has none to draw. */
  model: string;
  /** Whether that version switches the object off. */
  off: boolean;
  /** Where it stands, in whole game units. */
  at: [number, number, number];
  /** How it is turned about the x, y and z axes, in thousandths of a radian. */
  rot: [number, number, number];
  /** Its size relative to its base, in thousandths. */
  scale: number;
  /** Where the object stands now, in whole game units; null where it is switched off. */
  now: [number, number, number] | null;
  /** The interior cell it stands in, by its editor ID; null outside. */
  cell: string | null;
}

/** A restore's key among the choices. */
export const restoreKey = (object: ObjectRef) => `${RESTORE}${object.plugin}|${object.localId}`;

/** Whether a choice key is a restore's. */
export const isRestoreKey = (key: string) => key.startsWith(RESTORE);

/** The object a restore's key names. */
export function objectOfRestoreKey(key: string): ObjectRef | null {
  const bar = key.lastIndexOf("|");
  const localId = Number(key.slice(bar + 1));
  return bar <= RESTORE.length || !Number.isInteger(localId)
    ? null
    : { plugin: key.slice(RESTORE.length, bar), localId };
}

const triple = (value: unknown): [number, number, number] | null => {
  if (!Array.isArray(value) || value.length !== 3) {
    return null;
  }
  const numbers = value.map((each) =>
    typeof each === "number" && Number.isFinite(each) ? Math.round(each) : Number.NaN,
  );
  return numbers.some(Number.isNaN) ? null : (numbers as [number, number, number]);
};

function parseRestore(value: string | null): Restore | null {
  if (value === null) {
    return null;
  }
  try {
    const raw = JSON.parse(value) as Partial<Record<keyof Restore, unknown>>;
    const text = (field: unknown) => (typeof field === "string" ? field : "");
    const at = triple(raw.at);
    const rot = triple(raw.rot) ?? [0, 0, 0];
    if (text(raw.from) === "" || at === null) {
      return null;
    }
    return {
      from: text(raw.from),
      by: text(raw.by),
      name: text(raw.name),
      model: text(raw.model),
      off: raw.off === true,
      at,
      rot,
      scale:
        typeof raw.scale === "number" && Number.isFinite(raw.scale) ? Math.round(raw.scale) : 1000,
      now: triple(raw.now),
      cell: typeof raw.cell === "string" ? raw.cell : null,
    };
  } catch {
    return null;
  }
}

const cache = new WeakMap<PatchChoices, Map<string, { object: ObjectRef; restore: Restore }>>();

/** Every version taken back among the choices, by the object's {@link matchKey}. */
export function restoresOf(
  choices: PatchChoices,
): Map<string, { object: ObjectRef; restore: Restore }> {
  const known = cache.get(choices);
  if (known !== undefined) {
    return known;
  }
  const found = new Map<string, { object: ObjectRef; restore: Restore }>();
  for (const [key, value] of Object.entries(choices)) {
    if (!isRestoreKey(key)) {
      continue;
    }
    const bar = key.lastIndexOf("|");
    const localId = Number(key.slice(bar + 1));
    const restore = parseRestore(value);
    if (bar <= RESTORE.length || !Number.isInteger(localId) || restore === null) {
      continue;
    }
    const object = { plugin: key.slice(RESTORE.length, bar), localId };
    found.set(matchKey(object), { object, restore });
  }
  cache.set(choices, found);
  return found;
}

/** The version taken back of one object, if one is. */
export function restoreOf(choices: PatchChoices, object: ObjectRef): Restore | null {
  return restoresOf(choices).get(matchKey(object))?.restore ?? null;
}

/** The choices with the versions of `changes` taken back; null keeps the version the game uses. */
export function withRestores(
  choices: PatchChoices,
  changes: { object: ObjectRef; restore: Restore | null }[],
): PatchChoices {
  const next = { ...choices };
  for (const { object, restore } of changes) {
    // Any spelling of the plugin goes.
    for (const key of Object.keys(next)) {
      if (isRestoreKey(key) && key.toLowerCase() === restoreKey(object).toLowerCase()) {
        delete next[key];
      }
    }
    if (restore !== null) {
      next[restoreKey(object)] = JSON.stringify(restore);
    }
  }
  return next;
}

/** A version a passage names, as a decision keeps it. */
export function restoreFrom(
  game: PassageGameObject,
  back: TakenBack,
  cell: string | null,
): Restore {
  return {
    from: back.plugin,
    by: game.winner,
    name: back.name,
    model: back.model ?? "",
    off: back.off,
    at: [...back.position],
    rot: [...back.rotation],
    scale: back.scale,
    now: game.now === null || game.now === undefined ? null : [...game.now],
    cell,
  };
}

/** Which version of a passage a decision keeps: one side's, or the game's. */
export type PassageKeep = 0 | 1 | "game";

/** The interior cell of a passage, by its editor ID; null outside. */
export const cellOf = (passage: MapPassage) =>
  passage.location.type === "interior" ? passage.location.cell : null;

/**
 * The versions that keeping `keep` of `passage` takes back. For one side:
 * the objects of the game the other side changed that the kept side's parts
 * stand on, hang from or are set into, that stand in the kept side's way,
 * or that are the other side's parts themselves, as the game would have them without the other side. For the
 * game's version: every object of the game either side changed, as the
 * game has it without both. An object of the game the other side switched
 * off nearby, that nothing of the kept side needs, stays as it is unless
 * the game's version is kept.
 */
export function passageRestores(
  passage: MapPassage,
  keep: PassageKeep,
): { object: ObjectRef; restore: Restore; game: PassageGameObject }[] {
  const games = passage.game ?? [];
  if (games.length === 0) {
    return [];
  }
  const cell = cellOf(passage);
  return games.flatMap((game) => {
    const back = keep === "game" ? game.original : game.keep[keep];
    const needed =
      keep === "game" ||
      game.reliedOn[keep] ||
      (game.inTheWay?.[keep] ?? false) ||
      (passage.parts[keep === 0 ? 1 : 0] ?? []).some(
        (part) => matchKey(part.object) === matchKey(game.object),
      );
    return back === null || back === undefined || !needed
      ? []
      : [{ object: game.object, restore: restoreFrom(game, back, cell), game }];
  });
}

/** The choices with every version a passage could take back put back to the game's use. */
export function withoutPassageRestores(choices: PatchChoices, passage: MapPassage): PatchChoices {
  return withRestores(
    choices,
    (passage.game ?? []).map((game) => ({ object: game.object, restore: null })),
  );
}

/** Whether the versions of `keep` are what `choices` take back in `passage`. */
export function takesBack(choices: PatchChoices, passage: MapPassage, keep: PassageKeep): boolean {
  const wanted = passageRestores(passage, keep);
  return (
    wanted.length > 0 &&
    wanted.every(({ object, restore }) => restoreOf(choices, object)?.from === restore.from)
  );
}

/** The moves of the plugin of moves for the versions taken back, merged into `moves`. */
export function withRestoreMoves(moves: ObjectMove[], choices: PatchChoices): ObjectMove[] {
  const restores = restoresOf(choices);
  if (restores.size === 0) {
    return moves;
  }
  const merged = moves.map((move) => {
    const found = restores.get(matchKey(move.object));
    return found === undefined ? move : { ...move, restore: found.restore.from };
  });
  const moved = new Set(moves.map((move) => matchKey(move.object)));
  for (const [key, { object, restore }] of restores) {
    if (!moved.has(key)) {
      merged.push({
        object,
        cell: restore.cell,
        from: restore.now ?? restore.at,
        offset: [0, 0, 0],
        turn: 0,
        restore: restore.from,
      });
    }
  }
  return merged.sort((a, b) => matchKey(a.object).localeCompare(matchKey(b.object)));
}

/**
 * The objects of `area` as the versions taken back draw them, by the
 * object's {@link matchKey}: each in its earlier version's model and pose,
 * those whose earlier version is switched off left out, and those the game
 * now leaves switched off added where they stand within the area.
 */
export function areaWithRestores(
  area: AreaObjects,
  restores: ReadonlyMap<string, { object: ObjectRef; restore: Restore }>,
): AreaObjects {
  if (restores.size === 0) {
    return area;
  }
  const drawn = (object: AreaObject, restore: Restore): AreaObject => ({
    ...object,
    plugin: restore.from,
    model: restore.model === "" ? object.model : restore.model,
    position: [...restore.at],
    rotation: restore.rot.map((value) => value / 1000) as [number, number, number],
    scale: restore.scale / 1000,
    game: null,
  });
  const seen = new Set<string>();
  const objects: AreaObject[] = [];
  for (const object of area.objects) {
    const key = matchKey(object.id);
    const found = restores.get(key);
    if (found === undefined) {
      objects.push(object);
      continue;
    }
    seen.add(key);
    if (!found.restore.off) {
      objects.push(drawn(object, found.restore));
    }
  }
  const [cx, cy] = area.centre;
  for (const [key, { object, restore }] of restores) {
    const [x, y] = restore.at;
    if (
      seen.has(key) ||
      restore.off ||
      restore.model === "" ||
      Math.max(Math.abs(x - cx), Math.abs(y - cy)) > area.radius
    ) {
      continue;
    }
    objects.push(
      drawn(
        {
          id: object,
          plugin: restore.from,
          model: restore.model,
          position: [x, y, restore.at[2]],
          rotation: [0, 0, 0],
          scale: 1,
          name: restore.name,
        },
        restore,
      ),
    );
  }
  return { ...area, objects };
}

/**
 * Whether a decision made without asking, such as Step by step's
 * automatic mode, may keep `keep` of a passage. Keeping one side's version
 * may: it brings back only what that side stands on and the other side's
 * own changes there ({@link passageRestores}), which is what keeping it
 * means. The game's version is never chosen without the user: it gives up
 * both mods' work at the place.
 */
export function mayKeepWithoutAsking(keep: PassageKeep | null): boolean {
  return keep !== "game";
}
