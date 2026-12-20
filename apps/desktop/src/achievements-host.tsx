// Mounted once in the app (package 19): works out the achievements from what
// the window knows, takes in those that arrive as the window event
// `mallet:achievement`, wears the chosen mallet skin, and shows a quiet
// toast for every achievement earned. Nothing else in the window knows
// about achievements.

import { Trophy, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import { achievementText } from "./achievement-texts";
import {
  ACHIEVEMENT_EVENT,
  type DecisionLook,
  decisionMade,
  earn,
  observe,
  onEarned,
  type Snapshot,
  useProgress,
} from "./achievements.ts";
import { activePatch } from "./book";
import { useCheckedInGame } from "./checked-marks";
import type { RenderedReport } from "./generated/rendered-report";
import { reportSpots } from "./health";
import { objectMovesOf } from "./moves";
import { stateOf } from "./patch-names";
import { isBroken, isSetAside, pathDecisionOf } from "./paths-between";
import { applySkin, useChosenSkin, wornSkin } from "./skins.ts";
import { Icon } from "./ui/icon";
import { useAchievementTexts } from "./use-achievement-texts";
import "./achievements.css";

/** How long a toast stays, in milliseconds. */
const TOAST_MS = 5000;
/** The prefix of a decision that keeps one of several stacked doors. */
const KEEP = "keep:";

/** What the host needs from the window that is not in the session. */
export interface AchievementsInput {
  /** The score of the game in use; null before a scan. */
  health: number | null;
  /** The game in use; empty before one is known. */
  game: string;
  /** How many games were scanned at least once. */
  games: number;
}

/** The snapshot of the window for the rules, with a report on show. */
function useSnapshot(report: RenderedReport, input: AchievementsInput): Snapshot | null {
  const { book, patchChoices, ignored, decided, decisions, pathConflicts } = useSession();
  const checked = useCheckedInGame(report);
  const signature = useMemo(() => JSON.stringify(patchChoices), [patchChoices]);
  const patchId = (book === null ? undefined : activePatch(book))?.id ?? "";
  const before = useRef<DecisionLook | null>(null);
  // A decision of the user: the choices of the same patch now differ, the
  // first one in an empty patch included. Choices that load in, or another
  // patch, are not one.
  // The look is only read while rendering and updated after the window is
  // drawn, so that a second render pass of the same state (StrictMode) sees
  // the same last look and tells the same.
  const changed = decisionMade(before.current, { patch: patchId, signature, report }, Date.now());
  useEffect(() => {
    const was = before.current;
    before.current = {
      patch: patchId,
      signature,
      report,
      reportAt: was?.report === report ? was.reportAt : Date.now(),
    };
  });
  return useMemo(() => {
    if (book === null) {
      return null;
    }
    const own = book.patches.filter((patch) => Object.keys(patch.decisions).length > 0);
    const spots = reportSpots(report, ignored, patchChoices);
    // Every broken path, decided or not: the achievements measure how many were decided,
    // so unlike the open counts they keep the decided ones in the total.
    const broken = (pathConflicts ?? report.pathConflicts ?? []).filter(
      (conflict) => isBroken(conflict) && !isSetAside(conflict, ignored),
    );
    const now = new Date();
    const day = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
    const patch = activePatch(book);
    return {
      scanned: true,
      patches: own.length,
      patchInGame: own.some((one) => one.off !== true && stateOf(report, one) === "in-game"),
      spotsDecided: spots.filter((spot) => spot.state !== "open").length,
      spotsTotal: spots.length,
      duels: Math.max(Object.keys(decisions).length, Object.keys(decided.duels).length),
      pairWhole: (book.pairRules?.length ?? 0) > 0,
      moves: objectMovesOf(patchChoices).length,
      doorMerged: Object.values(patchChoices).some(
        (value) => typeof value === "string" && value.startsWith(KEEP),
      ),
      checked: Math.max(
        checked.size,
        Object.values(patch?.checks ?? {}).filter((check) => check.fine === true).length,
      ),
      games: input.games,
      health: input.health,
      runs: book.runs?.length ?? 0,
      pathsBroken: broken.length,
      pathsDecided: broken.filter(
        (conflict) => pathDecisionOf(patchChoices, conflict.navmesh) !== undefined,
      ).length,
      changed,
      game: input.game,
      hour: now.getHours(),
      day,
    };
  }, [
    report,
    book,
    ignored,
    patchChoices,
    pathConflicts,
    decided,
    decisions,
    checked,
    input.games,
    input.health,
    input.game,
    changed,
  ]);
}

/** Watches the window and tells the achievements what it sees. */
function Watch({ report, input }: { report: RenderedReport; input: AchievementsInput }) {
  const snapshot = useSnapshot(report, input);
  useEffect(() => {
    if (snapshot !== null) {
      observe(snapshot);
    }
  }, [snapshot]);
  return null;
}

/** One toast: the title and the line of an achievement just earned. */
function Toast({ id, onDone }: { id: string; onDone: () => void }) {
  const { lang } = useSession();
  const text = useAchievementTexts();
  const shown = achievementText[lang][id];
  useEffect(() => {
    const timer = window.setTimeout(onDone, TOAST_MS);
    return () => window.clearTimeout(timer);
  }, [onDone]);
  if (shown === undefined) {
    return null;
  }
  return (
    <div className="achievement-toast" role="status">
      <span className="achievement-toast-icon">
        <Icon of={Trophy} size={18} />
      </span>
      <span className="achievement-toast-text">
        <small>{text.earnedToast}</small>
        <strong>{shown.title}</strong>
        <span>{shown.line}</span>
      </span>
      <button
        type="button"
        className="icon-button quiet small"
        aria-label={text.close}
        title={text.close}
        onClick={onDone}
      >
        <Icon of={X} size={14} />
      </button>
    </div>
  );
}

/**
 * The achievements of the app: the watcher, the window event, the skin on
 * the document and the toast. Draws nothing but the toast.
 */
export function AchievementsHost({
  report,
  health,
  games,
  game,
}: {
  report: RenderedReport | null;
  game: string;
  health: number | null;
  games: number;
}) {
  const [queue, setQueue] = useState<string[]>([]);
  const progress = useProgress();
  const chosen = useChosenSkin();

  useEffect(() => onEarned((id) => setQueue((waiting) => [...waiting, id])), []);
  useEffect(() => {
    const heard = (event: Event) => {
      const id = (event as CustomEvent<{ id?: unknown }>).detail?.id;
      if (typeof id === "string") {
        earn(id);
      }
    };
    window.addEventListener(ACHIEVEMENT_EVENT, heard);
    return () => window.removeEventListener(ACHIEVEMENT_EVENT, heard);
  }, []);
  useEffect(() => {
    applySkin(wornSkin(chosen, progress.earned));
  }, [chosen, progress.earned]);

  const [first] = queue;
  return (
    <>
      {report !== null && <Watch report={report} input={{ health, games, game }} />}
      {first !== undefined && (
        <Toast
          key={`${first}-${queue.length}`}
          id={first}
          onDone={() => setQueue((waiting) => waiting.slice(1))}
        />
      )}
    </>
  );
}
