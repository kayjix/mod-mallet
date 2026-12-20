// The one way the window shows that an action failed.

import { actionTexts } from "./action-texts";
import type { Lang } from "./i18n";
import { Notice } from "./ui/kit";

/** The failure of an action, as a notice; nothing where there is none. */
export function ActionFailure({
  error,
  lang,
  row,
}: {
  error: string | null;
  lang: Lang;
  row?: boolean;
}) {
  if (error === null) {
    return null;
  }
  return (
    <Notice tone="danger" role="alert" row={row}>
      <p>{actionTexts[lang].failed(error)}</p>
    </Notice>
  );
}
