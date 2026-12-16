// The tools of paths in the 3D views (ADR 0095, 0098): connecting pieces,
// blocking them, filling a gap and attaching a door: their ids and signs.
// They are registered by `path-edit-tools.tsx`.

import { Ban, DoorOpen, Link2, PaintBucket } from "lucide-react";
import { Icon } from "./ui/icon";

/** The tools of paths that have a place in the bar and the ring, in order. */
export const PATH_TOOL_IDS = ["paths.connect", "paths.block", "paths.fill", "paths.door"] as const;

/** A tool of paths that has a place in the bar and the ring. */
export type PathToolId = (typeof PATH_TOOL_IDS)[number];

function ConnectIcon() {
  return <Icon of={Link2} className="view-sign" />;
}

function BlockIcon() {
  return <Icon of={Ban} className="view-sign" />;
}

function FillIcon() {
  return <Icon of={PaintBucket} className="view-sign" />;
}

function DoorPathIcon() {
  return <Icon of={DoorOpen} className="view-sign" />;
}

/** The sign of each tool of paths. */
export const PATH_TOOL_ICONS = {
  "paths.connect": ConnectIcon,
  "paths.block": BlockIcon,
  "paths.fill": FillIcon,
  "paths.door": DoorPathIcon,
} as const;
