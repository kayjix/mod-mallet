// The places of the tools of paths in the 3D views (ADR 0095): connecting
// pieces, blocking them, filling a gap and attaching a door. Their work is
// done by the engine and built apart; until a tool is registered with its
// id (`tool-registry.ts`), its place shows it greyed out with why.

import { pathToolTexts } from "./path-tool-texts";
import { registerViewTool } from "./tool-registry";

/** The tools of paths that have a place in the bar and the ring, in order. */
export const PATH_TOOL_IDS = ["paths.connect", "paths.block", "paths.fill", "paths.door"] as const;

/** A tool of paths whose place is kept until it is built. */
export type PathToolId = (typeof PATH_TOOL_IDS)[number];

function ConnectIcon() {
  return (
    <svg
      className="view-sign"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M3 18 9 6h3" />
      <path d="M21 18 15 6h-3" />
      <path d="M12 6v12" strokeDasharray="2 2" />
    </svg>
  );
}

function BlockIcon() {
  return (
    <svg
      className="view-sign"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M4 19 12 5l8 14z" />
      <path d="M8 13h8" strokeWidth="3" />
    </svg>
  );
}

function FillIcon() {
  return (
    <svg
      className="view-sign"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M3 19 9 7l3 6" />
      <path d="M21 19 15 7l-3 6" />
      <path d="M9 7h6" />
      <path d="M12 13v6M9 16h6" />
    </svg>
  );
}

function DoorPathIcon() {
  return (
    <svg
      className="view-sign"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M13 21V4h7v17" />
      <path d="M17.5 12.5v.1" />
      <path d="M2 21l4-8h4" />
      <path d="M10 13l3 3" />
    </svg>
  );
}

const ICONS = {
  "paths.connect": ConnectIcon,
  "paths.block": BlockIcon,
  "paths.fill": FillIcon,
  "paths.door": DoorPathIcon,
} as const;

/**
 * Keeps the places of the tools of paths: each greyed out, saying it is
 * not built yet, until the tool registers itself with the same id.
 */
export function registerPathToolPlaces() {
  PATH_TOOL_IDS.forEach((id, index) => {
    registerViewTool({
      id,
      target: "paths",
      order: 10 + index * 10,
      label: (lang) => pathToolTexts[lang].names[id],
      icon: () => {
        const Icon = ICONS[id];
        return <Icon />;
      },
      ready: (_, lang) => pathToolTexts[lang].notYet,
      run: () => undefined,
    });
  });
}
