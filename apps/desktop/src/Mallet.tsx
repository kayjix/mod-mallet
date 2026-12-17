import { type CSSProperties, type PointerEvent, useEffect, useId, useRef, useState } from "react";
import { HammerGameHost } from "./hammer-game";
import { MALLET_FILL } from "./mallet-skin";
import {
  type Body,
  clampInside,
  type Frame,
  isResting,
  pushSample,
  releaseVelocity,
  type Sample,
  stepBody,
} from "./throw-physics";

/** How many clicks within {@link WINDOW_MS} break the frame. */
const CLICKS = 5;
const WINDOW_MS = 1000;
/** How long the hammer may lie untouched before everything mends. */
const IDLE_MS = 10_000;
/** How long mending takes; matches the CSS animation of the shards. */
const MEND_MS = 900;

/** The frame's corners and edge points, clockwise; with the centre each pair makes a shard. */
const RIM: [number, number][] = [
  [0, 0],
  [210, 0],
  [512, 0],
  [512, 230],
  [512, 512],
  [290, 512],
  [0, 512],
  [0, 270],
];
const CENTRE: [number, number] = [256, 256];

/** The shards of the frame: a triangle each, and where it flies. */
const SHARDS = RIM.map((point, index) => {
  const next = RIM[(index + 1) % RIM.length] ?? point;
  const cx = (CENTRE[0] + point[0] + next[0]) / 3;
  const cy = (CENTRE[1] + point[1] + next[1]) / 3;
  return {
    points: `${CENTRE.join(",")} ${point.join(",")} ${next.join(",")}`,
    dx: (cx - 256) * 3.2,
    dy: (cy - 256) * 3.2 + 260,
    rot: (index % 2 === 0 ? 1 : -1) * (40 + index * 17),
  };
});

type Phase = "whole" | "broken" | "mending";

/** Where the logo is on the screen, where the hammer starts and returns to. */
interface Origin {
  left: number;
  top: number;
  size: number;
}

function reducedMotion(): boolean {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

/** The hammer of the logo, in the logo's coordinates; `clip` names a clip path of its head. */
export function Hammer({ clip }: { clip: string }) {
  return (
    <g transform="translate(307.2 204.8) scale(0.9341) rotate(45)">
      <path
        style={{ fill: MALLET_FILL.handle }}
        d="M -17,80 L 17,80 L 24.99,321.17 A 25 25 0 1 1 -24.99,321.17 Z"
      />
      <path style={{ fill: MALLET_FILL.handleShade }} d="M 5,80 L 17,80 L 24.9,321 L 9,321 Z" />
      <path
        style={{ fill: MALLET_FILL.head }}
        d="M -122,-56 H 122 A 170 170 0 0 1 122,56 H -122 A 170 170 0 0 1 -122,-56 Z"
      />
      <g clipPath={`url(#${clip})`}>
        <rect style={{ fill: MALLET_FILL.band }} x="-92" y="-60" width="16" height="120" />
        <rect style={{ fill: MALLET_FILL.band }} x="76" y="-60" width="16" height="120" />
        <circle style={{ fill: MALLET_FILL.headShade }} cx="0" cy="-606" r="600" />
      </g>
    </g>
  );
}

/**
 * The hammer once it is loose: it falls, bounces off the edges of the
 * window, can be grabbed and thrown, and asks to go home when it has been
 * left alone long enough. Its position is written straight into the style,
 * not through React, so that it moves at the screen's pace. When it lies
 * still nothing runs at all until it is touched or the window changes.
 */
function LooseHammer({
  origin,
  mending,
  clip,
  onIdle,
}: {
  origin: Origin;
  mending: boolean;
  clip: string;
  onIdle: () => void;
}) {
  const element = useRef<SVGSVGElement>(null);
  const state = useRef({
    body: { x: 0, y: 0, vx: 260, vy: -380, angle: 0, spin: 540 } as Body,
    dragging: false,
    pointer: -1,
    grab: { x: 0, y: 0 },
    trail: [] as Sample[],
    mendFrom: null as { x: number; y: number; angle: number; at: number } | null,
  });
  const idle = useRef(onIdle);
  idle.current = onIdle;
  /** Starts the animation again, and cancels the wait for going home. */
  const wake = useRef<() => void>(() => undefined);

  const frame = (): Frame => ({
    left: origin.left,
    top: origin.top,
    size: origin.size,
    width: window.innerWidth,
    height: window.innerHeight,
  });
  const paint = () => {
    const { body } = state.current;
    if (element.current !== null) {
      element.current.style.transform = `translate(${body.x}px, ${body.y}px) rotate(${body.angle}deg)`;
    }
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: frame and paint read only refs and origin
  useEffect(() => {
    let raf = 0;
    let timer = 0;
    let previous = performance.now();
    const tick = (now: number) => {
      raf = 0;
      const s = state.current;
      const dt = Math.min(0.05, (now - previous) / 1000);
      previous = now;
      if (mending) {
        s.mendFrom ??= { x: s.body.x, y: s.body.y, angle: s.body.angle % 360, at: now };
        const share = Math.min(1, (now - s.mendFrom.at) / MEND_MS);
        const eased = 1 - (1 - share) ** 3;
        s.body = {
          ...s.body,
          x: s.mendFrom.x * (1 - eased),
          y: s.mendFrom.y * (1 - eased),
          angle: s.mendFrom.angle * (1 - eased),
        };
        paint();
        if (share < 1) {
          raf = requestAnimationFrame(tick);
        }
        return;
      }
      if (s.dragging) {
        // The pointer moves it; nothing to compute until it is let go.
        paint();
        return;
      }
      s.body = stepBody(s.body, dt, frame());
      paint();
      if (isResting(s.body, frame())) {
        // Lying still: one wait for going home, no work per frame.
        if (timer === 0) {
          timer = window.setTimeout(() => idle.current(), IDLE_MS);
        }
        return;
      }
      raf = requestAnimationFrame(tick);
    };
    const wakeUp = () => {
      window.clearTimeout(timer);
      timer = 0;
      if (raf === 0) {
        previous = performance.now();
        raf = requestAnimationFrame(tick);
      }
    };
    wake.current = wakeUp;
    // A resized window may leave a resting hammer outside of it.
    const onResize = () => {
      if (!mending) {
        wakeUp();
      }
    };
    window.addEventListener("resize", onResize);
    wakeUp();
    return () => {
      window.removeEventListener("resize", onResize);
      cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      wake.current = () => undefined;
    };
  }, [mending, origin]);

  const grab = (event: PointerEvent<SVGSVGElement>) => {
    if (mending) {
      return;
    }
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // A pointer that is already gone cannot be captured; the drag still works while it moves over the hammer.
    }
    const s = state.current;
    s.dragging = true;
    s.pointer = event.pointerId;
    s.grab = { x: event.clientX - s.body.x, y: event.clientY - s.body.y };
    s.trail = [{ t: performance.now(), x: s.body.x, y: s.body.y }];
    s.body = { ...s.body, vx: 0, vy: 0, spin: 0 };
    wake.current();
  };
  const move = (event: PointerEvent<SVGSVGElement>) => {
    const s = state.current;
    if (!s.dragging || event.pointerId !== s.pointer) {
      return;
    }
    const inside = clampInside(
      { x: event.clientX - s.grab.x, y: event.clientY - s.grab.y, angle: s.body.angle },
      frame(),
    );
    s.body = { ...s.body, ...inside };
    s.trail = pushSample(s.trail, { t: performance.now(), ...inside });
    paint();
  };
  /** Ends the drag; a lost or cancelled pointer throws nothing. */
  const end = (event: PointerEvent<SVGSVGElement>, thrown: boolean) => {
    const s = state.current;
    if (!s.dragging || event.pointerId !== s.pointer) {
      return;
    }
    s.dragging = false;
    s.pointer = -1;
    const { vx, vy } = thrown ? releaseVelocity(s.trail, performance.now()) : { vx: 0, vy: 0 };
    s.body = { ...s.body, vx, vy, spin: vx * 0.6 };
    s.trail = [];
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    wake.current();
  };

  return (
    <svg
      ref={element}
      className="mallet-loose"
      data-mending={mending}
      style={{ left: origin.left, top: origin.top, width: origin.size, height: origin.size }}
      viewBox="0 0 512 512"
      aria-hidden="true"
      onPointerDown={grab}
      onPointerMove={move}
      onPointerUp={(event) => end(event, true)}
      onPointerCancel={(event) => end(event, false)}
      onLostPointerCapture={(event) => end(event, false)}
    >
      <Hammer clip={clip} />
    </svg>
  );
}

/**
 * The logo. Hit it five times within a second and the frame shatters and
 * the hammer drops to the bottom of the window, where it can be picked up
 * and thrown. Left alone for ten seconds, it all mends. Nothing else
 * depends on it.
 */
export function Mallet() {
  const id = useId().replace(/:/g, "");
  const clicks = useRef<number[]>([]);
  const button = useRef<HTMLButtonElement>(null);
  const [phase, setPhase] = useState<Phase>("whole");
  const [origin, setOrigin] = useState<Origin | null>(null);
  const still = useRef(false);

  useEffect(() => {
    if (phase === "mending") {
      const timer = setTimeout(() => setPhase("whole"), MEND_MS);
      return () => clearTimeout(timer);
    }
    // Without animations there is no loose hammer to leave alone.
    if (phase === "broken" && still.current) {
      const timer = setTimeout(() => setPhase("mending"), IDLE_MS);
      return () => clearTimeout(timer);
    }
  }, [phase]);

  const hit = () => {
    if (phase !== "whole") {
      return;
    }
    const now = Date.now();
    clicks.current = [...clicks.current.filter((at) => now - at < WINDOW_MS), now];
    if (clicks.current.length < CLICKS) {
      return;
    }
    clicks.current = [];
    const box = button.current?.getBoundingClientRect();
    if (box !== undefined) {
      setOrigin({ left: box.left, top: box.top, size: box.width });
    }
    still.current = reducedMotion();
    setPhase("broken");
  };

  const clip = `mallet-head-${id}`;
  return (
    <>
      <HammerGameHost />
      <button
        ref={button}
        type="button"
        className="mallet"
        data-phase={phase}
        aria-label="Mod Mallet"
        onClick={hit}
      >
        <svg viewBox="0 0 512 512" aria-hidden="true">
          <defs>
            <clipPath id={clip}>
              <path d="M -122,-56 H 122 A 170 170 0 0 1 122,56 H -122 A 170 170 0 0 1 -122,-56 Z" />
            </clipPath>
            <clipPath id={`mallet-frame-${id}`}>
              <rect width="512" height="512" rx="112" />
            </clipPath>
          </defs>
          {/* Each shard is clipped on its own, so it keeps its rounded corner while it flies. */}
          <g>
            {SHARDS.map((shard) => (
              <polygon
                key={shard.points}
                className="mallet-shard"
                clipPath={`url(#mallet-frame-${id})`}
                points={shard.points}
                fill="#0B7285"
                stroke="#0B7285"
                strokeWidth="2"
                style={
                  {
                    "--dx": `${shard.dx}px`,
                    "--dy": `${shard.dy}px`,
                    "--rot": `${shard.rot}deg`,
                  } as CSSProperties
                }
              />
            ))}
          </g>
          <g className="mallet-head">
            <Hammer clip={clip} />
          </g>
        </svg>
      </button>
      {phase !== "whole" && origin !== null && !still.current && (
        <LooseHammer
          origin={origin}
          mending={phase === "mending"}
          clip={clip}
          onIdle={() => setPhase((current) => (current === "broken" ? "mending" : current))}
        />
      )}
    </>
  );
}
