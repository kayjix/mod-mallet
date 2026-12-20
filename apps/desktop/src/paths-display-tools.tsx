// The one button of the bar for how the page of paths draws its nets: it
// opens a small panel with the nets that lie over each other (all of them,
// only the repair's, only the game's), the switch for what a repair takes
// out. They sit behind one sign so that
// the bar of a view stays short (see `paths-display.ts`). Words are short
// here and fuller in the tooltips.

import { Eraser, Gamepad2, Layers, Wrench } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import { NETS_MODES, type NetsMode, narrowed, pathsDisplay } from "./paths-display";
import { pathsDisplayTexts } from "./paths-display-texts";
import { Icon } from "./ui/icon";
import { useShared } from "./use-shared";
import "./paths-display-tools.css";

/** The sign of each mode: layers for all of them, a wrench for the repair, a controller for the game. */
const SIGN: Record<NetsMode, typeof Layers> = { all: Layers, repair: Wrench, game: Gamepad2 };

/**
 * The button and panel of the bar. The height cut is not in it: it has a
 * button of its own in the bar of every view (rule T2).
 */
export function PathsDisplayMenu() {
  const { lang } = useSession();
  const t = pathsDisplayTexts[lang];
  const [display, setDisplay] = useShared(pathsDisplay);
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!open) {
      return;
    }
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const keys = (event: KeyboardEvent) => {
    if (open && event.key === "Escape") {
      // Closes the panel only.
      event.stopPropagation();
      setOpen(false);
      button.current?.focus();
    }
  };
  const changed = narrowed(display);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only catches Escape for the panel inside
    <span className="view-tool paths-display" ref={root} onKeyDown={keys}>
      <button
        ref={button}
        type="button"
        className="icon-toggle"
        aria-pressed={changed}
        aria-expanded={open}
        aria-haspopup="true"
        title={t.menu}
        aria-label={t.menu}
        onClick={() => setOpen(!open)}
      >
        <Icon of={SIGN[display.nets]} />
      </button>
      {open && (
        <div className="paths-display-panel">
          <div className="paths-display-row">
            <span className="paths-display-name">{t.netsName}</span>
            <span className="paths-display-segments">
              {NETS_MODES.map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className="paths-display-segment"
                  aria-pressed={display.nets === mode}
                  title={t.modeTips[mode]}
                  onClick={() => setDisplay({ ...display, nets: mode })}
                >
                  <Icon of={SIGN[mode]} />
                  {t.modes[mode]}
                </button>
              ))}
            </span>
          </div>
          <button
            type="button"
            className="paths-display-switch"
            aria-pressed={display.hideTakenOut}
            title={t.hideTakenOutTip}
            onClick={() => setDisplay({ ...display, hideTakenOut: !display.hideTakenOut })}
          >
            <Icon of={Eraser} />
            {t.hideTakenOut}
          </button>
        </div>
      )}
    </span>
  );
}
