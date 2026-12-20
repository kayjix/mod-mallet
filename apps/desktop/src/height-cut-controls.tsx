// The height cut of the room views: a switch for the bar and a slim slider
// along the right edge. The rules are in `height-cut.ts`.

import { Ghost, ScissorsLineDashed } from "lucide-react";
import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";
import { useSession } from "./Actions";
import { clampLower, clampUpper, keyMetres, metresLabel, wheelMetres } from "./height-cut";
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
export function HeightCutTool({
  on,
  onChange,
  outside = false,
  unavailable = false,
}: {
  on: boolean;
  onChange: (on: boolean) => void;
  /** In the open world, where only the paths are cut. */
  outside?: boolean;
  /** There are no paths with heights to cut: the button stays, switched off. */
  unavailable?: boolean;
}) {
  const { lang } = useSession();
  return (
    <span className="view-tool">
      <IconToggle
        on={on}
        onChange={onChange}
        icon={<Icon of={ScissorsLineDashed} />}
        disabled={unavailable}
        label={
          unavailable
            ? heightCutTexts[lang].unavailable
            : outside
              ? heightCutTexts[lang].toggleOutside
              : heightCutTexts[lang].toggle
        }
      />
    </span>
  );
}

/** What a page adds to the bar of a view: its own tools; the cut is the view's, never the page's. */
export type BarTools = ReactNode;

/** Whether what lies above the line is faded (the default) rather than cut away, remembered across starts. */
export function useFadeAbove(kind: string): [boolean, (on: boolean) => void] {
  const key = `mallet.heightFade.${kind}`;
  const [on, setOn] = useState(() => {
    try {
      return window.localStorage.getItem(key) !== "off";
    } catch {
      return true;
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

/** The end of the band a value is nearer to: the lower one only where there is one. */
export function nearerEnd(
  value: number,
  upper: number,
  lower: number | undefined,
): "upper" | "lower" {
  if (lower === undefined) {
    return "upper";
  }
  return Math.abs(value - lower) < Math.abs(value - upper) || (value < lower && value < upper)
    ? "lower"
    : "upper";
}

/**
 * The slider of the cut, standing along the right edge of the view: its
 * top is the top of what is drawn, `metres` the height of the cut above the
 * lowest point, `span` the whole height in metres. With `lower` it is a
 * band: a second end below which the paths are left out.
 */
export function HeightCutSlider({
  metres,
  span,
  onChange,
  lower,
  onLower,
  fade,
  onFade,
}: {
  metres: number;
  span: number;
  onChange: (metres: number) => void;
  lower?: number;
  onLower?: (metres: number) => void;
  /** Whether what lies above the line is faded rather than cut away; with `onFade` the slider offers the switch. */
  fade?: boolean;
  onFade?: (fade: boolean) => void;
}) {
  const { lang } = useSession();
  const t = heightCutTexts[lang];
  const track = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState<"upper" | "lower" | null>(null);
  const now = useRef({ metres, span, onChange, lower, onLower });
  now.current = { metres, span, onChange, lower, onLower };
  const banded = lower !== undefined && onLower !== undefined;

  /** The metres a point of the screen stands for on the slider. */
  const valueAt = (clientY: number): number | null => {
    const rect = track.current?.getBoundingClientRect();
    if (rect === undefined || rect.height <= 0) {
      return null;
    }
    return Math.round((1 - (clientY - rect.top) / rect.height) * now.current.span);
  };
  const setEnd = (end: "upper" | "lower", value: number) => {
    const {
      onChange: tellUpper,
      onLower: tellLower,
      metres: up,
      lower: low,
      span: all,
    } = now.current;
    if (end === "lower") {
      tellLower?.(clampLower(value, up, all));
    } else {
      tellUpper(clampUpper(value, low ?? 0, all));
    }
  };

  // The wheel steps the end nearer to it; attached directly so that the page does not scroll.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `valueAt` and `setEnd` read only refs.
  useEffect(() => {
    const element = root.current;
    if (element === null) {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const { metres: at, span: all, lower: low } = now.current;
      const point = valueAt(event.clientY);
      const end = point === null ? "upper" : nearerEnd(point, at, low);
      const from = end === "lower" ? (low ?? 0) : at;
      setEnd(end, wheelMetres(from, all, event.deltaY, event.shiftKey));
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  const onKeyDown = (end: "upper" | "lower") => (event: KeyboardEvent<HTMLDivElement>) => {
    const from = end === "lower" ? (lower ?? 0) : metres;
    const next = keyMetres(from, span, event.key, event.shiftKey);
    if (next !== null) {
      event.preventDefault();
      event.stopPropagation();
      setEnd(end, next);
    }
  };
  const thumbs = useRef<Record<"upper" | "lower", HTMLDivElement | null>>({
    upper: null,
    lower: null,
  });
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    const value = valueAt(event.clientY);
    if (value === null) {
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    const end = nearerEnd(value, metres, lower);
    thumbs.current[end]?.focus({ preventScroll: true });
    setDragging(end);
    setEnd(end, value);
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const value = dragging === null ? null : valueAt(event.clientY);
    if (dragging !== null && value !== null) {
      setEnd(dragging, value);
    }
  };
  const shareOf = (value: number) => (span <= 0 ? 1 : value / span);
  const share = shareOf(metres);
  const thumb = (end: "upper" | "lower", value: number) => (
    <div
      key={end}
      className="height-cut-thumb"
      data-end={end}
      ref={(element) => {
        thumbs.current[end] = element;
      }}
      style={{ bottom: `${shareOf(value) * 100}%` }}
      role="slider"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={end === "lower" ? t.lowerSlider : t.slider}
      aria-valuemin={0}
      aria-valuemax={span}
      aria-valuenow={Math.round(value * 10) / 10}
      aria-valuetext={(end === "lower" ? t.lowerValueText : t.valueText)(metresLabel(value))}
      onKeyDown={onKeyDown(end)}
    >
      <span className="height-cut-label">{metresLabel(value)}</span>
    </div>
  );
  return (
    <div
      className="height-cut"
      ref={root}
      title={banded ? t.bandHint : t.sliderHint}
      data-band={banded || undefined}
    >
      <div
        className="height-cut-track"
        ref={track}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={() => setDragging(null)}
        onPointerCancel={() => setDragging(null)}
      >
        <div className="height-cut-above" style={{ height: `${(1 - share) * 100}%` }} />
        {banded && (
          <div className="height-cut-below" style={{ height: `${shareOf(lower) * 100}%` }} />
        )}
        {thumb("upper", metres)}
        {banded && thumb("lower", lower)}
      </div>
      {onFade !== undefined && (
        <button
          type="button"
          className="height-cut-fade"
          aria-pressed={fade === true}
          title={fade === true ? t.fadeOnHint : t.fadeOffHint}
          aria-label={t.fade}
          onClick={() => onFade(fade !== true)}
        >
          <Icon of={Ghost} />
        </button>
      )}
    </div>
  );
}
