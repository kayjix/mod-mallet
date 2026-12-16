// The texts of Step by step as a wizard: the bar of its steps,
// the two cards of the start, the pictures and grades of a pair question,
// and the progress of a batch, in every language.

import type { Lang } from "./i18n";

export interface WizardTexts {
  /** The bar of the steps, for a screen reader. */
  barLabel: string;
  /** "Step 2 of 5". */
  stepOf: (at: number, total: number) => string;
  /** The steps of the start. */
  startSteps: { patch: string; mode: string; go: string };
  /** The first card: carry on with the patch, or begin a new one. */
  continueLine: string;
  newLine: string;
  /** The second card: how to go through it. */
  guidedLine: string;
  automaticLine: string;
  back: string;
  chosen: string;
  choose: string;
  /** Under the cards once Automatic is chosen. */
  automaticOpened: string;
  /** A pair question's picture. */
  pictureOf: (near: string | null, world: string | null) => string;
  insidePicture: (cell: string) => string;
  noPicture: string;
  largestPlace: string;
  /** The grade of a mod before its name. */
  gradeOf: (mod: string) => string;
  /** Progress of a batch. */
  takeProgress: (done: number, total: number) => string;
  rulesProgress: (done: number, total: number) => string;
  runProgress: (done: number, total: number) => string;
  questionsDone: (decided: number, total: number) => string;
}

const en: WizardTexts = {
  barLabel: "Progress through Step by step",
  stepOf: (at, total) => `Step ${at} of ${total}`,
  startSteps: { patch: "Patch", mode: "How", go: "Go" },
  continueLine: "Carry on with the patch you are editing.",
  newLine: "Start with an empty patch of its own.",
  guidedLine: "Go through your setup with Mod Mallet and decide place by place.",
  automaticLine: "Mod Mallet takes every safe decision itself and lists what it left for you.",
  back: "Back",
  chosen: "Chosen",
  choose: "Choose",
  automaticOpened: "Read the warning, tick the box, then start.",
  pictureOf: (near, world) =>
    near !== null
      ? `The largest shared place, around ${near}`
      : `The largest shared place, in ${world ?? "the world"}`,
  insidePicture: (cell) => `Inside: ${cell}`,
  noPicture: "No picture of this place",
  largestPlace: "Largest shared place",
  gradeOf: (mod) => `Trouble report of ${mod}`,
  takeProgress: (done, total) => `Looking at place ${done} of ${total}…`,
  rulesProgress: (done, total) => `Applying rule ${done} of ${total}…`,
  runProgress: (done, total) => `${done} of ${total} steps`,
  questionsDone: (decided, total) => `${decided} of ${total} questions answered`,
};

const de: WizardTexts = {
  barLabel: "Fortschritt in Step by step",
  stepOf: (at, total) => `Schritt ${at} von ${total}`,
  startSteps: { patch: "Patch", mode: "Wie", go: "Los" },
  continueLine: "Mit dem Patch weitermachen, den du gerade bearbeitest.",
  newLine: "Mit einem leeren, eigenen Patch anfangen.",
  guidedLine: "Geh dein Setup mit Mod Mallet durch und entscheide Stelle für Stelle.",
  automaticLine:
    "Mod Mallet trifft jede sichere Entscheidung selbst und listet auf, was es dir überlässt.",
  back: "Zurück",
  chosen: "Gewählt",
  choose: "Wählen",
  automaticOpened: "Lies die Warnung, setze den Haken und starte dann.",
  pictureOf: (near, world) =>
    near !== null
      ? `Die größte gemeinsame Stelle, bei ${near}`
      : `Die größte gemeinsame Stelle, in ${world ?? "der Welt"}`,
  insidePicture: (cell) => `Drinnen: ${cell}`,
  noPicture: "Kein Bild von dieser Stelle",
  largestPlace: "Größte gemeinsame Stelle",
  gradeOf: (mod) => `Ärger-Zeugnis von ${mod}`,
  takeProgress: (done, total) => `Stelle ${done} von ${total} wird angesehen …`,
  rulesProgress: (done, total) => `Regel ${done} von ${total} wird angewendet …`,
  runProgress: (done, total) => `${done} von ${total} Schritten`,
  questionsDone: (decided, total) => `${decided} von ${total} Fragen beantwortet`,
};

export const wizardTexts: Record<Lang, WizardTexts> = { en, de };
