// Texts of the keys of the 3D views and their settings (ADR 0095), kept
// apart from `i18n.ts` like the texts of every newer part of the window.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { KeyAction, KeyModifier, Modifier } from "./key-bindings";

export interface KeyTexts {
  tab: string;
  intro: string;
  groups: Record<"move" | "view", string>;
  actions: Record<KeyAction, string>;
  modifiers: Record<KeyModifier, string>;
  modifierNames: Record<Modifier, string>;
  /** Keys whose names differ from what the keyboard shows. */
  keyNames: Record<string, string>;
  numpad: string;
  press: string;
  pressHint: string;
  add: string;
  remove: (key: string) => string;
  change: (key: string) => string;
  reset: string;
  resetAll: string;
  /** Another action on the same key. */
  conflict: (others: string[]) => string;
  modifiersClash: string;
  directions: string;
  directionsHint: string;
  directionsView: string;
  directionsCompass: string;
  /** A short list of keys for the hints of the move mode: "↑ ↓ ← → move". */
  hintMove: string;
  hintUpDown: string;
  hintTurn: string;
  hintStep: string;
  hintBigger: (modifier: string) => string;
  hintSmaller: (modifier: string) => string;
  hintKeys: (parts: string[]) => string;
  compassNorth: string;
}

const en: KeyTexts = {
  tab: "Keys",
  intro:
    "The keys of the 3D views. Click a key to change it, then press the new one. Every key also has a button on screen.",
  groups: { move: "Moving objects", view: "In every 3D view" },
  actions: {
    "move.forward": "Move forward (or north)",
    "move.back": "Move back (or south)",
    "move.left": "Move left (or west)",
    "move.right": "Move right (or east)",
    "move.up": "Move up",
    "move.down": "Move down",
    "move.turnLeft": "Turn anticlockwise",
    "move.turnRight": "Turn clockwise",
    "move.stepSmaller": "Smaller steps",
    "move.stepBigger": "Bigger steps",
    "move.directions": "Arrows along the view or by the compass",
    "move.undo": "Undo the last step",
    "move.done": "Record the move",
    "move.cancel": "Leave without moving",
    "view.pickNothing": "Pick nothing",
    "view.toolMenu": "Tool menu at the mouse",
    "view.moveMode": "Move what is picked",
    "view.editTarget": "Switch between objects and paths",
  },
  modifiers: {
    "move.coarse": "Hold for steps 5 times bigger",
    "move.fine": "Hold for steps 5 times smaller",
    "tool.drag": "Hold and drag up or down to set a tool's level",
  },
  modifierNames: { Ctrl: "Ctrl", Alt: "Alt", Shift: "Shift" },
  keyNames: {
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
    PageUp: "Page Up",
    PageDown: "Page Down",
    Escape: "Esc",
    Space: "Space",
    Enter: "Enter",
    Backspace: "Backspace",
    Delete: "Delete",
    NumpadAdd: "Num +",
    NumpadSubtract: "Num −",
    NumpadMultiply: "Num ×",
    NumpadDivide: "Num ÷",
    NumpadEnter: "Num Enter",
    NumpadDecimal: "Num ,",
  },
  numpad: "Num",
  press: "Press a key…",
  pressHint: "Press the new key; Esc keeps the old one.",
  add: "Add a key",
  remove: (key) => `Remove ${key}`,
  change: (key) => `Change ${key}`,
  reset: "As it came",
  resetAll: "All keys as they came",
  conflict: (others) => `Also on this key: ${others.join(", ")}. Only the first one works.`,
  modifiersClash: "Bigger and smaller steps are on the same key: neither works.",
  directions: "Arrow keys move",
  directionsHint:
    "Along the view: up moves away from you, whichever way you look. By the compass: up always moves north, as the compass in the move panel shows.",
  directionsView: "Along the view",
  directionsCompass: "By the compass",
  hintMove: "move",
  hintUpDown: "up and down",
  hintTurn: "turn",
  hintStep: "step size",
  hintBigger: (modifier) => `${modifier}: bigger steps`,
  hintSmaller: (modifier) => `${modifier}: smaller steps`,
  hintKeys: (parts) => `Keys: ${parts.join(" · ")}. Change them under Settings, Keys.`,
  compassNorth: "N",
};

const de: KeyTexts = {
  tab: "Tasten",
  intro:
    "Die Tasten der 3D-Ansichten. Klick eine Taste an, um sie zu ändern, und drück dann die neue. Jede Taste hat auch einen Knopf auf dem Bildschirm.",
  groups: { move: "Objekte bewegen", view: "In jeder 3D-Ansicht" },
  actions: {
    "move.forward": "Nach vorn (oder Norden)",
    "move.back": "Nach hinten (oder Süden)",
    "move.left": "Nach links (oder Westen)",
    "move.right": "Nach rechts (oder Osten)",
    "move.up": "Hoch",
    "move.down": "Runter",
    "move.turnLeft": "Gegen den Uhrzeigersinn drehen",
    "move.turnRight": "Im Uhrzeigersinn drehen",
    "move.stepSmaller": "Kleinere Schritte",
    "move.stepBigger": "Größere Schritte",
    "move.directions": "Pfeile nach Ansicht oder Kompass",
    "move.undo": "Letzten Schritt zurücknehmen",
    "move.done": "Verschiebung festhalten",
    "move.cancel": "Ohne Verschieben verlassen",
    "view.pickNothing": "Nichts wählen",
    "view.toolMenu": "Werkzeugmenü an der Maus",
    "view.moveMode": "Gewähltes bewegen",
    "view.editTarget": "Zwischen Objekten und Wegen wechseln",
  },
  modifiers: {
    "move.coarse": "Halten für 5-mal größere Schritte",
    "move.fine": "Halten für 5-mal kleinere Schritte",
    "tool.drag": "Halten und hoch oder runter ziehen, um die Stufe eines Werkzeugs zu stellen",
  },
  modifierNames: { Ctrl: "Strg", Alt: "Alt", Shift: "Umschalt" },
  keyNames: {
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
    PageUp: "Bild ↑",
    PageDown: "Bild ↓",
    Escape: "Esc",
    Space: "Leertaste",
    Enter: "Enter",
    Backspace: "Rücktaste",
    Delete: "Entf",
    NumpadAdd: "Num +",
    NumpadSubtract: "Num −",
    NumpadMultiply: "Num ×",
    NumpadDivide: "Num ÷",
    NumpadEnter: "Num Enter",
    NumpadDecimal: "Num ,",
  },
  numpad: "Num",
  press: "Taste drücken …",
  pressHint: "Drück die neue Taste; Esc behält die alte.",
  add: "Taste hinzufügen",
  remove: (key) => `${key} entfernen`,
  change: (key) => `${key} ändern`,
  reset: "Wie anfangs",
  resetAll: "Alle Tasten wie anfangs",
  conflict: (others) => `Auch auf dieser Taste: ${others.join(", ")}. Nur das Erste davon wirkt.`,
  modifiersClash:
    "Größere und kleinere Schritte liegen auf derselben Taste: Keins von beiden wirkt.",
  directions: "Pfeiltasten bewegen",
  directionsHint:
    "Nach Ansicht: Hoch bewegt von dir weg, egal wohin du schaust. Nach Kompass: Hoch bewegt immer nach Norden, wie der Kompass im Bewegen-Feld zeigt.",
  directionsView: "Nach Ansicht",
  directionsCompass: "Nach Kompass",
  hintMove: "bewegen",
  hintUpDown: "hoch und runter",
  hintTurn: "drehen",
  hintStep: "Schrittweite",
  hintBigger: (modifier) => `${modifier}: größere Schritte`,
  hintSmaller: (modifier) => `${modifier}: kleinere Schritte`,
  hintKeys: (parts) => `Tasten: ${parts.join(" · ")}. Ändern unter Einstellungen, Tasten.`,
  compassNorth: "N",
};

export const keyTexts: Record<Lang, KeyTexts> = { en, de };

/** The texts of the keys in the window's language. */
export function useKeyTexts(): KeyTexts {
  return keyTexts[useSession().lang];
}
