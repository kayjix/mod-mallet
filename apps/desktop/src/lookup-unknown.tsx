// What a decision says where a lookup it needs could not be read: the part
// stays as it is and the user can ask again.

import { actionTexts } from "./action-texts";
import type { Lang } from "./i18n";
import { Notice } from "./ui/kit";

/** The lookups a decision can wait for. */
export type UnknownWhat = "ties" | "walks" | "anchors";

/** The notice that `what` is not known, with a button to ask again. */
export function LookupUnknown({
  what,
  lang,
  onRetry,
  row,
  plugins,
}: {
  what: UnknownWhat;
  lang: Lang;
  onRetry?: () => void;
  row?: boolean;
  /** The plugins that could not be read, when that is why it is not known. */
  plugins?: readonly string[];
}) {
  const say = actionTexts[lang].unknown;
  return (
    <Notice
      tone="warning"
      role="alert"
      row={row}
      actions={
        onRetry === undefined ? undefined : (
          <button type="button" onClick={onRetry}>
            {say.retry}
          </button>
        )
      }
    >
      <p>{say[what]}</p>
      {plugins !== undefined && plugins.length > 0 && <p>{say.unreadable(plugins.join(", "))}</p>}
    </Notice>
  );
}
