// The floor control of the interior views: which floor's paths are shown,
// one step up or down, or all of them at once. The paths are drawn over
// everything, so without it those of every floor show through a ceiling.

import { ChevronDown, ChevronUp } from "lucide-react";
import { useSession } from "./Actions";
import { floorTexts } from "./floor-texts";
import { firstKey, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { Icon } from "./ui/icon";

/** The floor looked at (from 0) of `count`, one step up or down, or all of them. */
export function FloorTool({
  floor,
  count,
  all,
  onStep,
  onAll,
}: {
  /** The floor shown, from 0; the floor that "all" would leave when it is on. */
  floor: number;
  count: number;
  all: boolean;
  onStep: (step: 1 | -1) => void;
  onAll: (all: boolean) => void;
}) {
  const { lang } = useSession();
  const f = floorTexts[lang];
  const [bindings] = useKeyBindings();
  const k = useKeyTexts();
  return (
    <fieldset className="view-tool floor-tool" aria-label={f.group}>
      <button
        type="button"
        className="map-zoom-button"
        disabled={!all && floor <= 0}
        onClick={() => onStep(-1)}
        title={f.down(firstKey(bindings, "view.floorDown", k))}
        aria-label={f.down("")}
      >
        <Icon of={ChevronDown} />
      </button>
      <span className="floor-tool-label" role="status">
        {all ? f.all : f.floor(floor + 1, count)}
      </span>
      <button
        type="button"
        className="map-zoom-button"
        disabled={!all && floor >= count - 1}
        onClick={() => onStep(1)}
        title={f.up(firstKey(bindings, "view.floorUp", k))}
        aria-label={f.up("")}
      >
        <Icon of={ChevronUp} />
      </button>
      <button
        type="button"
        className="map-zoom-button floor-tool-all"
        aria-pressed={all}
        onClick={() => onAll(!all)}
        title={f.allHint}
      >
        {f.all}
      </button>
    </fieldset>
  );
}
