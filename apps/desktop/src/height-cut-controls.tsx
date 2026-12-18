// The height cut of the room views: a switch for the bar and a slim slider
// along the right edge. The rules are in `height-cut.ts`.

import { ScissorsLineDashed } from "lucide-react";
import { type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import { clampMetres, keyMetres, metresLabel, wheelMetres } from "./height-cut";
import { heightCutTexts } from "./height-cut-texts";
import "./height-cut-controls.css";
import { Icon } from "./ui/icon";
import { IconToggle } from "./ui/icon-badge";

/** Whether the cut is on in a kind of view ("interior"), remembered across starts. */
export function useHeightCutOn(kind: string): [boolean, (on: boolean) => void] {
  const key = `mallet.heightCut.${kind}`;
  const [on, setOn] = useState(() => {
    try {
      return window.localStorage.getItem(key) === "on";
    } catch {
      return false;
    }
  });
  return [
    on,
    (value) => {
      setOn(value);
      try {
        window.localStorage.setItem(key, value ? "on" : "off");
      } catch {
        // Kept for this run only.
      }
    },
  ];
}

/** The switch of the cut, one sign in the bar. */
export function HeightCutTool({ on, onChange }: { on: boolean; onChange: (on: boolean) => void }) {
  const { lang } = useSession();
  return (
    <span className="view-tool">
      <IconToggle
        on={on}
        onChange={onChange}
        icon={<Icon of={ScissorsLineDashed} />}
        label={heightCutTexts[lang].toggle}
      />
    </span>
  );
}

/**
 * The slider of the cut, standing along the right edge of the view: its
 * top is the top of the place, `metres` the height of the cut above the
 * lowest point, `span` the whole height in metres.
 */
export function HeightCutSlider({
  metres,
  span,
  onChange,
}: {
  metres: number;
  span: number;
  onChange: (metres: number) => void;
}) {
  const { lang } = useSession();
  const t = heightCutTexts[lang];
  const track = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);
  const now = useRef({ metres, span, onChange });
  now.current = { metres, span, onChange };

  // The wheel steps; attached directly so that the page does not scroll.
  useEffect(() => {
    const element = root.current;
    if (element === null) {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const { metres: at, span: all, onChange: tell } = now.current;
      tell(wheelMetres(at, all, event.deltaY, event.shiftKey));
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = keyMetres(metres, span, event.key, event.shiftKey);
    if (next !== null) {
      event.preventDefault();
      event.stopPropagation();
      onChange(next);
    }
  };
  const setFrom = (clientY: number) => {
    const rect = track.current?.getBoundingClientRect();
    if (rect === undefined || rect.height <= 0) {
      return;
    }
    const share = 1 - (clientY - rect.top) / rect.height;
    onChange(clampMetres(Math.round(share * span), span));
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    event.currentTarget.focus({ preventScroll: true });
    setDragging(true);
    setFrom(event.clientY);
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (dragging) {
      setFrom(event.clientY);
    }
  };
  const label = metresLabel(metres);
  const share = span <= 0 ? 1 : metres / span;
  return (
    <div className="height-cut" ref={root} title={t.sliderHint}>
      <div
        className="height-cut-track"
        ref={track}
        role="slider"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={t.slider}
        aria-valuemin={0}
        aria-valuemax={span}
        aria-valuenow={Math.round(metres * 10) / 10}
        aria-valuetext={t.valueText(label)}
        onKeyDown={onKeyDown}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={() => setDragging(false)}
        onPointerCancel={() => setDragging(false)}
      >
        <div className="height-cut-above" style={{ height: `${(1 - share) * 100}%` }} />
        <div className="height-cut-thumb" style={{ bottom: `${share * 100}%` }}>
          <span className="height-cut-label">{label}</span>
        </div>
      </div>
    </div>
  );
}
