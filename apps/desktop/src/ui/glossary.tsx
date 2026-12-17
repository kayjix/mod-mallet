// The few words of Mod Mallet that a newcomer has not met: what each means,
// as a tooltip on the word where it stands in a label or a heading. A
// tooltip (not an ⓘ button) so that it also works inside a button or a tab.

import type { ReactNode } from "react";
import { useSession } from "../Actions";
import { glossaryText, type TermId } from "./glossary-texts";
import "./glossary.css";

/** A word with its explanation as a tooltip, marked by a dotted underline. */
export function Term({ id, children }: { id: TermId; children: ReactNode }) {
  const { lang } = useSession();
  return (
    <span className="glossary-term" title={glossaryText(lang, id)}>
      {children}
    </span>
  );
}
