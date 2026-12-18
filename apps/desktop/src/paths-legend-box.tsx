// The one legend of the 3D views' paths mode, out of the way: a small row in
// the corner of the view (the switch of what the view shows always at hand),
// opened by a click to the full legend. Whether it is open is remembered.

import { ChevronDown, ChevronUp } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Icon } from "./ui/icon";

/** Where the browser keeps whether the legend is open; only a convenience. */
const OPEN_KEY = "mod-mallet.paths-legend.open";

/** Whether the legend was left open; closed by default. */
function rememberedOpen(): boolean {
  try {
    return localStorage.getItem(OPEN_KEY) === "on";
  } catch {
    return false;
  }
}

/** Whether the legend is open, kept for the next visit. */
export function useLegendOpen(): [boolean, (open: boolean) => void] {
  const [open, setOpen] = useState(rememberedOpen);
  return [
    open,
    (next) => {
      setOpen(next);
      try {
        localStorage.setItem(OPEN_KEY, next ? "on" : "off");
      } catch {
        // Only a convenience.
      }
    },
  ];
}

/**
 * The legend's box: a row with the title, a glimpse of its colours and the
 * `switcher`, and under it, once opened, the `children`. `className` is the
 * kind of legend it is.
 */
export function LegendBox({
  title,
  show,
  hide,
  glimpse,
  switcher,
  className,
  children,
}: {
  title: string;
  /** The tooltip of the closed legend's button, and of the open one's. */
  show: string;
  hide: string;
  /** Small swatches of what the legend names, to see in the closed row. */
  glimpse?: ReactNode;
  /** What always shows: the switch of what the view shows. */
  switcher?: ReactNode;
  className: string;
  children: ReactNode;
}) {
  const [open, setOpen] = useLegendOpen();
  return (
    <section className={className} data-open={open} aria-label={title}>
      <div className="paths-legend-head">
        <button
          type="button"
          className="paths-legend-toggle"
          aria-expanded={open}
          title={open ? hide : show}
          onClick={() => setOpen(!open)}
        >
          <Icon of={open ? ChevronDown : ChevronUp} size={14} />
          <strong className="paths-legend-title">{title}</strong>
          {!open && glimpse !== undefined && (
            <span className="paths-legend-glimpse">{glimpse}</span>
          )}
        </button>
        {switcher}
      </div>
      {open && <div className="paths-legend-body">{children}</div>}
    </section>
  );
}
