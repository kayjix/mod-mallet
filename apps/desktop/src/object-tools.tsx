// The tools of objects in the ring and the dials of the 3D views (ADR
// 0095): the magic wand (its level), moving (step and turn), hiding
// or showing what is picked, and the switches every view shares (markings,
// trees, places where characters sit, lean or work). The same tools stay
// in the bar above each view.

import { useDecisions, useSession } from "./Actions";
import { setActionIconsShown, useActionIconsShown } from "./action-places";
import { actionPlaceTexts } from "./action-places-texts";
import { STEPS, stepLabel, TURNS, useAnchorsOf } from "./move-controls";
import type { MoveMode, ViewSelection } from "./move-mode";
import { useMovesTexts } from "./moves-texts";
import { togetherNotes } from "./provenance";
import { MoveIcon, SitIcon, TreeIcon } from "./ui/view-icons";
import { useViewControlTexts } from "./view-control-texts";
import type { ViewToolSpec } from "./view-tool-control";
import { viewToolTexts } from "./view-tool-texts";
import { Eye, useMarkings, useMarkingsReplacement, useTreesShown } from "./view-tools";
import { useWandTexts, WandIcon, wandLevelSay } from "./wand";

/** The levels of the magic wand, from off to the highest. */
const levelsOf = (count: number) => Array.from({ length: count }, (_, index) => index);

/** The tools of objects of a view, for {@link useToolControl}. */
export function useObjectTools({
  picking,
  move,
  place,
}: {
  picking: ViewSelection;
  move: MoveMode;
  /** The worldspace or interior cell shown. */
  place: string | null;
}): ViewToolSpec[] {
  const { lang } = useSession();
  const c = useViewControlTexts();
  const w = useWandTexts();
  const m = useMovesTexts();
  const v = viewToolTexts[lang];
  const { decisions, setChoices } = useDecisions();
  const [storedMarkings, setStoredMarkings] = useMarkings();
  // A page may give the eye another meaning (the repair of the page of paths).
  const replaced = useMarkingsReplacement();
  const markings = replaced?.on ?? storedMarkings;
  const setMarkings = replaced?.onChange ?? setStoredMarkings;
  const [trees, setTrees] = useTreesShown();
  const actions = useActionIconsShown();
  const switched = (now: boolean, set: (on: boolean) => void) => () => {
    set(!now);
    return now ? c.off : c.on;
  };
  const picked = picking.selection;
  // What ties each picked object is the engine's answer, as on the object's
  // card; the scan's flag only stands in while it is asked or cannot be told.
  const anchors = useAnchorsOf(place, picked);
  return [
    {
      id: "wand",
      label: w.wand,
      icon: <WandIcon />,
      target: "objects",
      order: 10,
      level: {
        name: c.level,
        values: levelsOf(w.levels.length),
        value: picking.level,
        set: picking.setLevel,
        say: (level) => wandLevelSay(w, level),
      },
    },
    {
      id: "move",
      label: m.moveMode,
      icon: <MoveIcon />,
      target: "objects",
      order: 20,
      on: move.on,
      choose: () => {
        if (move.on) {
          move.leave();
          return c.off;
        }
        if (picked.length === 0) {
          return c.pickFirst;
        }
        move.start();
        return c.on;
      },
      level: {
        name: c.step,
        values: STEPS,
        value: move.panel.step,
        set: move.panel.setStep,
        say: stepLabel,
      },
      strength: {
        name: c.turnBy,
        values: TURNS,
        value: move.panel.turn,
        set: move.panel.setTurn,
        say: (degrees) => `${degrees}°`,
      },
    },
    {
      id: "hide-show",
      label: c.hideShow,
      icon: <Eye open={false} />,
      target: "objects",
      order: 30,
      disabled: picked.length === 0,
      choose: () => {
        if (picked.length === 0) {
          return c.pickFirst;
        }
        const ids = picked.map((object) => object.id);
        if (ids.every((id) => decisions.isHidden(id))) {
          setChoices(decisions.show(ids));
          return c.shown(ids.length);
        }
        // What the game relies on staying stays: its card says why.
        const free = picked.filter((object, index) =>
          anchors === null || anchors === undefined
            ? object.anchored !== true
            : anchors[index]?.verdict !== "locked",
        );
        const [first] = picked;
        // Each says it went with the first object picked (ADR 0102).
        setChoices(
          decisions.hide(free.map((object) => object.id)),
          first === undefined ? undefined : togetherNotes(first.id, free, null),
        );
        return c.hidden(free.length);
      },
    },
    {
      id: "markings",
      label: replaced?.label ?? v.markings,
      icon: <Eye open={markings} />,
      on: markings,
      order: 70,
      choose: switched(markings, setMarkings),
    },
    {
      id: "trees",
      label: v.trees,
      icon: <TreeIcon />,
      on: trees,
      order: 80,
      choose: switched(trees, setTrees),
    },
    {
      id: "actions",
      label: actionPlaceTexts[lang].toggle,
      icon: <SitIcon />,
      on: actions,
      order: 90,
      choose: switched(actions, setActionIconsShown),
    },
  ];
}
