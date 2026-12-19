// Texts of the keys of the window and their settings (ADR 0095, 0104),
// kept apart from `i18n.ts` like the texts of every newer part of the
// window.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { KeyAction, KeyGroup, KeyModifier, Modifier } from "./key-bindings";

/** Keys and gestures that are not changed in the settings, listed so that every one is found in one place. */
export interface FixedKeys {
  title: string;
  /** What to do, and what it does. */
  rows: [string, string][];
}

/** The keys of the spots for their hint, each as the settings name it. */
export interface SpotKeys {
  spots: string;
  open: string;
  hide: string;
  keep: string;
  markings: string;
  fast: string;
}

export interface KeyTexts {
  tab: string;
  intro: string;
  groups: Record<KeyGroup, string>;
  /** When the keys of a group work. */
  groupHints: Record<KeyGroup, string>;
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
  /** The keys of the spots in one line, for the tooltip beside "Spot 3 of 40". */
  hintSpots: (keys: SpotKeys) => string;
  /** The keys and gestures that stay as they are; `modifier` turns a tool's dial, `ring` opens the ring. */
  fixed: (modifier: string, ring: string) => FixedKeys[];
  fixedIntro: string;
}

const en: KeyTexts = {
  tab: "Keys",
  intro:
    "Every key of Mod Mallet. Click a key to change it, then press the new one. Every key also has a button on screen.",
  groups: {
    move: "Moving objects",
    fly: "Free flight",
    view: "In every 3D view",
    spots: "Map collisions: going through the spots",
    window: "Anywhere in the window",
  },
  groupHints: {
    move: "While objects are being moved, only these keys work: the arrows move them and do not go to the next spot.",
    fly: "While you fly in a 3D view, only these keys work: W and the others fly instead of switching paths or opening the ring. Hold the left mouse button to look around, turn the wheel to change the speed.",
    view: "While the mouse is over a 3D view or the view has the focus.",
    spots: "On the page Map collisions, while no passage is open and nothing is being moved.",
    window: "Everywhere, while nothing is being moved.",
  },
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
    "view.paths": "Paths on or off",
    "view.floorUp": "Paths of the floor above",
    "view.floorDown": "Paths of the floor below",
    "view.names": "Names of objects on or off",
    "view.fly": "Free flight on or off",
    "fly.forward": "Fly forward",
    "fly.back": "Fly back",
    "fly.left": "Fly left",
    "fly.right": "Fly right",
    "fly.up": "Fly up",
    "fly.down": "Fly down",
    "spots.previous": "Previous spot",
    "spots.next": "Next spot",
    "spots.nextOpen": "Next open spot",
    "spots.keepBoth": "Keep both",
    "spots.hideFirst": "Hide the left mod's part",
    "spots.hideSecond": "Hide the right mod's part",
    "spots.markings": "Markings on or off",
    "spots.fastForward": "Fast forward on or off",
    "window.back": "Back to the page before",
    "window.forward": "Forward again",
  },
  modifiers: {
    "move.coarse": "Hold for steps 5 times bigger",
    "move.fine": "Hold for steps 5 times smaller",
    "tool.drag":
      "Hold and move the mouse up or down, or turn the mouse wheel, to change a tool's level",
    "fly.fast": "Hold to fly faster",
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
    Control: "Ctrl",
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
  hintSpots: ({ spots, open, hide, keep, markings, fast }) =>
    `Keys: ${spots} spots · ${open} next open · ${hide} hide · ${keep} keep both · ${markings} markings · ${fast} fast forward. Change them under Settings, Keys.`,
  fixedIntro: "These stay as they are.",
  fixed: (modifier, ring) => [
    {
      title: "Mouse in a 3D view",
      rows: [
        ["Click an object", "Pick it, with what the magic wand takes along"],
        ["Hold Shift and click", "Add it to what is picked"],
        ["Hold Ctrl and click", "Take one object in or out alone"],
        ["Hold the left button and move the mouse", "Slide the view"],
        ["Hold the right button and move the mouse, or hold Ctrl and do the same", "Turn the view"],
        ["Turn the mouse wheel", "Come closer or go farther away"],
        [
          `Hold ${modifier} and move the mouse up or down`,
          "Change the level of the tool chosen in the ring",
        ],
        [`Hold ${modifier} and turn the mouse wheel`, "The same, one notch a step"],
      ],
    },
    {
      title: "While flying",
      rows: [
        [
          "Hold the left button and move the mouse",
          "Look around; a click without moving still picks",
        ],
        ["Turn the mouse wheel", "Fly faster or slower"],
        ["Esc, or the flight's key again", "Back to turning round the point in front of you"],
      ],
    },
    {
      title: "In the ring of tools",
      rows: [
        [`Hold ${ring}, point at a tool, let go`, "Choose it"],
        ["1 to 9", "Choose that tool"],
        ["Arrow keys, then Enter", "Point at a tool and choose it"],
        ["Point at a tool and turn the mouse wheel", "Change its level"],
        [
          `Hold ${modifier}, point at a tool and turn the mouse wheel`,
          "Change its second setting, such as how far moving turns",
        ],
        ["Esc, or a click beside the ring", "Close it"],
      ],
    },
    {
      title: "Everywhere",
      rows: [
        ["The mouse's back and forward buttons", "Back to the page before, forward again"],
        ["Esc", "Close an open picture, tip or menu"],
        ["Tab, then Enter or Space", "Go from button to button and press it"],
      ],
    },
  ],
};

const de: KeyTexts = {
  tab: "Tasten",
  intro:
    "Alle Tasten von Mod Mallet. Klick eine Taste an, um sie zu ändern, und drück dann die neue. Jede Taste hat auch einen Knopf auf dem Bildschirm.",
  groups: {
    move: "Objekte bewegen",
    fly: "Freier Flug",
    view: "In jeder 3D-Ansicht",
    spots: "Karten-Kollisionen: durch die Stellen gehen",
    window: "Überall im Fenster",
  },
  groupHints: {
    move: "Solange Objekte bewegt werden, wirken nur diese Tasten: Die Pfeile bewegen sie und gehen nicht zur nächsten Stelle.",
    fly: "Solange du in einer 3D-Ansicht fliegst, wirken nur diese Tasten: W und die anderen fliegen, statt Wege umzuschalten oder den Ring zu öffnen. Linke Maustaste halten zum Umsehen, am Mausrad die Geschwindigkeit ändern.",
    view: "Solange die Maus über einer 3D-Ansicht ist oder die Ansicht den Fokus hat.",
    spots:
      "Auf der Seite Karten-Kollisionen, solange keine Passage offen ist und nichts bewegt wird.",
    window: "Überall, solange nichts bewegt wird.",
  },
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
    "view.paths": "Wege ein oder aus",
    "view.floorUp": "Wege des Stockwerks darüber",
    "view.floorDown": "Wege des Stockwerks darunter",
    "view.names": "Namen der Objekte an oder aus",
    "view.fly": "Freien Flug ein oder aus",
    "fly.forward": "Nach vorn fliegen",
    "fly.back": "Zurück fliegen",
    "fly.left": "Nach links fliegen",
    "fly.right": "Nach rechts fliegen",
    "fly.up": "Nach oben fliegen",
    "fly.down": "Nach unten fliegen",
    "spots.previous": "Vorige Stelle",
    "spots.next": "Nächste Stelle",
    "spots.nextOpen": "Nächste offene Stelle",
    "spots.keepBoth": "Beide behalten",
    "spots.hideFirst": "Teil der linken Mod ausblenden",
    "spots.hideSecond": "Teil der rechten Mod ausblenden",
    "spots.markings": "Markierungen an oder aus",
    "spots.fastForward": "Schnell weiter an oder aus",
    "window.back": "Zurück zur Seite davor",
    "window.forward": "Wieder vor",
  },
  modifiers: {
    "move.coarse": "Halten für 5-mal größere Schritte",
    "move.fine": "Halten für 5-mal kleinere Schritte",
    "tool.drag":
      "Halten und die Maus hoch oder runter bewegen oder das Mausrad drehen, um die Stufe eines Werkzeugs zu ändern",
    "fly.fast": "Halten, um schneller zu fliegen",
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
    Control: "Strg",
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
  hintSpots: ({ spots, open, hide, keep, markings, fast }) =>
    `Tasten: ${spots} Stellen · ${open} nächste offene · ${hide} ausblenden · ${keep} beide behalten · ${markings} Markierungen · ${fast} schnell weiter. Ändern unter Einstellungen, Tasten.`,
  fixedIntro: "Diese bleiben, wie sie sind.",
  fixed: (modifier, ring) => [
    {
      title: "Maus in einer 3D-Ansicht",
      rows: [
        ["Ein Objekt anklicken", "Es wählen, mit dem, was der Zauberstab mitnimmt"],
        ["Umschalt halten und klicken", "Zum Gewählten hinzufügen"],
        ["Strg halten und klicken", "Ein Objekt allein dazu- oder herausnehmen"],
        ["Linke Taste halten und die Maus bewegen", "Die Ansicht schieben"],
        [
          "Rechte Taste halten und die Maus bewegen, oder Strg halten und dasselbe tun",
          "Die Ansicht drehen",
        ],
        ["Mausrad drehen", "Näher heran oder weiter weg"],
        [
          `${modifier} halten und die Maus hoch oder runter bewegen`,
          "Die Stufe des im Ring gewählten Werkzeugs ändern",
        ],
        [`${modifier} halten und das Mausrad drehen`, "Dasselbe, eine Raste pro Schritt"],
      ],
    },
    {
      title: "Beim Fliegen",
      rows: [
        [
          "Linke Taste halten und die Maus bewegen",
          "Sich umsehen; ein Klick ohne Bewegung wählt weiter",
        ],
        ["Mausrad drehen", "Schneller oder langsamer fliegen"],
        ["Esc oder noch einmal die Taste des Flugs", "Zurück zum Drehen um den Punkt vor dir"],
      ],
    },
    {
      title: "Im Werkzeugring",
      rows: [
        [`${ring} halten, auf ein Werkzeug zeigen, loslassen`, "Es wählen"],
        ["1 bis 9", "Dieses Werkzeug wählen"],
        ["Pfeiltasten, dann Enter", "Auf ein Werkzeug zeigen und es wählen"],
        ["Auf ein Werkzeug zeigen und das Mausrad drehen", "Seine Stufe ändern"],
        [
          `${modifier} halten, auf ein Werkzeug zeigen und das Mausrad drehen`,
          "Seine zweite Einstellung ändern, etwa wie weit das Bewegen dreht",
        ],
        ["Esc oder ein Klick neben den Ring", "Ihn schließen"],
      ],
    },
    {
      title: "Überall",
      rows: [
        ["Die Zurück- und Vor-Tasten der Maus", "Zurück zur Seite davor, wieder vor"],
        ["Esc", "Ein offenes Bild, einen Hinweis oder ein Menü schließen"],
        ["Tab, dann Enter oder Leertaste", "Von Knopf zu Knopf gehen und ihn drücken"],
      ],
    },
  ],
};

export const keyTexts: Record<Lang, KeyTexts> = { en, de };

/** The texts of the keys in the window's language. */
export function useKeyTexts(): KeyTexts {
  return keyTexts[useSession().lang];
}
