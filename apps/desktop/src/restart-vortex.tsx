// The way out of an `unsupported` answer: Vortex still runs an older link
// than the one installed, and only a restart loads the new one (ADR 0115).
// Vortex is closed the way its window's close button does it and started
// again, only on the user's click.

import { useState } from "react";
import { useSession } from "./Actions";
import { toolboxTexts } from "./toolbox-texts";

/** Whether an answer of the mod manager is cured by restarting Vortex. */
export function needsRestart(status: string): boolean {
  return status === "unsupported";
}

/** A button that restarts Vortex, with what became of it. */
export function RestartVortexButton() {
  const { api, lang, linkChanged } = useSession();
  const texts = toolboxTexts[lang];
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const restart = async () => {
    setBusy(true);
    setNote(texts.restartingVortex);
    try {
      await api.restartManager();
      setNote(texts.restartedVortex);
      // Vortex takes a few seconds before its link answers again.
      setTimeout(linkChanged, 8000);
    } catch (error: unknown) {
      setNote(String(error));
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
