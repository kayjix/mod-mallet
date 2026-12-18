// The places on the page of paths where two mods, or a mod and the game,
// laid paths over each other (`navmeshes.paths-stacked`): a card each, with
// what lies there, why it matters and what can be done. The view draws both
// sides' triangles; the paths of the place can be laid anew (package 2C).

import { useCallback, useEffect, useId, useRef } from "react";
import { useSession } from "./Actions";
import type { PathBuildCheck } from "./generated/path-build-check";
import type { PathStack, RenderedReport } from "./generated/rendered-report";
import { readablePlace } from "./paths-between";
import type { PathsBetweenTexts } from "./paths-between-texts";
import { CardHead, CardLine, consoleOf, ShowAll } from "./paths-card";
import type { PathsOverlay } from "./paths-layer";
import { MalProposal } from "./paths-mal";
import { stackArea } from "./paths-relay";
import { pathsStackedTexts } from "./paths-stacked-texts";
import { RelayPaths } from "./relay-paths";
import { Chip } from "./ui/kit";
import type { WorldDrawn } from "./world-drawn";

/** The prefix of a stacked place's key among the page's open cards. */
const STACK = "stack:";

/** The key of a stacked place among the page's open cards; never a mesh's. */
export function stackKey(stack: PathStack): string {
  return `${STACK}${stack.place}|${stack.first}|${stack.second}`.toLowerCase();
}

/** What the view draws for a stacked place: the mod's paths green, the other side's red. */
export function stackOverlay(stack: PathStack): PathsOverlay {
  return { removed: stack.secondTriangles, added: stack.firstTriangles };
}

/** The middle of what lies twice, to look at. */
export function stackMiddle(stack: PathStack): [number, number, number] | null {
  const corners = [...stack.firstTriangles, ...stack.secondTriangles].flat();
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce(
    (total, corner) => [total[0] + corner[0], total[1] + corner[1], total[2] + corner[2]],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}

/** One stacked place in the list, as a card that opens like the others. */
export function StackCard({
  report,
  stack,
  open,
  onToggle,
  onRelay,
  onMal,
  t,
}: {
  report: RenderedReport;
  stack: PathStack;
  open: boolean;
  onToggle: () => void;
  /** The paths of the place laid anew, for the view to draw; null to draw it as it is. */
  onRelay?: (check: PathBuildCheck | null) => void;
  /** What Mal tries at the place, for the view to draw; null to draw it as it is. */
  onMal?: (key: string, drawn: WorldDrawn | null) => void;
  t: PathsBetweenTexts;
}) {
  const { lang } = useSession();
  // Stable, or Mal's proposal would redraw the view on every render of the page.
  const key = stackKey(stack);
  const malHere = useCallback((drawn: WorldDrawn | null) => onMal?.(key, drawn), [onMal, key]);
  const s = pathsStackedTexts[lang];
  const place = readablePlace(report, stack);
  const bodyId = useId();
  const card = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (open) {
      card.current?.scrollIntoView({ block: "nearest" });
    }
  }, [open]);
  return (
    <li ref={card} className="paths-card" data-open={open || undefined}>
      <button
        type="button"
        className="paths-row"
        aria-expanded={open}
        aria-controls={open ? bodyId : undefined}
        onClick={onToggle}
      >
        <span className="paths-row-place">
          {place.near ? t.near(place.name) : place.name}
          {place.aside !== null && <span className="paths-row-aside"> · {place.aside}</span>}
        </span>
        <span className="paths-row-who">{s.who(stack.first, stack.second, stack.game)}</span>
        <span className="paths-row-chips">
          <Chip tone="warning">{s.area(stack.squareMetres)}</Chip>
        </span>
        <span className="paths-row-chevron" aria-hidden="true" />
      </button>
      {open && (
        <div className="paths-card-body" id={bodyId}>
          <div className="paths-info">
            <CardHead command={consoleOf(stack.location)} t={t} />
            <CardLine
              kind="problem"
              text={s.whatShort(stack.first, stack.second, stack.game)}
              more={`${s.what(stack.first, stack.second, stack.game, stack.squareMetres)} ${s.why}`}
            />
            <CardLine
              kind="suggestion"
              text={s.nextShort}
              more={[
                s.nextPatch(stack.first, stack.second, stack.game),
                s.nextKeep(stack.game),
                s.nextNothing,
              ].join(" ")}
            />
            <RelayPaths area={stackArea(stack)} onCheck={onRelay} />
            {onMal !== undefined && (
              <MalProposal
                scope={report}
                location={stack.location}
                stacks={report.pathStacks ?? []}
                onPreview={malHere}
              />
            )}
            <ShowAll
              title={t.allProblems(3)}
              lines={[
                { key: "area", text: s.itemArea(stack.squareMetres) },
                {
                  key: "first",
                  text: s.itemSide(stack.first, stack.firstTriangles.length, false),
                },
                {
                  key: "second",
                  text: s.itemSide(stack.second, stack.secondTriangles.length, stack.game),
                },
              ]}
            />
          </div>
        </div>
      )}
    </li>
  );
}
