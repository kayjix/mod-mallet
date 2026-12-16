// The top bar's page-actions slot (ADR 0121): a page puts its one main
// action, and at most one beside it, here instead of drawing a head of its
// own. The top bar owns the slot; a page renders `PageActions` anywhere in
// its tree and its children appear in the bar.

import { type ReactNode, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";

let slot: HTMLElement | null = null;
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Called by the top bar with the element that holds the actions; null when it goes. */
export function registerPageActionsSlot(element: HTMLElement | null) {
  slot = element;
  for (const listener of listeners) {
    listener();
  }
}

/** Shows its children in the top bar's page-actions slot; nothing where there is no top bar. */
export function PageActions({ children }: { children: ReactNode }) {
  const target = useSyncExternalStore(
    subscribe,
    () => slot,
    () => null,
  );
  if (target === null || children === null || children === undefined || children === false) {
    return null;
  }
  return createPortal(children, target);
}
