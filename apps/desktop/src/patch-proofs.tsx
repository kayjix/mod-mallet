// What was written and what reading it back proved (package 7.9): the
// archive's place, and one line for every kind of repair the patch carries,
// the ones that are not as planned first and opened.

import { Check, TriangleAlert } from "lucide-react";
import { useSession } from "./Actions";
import type { WrittenPatch } from "./generated/written-patch";
import { InfoTip } from "./info-tip";
import { usePatchCompactTexts } from "./patch-compact-texts";
import type { PatchTexts } from "./patch-texts";
import { type ProofRow, proofSummary } from "./repair-proofs";
import { Icon } from "./ui/icon";
import { Notice } from "./ui/notice";
import { CappedList } from "./ui/pager";

/** One repair of the read-back, in words. */
function ProofLine({ row }: { row: ProofRow }) {
  const c = usePatchCompactTexts();
  return (
    <li className="patch-proof" data-proven={row.proven}>
      <Icon of={row.proven ? Check : TriangleAlert} />
      <code>{row.key}</code>
      <span className="aside">
        {row.proven ? c.proofOk : c.proofNot}
        {row.lostCount > 0 ? ` · ${c.proofLost(row.lostCount)}` : ""}
        {row.reachChecked ? "" : ` · ${c.proofNoReach}`}
      </span>
    </li>
  );
}

/** The file just written, and what reading its paths back showed. */
export function WrittenNote({ written, p }: { written: WrittenPatch; p: PatchTexts }) {
  const { t, api } = useSession();
  const c = usePatchCompactTexts();
  const summary = proofSummary(written);
  const allProven = summary.proven === summary.total;
  return (
    <div className="patch-file">
      <span>
        {p.written} <code>{written.path}</code>
      </span>
      <button type="button" className="small" onClick={() => api.openFolder("patches")}>
        {t.openFolder}
      </button>
      {(written.clashes ?? []).length > 0 && (
        <Notice
          tone="warning"
          role="status"
          details={[
            c.clashesNote,
            ...(written.clashes ?? []).map((clash) =>
              c.clashLine(clash.patch, clash.kind, clash.record),
            ),
          ].join("\n")}
        >
          {c.clashes((written.clashes ?? []).length)}
        </Notice>
      )}
      {summary.total > 0 && (
        <div className="patch-proofs">
          <p className="patch-proofs-line" data-proven={allProven}>
            <Icon of={allProven ? Check : TriangleAlert} />
            {allProven ? c.proofsAll(summary.total) : c.proofsSome(summary.proven, summary.total)}
            <InfoTip
              text={[
                c.proofsNote,
                ...(allProven ? [] : [c.proofNotNote]),
                summary.byKind
                  .map((each) => c.proofKindCount(c.proofKind[each.kind], each.proven, each.total))
                  .join(" · "),
              ].join("\n")}
            />
          </p>
          <CappedList
            className="patch-proof-list"
            items={summary.rows}
            size={10}
            render={(row) => <ProofLine key={`${row.kind}:${row.key}`} row={row} />}
          />
        </div>
      )}
    </div>
  );
}
