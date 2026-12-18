// Texts of the places on the page of paths where two mods, or a mod and
// the game, laid paths over each other (`navmeshes.paths-stacked`).

import type { Lang } from "./i18n";

export interface PathsStackedTexts {
  /** What the group is about, in a tooltip. */
  hint: string;
  /** Who laid the paths, in a row of the list. */
  who: (first: string, second: string, game: boolean) => string;
  /** How much ground is covered twice, as a chip. */
  area: (squareMetres: number) => string;
  /** What lies here, why it matters, what can be done. */
  what: (first: string, second: string, game: boolean, squareMetres: number) => string;
  why: string;
  /** The short line of the open card; `what` and `why` are its tooltip. */
  whatShort: (first: string, second: string, game: boolean) => string;
  nextShort: string;
  /** The items of the full list. */
  itemArea: (squareMetres: number) => string;
  itemSide: (plugin: string, pieces: number, game: boolean) => string;
  nextPatch: (first: string, second: string, game: boolean) => string;
  nextKeep: (game: boolean) => string;
  nextNothing: string;
  /** The colours of the view. */
  legendFirst: (first: string) => string;
  legendSecond: (second: string, game: boolean) => string;
}

const en: PathsStackedTexts = {
  hint: "Here two mods, or a mod and the game, laid paths of their own on the same floor, one over the other, without joining them.",
  who: (first, second, game) =>
    game ? `${first} over the game’s paths` : `${first} and ${second}`,
  area: (squareMetres) => `${squareMetres} m² twice`,
  what: (first, second, game, squareMetres) =>
    `${first} laid paths of its own here over ${game ? "the game’s" : `${second}’s`}, on the same floor, without joining them: about ${squareMetres} square metres are covered twice.`,
  whatShort: (first, second, game) =>
    `${first} laid paths over ${game ? "the game’s" : `${second}’s`}`,
  nextShort: "Look for a patch for this place",
  itemArea: (squareMetres) => `About ${squareMetres} square metres are covered twice.`,
  itemSide: (plugin, pieces, game) =>
    `${pieces === 1 ? "1 piece" : `${pieces} pieces`} of ${game ? "the game’s paths" : `${plugin}’s paths`} lie under the other side’s.`,
  why: "At each spot the game uses only one of the two. Characters here may walk oddly, stop at an edge nobody can see, get stuck, or take a long way round.",
  nextPatch: (first, second, game) =>
    game
      ? `Look on the page of ${first} for an update or a patch for this place, and install it. The next scan shows whether it helped.`
      : `Look on the pages of ${first} and ${second} for a patch that makes them work together here, and install it. The next scan shows whether it helped.`,
  nextKeep: (game) =>
    game
      ? "If characters get stuck here, report it to the mod’s author."
      : "Or decide which of the two mods you want to keep for this place.",
  nextNothing: "Nothing needs doing if characters walk well here.",
  legendFirst: (first) => `${first}’s paths`,
  legendSecond: (second, game) =>
    game ? "the game’s paths in the same place" : `${second}’s paths in the same place`,
};

const de: PathsStackedTexts = {
  hint: "Hier haben zwei Mods, oder eine Mod und das Spiel, eigene Wege auf denselben Boden gelegt, übereinander, ohne sie zu verbinden.",
  who: (first, second, game) =>
    game ? `${first} über den Wegen des Spiels` : `${first} und ${second}`,
  area: (squareMetres) => `${squareMetres} m² doppelt`,
  what: (first, second, game, squareMetres) =>
    `${first} hat hier eigene Wege über ${game ? "die des Spiels" : `die von ${second}`} gelegt, auf denselben Boden, ohne sie zu verbinden: Etwa ${squareMetres} Quadratmeter sind doppelt belegt.`,
  whatShort: (first, second, game) =>
    `${first} hat Wege über ${game ? "die des Spiels" : `die von ${second}`} gelegt`,
  nextShort: "Such nach einem Patch für diesen Ort",
  itemArea: (squareMetres) => `Etwa ${squareMetres} Quadratmeter sind doppelt belegt.`,
  itemSide: (plugin, pieces, game) =>
    `${pieces === 1 ? "1 Stück" : `${pieces} Stücke`} der Wege ${game ? "des Spiels" : `von ${plugin}`} liegen unter denen der anderen Seite.`,
  why: "An jeder Stelle nimmt das Spiel nur einen der beiden. Figuren laufen hier deshalb seltsam, bleiben an einer unsichtbaren Kante stehen, stecken fest oder nehmen einen Umweg.",
  nextPatch: (first, second, game) =>
    game
      ? `Such auf der Seite von ${first} nach einem Update oder einem Patch für diesen Ort und installiere ihn. Der nächste Scan zeigt, ob es geholfen hat.`
      : `Such auf den Seiten von ${first} und ${second} nach einem Patch, der beide hier zusammen arbeiten lässt, und installiere ihn. Der nächste Scan zeigt, ob es geholfen hat.`,
  nextKeep: (game) =>
    game
      ? "Bleiben Figuren hier hängen, melde es dem Autor der Mod."
      : "Oder entscheide, welche der beiden Mods du für diesen Ort behalten willst.",
  nextNothing: "Laufen die Figuren hier gut, ist nichts zu tun.",
  legendFirst: (first) => `Wege von ${first}`,
  legendSecond: (second, game) =>
    game ? "die Wege des Spiels an derselben Stelle" : `Wege von ${second} an derselben Stelle`,
};

export const pathsStackedTexts: Record<Lang, PathsStackedTexts> = { en, de };
