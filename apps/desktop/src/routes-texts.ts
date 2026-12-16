// Texts of the ways characters walk, as the paths mode shows them in the
// 3D views (ADR 0106).

import type { Lang } from "./i18n";
import type { RouteStyle } from "./routes-view";

export interface RoutesTexts {
  title: string;
  /** One line that says what a way is. */
  explain: string;
  reading: string;
  failed: string;
  nothing: string;
  /** What the ways of each style lead to. */
  styles: Record<RouteStyle, string>;
  /** A number of ways. */
  count: (count: number) => string;
  longer: string;
  broken: string;
  added: string;
  /** The badge on a way that gets longer. */
  longerBy: (metres: number) => string;
  /** A way the choices change, by where it starts and ends. */
  changed: (from: string, to: string, state: "longer" | "broken" | "new", metres: number) => string;
  /** More changed ways than are named. */
  moreChanged: (count: number) => string;
  /** Places left out past the most that are joined. */
  leftOut: (count: number) => string;
  /** Where to see the triangles the ways run over. */
  /** Says how to see the triangles; `key` is the key that switches what clicks pick, " (P)". */
  meshHint: (key: string) => string;
  /** A place without a name. */
  unnamed: string;
  /** The switch's tooltip while it shows the ways. */
  toggleHint: string;
}

export const routesTexts: Record<Lang, RoutesTexts> = {
  en: {
    title: "Ways characters walk",
    explain:
      "A way is how a character walks from a door to a bed, a seat or work, from door to door, or along a patrol, over the game's paths.",
    reading: "Finding the ways…",
    failed: "The ways here could not be found.",
    nothing: "No doors or places to walk to here.",
    styles: {
      between: "Between doors",
      sleep: "To beds",
      sit: "To seats and places to lean",
      work: "To work",
      other: "To other places",
      patrol: "Patrols along linked markers",
    },
    count: (count) => `${count.toLocaleString("en")} ${count === 1 ? "way" : "ways"}`,
    longer: "Much longer with your choices",
    broken: "Broken by your choices",
    added: "New with your choices",
    longerBy: (metres) => `+${metres.toLocaleString("en")} m`,
    changed: (from, to, state, metres) =>
      state === "broken"
        ? `${from} → ${to}: no way left`
        : state === "longer"
          ? `${from} → ${to}: ${metres.toLocaleString("en")} m longer`
          : `${from} → ${to}: a new way`,
    moreChanged: (count) => `and ${count.toLocaleString("en")} more`,
    leftOut: (count) =>
      `${count.toLocaleString("en")} more ${count === 1 ? "place" : "places"} farther out are left out.`,
    meshHint: (key) =>
      `Choose “Paths” as what clicks pick${key} to see the triangles characters walk on.`,
    unnamed: "a place",
    toggleHint:
      "Shows the ways characters walk between doors, beds, seats and work, and what your choices do to them.",
  },
  de: {
    title: "Wege der Figuren",
    explain:
      "Ein Weg ist, wie eine Figur von einer Tür zu einem Bett, einem Sitzplatz oder zur Arbeit geht, von Tür zu Tür oder eine Wache entlang ihrer Runde – über die Wege des Spiels.",
    reading: "Wege werden gesucht …",
    failed: "Die Wege hier konnten nicht gefunden werden.",
    nothing: "Hier gibt es keine Türen oder Plätze, zu denen Figuren gehen.",
    styles: {
      between: "Zwischen Türen",
      sleep: "Zu Betten",
      sit: "Zu Sitz- und Lehnplätzen",
      work: "Zur Arbeit",
      other: "Zu anderen Plätzen",
      patrol: "Runden entlang verknüpfter Markierungen",
    },
    count: (count) => `${count.toLocaleString("de")} ${count === 1 ? "Weg" : "Wege"}`,
    longer: "Mit deinen Entscheidungen viel länger",
    broken: "Durch deine Entscheidungen unterbrochen",
    added: "Mit deinen Entscheidungen neu",
    longerBy: (metres) => `+${metres.toLocaleString("de")} m`,
    changed: (from, to, state, metres) =>
      state === "broken"
        ? `${from} → ${to}: kein Weg mehr`
        : state === "longer"
          ? `${from} → ${to}: ${metres.toLocaleString("de")} m länger`
          : `${from} → ${to}: ein neuer Weg`,
    moreChanged: (count) => `und ${count.toLocaleString("de")} weitere`,
    leftOut: (count) =>
      `${count.toLocaleString("de")} weitere ${count === 1 ? "Platz" : "Plätze"} weiter draußen sind ausgelassen.`,
    meshHint: (key) =>
      `Wähle „Wege“ als das, was Klicks auswählen${key}, um die Dreiecke zu sehen, auf denen Figuren laufen.`,
    unnamed: "ein Platz",
    toggleHint:
      "Zeigt die Wege der Figuren zwischen Türen, Betten, Sitzplätzen und Arbeit und was deine Entscheidungen daraus machen.",
  },
};
