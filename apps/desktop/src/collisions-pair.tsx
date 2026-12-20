// The pair of mods of a spot, decided as a whole (ADR 0048).

import { X } from "lucide-react";
import { useEffect, useRef } from "react";
import { useSession } from "./Actions";
import { type Item, sidesOfMods } from "./collisions-model";
import { collisionsTexts } from "./collisions-texts";
import { modPairOf } from "./conflicts";
import type { RenderedDuel } from "./generated/rendered-report";
import type { Pair } from "./patch";
import { IconButton } from "./ui/controls";

/**
 * What is decided for a pair of mods: on every spot the same mod hidden,
 * and whether the duel of the two (ADR 0029) says the same.
 */
function PairVerdict({
  findings,
  spots,
  decision,
  duels,
}: {
  findings: Pair[];
  spots: Item[];
  decision: (item: Item) => string | null | undefined;
  duels: RenderedDuel[];
}) {
  const { t, decisions } = useSession();
  const losers = new Set(spots.map((item) => decision(item)));
  const duel = duels.find((rendered) =>
    findings.some((pair) => rendered.duel.findings.includes(pair.id)),
  );
  const duelWinner = duel === undefined ? undefined : decisions[duel.duel.id];
  const [loser] = [...losers];
  if (losers.size !== 1 || loser === undefined || loser === null) {
    return duel !== undefined && duelWinner !== undefined ? (
      <span className="work-verdict">
        {t.workDuelWinner(duel.duel.sides[duelWinner === 0 ? 0 : 1].name)}
      </span>
    ) : null;
  }
  const winner = sidesOfMods(findings).find(
    (side) => side.plugin.toLowerCase() !== loser.toLowerCase(),
  );
  return (
    <span className="work-verdict" data-done="true">
      {t.workWinsEverywhere(winner?.plugin ?? "")}
    </span>
  );
}

/**
 * A pair of mods whose objects collide, to decide as a whole: one mod's
 * objects hidden on every spot of the two, or both kept everywhere.
 */
export function PairPanel({
  findings,
  spots,
  decision,
  duels,
  onDecideMods,
  onClose,
}: {
  findings: Pair[];
  spots: Item[];
  decision: (item: Item) => string | null | undefined;
  /** The duels of the report, to tell where one was decided. */
  duels: RenderedDuel[];
  onDecideMods: (pairs: Pair[], plugin: string | null) => void;
  onClose: () => void;
}) {
  const { t, lang, openCompare } = useSession();
  const own = collisionsTexts[lang];
  const sides = sidesOfMods(findings);
  const decided = spots.filter((item) => decision(item) !== undefined).length;
  // The duel of the two about files is decided among the assets.
  const duel = duels.find((rendered) =>
    findings.some((pair) => rendered.duel.findings.includes(pair.id)),
  );
  const files = duel?.duel.topics.some(
    (topic) => topic.topic !== "objects" && topic.topic !== "contained",
  );
  // Opened below the panel, it comes into sight.
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    panel.current?.scrollIntoView({ block: "nearest" });
  }, []);
  return (
    <section className="work-pair-row" aria-label={own.openThePair} ref={panel}>
      <div className="work-pair-head">
        <strong>{sides.map((side) => side.plugin).join(" × ")}</strong>
        <PairVerdict findings={findings} spots={spots} decision={decision} duels={duels} />
        <span className="aside">{t.workProgress(decided, spots.length)}</span>
        <span className="spacer" />
        <IconButton icon={X} label={t.viewerClose} onClick={onClose} />
      </div>
      <div className="work-pair-actions">
        {sides.map((side) => (
          <button
            type="button"
            className="small"
            key={side.plugin}
            disabled={side.objects === 0}
            onClick={() => onDecideMods(findings, side.plugin)}
          >
            {t.workEverywhere(side.plugin)}
          </button>
        ))}
        <button type="button" className="small" onClick={() => onDecideMods(findings, null)}>
          {t.workKeepEverywhere}
        </button>
        {duel !== undefined && files === true && (
          <button type="button" className="small quiet" onClick={() => openCompare(duel.duel.id)}>
            {own.compareFiles}
          </button>
        )}
      </div>
    </section>
  );
}

/**
 * The two mods whose doors stack, to open all their collisions: the pair
 * of the spot's finding, keyed as the worklist keys pairs (by the plugins
 * that placed the doors, not those whose versions win); null where the
 * doors are one mod's.
 */
export function doorPair(
  item: Item,
  open: (key: string) => void,
): { first: string; second: string; onOpen: () => void } | null {
  const pair = modPairOf(item.pairs[0]?.sides.map((side) => side.plugin) ?? []);
  return pair === null ? null : { ...pair, onOpen: () => open(item.mods.key) };
}
