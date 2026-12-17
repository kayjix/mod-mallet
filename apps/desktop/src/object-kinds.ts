// What a placed object is, for the badges of the 3D views (ADR 0095): a
// place where characters sit, lean, sleep or work, a marker, an effect, a
// light, a door, a plant, or any other object. Told from the model's path
// and the action places the engine found (ADR 0069), as far as they tell;
// a badge counts, it decides nothing. Pure, so that a test can run it.

/** What a placed object is, as the badges count it. */
export type ObjectKind =
  | "object"
  | "door"
  | "light"
  | "effect"
  | "marker"
  | "person"
  | "sit"
  | "lean"
  | "sleep"
  | "work"
  | "plant";

/** The order the badges stand in: what is built first, what goes along last. */
export const OBJECT_KINDS: readonly ObjectKind[] = [
  "object",
  "door",
  "light",
  "sit",
  "lean",
  "sleep",
  "work",
  "plant",
  "effect",
  "marker",
  "person",
];

/** The kinds of action places (ADR 0069), as the engine names them. */
export type ActionKind =
  | "sit"
  | "lean"
  | "sleep"
  | "chop-wood"
  | "mine"
  | "smith"
  | "craft"
  | "cook"
  | "pray"
  | "work"
  | "stand"
  | "other";

const EFFECTS = /(^|[\\/])(effects|fx)[\\/]/i;
const LIGHTS =
  /(^|[\\/])lights?[\\/]|lantern|candle|torch|brazier|chandelier|sconce|lamp(post)?\b|firepit/i;
const DOORS = /door/i;
const NOT_DOORS = /outdoor/i;
const FLORA = /(^|[\\/])(trees|plants|flora|grass)[\\/]/i;

/** The badge an action place's kind counts under; null for one that stands for no badge of its own. */
export function kindOfAction(kind: ActionKind): ObjectKind | null {
  switch (kind) {
    case "sit":
    case "lean":
    case "sleep":
      return kind;
    case "chop-wood":
    case "mine":
    case "smith":
    case "craft":
    case "cook":
    case "work":
      return "work";
    default:
      return null;
  }
}

/**
 * What an object with `model` is: `action` is the kind of action place it
 * is, if the engine found it to be one. An object with nothing to draw is
 * a marker; `drawn` false says its model has nothing to draw, as fire and
 * smoke have.
 */
export function kindOf(model: string, action: ActionKind | null = null, drawn = true): ObjectKind {
  const fromAction = action === null ? null : kindOfAction(action);
  if (fromAction !== null) {
    return fromAction;
  }
  if (model === "") {
    return "marker";
  }
  if (EFFECTS.test(model) || !drawn) {
    return "effect";
  }
  if (LIGHTS.test(model)) {
    return "light";
  }
  if (DOORS.test(model) && !NOT_DOORS.test(model)) {
    return "door";
  }
  if (FLORA.test(model)) {
    return "plant";
  }
  return "object";
}

/** How many of `objects` are of each kind, in the badges' order, kinds with none left out. */
export function countKinds<T>(
  objects: readonly T[],
  kind: (object: T) => ObjectKind,
): { kind: ObjectKind; count: number }[] {
  const counts = new Map<ObjectKind, number>();
  for (const object of objects) {
    const found = kind(object);
    counts.set(found, (counts.get(found) ?? 0) + 1);
  }
  return OBJECT_KINDS.flatMap((found) => {
    const count = counts.get(found) ?? 0;
    return count === 0 ? [] : [{ kind: found, count }];
  });
}
