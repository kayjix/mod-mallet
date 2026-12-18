// When the window itself runs into an error: what was drawn stays a page
// that says so and offers to load again, instead of a blank window, and the
// error goes into the app's log, as a release build has no console to read
// it in (docs/src/reference/logs.md).

import { invoke } from "@tauri-apps/api/core";
import { Component, type ErrorInfo, type ReactNode } from "react";
import { initialLang, type Lang } from "./i18n";
import { EmptyState } from "./ui/kit";

const TEXTS: Record<Lang, { broken: string; reload: string }> = {
  en: {
    broken: "Something went wrong while drawing this window.",
    reload: "Load again",
  },
  de: {
    broken: "Beim Zeichnen dieses Fensters ist etwas schiefgegangen.",
    reload: "Neu laden",
  },
};

/** The most of one error that goes into the log. */
const MOST = 4000;

/** The text of an error as it goes into the log: message, then where. */
export function errorText(error: unknown, where?: string | null): string {
  const head =
    error instanceof Error ? (error.stack ?? `${error.name}: ${error.message}`) : String(error);
  const text = where ? `${head}\n${where}` : head;
  return text.length > MOST ? text.slice(0, MOST) : text;
}

/** Writes an error of the window into the app's log, or to the console outside the app. */
export function reportWindowError(error: unknown, where?: string | null): void {
  const text = errorText(error, where);
  if ("__TAURI_INTERNALS__" in window) {
    invoke("log_window_error", { text }).catch(() => {
      // Without the log the error is lost, but the window must go on.
    });
  } else {
    console.error(text);
  }
}

/** Sends errors nothing caught into the log as well. */
export function listenForWindowErrors(): void {
  window.addEventListener("error", (event) => reportWindowError(event.error ?? event.message));
  window.addEventListener("unhandledrejection", (event) => reportWindowError(event.reason));
}

/** Catches an error while drawing, logs it and offers to load the window again. */
export class WindowErrorBoundary extends Component<{ children: ReactNode }, { broken: boolean }> {
  override state = { broken: false };

  static getDerivedStateFromError(): { broken: boolean } {
    return { broken: true };
  }

  override componentDidCatch(error: Error, info: ErrorInfo): void {
    reportWindowError(error, info.componentStack);
  }

  override render(): ReactNode {
    if (!this.state.broken) {
      return this.props.children;
    }
    const texts = TEXTS[initialLang()];
    return (
      <main className="window-broken">
        <EmptyState
          action={
            <button type="button" className="primary" onClick={() => window.location.reload()}>
              {texts.reload}
            </button>
          }
        >
          {texts.broken}
        </EmptyState>
      </main>
    );
  }
}
