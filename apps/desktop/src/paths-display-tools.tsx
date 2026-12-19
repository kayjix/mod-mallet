// The bar's switches for what the page of paths draws of the nets that lie
// over each other (see `paths-display.ts`): one button that goes through
// all, only the repair's and only the game's, and one that leaves out what a
// repair takes out. Signs only; their words are in the tooltips.

import { Eraser, Gamepad2, Layers, Wrench } from "lucide-react";
import { useSession } from "./Actions";
import { type NetsMode, nextNets, pathsDisplay } from "./paths-display";
import { pathsDisplayTexts } from "./paths-display-texts";
import { Icon } from "./ui/icon";
import { IconToggle } from "./ui/icon-badge";
import "./ui/icon-badge.css";
import { useShared } from "./use-shared";

/** The sign of each mode: layers for all of them, a wrench for the repair, a controller for the game. */
const SIGN: Record<NetsMode, typeof Layers> = { all: Layers, repair: Wrench, game: Gamepad2 };

/** The two switches of the bar. */
export function PathsDisplayTools() {
  const { lang } = useSession();
  const t = pathsDisplayTexts[lang];
  const [display, setDisplay] = useShared(pathsDisplay);
  const next = nextNets(display.nets);
  const label = t.nets(t.modes[display.nets], t.modes[next]);
  return (
    <span className="view-tool">
      <button
        type="button"
        className="icon-toggle"
        aria-pressed={display.nets !== "all"}
        title={label}
        aria-label={label}
        onClick={() => setDisplay({ ...display, nets: next })}
      >
        <Icon of={SIGN[display.nets]} />
      </button>
      <IconToggle
        on={display.hideTakenOut}
        onChange={(on) => setDisplay({ ...display, hideTakenOut: on })}
        icon={<Icon of={Eraser} />}
        label={t.hideTakenOut}
      />
    </span>
  );
}
