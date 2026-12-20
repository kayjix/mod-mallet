// Paths characters walk on over objects a decision would hide (ADR 0050,
// ADR 0051). Hiding an object takes away what characters stand on, but not
// the paths they follow over it. Before a keep choice, an item toggle or
// the bulk hides objects, the window asks which of them carry paths the
// game uses, once per place and object, and warns.

import { useCallback, useEffect, useState } from "react";
import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import { type WalkQuery, walkedOn } from "./walk-query";
import "./walkways.css";

export interface WalkTexts {
  /** How many pieces of path, as the finding counts them. */
  pieces: (count: number) => string;
  /** The warning on one object or a few. */
  warning: (count: number) => string;
  /** What keeping a side does to the other side's parts characters walk on. */
  keepWarning: (count: number) => string;
  /** The names and numbers behind the warning, for its (i). */
  keepDetails: (loser: string, names: string, triangles: number) => string;
  hideAnyway: (loser: string, count: number) => string;
  /** On the collisions page: hiding one side of a spot. */
  spotWarning: (names: string, mod: string, triangles: number) => string;
  pickedWalked: (name: string, triangles: number) => string;
  legend: string;
  doubtfulTitle: (count: number) => string;
}

const en: WalkTexts = {
  pieces: (count) => (count === 1 ? "1 piece of path" : `${count} pieces of path`),
  warning: (count) =>
    `Characters walk on this (${en.pieces(count)}). Hiding it leaves them walking on thin air or stuck.`,
  keepWarning: (count) =>
    `Characters walk on ${count === 1 ? "this part" : "these parts"} of the other side, so ${count === 1 ? "it stays" : "they stay"}.`,
  keepDetails: (loser, names, triangles) =>
    `${names} of ${loser} (${en.pieces(triangles)}). Hidden, characters would walk on thin air or get stuck. Keep this side or both, or hide anyway if nobody needs to walk there.`,
  hideAnyway: (loser, count) =>
    count === 1
      ? `Hide the part of ${loser} anyway, though characters walk on it`
      : `Hide the ${count} parts of ${loser} anyway, though characters walk on some`,
  spotWarning: (names, mod, triangles) =>
    `Characters walk on ${names} of ${mod} (${en.pieces(triangles)}). Hiding it leaves them walking on thin air or stuck. Keep it or both, or hide it knowingly if nobody needs to walk there.`,
  pickedWalked: (name, triangles) =>
    `${name} is hidden now, though characters walk on it (${en.pieces(triangles)}): they walk on thin air there or get stuck. A second click shows it again.`,
  legend: "characters walk on it",
  doubtfulTitle: (count) =>
    count === 1
      ? "Left open because characters walk on what would go:"
      : `${count} places left open because characters walk on what would go:`,
};

const de: WalkTexts = {
  pieces: (count) => (count === 1 ? "1 Wegstück" : `${count} Wegstücke`),
  warning: (count) =>
    `Hier laufen Figuren (${de.pieces(count)}). Versteckt, laufen sie durch die Luft oder bleiben hängen.`,
  keepWarning: (count) =>
    `Figuren laufen über ${count === 1 ? "dieses Teil" : "diese Teile"} der anderen Seite, darum ${count === 1 ? "bleibt es" : "bleiben sie"}.`,
  keepDetails: (loser, names, triangles) =>
    `${names} von ${loser} (${de.pieces(triangles)}). Versteckt, liefen Figuren durch die Luft oder blieben hängen. Behalte diese Seite oder beide, oder blende trotzdem aus, wenn dort niemand laufen muss.`,
  hideAnyway: (loser, count) =>
    count === 1
      ? `Das Teil von ${loser} trotzdem ausblenden, obwohl Figuren darauf laufen`
      : `Die ${count} Teile von ${loser} trotzdem ausblenden, obwohl Figuren auf manchen laufen`,
  spotWarning: (names, mod, triangles) =>
    `Figuren laufen über ${names} von ${mod} (${de.pieces(triangles)}). Versteckt, laufen sie durch die Luft oder bleiben hängen. Behalte es oder beide, oder blende es bewusst aus, wenn dort niemand laufen muss.`,
  pickedWalked: (name, triangles) =>
    `${name} ist jetzt ausgeblendet, obwohl Figuren darauf laufen (${de.pieces(triangles)}): Dort laufen sie durch die Luft oder bleiben hängen. Ein zweiter Klick zeigt es wieder.`,
  legend: "darauf laufen Figuren",
  doubtfulTitle: (count) =>
    count === 1
      ? "Offen gelassen, weil Figuren auf dem laufen, was weg würde:"
      : `${count} Bereiche offen gelassen, weil Figuren auf dem laufen, was weg würde:`,
};

export const walkTexts: Record<Lang, WalkTexts> = { en, de };

/** The walkway texts in the window's language. */
export function useWalkTexts(): WalkTexts {
  return walkTexts[useSession().lang];
}

export { type WalkQuery, walkedOn };

/** What {@link useWalkedState} knows: the pieces of path, still asking, or not readable. */
export interface WalkState {
  /** The pieces of path on the objects by key; null while asking and where it failed. */
  walked: Map<string, number> | null;
  /** Whether the lookup failed: nothing is known, so nothing may be hidden on its word. */
  failed: boolean;
  /** Asks again. */
  retry: () => void;
}

/**
 * The pieces of path on `objects` by key, for the parts named by `key`;
 * `walked` is null while asking, and `failed` says where the setup could
 * not be read (a failed lookup is never an empty map).
 */
export function useWalkedState(
  key: string,
  place: string | null,
  centre: [number, number] | null,
  objects: WalkQuery[],
): WalkState {
  const { api } = useSession();
  const [found, setFound] = useState<{
    key: string;
    walked: Map<string, number> | null;
  } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const retry = useCallback(() => {
    setFound(null);
    setAttempt((count) => count + 1);
  }, []);
  const objectsNow = objects;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the objects are compared by `key`.
  useEffect(() => {
    if (place === null || objectsNow.length === 0) {
      setFound({ key, walked: new Map() });
      return;
    }
    let outdated = false;
    walkedOn(api, place, centre, objectsNow)
      .then((walked) => {
        if (!outdated) {
          setFound({ key, walked });
        }
      })
      .catch(() => {
        if (!outdated) {
          setFound({ key, walked: null });
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, key, place, attempt]);
  const mine = found !== null && found.key === key ? found : null;
  return { walked: mine?.walked ?? null, failed: mine !== null && mine.walked === null, retry };
}

/** The outline of the path sign, in a box 24 units wide: a dashed path. */
export const PATH_TRACK = "M8 19 C8 13 16 12 16 5";

/** The sign's colour: yellow (Okabe–Ito), with a dark rim and path. */
export const PATH_COLOUR = "#f0e442";

/** A path sign: a dashed winding path on a yellow disc, told apart by its shape. */
export function PathIcon() {
  return (
    <svg className="path-icon" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="10.5" />
      <path d={PATH_TRACK} />
    </svg>
  );
}

/** The path sign beside one object's name, with how many pieces of path lie on it. */
export function PathMark({ triangles }: { triangles: number }) {
  const w = useWalkTexts();
  const text = w.warning(triangles);
  return (
    <span className="path-mark" title={text}>
      <PathIcon />
      {triangles}
      <span className="visually-hidden">{text}</span>
    </span>
  );
}

/** Draws the path sign centred on `x`, `y` in a 2D context, `size` pixels wide. */
export function drawPathSign(
  context: CanvasRenderingContext2D,
  x: number,
  y: number,
  size: number,
) {
  const scale = size / 24;
  context.save();
  context.translate(x - size / 2, y - size / 2);
  context.scale(scale, scale);
  context.beginPath();
  context.arc(12, 12, 10.5, 0, Math.PI * 2);
  context.fillStyle = PATH_COLOUR;
  context.fill();
  context.lineWidth = 2;
  context.strokeStyle = "#1b1b1b";
  context.stroke();
  context.setLineDash([3, 2.5]);
  context.lineWidth = 2.4;
  context.lineCap = "round";
  context.stroke(new Path2D(PATH_TRACK));
  context.restore();
}
