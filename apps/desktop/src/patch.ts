// The patch's choice of objects, shared by the patch view, the task list
// and the collisions' worklist.
//
// For each collision the user picks the mod whose objects disappear: for
// the whole finding at once, or spot by spot where one spot needs another
// answer than the rest. The choices are made in Collisions and kept in
// the settings of the game; until there are any, they start from the
// patch that is installed. The patch page lists them by pair of mods and
// turns them into a patch (ADR 0048).

// With its ending, so that the tests of the patch logic run it in Node.
import { isCollision } from "./arrange.ts";
import { isGamePlugin, isTheGamesOwn } from "./game-plugins.ts";
import type {
  MapSpot,
  ObjectRef,
  PatchPart,
  RenderedFinding,
  RenderedReport,
  SpotPart,
} from "./generated/rendered-report";

/**
 * The chosen mod per collision finding (by its id) or per spot (by
 * {@link spotKey}); null keeps both. A spot's own choice wins over its
 * finding's.
 */
export type PatchChoices = Record<string, string | null>;

/** One spot of a collision with what of it can be hidden. */
export interface PairSpot {
  key: string;
  parts: SpotPart[];
}

/** One collision finding with what can be hidden of it, side by side. */
export interface Pair {
  id: string;
  headline: string;
  /** The two mods, by the names the mod manager shows for them. */
  mods: [string, string];
  /** The two plugins, each with the objects of it that can be hidden. */
  sides: { plugin: string; objects: ObjectRef[] }[];
  /** The plugin suggested for hiding, if any. */
  suggested: string | null;
  /** Its spots that name their objects. */
  spots: PairSpot[];
}

/** The prefix of a spot's own choice among the {@link PatchChoices}. */
const SPOT = "spot:";

/**
 * The prefix of a spot's choice that keeps one object there and hides the
 * others, whichever plugin they are of: stacked doors merged into one
 * (ADR 0067). The value names the kept object.
 */
const KEEP = "keep:";

/** The choice of a spot that keeps `object` and hides the rest there. */
export const keepChoice = (object: ObjectRef) => `${KEEP}${object.plugin}|${object.localId}`;

/** The object a spot's choice keeps, if it is a {@link keepChoice}. */
export function keptBy(decided: string | null | undefined): ObjectRef | null {
  if (typeof decided !== "string" || !decided.startsWith(KEEP)) {
    return null;
  }
  const bar = decided.lastIndexOf("|");
  const localId = Number(decided.slice(bar + 1));
  return bar > KEEP.length && Number.isInteger(localId)
    ? { plugin: decided.slice(KEEP.length, bar), localId }
    : null;
}

/**
 * The prefix of an object hidden on its own, outside any collision (or
 * besides it); the value is the plugin that placed it.
 */
const OBJECT = "object:";

/** An object's identity among the choices, when it is hidden on its own. */
export const objectChoiceKey = (object: ObjectRef) => `${OBJECT}${object.plugin}|${object.localId}`;

/** The objects hidden on their own. */
export function freeObjects(choices: PatchChoices): ObjectRef[] {
  return Object.entries(choices).flatMap(([key, plugin]) => {
    if (!key.startsWith(OBJECT) || plugin === null) {
      return [];
    }
    const localId = Number(key.slice(key.lastIndexOf("|") + 1));
    return Number.isInteger(localId) ? [{ plugin, localId }] : [];
  });
}

/**
 * The choices with one object hidden on its own, or shown again. Showing
 * one again is kept as a choice of its own (null), so that the installed
 * patch, read again at the next start, does not hide it once more.
 */
export function chooseObject(
  choices: PatchChoices,
  object: ObjectRef,
  hide: boolean,
): PatchChoices {
  const next = withoutObjectKeys(choices, new Set([matchKey(object)]));
  next[objectChoiceKey(object)] = hide ? object.plugin : null;
  return next;
}

/** The choices without any choice of these objects on their own, hidden or shown again. */
export function forgetObjects(choices: PatchChoices, objects: ObjectRef[]): PatchChoices {
  return withoutObjectKeys(choices, new Set(objects.map(matchKey)));
}

/** The choices without any key of these objects hidden on their own, in any spelling. */
export function withoutObjectKeys(choices: PatchChoices, wanted: Set<string>): PatchChoices {
  const next: PatchChoices = {};
  for (const [key, value] of Object.entries(choices)) {
    const own = objectOfKey(key);
    if (own === undefined || !wanted.has(matchKey(own))) {
      next[key] = value;
    }
  }
  return next;
}

/** The object a choice key names when it is one hidden on its own (or shown again). */
function objectOfKey(key: string): ObjectRef | undefined {
  if (!key.startsWith(OBJECT)) {
    return undefined;
  }
  const bar = key.lastIndexOf("|");
  const localId = Number(key.slice(bar + 1));
  return bar > OBJECT.length && Number.isInteger(localId)
    ? { plugin: key.slice(OBJECT.length, bar), localId }
    : undefined;
}

/**
 * The installed patch's choices with the user's own kept ones over them.
 * An object the user hid or showed again replaces the installed choice of
 * the same object in any spelling of its plugin.
 */
export function mergeChoices(installed: PatchChoices, own: PatchChoices): PatchChoices {
  const mine = new Set(
    Object.keys(own).flatMap((key) => {
      const object = objectOfKey(key);
      return object === undefined ? [] : [matchKey(object)];
    }),
  );
  return { ...withoutObjectKeys(installed, mine), ...own };
}

/**
 * A spot's identity among the choices: the objects in it, which do not
 * depend on the load order (ADR 0007); null for a spot that names none.
 */
export function spotKey(spot: MapSpot): string | null {
  const parts = spot.parts ?? [];
  return parts.length === 0
    ? null
    : `${SPOT}${spot.finding}|${signatureOf(parts.map((part) => part.object))}`;
}

/** The pair of one collision finding, from its spots; null if nothing in it can be hidden. */
export function pairFor(
  id: string,
  headline: string,
  found: MapSpot[],
  mods: [string, string] = ["", ""],
): Pair | null {
  const sides = new Map<string, ObjectRef[]>();
  const votes = new Map<string, number>();
  const spots: PairSpot[] = [];
  for (const spot of found) {
    const key = spotKey(spot);
    if (key !== null) {
      spots.push({ key, parts: spot.parts ?? [] });
    }
    for (const part of spot.parts ?? []) {
      const { plugin } = part;
      sides.set(plugin, [
        ...(sides.get(plugin) ?? []),
        ...(goesWithSide(part) ? [part.object] : []),
      ]);
      if (part.suggested) {
        votes.set(plugin, (votes.get(plugin) ?? 0) + 1);
      }
    }
  }
  if (sides.size === 0) {
    return null;
  }
  const suggested = [...votes.entries()].sort((x, y) => y[1] - x[1])[0]?.[0] ?? null;
  return {
    id,
    headline,
    mods,
    sides: [...sides.entries()].map(([plugin, objects]) => ({ plugin, objects })),
    suggested,
    spots,
  };
}

export function pairsOf(report: RenderedReport, ignored: Set<string>): Pair[] {
  const spots = new Map<string, MapSpot[]>();
  for (const spot of report.map.spots) {
    spots.set(spot.finding, [...(spots.get(spot.finding) ?? []), spot]);
  }
  return report.findings
    .filter((rendered) => isCollision(rendered) && !ignored.has(rendered.finding.id))
    .flatMap((rendered) => {
      const pair = pairFor(
        rendered.finding.id,
        rendered.headline,
        spots.get(rendered.finding.id) ?? [],
        modsOf(rendered),
      );
      return pair === null ? [] : [pair];
    });
}

/** One object as a text, for comparing. */
export function keyOf(object: ObjectRef): string {
  return `${object.plugin}:${object.localId}`;
}

/**
 * One object as a text to match by: plugin names are compared without
 * regard to case, as the game does (the installed patch writes them in
 * lower case).
 */
export function matchKey(object: ObjectRef): string {
  return keyOf(object).toLowerCase();
}

/** Whether two references name the same placed object. */
export function sameObject(a: ObjectRef, b: ObjectRef): boolean {
  return matchKey(a) === matchKey(b);
}

/**
 * The choices without objects hidden on their own that a collision names
 * under another spelling of the plugin: an earlier reading of the
 * installed patch made them, and the collision's own choice covers them.
 */
export function withoutMisspelt(choices: PatchChoices, pairs: Pair[]): PatchChoices {
  const named = new Map<string, string>();
  for (const part of pairs.flatMap((pair) => pair.spots.flatMap((spot) => spot.parts))) {
    named.set(matchKey(part.object), part.object.plugin);
  }
  const next: PatchChoices = {};
  for (const [key, value] of Object.entries(choices)) {
    const object = freeObjects({ [key]: value })[0];
    const spelt = object === undefined ? undefined : named.get(matchKey(object));
    if (object !== undefined && spelt !== undefined && spelt !== object.plugin) {
      continue;
    }
    next[key] = value;
  }
  return next;
}

/** A text that is the same for the same choice of objects, in any order. */
export function signatureOf(objects: ObjectRef[]): string {
  return [...new Set(objects.map(keyOf))].sort().join(",");
}

/** The objects hidden on their own, by {@link matchKey}, once per set of choices. */
const freeKeys = new WeakMap<PatchChoices, Set<string>>();

function freeKeysOf(choices: PatchChoices): Set<string> {
  let found = freeKeys.get(choices);
  if (found === undefined) {
    found = new Set(freeObjects(choices).map(matchKey));
    freeKeys.set(choices, found);
  }
  return found;
}

/**
 * What is decided for a spot, read the way a person looks at the screen
 * (rule R6 of the map collisions book): the choice of the spot, unless
 * hiding by hand has made it untrue. A spot decided "keep both" with one
 * side's parts hidden since reads as that side going (when every part of
 * it that may go is hidden), else as undefined, "custom": not one decision
 * any more, with what differs shown in its parts. A spot decided against
 * one plugin, with the other side's parts hidden by hand in part, reads
 * the same way; both sides gone entirely stays the decision (the game's
 * version of a passage is made so). {@link choiceAt} stays what the patch
 * does: hiding follows it, never this.
 */
export function decisionAt(
  choices: PatchChoices,
  finding: string,
  key: string | null,
  parts: SpotPart[] = [],
): string | null | undefined {
  const chosen = choiceAt(choices, finding, key, parts);
  if (chosen === undefined || parts.length === 0 || keptBy(chosen) !== null) {
    return chosen;
  }
  const free = freeKeysOf(choices);
  const standing = standingKeysOf(choices);
  const effect = new Set(hiddenAt(parts, chosen, standing).map(matchKey));
  const sides = new Map<string, { plugin: string; candidates: number; hidden: number }>();
  for (const part of parts) {
    const match = matchKey(part.object);
    if (!goesWithSide(part) || standing.has(match)) {
      continue;
    }
    const plugin = part.plugin.toLowerCase();
    const side = sides.get(plugin) ?? { plugin: part.plugin, candidates: 0, hidden: 0 };
    side.candidates += 1;
    side.hidden += free.has(match) || effect.has(match) ? 1 : 0;
    sides.set(plugin, side);
  }
  const gone = (side: { candidates: number; hidden: number }) =>
    side.candidates > 0 && side.hidden === side.candidates;
  const against = chosen === null ? null : chosen.toLowerCase();
  const touched = [...sides.entries()].filter(([, side]) => side.hidden > 0);
  const untrue =
    against === null
      ? touched.length > 0
      : touched.some(([plugin, side]) => plugin !== against && !gone(side));
  if (!untrue) {
    return chosen;
  }
  const [only] = touched;
  return touched.length === 1 && only !== undefined && gone(only[1]) ? only[1].plugin : undefined;
}

/**
 * What the choices of a spot (or its finding) say, and what hiding on its
 * own makes of it where they say nothing: the plugin whose objects go,
 * null to keep both, undefined while nothing is decided. This is what the
 * patch DOES at the spot, what is hidden follows it; what a person is told
 * of the spot is {@link decisionAt}, which reads it against what is
 * hidden in fact (rule R6).
 */
export function choiceAt(
  choices: PatchChoices,
  finding: string,
  key: string | null,
  parts: SpotPart[] = [],
): string | null | undefined {
  if (key !== null && key in choices) {
    return choices[key] ?? null;
  }
  if (finding in choices) {
    return choices[finding] ?? null;
  }
  if (parts.length > 0) {
    const free = freeKeysOf(choices);
    const standing = standingKeysOf(choices);
    const hidden = parts.filter((part) => free.has(matchKey(part.object)));
    const shown = parts.filter((part) => !free.has(matchKey(part.object)));
    const [first] = hidden;
    // All parts of one plugin (names compared without regard to case) that
    // the patch may hide are hidden or stand on purpose: that plugin goes
    // here (rule R2 of the map collisions book).
    if (first !== undefined) {
      const plugin = first.plugin.toLowerCase();
      if (
        hidden.every((part) => part.plugin.toLowerCase() === plugin) &&
        shown.every(
          (part) =>
            part.plugin.toLowerCase() !== plugin ||
            !goesWithSide(part) ||
            standing.has(matchKey(part.object)),
        )
      ) {
        return first.plugin;
      }
    }
    // All parts but one hidden, of whichever plugins: that one is kept.
    const [kept] = shown;
    if (hidden.length > 0 && shown.length === 1 && kept !== undefined) {
      return keepChoice(kept.object);
    }
  }
  return undefined;
}

const standingKeys = new WeakMap<PatchChoices, Set<string>>();

/**
 * The objects shown again on purpose (their own choice is null), by
 * {@link matchKey}. A passage's decision marks this way the parts of the
 * side given up that the game relies on and that therefore stay.
 */
export function standingKeysOf(choices: PatchChoices): Set<string> {
  const cached = standingKeys.get(choices);
  if (cached !== undefined) {
    return cached;
  }
  const found = new Set<string>();
  standingKeys.set(choices, found);
  for (const [key, value] of Object.entries(choices)) {
    const object = value === null ? objectOfKey(key) : undefined;
    if (object !== undefined) {
      found.add(matchKey(object));
    }
  }
  return found;
}

/** The choices with `plugin` chosen for a whole finding, its spots' own choices dropped. */
export function chooseFinding(
  choices: PatchChoices,
  pair: Pair,
  plugin: string | null,
): PatchChoices {
  const next: PatchChoices = { ...choices, [pair.id]: plugin };
  for (const spot of pair.spots) {
    delete next[spot.key];
  }
  return next;
}

/** The choices with `plugin` chosen for one spot. */
export function chooseSpot(
  choices: PatchChoices,
  key: string,
  plugin: string | null,
): PatchChoices {
  return { ...choices, [key]: plugin };
}

/**
 * The choices with `plugin` chosen for one spot by the user: the parts of
 * that mod that stood on purpose there (a passage's, rule R3) are hidden
 * with it, as a mark of standing would keep them shown otherwise.
 */
export function chooseSpotHiding(
  choices: PatchChoices,
  key: string,
  parts: SpotPart[],
  plugin: string | null,
): PatchChoices {
  const standing = standingKeysOf(choices);
  const hiding =
    plugin === null
      ? []
      : hiddenAt(parts, plugin).filter((object) => standing.has(matchKey(object)));
  return chooseSpot(withoutObjectKeys(choices, new Set(hiding.map(matchKey))), key, plugin);
}

/** The choices without a spot's own choice: it follows its finding again. */
export function undecideSpot(choices: PatchChoices, key: string): PatchChoices {
  const next = { ...choices };
  delete next[key];
  return next;
}

/**
 * Of the spots `keys`, those where choosing `plugin` would hide one of
 * `held` (by {@link matchKey}): a spot's choice hides every part of that
 * plugin there that may be hidden, so a part that must stay keeps its
 * spot from being decided.
 */
export function spotsHiding(
  spots: Map<string, MapSpot[]>,
  keys: readonly string[],
  plugin: string,
  held: ReadonlySet<string>,
): Set<string> {
  const found = new Set<string>();
  if (held.size === 0) {
    return found;
  }
  const wanted = new Set(keys);
  for (const list of spots.values()) {
    for (const spot of list) {
      const key = spotKey(spot);
      if (
        key !== null &&
        wanted.has(key) &&
        hiddenAt(spot.parts ?? [], plugin).some((object) => held.has(matchKey(object)))
      ) {
        found.add(key);
      }
    }
  }
  return found;
}

/** The objects of a spot that hiding `plugin` there takes away. */
export function hiddenAt(
  parts: SpotPart[],
  plugin: string | null,
  /** Objects that stand on purpose ({@link standingKeysOf}): a choice never hides them. */
  standing: ReadonlySet<string> = NOTHING,
): ObjectRef[] {
  const kept = keptBy(plugin);
  const stays = (part: SpotPart) => standing.has(matchKey(part.object));
  if (kept !== null) {
    return parts
      .filter((part) => part.hideable && matchKey(part.object) !== matchKey(kept) && !stays(part))
      .map((part) => part.object);
  }
  return parts
    .filter(
      (part) => goesWithSide(part) && plugin !== null && part.plugin === plugin && !stays(part),
    )
    .map((part) => part.object);
}

const NOTHING: ReadonlySet<string> = new Set();

/**
 * Whether a part is an object of the game that counts as a mod's because
 * the mod moved or swapped it: its record is the game's, its side the mod's.
 */
export function isChangedGameObject(part: SpotPart): boolean {
  return isTheGamesOwn(part.object) && !isGamePlugin(part.plugin);
}

/**
 * Whether a part goes when its side is hidden at a spot, in a pair or a
 * passage: the scan lets it be hidden, and it is not an object of the
 * game that the side's mod moved or swapped. Hiding that would take it
 * from the game, not from the mod.
 */
export function goesWithSide(part: SpotPart): boolean {
  return part.hideable && !isChangedGameObject(part);
}

/**
 * The choices the installed patch stands for: per collision, the side of
 * which it hides the most objects, and per spot where the patch hides
 * something else there.
 */
export function choicesOf(
  pairs: Pair[],
  installed: Set<string>,
  installedObjects: ObjectRef[] = [],
): PatchChoices {
  const choices: PatchChoices = {};
  // What no collision names was hidden on its own.
  const named = new Set(
    pairs.flatMap((pair) =>
      pair.spots.flatMap((spot) => spot.parts.map((part) => matchKey(part.object))),
    ),
  );
  for (const object of installedObjects) {
    if (!named.has(matchKey(object))) {
      choices[objectChoiceKey(object)] = object.plugin;
    }
  }
  const hiddenSide = (sides: { plugin: string; objects: ObjectRef[] }[]) => {
    let best: { plugin: string; hidden: number } | null = null;
    for (const side of sides) {
      const hidden = side.objects.filter((object) => installed.has(matchKey(object))).length;
      if (hidden > 0 && (best === null || hidden > best.hidden)) {
        best = { plugin: side.plugin, hidden };
      }
    }
    return best?.plugin ?? null;
  };
  for (const pair of pairs) {
    const whole = hiddenSide(pair.sides);
    if (whole === null) {
      continue;
    }
    choices[pair.id] = whole;
    for (const spot of pair.spots) {
      const plugins = [...new Set(spot.parts.map((part) => part.plugin))];
      const here = hiddenSide(
        plugins.map((plugin) => ({ plugin, objects: hiddenAt(spot.parts, plugin) })),
      );
      if (here !== whole) {
        choices[spot.key] = here;
      }
    }
  }
  return choices;
}

/**
 * Calls `visit` with what each choice hides: the plugin whose objects go,
 * the plugin of the pair it was decided against (null for objects hidden
 * on their own), and the objects.
 */
function eachHidden(
  pairs: Pair[],
  choices: PatchChoices,
  visit: (plugin: string, against: string | null, objects: ObjectRef[]) => void,
) {
  const standing = standingKeysOf(choices);
  for (const pair of pairs) {
    const whole = choices[pair.id] ?? null;
    const against = (plugin: string) =>
      pair.sides.find((side) => side.plugin !== plugin)?.plugin ?? null;
    if (pair.spots.length === 0) {
      const side = pair.sides.find((side) => side.plugin === whole);
      if (side !== undefined) {
        visit(side.plugin, against(side.plugin), side.objects);
      }
      continue;
    }
    for (const spot of pair.spots) {
      const plugin = spot.key in choices ? (choices[spot.key] ?? null) : whole;
      const kept = keptBy(plugin);
      if (kept !== null) {
        const byPlugin = new Map<string, ObjectRef[]>();
        for (const object of hiddenAt(spot.parts, plugin, standing)) {
          byPlugin.set(object.plugin, [...(byPlugin.get(object.plugin) ?? []), object]);
        }
        for (const [loser, objects] of byPlugin) {
          visit(loser, loser === kept.plugin ? null : kept.plugin, objects);
        }
      } else if (plugin !== null) {
        visit(plugin, against(plugin), hiddenAt(spot.parts, plugin, standing));
      }
    }
  }
  for (const object of freeObjects(choices)) {
    visit(object.plugin, null, [object]);
  }
}

/** The objects hidden by a choice, each once. */
export function objectsOf(pairs: Pair[], choices: PatchChoices): ObjectRef[] {
  const found = new Map<string, ObjectRef>();
  eachHidden(pairs, choices, (_plugin, _against, objects) => {
    for (const object of objects) {
      found.set(matchKey(object), object);
    }
  });
  return [...found.values()];
}

/** The name of the patch, until the patch page lets the user choose one. */
export const PATCH_NAME = "Mod Mallet Patch";

/**
 * The choices as the parts of a patch (ADR 0053): per plugin whose objects
 * go and the plugin they were decided against, or none for objects hidden
 * on their own. Each object once per part; parts in a fixed order.
 */
export function partsOf(pairs: Pair[], choices: PatchChoices): PatchPart[] {
  const parts = new Map<string, { part: PatchPart; keys: Set<string> }>();
  eachHidden(pairs, choices, (plugin, against, objects) => {
    const id = `${plugin}\u0000${against ?? ""}`;
    let entry = parts.get(id);
    if (entry === undefined) {
      entry = { part: { plugin, against, objects: [] }, keys: new Set() };
      parts.set(id, entry);
    }
    for (const object of objects) {
      const key = matchKey(object);
      if (!entry.keys.has(key)) {
        entry.keys.add(key);
        entry.part.objects.push(object);
      }
    }
  });
  return [...parts.entries()]
    .filter(([, entry]) => entry.part.objects.length > 0)
    .sort(([x], [y]) => x.localeCompare(y))
    .map(([, entry]) => entry.part);
}

/** What the choices hide, by {@link matchKey}, from the spots of the collisions. */
const hiddenCache = new WeakMap<PatchChoices, Set<string>>();

export function hiddenKeysOf(spots: Map<string, MapSpot[]>, choices: PatchChoices): Set<string> {
  const known = hiddenCache.get(choices);
  if (known !== undefined) {
    return known;
  }
  const found = new Set(freeObjects(choices).map(matchKey));
  const standing = standingKeysOf(choices);
  for (const [finding, list] of spots) {
    for (const spot of list) {
      const parts = spot.parts ?? [];
      const decided = choiceAt(choices, finding, spotKey(spot), parts);
      if (typeof decided === "string") {
        for (const object of hiddenAt(parts, decided, standing)) {
          found.add(matchKey(object));
        }
      }
    }
  }
  hiddenCache.set(choices, found);
  return found;
}

/**
 * The choices with `objects` shown again, however they were hidden: on
 * their own, or at a spot whose choice hides them (that spot then keeps
 * both).
 */
export function revealObjects(
  choices: PatchChoices,
  spots: Map<string, MapSpot[]>,
  objects: ObjectRef[],
): PatchChoices {
  const wanted = new Set(objects.map(matchKey));
  const next = withoutObjectKeys(choices, wanted);
  // Shown again on purpose: kept, so the installed patch does not hide them again.
  for (const object of objects) {
    next[objectChoiceKey(object)] = null;
  }
  for (const [finding, list] of spots) {
    for (const spot of list) {
      const key = spotKey(spot);
      const parts = spot.parts ?? [];
      const decided = key === null ? undefined : choiceAt(next, finding, key, parts);
      if (key === null || typeof decided !== "string") {
        continue;
      }
      const hiddenHere = hiddenAt(parts, decided);
      if (hiddenHere.some((object) => wanted.has(matchKey(object)))) {
        next[key] = null;
        // A spot that kept one object: the others it hid stay hidden.
        if (keptBy(decided) !== null) {
          for (const object of hiddenHere.filter((other) => !wanted.has(matchKey(other)))) {
            next[objectChoiceKey(object)] = object.plugin;
          }
        }
      }
    }
  }
  return next;
}

/** The objects of the patch in the game, by key. */
export function installedKeys(report: RenderedReport): Set<string> {
  return new Set((report.installedPatch?.objects ?? []).map(matchKey));
}

/**
 * The two mods a collision finding is about, by the names the mod manager
 * shows; a contained plugin names them as the plugin and its container.
 */
function modsOf(rendered: RenderedFinding): [string, string] {
  const { args } = rendered.finding;
  const name = (value: string | number | undefined) => (value === undefined ? "" : String(value));
  return [name(args.first ?? args.plugin), name(args.second ?? args.container)];
}

/** What was decided about one pair of mods, over all its collision findings. */
export interface PairDecision {
  /** The two mods, in a fixed order. */
  mods: [string, string];
  /** The collision findings about the two. */
  pairs: Pair[];
  /**
   * What was decided for the pair as a whole, per finding decided so: the
   * plugin whose objects go, or null to keep both. Empty if only spots
   * were decided.
   */
  wholes: (string | null)[];
  /** The keys of the spots decided on their own. */
  spots: string[];
  /** The objects the decisions about the pair hide. */
  hidden: ObjectRef[];
}

/** The choices without the objects hidden on their own. */
function withoutFreeObjects(choices: PatchChoices): PatchChoices {
  return Object.fromEntries(Object.entries(choices).filter(([key]) => !key.startsWith(OBJECT)));
}

/**
 * The decisions, one per pair of mods that has any, in the order of the
 * mods' names.
 */
export function decisionsOf(pairs: Pair[], choices: PatchChoices): PairDecision[] {
  const byMods = new Map<string, Pair[]>();
  for (const pair of pairs) {
    const key = [...pair.mods].sort().join("\u0000");
    byMods.set(key, [...(byMods.get(key) ?? []), pair]);
  }
  const collisionChoices = withoutFreeObjects(choices);
  const decisions: PairDecision[] = [];
  for (const group of byMods.values()) {
    const wholes = group
      .filter((pair) => pair.id in choices)
      .map((pair) => choices[pair.id] ?? null);
    const spots = group.flatMap((pair) =>
      pair.spots.filter((spot) => spot.key in choices).map((spot) => spot.key),
    );
    const first = group[0];
    if (first === undefined || (wholes.length === 0 && spots.length === 0)) {
      continue;
    }
    const [a, b] = [...first.mods].sort();
    decisions.push({
      mods: [a ?? "", b ?? ""],
      pairs: group,
      wholes,
      spots,
      hidden: objectsOf(group, collisionChoices),
    });
  }
  return decisions.sort((x, y) => x.mods.join(" ").localeCompare(y.mods.join(" ")));
}

/** The spots of collisions nothing is decided for yet, and in how many pairs of mods. */
export function openSpots(pairs: Pair[], choices: PatchChoices): { keys: string[]; pairs: number } {
  const keys: string[] = [];
  const open = new Set<string>();
  for (const pair of pairs) {
    for (const spot of pair.spots) {
      if (decisionAt(choices, pair.id, spot.key, spot.parts) === undefined) {
        keys.push(spot.key);
        open.add([...pair.mods].sort().join("\u0000"));
      }
    }
  }
  return { keys, pairs: open.size };
}

/** The spots of a report by their key among the choices. */
export function spotsByKey(report: RenderedReport): Map<string, MapSpot> {
  const found = new Map<string, MapSpot>();
  for (const spot of report.map.spots) {
    const key = spotKey(spot);
    if (key !== null) {
      found.set(key, spot);
    }
  }
  return found;
}

/**
 * The prefix of a pin among the choices: a spot the user marked to solve
 * later by hand. A pin is no decision; the patch reads none.
 */
const PIN = "pin:";

/**
 * The marker after the prefix of a second entry that says a pin was set on
 * a spot that was already decided: "look again later". Such a pin stays
 * until the user takes it off (ADR 0050).
 */
const LOOK_AGAIN = "~";

/** The spots pinned to solve later, by their keys (see {@link spotKey}). */
export function pinsOf(choices: PatchChoices): Set<string> {
  return new Set(
    Object.keys(choices)
      .filter((key) => key.startsWith(PIN) && !key.startsWith(`${PIN}${LOOK_AGAIN}`))
      .map((key) => key.slice(PIN.length)),
  );
}

/** The pinned spots whose pin was set to look at them again, though decided. */
export function lookAgainOf(choices: PatchChoices): Set<string> {
  const prefix = `${PIN}${LOOK_AGAIN}`;
  return new Set(
    Object.keys(choices)
      .filter((key) => key.startsWith(prefix))
      .map((key) => key.slice(prefix.length)),
  );
}

/**
 * The choices with the spots `keys` pinned, or no longer. With `lookAgain`
 * the pin is for a spot that is decided already and stays until it is taken
 * off.
 */
export function setPins(
  choices: PatchChoices,
  keys: string[],
  pinned: boolean,
  lookAgain = false,
): PatchChoices {
  const next = { ...choices };
  for (const key of keys) {
    if (pinned) {
      next[`${PIN}${key}`] = "pinned";
      if (lookAgain) {
        next[`${PIN}${LOOK_AGAIN}${key}`] = "pinned";
      }
    } else {
      delete next[`${PIN}${key}`];
      delete next[`${PIN}${LOOK_AGAIN}${key}`];
    }
  }
  return next;
}

/**
 * The choices without the pins of spots that are decided now: a pin is
 * there to find a spot again, and a decided spot needs it no more. Also
 * says how many were cleared.
 */
export function withoutDecidedPins(
  choices: PatchChoices,
  spots: Map<string, MapSpot[]>,
): { choices: PatchChoices; cleared: number } {
  const lookAgain = lookAgainOf(choices);
  const pinned = new Set([...pinsOf(choices)].filter((key) => !lookAgain.has(key)));
  if (pinned.size === 0) {
    return { choices, cleared: 0 };
  }
  const decided: string[] = [];
  for (const [finding, list] of spots) {
    for (const spot of list) {
      const key = spotKey(spot);
      if (key !== null && pinned.has(key)) {
        if (decisionAt(choices, finding, key, spot.parts ?? []) !== undefined) {
          decided.push(key);
        }
      }
    }
  }
  return decided.length === 0
    ? { choices, cleared: 0 }
    : { choices: setPins(choices, decided, false), cleared: decided.length };
}
