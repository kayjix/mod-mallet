// What stands on a moved object goes with it (the harbour rule): a place
// to sit or work, a marker or a character whose move was never recorded
// (the move was made before that was the rule, or while a model was not
// read yet) is moved by the engine when the patch is written. The views
// ask the engine for the same moves, so that they draw what the patch
// will do: the icons stand on the deck where the boat now is, and the ways
// lead there. A thing with a move of its own keeps it.

import type { RefObject } from "react";
import { useEffect, useMemo, useState } from "react";
import type { Api } from "./api";
import type { AreaLayer } from "./area-layer";
import type { ObjectMove } from "./generated/rendered-report";
import { type Move, objectMovesOf } from "./moves.ts";
import { matchKey, type PatchChoices } from "./patch.ts";

/** How far beyond what a view shows a move still counts as in it, in game units. */
export const AROUND_VIEW = 2048;

/** The part of the world a view shows. */
export interface ShownArea {
  world: string;
  centre: readonly [number, number];
  radius: number;
}

/** The decided moves outside that lie in or near `area`: what the engine is asked about. */
export function movesNear(choices: PatchChoices, area: ShownArea): ObjectMove[] {
  const reach = area.radius + AROUND_VIEW;
  return objectMovesOf(choices).filter(
    (move) =>
      move.cell == null &&
      Math.abs(move.from[0] - area.centre[0]) <= reach &&
      Math.abs(move.from[1] - area.centre[1]) <= reach,
  );
}

/**
 * The moves the ways of an area are asked with: outside those in or near
 * it, inside those of the cell.
 */
export function movesForWays(
  choices: PatchChoices,
  area: ShownArea,
  interior: boolean,
): ObjectMove[] {
  if (!interior) {
    return movesNear(choices, area);
  }
  const cell = area.world.toLowerCase();
  return objectMovesOf(choices).filter((move) => move.cell?.toLowerCase() === cell);
}

/** The engine's moves as the views draw them, by the object's key. */
export function alongMoves(found: readonly ObjectMove[]): Map<string, Move> {
  return new Map(
    found.map((move) => [
      matchKey(move.object),
      {
        dx: move.offset[0] ?? 0,
        dy: move.offset[1] ?? 0,
        dz: move.offset[2] ?? 0,
        rz: move.turn,
        at: [move.from[0] ?? 0, move.from[1] ?? 0, move.from[2] ?? 0],
        cell: move.cell ?? null,
      },
    ]),
  );
}

/** The decided moves with those of what goes along; a move of its own wins. */
export function withAlong(
  decided: ReadonlyMap<string, Move>,
  along: ReadonlyMap<string, Move>,
): Map<string, Move> {
  return along.size === 0 ? new Map(decided) : new Map([...along, ...decided]);
}

const NONE: Map<string, Move> = new Map();

/**
 * What the engine answered, by world and moves, so that every view of a
 * place asks once. A failed call is not kept: the next ask tries again.
 */
const answers = new Map<string, Promise<ObjectMove[] | null>>();

/** The engine's moves, or null when it could not be asked (unknown, not "nothing goes along"). */
function ask(api: Api, world: string, moves: ObjectMove[]): Promise<ObjectMove[] | null> {
  const key = `${world}|${JSON.stringify(moves)}`;
  let found = answers.get(key);
  if (found === undefined) {
    const asked: Promise<ObjectMove[] | null> = api.carriedMoves(world, moves).catch(() => {
      if (answers.get(key) === asked) {
        answers.delete(key);
      }
      return null;
    });
    found = asked;
    answers.set(key, found);
    // A few answers are enough: the moves change with every step of the user.
    if (answers.size > 24) {
      const first = answers.keys().next().value;
      if (first !== undefined) {
        answers.delete(first);
      }
    }
  }
  return found;
}

/**
 * The moves of what stands on the objects the choices move in the area
 * `layer` shows and has no move of its own, by the object's key: empty
 * inside, while the engine is asked, and where nothing was left behind.
 */
export function useCarriedAlong(
  api: Api,
  layer: RefObject<AreaLayer | null>,
  interior: boolean,
  choices: PatchChoices,
): Map<string, Move> {
  const [area, setArea] = useState<ShownArea | null>(null);
  useEffect(() => {
    const current = layer.current;
    if (current === null || interior) {
      return;
    }
    const tell = () => {
      const shown = current.area;
      setArea((before) =>
        shown === null
          ? null
          : before !== null &&
              before.world === shown.world &&
              before.centre[0] === shown.centre[0] &&
              before.centre[1] === shown.centre[1] &&
              before.radius === shown.radius
            ? before
            : {
                world: shown.world,
                centre: [shown.centre[0], shown.centre[1]],
                radius: shown.radius,
              },
      );
    };
    tell();
    return current.watch(tell);
  }, [layer, interior]);
  const near = useMemo(
    () => (area === null || interior ? [] : movesNear(choices, area)),
    [choices, area, interior],
  );
  const key = area === null || near.length === 0 ? "" : `${area.world}|${JSON.stringify(near)}`;
  const [found, setFound] = useState<{ key: string; moves: Map<string, Move> } | null>(null);
  // A failed question is asked again a few times; until it answers nothing is drawn as carried.
  const [attempt, setAttempt] = useState({ key: "", n: 0 });
  // biome-ignore lint/correctness/useExhaustiveDependencies: the world and the moves are compared by `key`.
  useEffect(() => {
    if (key === "" || area === null) {
      return;
    }
    let current = true;
    let retry: number | undefined;
    const tried = attempt.key === key ? attempt.n : 0;
    void ask(api, area.world, near).then((moves) => {
      if (!current) {
        return;
      }
      if (moves !== null) {
        setFound({ key, moves: alongMoves(moves) });
      } else if (tried < 3) {
        retry = window.setTimeout(() => setAttempt({ key, n: tried + 1 }), 2000 * (tried + 1));
      }
    });
    return () => {
      current = false;
      window.clearTimeout(retry);
    };
  }, [api, key, attempt]);
  return key !== "" && found?.key === key ? found.moves : NONE;
}
