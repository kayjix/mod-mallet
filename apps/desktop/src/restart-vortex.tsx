// The way out of an `unsupported` answer: Vortex still runs an older link
// than the one installed, and only a restart loads the new one (ADR 0115).
// Vortex is closed the way its window's close button does it and started
// again, only on the user's click.

import { useCallback, useRef, useState } from "react";
import { useSession } from "./Actions";
import { actionTexts } from "./action-texts";
import { toolboxTexts } from "./toolbox-texts";

/** How long Vortex takes before its link answers again after a restart, in milliseconds. */
const LINK_WAIT_MS = 8000;

/** The one wait for the link to answer again; it outlives the page that asked. */
let linkTimer: number | null = null;

/**
 * Restarts Vortex; `later` runs once its link may answer again, also when
 * the page was left meanwhile (the link state is the session's, not the
 * page's). Rejects where the restart failed.
 */
export function useVortexRestart(later: () => void): () => Promise<void> {
  const { api } = useSession();
  const then = useRef(later);
  then.current = later;
  return useCallback(async () => {
    await api.restartManager();
    if (linkTimer !== null) {
      window.clearTimeout(linkTimer);
    }
    linkTimer = window.setTimeout(() => {
      linkTimer = null;
      then.current();
    }, LINK_WAIT_MS);
  }, [api]);
}

/** Whether an answer of the mod manager is cured by restarting Vortex. */
export function needsRestart(status: string): boolean {
  return status === "unsupported";
}

/** A button that restarts Vortex, with what became of it. */
export function RestartVortexButton() {
  const { lang, linkChanged } = useSession();
  const texts = toolboxTexts[lang];
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const restartVortex = useVortexRestart(linkChanged);
  const restart = async () => {
    setBusy(true);
    setNote(texts.restartingVortex);
    try {
      await restartVortex();
      setNote(texts.restartedVortex);
    } catch (error: unknown) {
      setNote(actionTexts[lang].failed(String(error)));
    } finally {
      setBusy(false);
      linkChanged();
    }
  };
  return (
    <>
      <button type="button" onClick={restart} disabled={busy} title={texts.restartHint}>
        {texts.restartVortex}
      </button>
      {note !== null && (
        <span className="aside" role="status">
          {note}
        </span>
      )}
    </>
  );
}
