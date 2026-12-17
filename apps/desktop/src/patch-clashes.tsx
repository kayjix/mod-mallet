// Where the patch being edited decides something differently from another
// patch of the user's: a quiet line with an (i) that lists the places. The
// engine reads the other written patches; nothing is written.

import { useEffect, useState } from "react";
import { useSession } from "./Actions";
import type { Patch } from "./generated/rendered-report";
import type { PatchClash } from "./generated/written-patch";
import { InfoTip } from "./info-tip";
import { usePatchCompactTexts } from "./patch-compact-texts";

/** How long the page waits after the last change before it asks. */
const WAIT_MS = 400;

/** The clashes of `patch` with the user's other written patches, once known. */
export function usePatchClashes(patch: Patch): PatchClash[] {
  const { api } = useSession();
  const [found, setFound] = useState<PatchClash[]>([]);
  useEffect(() => {
    let current = true;
    const timer = setTimeout(() => {
      api
        .patchClashes(patch)
        .then((clashes) => {
          if (current) {
            setFound(clashes);
          }
        })
        .catch(() => {
          if (current) {
            setFound([]);
          }
        });
    }, WAIT_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [api, patch]);
  return found;
}

/** The line: how many things another patch decides differently, the places behind the (i). */
export function PatchClashesLine({ patch }: { patch: Patch }) {
  const c = usePatchCompactTexts();
  const clashes = usePatchClashes(patch);
  if (clashes.length === 0) {
    return null;
  }
  return (
    <p className="patch-mods-line patch-clashes-line">
      <span>{c.clashes(clashes.length)}</span>
      <InfoTip
        text={[
          c.clashesNote,
          ...clashes.map((clash) => c.clashLine(clash.patch, clash.kind, clash.record)),
        ].join("\n")}
      />
    </p>
  );
}
