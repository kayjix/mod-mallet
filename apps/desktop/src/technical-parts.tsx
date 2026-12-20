// The parts of the page of a duel that are about technical files
// (package 7.7): the folded group, the line that says how a file is
// decided, and the notice for a duel the clear rules settle as a whole.

import type { ReactNode } from "react";
import { useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import { duelNames, usePick } from "./Duels";
import type { FileComparison } from "./generated/file-comparison";
import type { DuelFile, RenderedDuel, RenderedFinding } from "./generated/rendered-report";
import { duelVerdict, type FileVerdict } from "./technical-files.ts";
import { useTechnicalFilesTexts } from "./technical-files-texts";
import { Disclosure } from "./ui/disclosure";
import { Notice } from "./ui/notice";

/** The technical files of a duel, folded: they are not what a person chooses by looking. */
export function TechnicalGroup({ count, children }: { count: number; children: ReactNode }) {
  const c = useTechnicalFilesTexts();
  return (
    <Disclosure className="technical-group" title={c.group(count)}>
      <p className="aside">{c.groupHint}</p>
      {children}
    </Disclosure>
  );
}

/** How one file is decided, in a sentence, with `names` of the two sides. */
export function VerdictLine({
  verdict,
  names,
}: {
  verdict: FileVerdict;
  names: readonly [string, string];
}) {
  const c = useTechnicalFilesTexts();
  return (
    <p className="aside technical-verdict" data-kind={verdict.kind}>
      {c.line(verdict, names)}
    </p>
  );
}

/**
 * For a duel whose every file is a technical one that is the same or that
 * a clear rule decides, to one side: says so and offers to let that side
 * win, and afterwards says it was decided so. Nothing for any other duel.
 */
export function TechnicalDuelNotice({
  rendered,
  byId,
  files,
  comparisons,
}: {
  rendered: RenderedDuel;
  byId: Map<string, RenderedFinding>;
  files: readonly DuelFile[];
  comparisons: readonly FileComparison[] | null | undefined;
}) {
  const { decisions, mods, lang } = useSession();
  const c = useTechnicalFilesTexts();
  const { busy, error, pick } = usePick(rendered, byId);
  const { duel } = rendered;
  const verdict = duelVerdict(duel, files, comparisons);
  if (verdict.kind !== "decided") {
    return null;
  }
  const winner = duelNames(duel, mods)[verdict.side];
  const decided = decisions[duel.id];
  if (decided === verdict.side) {
    return (
      <Notice tone="ok" role="status" className="technical-notice">
        {c.settled(winner, verdict.reasons)}
      </Notice>
    );
  }
  if (decided !== undefined) {
    return null;
  }
  return (
    <>
      <Notice
        tone="info"
        className="technical-notice"
        actions={
          <button
            type="button"
            className="primary small"
            disabled={busy}
            onClick={() => pick(verdict.side)}
          >
            {c.take(winner)}
          </button>
        }
      >
        {c.duelNotice(winner, verdict.reasons)}
      </Notice>
      <ActionFailure error={error} lang={lang} />
    </>
  );
}
