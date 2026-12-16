// The tools of paths in the 3D views (ADR 0095, 0098): connecting pieces,
// blocking them, filling a gap and attaching a door: their ids and signs.
// They are registered by `path-edit-tools.tsx`.

/** The tools of paths that have a place in the bar and the ring, in order. */
export const PATH_TOOL_IDS = ["paths.connect", "paths.block", "paths.fill", "paths.door"] as const;

/** A tool of paths that has a place in the bar and the ring. */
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

/** The sign of each tool of paths. */
export const PATH_TOOL_ICONS = {
  "paths.connect": ConnectIcon,
  "paths.block": BlockIcon,
  "paths.fill": FillIcon,
  "paths.door": DoorPathIcon,
} as const;
