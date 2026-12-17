// The texts of keeping an installed patch working (ADR 0116), in the
// window's language. The words themselves are in `patch-care-words.ts`, so
// that tests can reach them without the window.

import { useSession } from "./Actions";
import { type PatchCareTexts, patchCareTexts } from "./patch-care-words.ts";

export { type PatchCareTexts, patchCareTexts, someNames } from "./patch-care-words.ts";

/** The texts in the window's language. */
export function usePatchCareTexts(): PatchCareTexts {
  return patchCareTexts[useSession().lang];
}
