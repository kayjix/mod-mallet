// What the game uses of the paths characters walk on over objects, asked
// of the engine: once per place and object, and failing where the setup
// could not be read, never as "nobody walks here".

import type { Api } from "./api";
import type { ObjectRef } from "./generated/rendered-report";
import { CELL } from "./map-places.ts";
import { objectKey } from "./object-key.ts";

/** An object to ask about, with where it stands if known (game units). */
export interface WalkQuery {
  id: ObjectRef;
  position?: [number, number, number] | null;
}

/**
 * How far apart the points asked from lie, in game units: the engine looks
 * one cell around a point, so each object lies well within its square's.
 */
const SQUARE = CELL;

/** What is known of each object, asked once per place and object; a failed asking is not kept. */
const asked = new Map<string, Promise<number>>();

/**
 * How many pieces of path the game uses lie on each of `objects`, by
 * `objectKey`, in the worldspace `place` (outside, `centre` for objects
 * without a position) or the interior cell `place` (`centre` null). Objects
 * without paths count 0. Asked once per place and object for the window's
 * life, in as few calls as the objects' squares allow. Rejects where the
 * setup could not be read for any of them: "nobody walks here" is only said
 * where it is known.
 */
export async function walkedOn(
  api: Api,
  place: string,
  centre: [number, number] | null,
  objects: WalkQuery[],
): Promise<Map<string, number>> {
  const keyOf = (object: WalkQuery) => `${place}|${objectKey(object.id.plugin, object.id.localId)}`;
  // The objects not asked about yet, by the square their point lies in.
  const squares = new Map<string, { at: [number, number] | null; objects: WalkQuery[] }>();
  for (const object of objects) {
    if (asked.has(keyOf(object))) {
      continue;
    }
    const point: [number, number] | null =
      centre === null
        ? null
        : object.position != null
          ? [object.position[0], object.position[1]]
          : centre;
    const square: [number, number] | null =
      point === null ? null : [Math.floor(point[0] / SQUARE), Math.floor(point[1] / SQUARE)];
    const name = square === null ? "inside" : square.join(",");
    const entry = squares.get(name) ?? {
      at: square === null ? null : [(square[0] + 0.5) * SQUARE, (square[1] + 0.5) * SQUARE],
      objects: [],
    };
    if (!entry.objects.some((other) => keyOf(other) === keyOf(object))) {
      entry.objects.push(object);
    }
    squares.set(name, entry);
  }
  for (const { at, objects: these } of squares.values()) {
    const answer = api
      .hiddenWalkways(
        place,
        at?.[0] ?? null,
        at?.[1] ?? null,
        these.map(({ id }) => ({ plugin: id.plugin, localId: id.localId })),
      )
      .then((found) => {
        if (found === null) {
          throw new Error("the setup could not be read");
        }
        const triangles = new Map<string, number>();
        for (const walkway of found.walkways) {
          // A version another plugin replaces does no harm.
          if (walkway.used) {
            const key = objectKey(walkway.object.plugin, walkway.object.localId);
            triangles.set(key, (triangles.get(key) ?? 0) + walkway.triangles);
          }
        }
        return triangles;
      });
    for (const object of these) {
      const key = keyOf(object);
      asked.set(
        key,
        answer
          .then((triangles) => triangles.get(objectKey(object.id.plugin, object.id.localId)) ?? 0)
          .catch((error: unknown) => {
            // Not known: asked again next time.
            asked.delete(key);
            throw error;
          }),
      );
    }
  }
  const answers = await Promise.allSettled(
    objects.map((object) => asked.get(keyOf(object)) ?? Promise.resolve(0)),
  );
  const result = new Map<string, number>();
  let failure: unknown = null;
  for (const [index, answer] of answers.entries()) {
    const object = objects[index];
    if (object === undefined) {
      continue;
    }
    if (answer.status === "rejected") {
      failure = answer.reason;
    } else if (answer.value > 0) {
      result.set(objectKey(object.id.plugin, object.id.localId), answer.value);
    }
  }
  if (failure !== null) {
    throw failure instanceof Error ? failure : new Error(String(failure));
  }
  return result;
}
