// What the debug page's commands return (crates/mallet-engine/src/diagnostics.rs).

/** One warning or error from a log. */
export interface LoggedProblem {
  source: "app" | "extension";
  level: "warn" | "error";
  /** When, as the log wrote it (UTC). */
  time: string;
  text: string;
}

/** The logs, versions and cache of this Mod Mallet. */
export interface Diagnostics {
  appVersion: string;
  os: string;
  appLog: string[];
  extensionLog: string[] | null;
  problems: LoggedProblem[];
  extensionInstalled: string | null;
  extensionRunning: string | null;
  cacheBytes: number | null;
  cacheAgeSecs: number | null;
}

/** How things stand between Mod Mallet and Vortex. */
export interface LinkState {
  installed: boolean;
  running: boolean;
  restartNeeded: boolean;
}
