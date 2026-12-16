// The places on the page of paths where two mods, or a mod and the game,
// laid paths over each other (`navmeshes.paths-stacked`): a card each, with
// what lies there, why it matters and what can be done. The view draws both
// sides' triangles; the paths of the place can be laid anew (package 2C).

import { useEffect, useId, useRef } from "react";
import { CopyButton, useSession } from "./Actions";
import type { PathStack, RenderedReport } from "./generated/rendered-report";
import { readablePlace } from "./paths-between";
import type { PathsBetweenTexts } from "./paths-between-texts";
import type { PathsOverlay } from "./paths-layer";
import { stackArea } from "./paths-relay";
import { pathsStackedTexts } from "./paths-stacked-texts";
import { RelayPaths } from "./relay-paths";
import { Chip } from "./ui/kit";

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
  t,
}: {
  report: RenderedReport;
  stack: PathStack;
  open: boolean;
  onToggle: () => void;
  t: PathsBetweenTexts;
}) {
  const { lang } = useSession();
  const s = pathsStackedTexts[lang];
  const place = readablePlace(report, stack);
  const bodyId = useId();
  const card = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (open) {
      card.current?.scrollIntoView({ block: "nearest" });
    }
  }, [open]);
  const console =
    stack.location.type === "exterior"
      ? `cow ${stack.location.world} ${stack.location.x} ${stack.location.y}`
      : `coc ${stack.location.cell}`;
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
            <p>{s.what(stack.first, stack.second, stack.game, stack.squareMetres)}</p>
            <p>{s.why}</p>
            <ul className="paths-next">
              <li>{s.nextPatch(stack.first, stack.second, stack.game)}</li>
              <li>{s.nextKeep(stack.game)}</li>
              <li className="aside">{s.nextNothing}</li>
            </ul>
            <RelayPaths area={stackArea(stack)} />
            <div className="console">
              <span className="aside">{t.inGame}</span> <code className="command">{console}</code>
              <CopyButton text={console} />
            </div>
          </div>
        </div>
      )}
    </li>
  );
}
