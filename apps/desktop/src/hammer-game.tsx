// The hidden mini-game (Mal's cabbage toss): Mal hits a grumpy cabbage off
// a cliff, and it flies, bounces and slides over a snowy hill country. It
// opens as an overlay over the current page and changes nothing on it.
// Found by ten quick clicks on Mal or the code word in the search (see
// `hammer-game-store.ts`); the rules are in `hammer-game-physics.ts`, the
// picture in `hammer-game-draw.ts`.

import { X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { drawPower, drawScene, HEIGHT, type Speck, WIDTH } from "./hammer-game-draw";
import {
  angleOf,
  type Creature,
  GOAL_METRES,
  hitCreature,
  metresOf,
  obstaclesBetween,
  startCreature,
  stepCreature,
  sweep,
} from "./hammer-game-physics";
import { addScore, readScores, type Score, writeScores } from "./hammer-game-scores";
import { dispatchAchievement, OPEN_GAME } from "./hammer-game-store";
import { useHammerGameTexts } from "./hammer-game-texts";
import { InfoTip } from "./info-tip";
import { malletColours } from "./mallet-skin";
import { IconButton } from "./ui/controls";
import "./hammer-game.css";

/** How long a gauge takes to sweep from one end to the other and back. */
const ANGLE_PERIOD = 1.6;
const POWER_PERIOD = 1.0;
/** The mallet's angle at which it touches the cabbage, and where the swing ends. */
const CONTACT = 62;
const SWING_END = 80;
const SWING_SECONDS = 0.17;
/** The step of the flight, in seconds. */
const STEP = 1 / 120;

type Phase = "angle" | "power" | "swing" | "flight" | "done";

/** Everything that changes while the game runs; it lives outside React. */
interface Game {
  phase: Phase;
  phaseAt: number;
  time: number;
  angleT: number;
  powerT: number;
  swing: number;
  swingFrom: number;
  /** How far the swing is, 0 to 1, or null while Mal is not swinging. */
  swingS: number | null;
  creature: Creature;
  camera: { x: number; y: number };
  specks: Speck[];
  snow: Speck[];
  carry: number;
  goalSent: boolean;
  resultAt: number | null;
}

function newGame(motion: boolean): Game {
  const snow: Speck[] = [];
  for (let i = 0; i < (motion ? 70 : 0); i += 1) {
    snow.push({
      x: Math.random() * WIDTH,
      y: Math.random() * HEIGHT,
      vx: -10 - Math.random() * 14,
      vy: 20 + Math.random() * 30,
      life: 1,
      total: 1,
      size: 1 + Math.random() * 1.8,
      colour: "#fff",
    });
  }
  return {
    phase: "angle",
    phaseAt: 0,
    time: 0,
    angleT: 0,
    powerT: 0,
    swing: -20,
    swingFrom: -20,
    swingS: null,
    creature: startCreature(),
    camera: { x: 0, y: 0 },
    specks: [],
    snow,
    carry: 0,
    goalSent: false,
    resultAt: null,
  };
}

/** What a finished throw shows. */
interface Result {
  metres: number;
  place: number | null;
  scores: Score[];
  at: string;
}

function puff(game: Game, colour: string, count: number, power: number): void {
  const c = game.creature;
  for (let i = 0; i < count; i += 1) {
    const angle = Math.random() * Math.PI;
    game.specks.push({
      x: c.x,
      y: c.y - 10,
      vx: Math.cos(angle) * power * (0.4 + Math.random()),
      vy: Math.sin(angle) * power * (0.4 + Math.random()),
      life: 0.5,
      total: 0.5,
      size: 2 + Math.random() * 3,
      colour,
    });
  }
}

const EVENT_COLOURS = {
  bounce: "#ffffff",
  mushroom: "#ffd84a",
  hive: "#ffcf24",
  thorns: "#a889b3",
  mammoth: "#c98b4d",
  ice: "#8fe3f5",
} as const;

function HammerGame({ onClose }: { onClose: () => void }) {
  const t = useHammerGameTexts();
  const texts = useRef(t);
  texts.current = t;
  const dialog = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const again = useRef<HTMLButtonElement>(null);
  const game = useRef<Game>(newGame(false));
  const best = useRef(readScores()[0]?.metres ?? 0);
  const [result, setResult] = useState<Result | null>(null);
  const [scores, setScores] = useState<Score[]>(() => readScores());

  /** The two clicks: the first lifts the mallet and fixes the angle, the second swings. */
  const act = useCallback(() => {
    const g = game.current;
    if (g.phase === "angle") {
      g.angleT = sweep(g.time - g.phaseAt, ANGLE_PERIOD);
      g.phase = "power";
      g.phaseAt = g.time;
    } else if (g.phase === "power") {
      g.powerT = sweep(g.time - g.phaseAt, POWER_PERIOD);
      g.phase = "swing";
      g.phaseAt = g.time;
      g.swingFrom = g.swing;
      g.swingS = 0;
    }
  }, []);

  const restart = useCallback(() => {
    const motion = !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    game.current = newGame(motion);
    setResult(null);
    dialog.current?.focus();
  }, []);

  // The loop.
  useEffect(() => {
    const element = canvas.current;
    const ctx = element?.getContext("2d");
    if (element === null || ctx === null || ctx === undefined) {
      return;
    }
    const motion = !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    game.current = newGame(motion);
    const colours = malletColours();
    const fit = () => {
      const box = element.getBoundingClientRect();
      const ratio = window.devicePixelRatio || 1;
      element.width = Math.max(1, Math.round(box.width * ratio));
      element.height = Math.max(1, Math.round(box.height * ratio));
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    let raf = 0;
    let last = performance.now();
    let resultTimer = 0;

    const finish = (g: Game) => {
      g.phase = "done";
      const metres = metresOf(g.creature.furthest);
      const at = new Date().toISOString();
      const added = addScore(readScores(), { metres, at });
      writeScores(added.scores);
      best.current = added.scores[0]?.metres ?? best.current;
      g.resultAt = g.time;
      resultTimer = window.setTimeout(() => {
        setScores(added.scores);
        setResult({ metres, place: added.place, scores: added.scores, at });
      }, 700);
    };

    const update = (g: Game, dt: number) => {
      g.time += dt;
      if (g.phase === "angle") {
        g.swing = -20 - 40 * sweep(g.time - g.phaseAt, ANGLE_PERIOD);
      } else if (g.phase === "power") {
        g.swing = -60 - 10 * sweep(g.time - g.phaseAt, POWER_PERIOD);
      }
      if (g.swingS !== null) {
        g.swingS = Math.min(1, g.swingS + dt / SWING_SECONDS);
        const eased = g.swingS * g.swingS;
        g.swing = g.swingFrom + (SWING_END - g.swingFrom) * eased;
        if (g.phase === "swing" && g.swing >= CONTACT) {
          g.creature = hitCreature(g.angleT, g.powerT);
          g.phase = "flight";
          g.phaseAt = g.time;
          if (motion) {
            puff(g, "#ffffff", 12, 160);
          }
        }
        if (g.swingS >= 1) {
          g.swingS = null;
        }
      }
      if (g.phase === "flight") {
        const c0 = g.creature;
        const things = obstaclesBetween(c0.x - 200, c0.x + 200 + Math.abs(c0.vx) * 0.1);
        g.carry += dt;
        while (g.carry >= STEP && !g.creature.done) {
          g.creature = stepCreature(g.creature, STEP, things);
          g.carry -= STEP;
          const event = g.creature.event;
          if (event !== null && motion) {
            puff(
              g,
              EVENT_COLOURS[event],
              event === "bounce" ? 4 : 14,
              event === "bounce" ? 70 : 190,
            );
          }
        }
        if (!g.goalSent && metresOf(g.creature.furthest) >= GOAL_METRES) {
          g.goalSent = true;
          dispatchAchievement("game-distance-100");
        }
        if (g.creature.done) {
          finish(g);
        }
      }
      // The camera follows the cabbage.
      const targetX =
        g.phase === "flight" || g.phase === "done" ? Math.max(0, g.creature.x - 300) : 0;
      const targetY = Math.max(0, g.creature.y - 320);
      const follow = motion ? 1 - Math.exp(-dt * 5) : 1;
      g.camera = {
        x: g.camera.x + (targetX - g.camera.x) * follow,
        y: g.camera.y + (targetY - g.camera.y) * follow,
      };
      for (const flake of g.snow) {
        flake.x += flake.vx * dt;
        flake.y += flake.vy * dt;
        if (flake.y > HEIGHT) {
          flake.y = -4;
        }
        if (flake.x < -4) {
          flake.x = WIDTH + 4;
        }
      }
      g.specks = g.specks
        .map((s) => ({
          ...s,
          x: s.x + s.vx * dt,
          y: s.y + s.vy * dt,
          vy: s.vy - 500 * dt,
          life: s.life - dt,
        }))
        .filter((s) => s.life > 0);
    };

    const text = (
      ctx2: CanvasRenderingContext2D,
      value: string,
      x: number,
      y: number,
      align: CanvasTextAlign,
      size = 22,
    ) => {
      ctx2.font = `700 ${size}px system-ui, "Segoe UI", sans-serif`;
      ctx2.textAlign = align;
      ctx2.lineWidth = 5;
      ctx2.strokeStyle = "rgb(10 30 45 / 75%)";
      ctx2.strokeText(value, x, y);
      ctx2.fillStyle = "#ffffff";
      ctx2.fillText(value, x, y);
    };

    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      // Paused while the window is hidden; the first frame after is not a jump.
      if (document.hidden) {
        last = now;
        return;
      }
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const g = game.current;
      update(g, dt);
      ctx.setTransform(element.width / WIDTH, 0, 0, element.height / HEIGHT, 0, 0);
      const guide =
        g.phase === "angle"
          ? angleOf(sweep(g.time - g.phaseAt, ANGLE_PERIOD))
          : g.phase === "power" || g.phase === "swing"
            ? angleOf(g.angleT)
            : null;
      drawScene(ctx, {
        camera: g.camera,
        time: g.time,
        motion,
        colours,
        creature: g.creature,
        obstacles: obstaclesBetween(g.camera.x - 200, g.camera.x + WIDTH + 200),
        swing: g.swing,
        guide,
        specks: g.specks,
        snow: g.snow,
      });
      const words = texts.current;
      const metres = metresOf(g.creature.furthest);
      text(ctx, words.distance(metres), 24, 40, "left", 28);
      if (best.current > 0) {
        text(ctx, words.best(best.current), WIDTH - 24, 38, "right", 18);
      }
      if (g.phase === "angle") {
        text(ctx, words.promptAngle, WIDTH / 2, HEIGHT - 52, "center");
      } else if (g.phase === "power") {
        text(ctx, words.promptPower, WIDTH / 2, HEIGHT - 52, "center");
        drawPower(ctx, sweep(g.time - g.phaseAt, POWER_PERIOD), false);
      } else if (g.phase === "swing") {
        drawPower(ctx, g.powerT, true);
      }
    };
    raf = requestAnimationFrame(frame);
    return () => {
      cancelAnimationFrame(raf);
      window.clearTimeout(resultTimer);
      observer.disconnect();
    };
  }, []);

  // Esc closes; the two clicks may be Space or Enter; nothing else reaches the page below.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        onClose();
        return;
      }
      if (event.key === "Tab" || /^F\d+$/.test(event.key)) {
        return;
      }
      if (event.ctrlKey || event.metaKey || event.altKey) {
        // The browser keeps its shortcuts, but the page below (the global
        // search on Ctrl+K) does not hear them.
        event.stopImmediatePropagation();
        return;
      }
      const onButton =
        event.target instanceof HTMLElement && event.target.closest("button") !== null;
      if ((event.key === " " || event.key === "Enter") && !onButton) {
        event.preventDefault();
        act();
      }
      event.stopImmediatePropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [act, onClose]);

  // The focus goes into the game and comes back to where it was.
  useEffect(() => {
    const before = document.activeElement;
    dialog.current?.focus();
    return () => {
      if (before instanceof HTMLElement) {
        before.focus();
      }
    };
  }, []);
  useEffect(() => {
    if (result !== null) {
      again.current?.focus();
    }
  }, [result]);

  return (
    <div className="hg-backdrop">
      <div
        ref={dialog}
        className="hg-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={t.title}
        tabIndex={-1}
      >
        <div className="hg-head">
          <h2>{t.title}</h2>
          <InfoTip text={t.how} />
          <IconButton icon={X} label={t.close} keys="Esc" onClick={onClose} />
        </div>
        <div
          className="hg-stage"
          role="img"
          aria-label={t.stageLabel}
          onPointerDown={(event) => event.button === 0 && act()}
        >
          <canvas ref={canvas} />
          {result !== null && (
            <div className="hg-result" onPointerDown={(event) => event.stopPropagation()}>
              <div className="hg-card">
                <h3>{t.resultTitle(result.metres)}</h3>
                <p>
                  {result.place === 1 && result.metres > 0
                    ? t.newBest
                    : result.place === null
                      ? t.noPlace
                      : t.place(result.place)}
                </p>
                <strong>{t.listTitle}</strong>
                <ol className="hg-list">
                  {scores.map((score, index) => (
                    <li key={`${score.at}-${score.metres}`} data-new={score.at === result.at}>
                      <span>{index + 1}.</span>
                      <span>{t.distance(score.metres)}</span>
                    </li>
                  ))}
                </ol>
                <div className="hg-actions">
                  <button type="button" className="small quiet" onClick={onClose}>
                    {t.close}
                  </button>
                  <button ref={again} type="button" className="small" onClick={restart}>
                    {t.again}
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

// Tells the achievements once per session that the game was found.
let foundSent = false;

/**
 * Where the game is mounted: it waits for the event that opens it, over
 * whatever page is shown. Opening it is itself an achievement.
 */
export function HammerGameHost() {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const onOpen = () => setOpen(true);
    window.addEventListener(OPEN_GAME, onOpen);
    return () => window.removeEventListener(OPEN_GAME, onOpen);
  }, []);
  useEffect(() => {
    if (open && !foundSent) {
      foundSent = true;
      dispatchAchievement("secret-game");
    }
  }, [open]);
  return open ? createPortal(<HammerGame onClose={() => setOpen(false)} />, document.body) : null;
}
