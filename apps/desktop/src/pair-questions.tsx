// One question per pair of mods and area in Step by step's guided mode
// (ADR 0116, the analysis' §2.3): "Prefer Lux Via here", "Prefer JK's
// here", "Decide place by place" or "Keep both", for all the open places
// of two mods around one city at once. An answer is carried out by the
// same careful function as *Take suggestions*, with the side the user
// chose standing in for the suggestion.

import { ArrowLeftRight } from "lucide-react";
import { useMemo, useState } from "react";
import { useSession } from "./Actions";
import type { RenderedReport } from "./generated/rendered-report";
import { type PairArea, pairAreas, sideOfMod } from "./pair-areas";
import { hitsOf, preferredIn, type RuleHit, ruleOf, withoutRule, withRule } from "./pair-rules";
import { usePairRuleTexts } from "./pair-rules-texts";
import { chooseSpot, decisionAt, type PatchChoices, spotKey } from "./patch";
import { modNamer } from "./patch-entries";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import { useStepModesTexts } from "./step-modes-texts";
import { sameChoices, type TakeResult } from "./take-suggestions";
import { TakenNote, takeEverySuggestion } from "./take-suggestions-run";
import { Icon } from "./ui/icon";

/** How many questions are shown before "Show more". */
const SHOWN = 6;

/** A pair with fewer places than this is no question: it is one place. */
const AT_LEAST = 2;

/** Both sides kept at every open spot of the places: each spot decided to keep both. */
export function keepBothAt(choices: PatchChoices, places: readonly Cluster[]): PatchChoices {
  let next = choices;
  for (const cluster of places) {
    for (const { item } of cluster.spots) {
      const key = spotKey(item.spot);
      if (
        key !== null &&
        decisionAt(next, item.spot.finding, key, item.spot.parts ?? []) === undefined
      ) {
        next = chooseSpot(next, key, null);
      }
    }
  }
  return next;
}

export function PairQuestions({
  report,
  clusters,
  survey,
  onGo,
  labelOf,
}: {
  report: RenderedReport;
  clusters: readonly Cluster[];
  survey: ReadonlyMap<string, StageSegment[]>;
  /** Opens a place in the collisions step. */
  onGo: (key: string) => void;
  labelOf: (key: string) => string | null;
}) {
  const s = useStepModesTexts();
  const r = usePairRuleTexts();
  const { api, patchChoices, setPatchChoices, book, changeBook } = useSession();
  const modOf = useMemo(() => modNamer(report), [report]);
  const everyGroup = useMemo(
    () => pairAreas(clusters, report.map.worlds, modOf),
    [clusters, report, modOf],
  );
  const groups = useMemo(
    () => everyGroup.filter((group) => group.places.length >= AT_LEAST),
    [everyGroup],
  );
  const rules = book?.pairRules ?? [];
  const hits = useMemo(() => hitsOf(book?.pairRules ?? [], everyGroup), [book, everyGroup]);
  const [remember, setRemember] = useState(true);
  const [ruled, setRuled] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  const [hidden, setHidden] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [last, setLast] = useState<{
    result: TakeResult | null;
    kept: number;
    before: PatchChoices;
    after: PatchChoices;
  } | null>(null);
  if ((groups.length === 0 && hits.length === 0) || hidden) {
    return null;
  }
  const keepRule = (group: PairArea, mod: string | null) => {
    if (remember) {
      changeBook((now) => withRule(now, ruleOf(group, mod)));
    }
  };
  // Your rules, applied to the open places of this scan in one batch: the
  // same careful function as an answer, one undo for all of it.
  const applyRules = async (wanted: readonly RuleHit[]) => {
    setBusy("rules");
    try {
      const before = patchChoices;
      let choices = before;
      let places = 0;
      let kept = 0;
      for (const hit of wanted) {
        const mod = preferredIn(hit);
        if (mod === null) {
          const next = keepBothAt(choices, hit.group.places);
          kept += 1;
          choices = next;
          continue;
        }
        const result = await takeEverySuggestion(api, {
          choices,
          clusters: hit.group.places,
          survey,
          worlds: report.map.worlds,
          keep: (cluster) => sideOfMod(cluster, mod, modOf),
        });
        places += result.taken.length;
        choices = result.choices;
      }
      setPatchChoices(choices);
      setRuled(r.applied(places, kept));
      setLast({ result: null, kept: 0, before, after: choices });
    } finally {
      setBusy(null);
    }
  };
  const prefer = async (group: PairArea, mod: string) => {
    setBusy(group.key);
    try {
      const before = patchChoices;
      const result = await takeEverySuggestion(api, {
        choices: before,
        clusters: group.places,
        survey,
        worlds: report.map.worlds,
        keep: (cluster) => sideOfMod(cluster, mod, modOf),
      });
      setPatchChoices(result.choices);
      keepRule(group, mod);
      setRuled(null);
      setLast({ result, kept: 0, before, after: result.choices });
    } finally {
      setBusy(null);
    }
  };
  const keepBoth = (group: PairArea) => {
    const before = patchChoices;
    const after = keepBothAt(before, group.places);
    setPatchChoices(after);
    keepRule(group, null);
    setRuled(null);
    setLast({ result: null, kept: group.places.length, before, after });
  };
  const shown = all ? groups : groups.slice(0, SHOWN);
  const where = (hit: RuleHit) =>
    r.where(hit.group.area.near, hit.group.area.key === "inside", hit.group.area.world);
  return (
    <section className="pair-questions" aria-label={s.pairsTitle(groups.length)}>
      {hits.length > 0 && (
        <section className="pair-rules" aria-label={r.title(hits.length)}>
          <header>
            <h3>{r.title(hits.length)}</h3>
            <button
              type="button"
              className="primary small"
              disabled={busy !== null}
              onClick={() => void applyRules(hits)}
            >
              {r.apply}
            </button>
          </header>
          <p className="aside">{r.intro}</p>
          <ul>
            {hits.map((hit) => (
              <li key={hit.rule.id}>
                <span>{r.rule(preferredIn(hit), hit.group.mods, where(hit))}</span>{" "}
                <span className="aside">{r.hits(hit.group.places.length)}</span>
                <button
                  type="button"
                  className="small"
                  disabled={busy !== null}
                  onClick={() => void applyRules([hit])}
                >
                  {r.applyOne}
                </button>
                <button
                  type="button"
                  className="small quiet"
                  disabled={busy !== null}
                  onClick={() => changeBook((now) => withoutRule(now, hit.rule.id))}
                >
                  {r.remove}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {ruled !== null && <p role="status">{ruled}</p>}
      {groups.length > 0 && (
        <label className="pair-remember" title={r.rememberHint}>
          <input
            type="checkbox"
            checked={remember}
            onChange={(event) => setRemember(event.target.checked)}
          />{" "}
          {r.remember}
          {rules.length > 0 && <span className="aside"> · {r.kept(rules.length)}</span>}
        </label>
      )}
      <header>
        <h3>{s.pairsTitle(groups.length)}</h3>
        <button type="button" className="quiet small" onClick={() => setHidden(true)}>
          {s.hidePairs}
        </button>
      </header>
      <p className="aside">{s.pairsIntro}</p>
      {last !== null &&
        (last.result === null ? (
          <p role="status">{s.keptBoth(last.kept)}</p>
        ) : (
          <TakenNote
            result={last.result}
            chosen
            labelOf={labelOf}
            onGo={onGo}
            onUndo={
              sameChoices(patchChoices, last.after)
                ? () => {
                    setPatchChoices(last.before);
                    setLast(null);
                  }
                : null
            }
          />
        ))}
      <ul className="pair-question-list">
        {shown.map((group) => {
          const [first, second] = group.mods;
          return (
            <li key={group.key} className="pair-question">
              <p className="pair-question-head">
                <strong>
                  {first} <Icon of={ArrowLeftRight} /> {second}
                </strong>{" "}
                {s.pairArea(group.area.near, group.area.key === "inside", group.area.world)}
              </p>
              <p className="aside">{s.pairCounts(group.places.length, group.passages)}</p>
              <div className="pair-question-buttons">
                <button
                  type="button"
                  disabled={busy !== null}
                  title={s.preferHint(first, second)}
                  onClick={() => void prefer(group, first)}
                >
                  {s.prefer(first)}
                </button>
                <button
                  type="button"
                  disabled={busy !== null}
                  title={s.preferHint(second, first)}
                  onClick={() => void prefer(group, second)}
                >
                  {s.prefer(second)}
                </button>
                <button
                  type="button"
                  disabled={busy !== null}
                  onClick={() => {
                    const place = group.places[0];
                    if (place !== undefined) {
                      onGo(place.key);
                    }
                  }}
                >
                  {s.oneByOne}
                </button>
                <button
                  type="button"
                  className="quiet"
                  disabled={busy !== null}
                  title={s.keepBothHint}
                  onClick={() => keepBoth(group)}
                >
                  {s.keepBoth}
                </button>
              </div>
            </li>
          );
        })}
      </ul>
      {!all && groups.length > SHOWN && (
        <button type="button" className="quiet" onClick={() => setAll(true)}>
          {s.morePairs(groups.length - SHOWN)}
        </button>
      )}
    </section>
  );
}
