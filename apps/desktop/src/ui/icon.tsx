// The one icon set of the app (ADR 0121): Lucide, behind one wrapper so that
// every icon has the same stroke, hides itself from a screen reader and can
// be sized by its class or by `size`. Pages never draw an icon by hand;
// the mallet logo and the mascot are art, not icons, and stay as they are.

import type { LucideIcon } from "lucide-react";

export type { LucideIcon } from "lucide-react";

/** One icon of the set: pass the Lucide glyph as `of`. */
export function Icon({
  of: Glyph,
  className,
  size = 16,
  strokeWidth = 1.8,
  filled = false,
}: {
  of: LucideIcon;
  className?: string;
  /** Pixels; a class that sets a width wins over it. */
  size?: number;
  strokeWidth?: number;
  /** Fills the shape with the text colour, such as a pin that is set. */
  filled?: boolean;
}) {
  return (
    <Glyph
      className={className}
      size={size}
      strokeWidth={strokeWidth}
      fill={filled ? "currentColor" : "none"}
      aria-hidden="true"
      focusable="false"
    />
  );
}
