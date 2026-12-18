// The words of Mal on the page of paths (see paths-mal-words.ts), read for the language of the session.

import { useSession } from "./Actions";
import { type PathsMalTexts, pathsMalTexts } from "./paths-mal-words";

export { type PathsMalTexts, pathsMalTexts };

export function usePathsMalTexts(): PathsMalTexts {
  return pathsMalTexts[useSession().lang];
}
