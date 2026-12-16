// The name of the page that is open (ADR 0121): the shell provides it, and
// the page's `PageHeader` shows it, so that every page opens with its head.

import { createContext, useContext } from "react";

/** The open page's name in the window's language; null where the shell gives none. */
export const PageTitleContext = createContext<string | null>(null);

/** The open page's name. */
export function usePageTitle(): string | null {
  return useContext(PageTitleContext);
}
