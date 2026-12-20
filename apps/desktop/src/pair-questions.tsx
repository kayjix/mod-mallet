// One question per pair of mods and area in Step by step's guided mode
// (ADR 0116, the analysis' §2.3): "Prefer Lux Via here", "Prefer JK's
// here", "Decide place by place" or "Keep both", for all the open places
// of two mods around one city at once. An answer is carried out by the
// same careful function as *Take suggestions*, with the side the user
// chose standing in for the suggestion.

import { ArrowLeftRight } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import type { PairRule } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { type PairArea, pairAreas, sideOfMod } from "./pair-areas";
import { PairPicture } from "./pair-picture";
import { hitsOf, preferredIn, type RuleHit, ruleOf, withoutRule, withRule } from "./pair-rules";
import { applyPairRules, keepBothAt } from "./pair-rules-run";
import { usePairRuleTexts } from "./pair-rules-texts";
import type { PatchChoices } from "./patch";
import { modNamer } from "./patch-entries";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import { useStepModesTexts } from "./step-modes-texts";
import { sameChoices, type TakeResult, withBatch } from "./take-suggestions";
import { TakenNote, takeEverySuggestion } from "./take-suggestions-run";
import { troubleOf } from "./trouble";
import { GradeChip } from "./trouble-panel";
import { Icon } from "./ui/icon";
import { UndoButton } from "./ui/kit";
import { useGuarded } from "./use-guarded";
import { useWizardTexts } from "./use-home-texts";
import { BatchProgress } from "./wizard";

/** How many questions are shown before "Show more". */
const SHOWN = 6;

/** A pair with fewer places than this is no question: it is one place. */
const AT_LEAST = 2;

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
  const w = useWizardTexts();
  const { api, lang, patchChoices, setPatchChoices, book, changeBook } = useSession();
  const guard = useGuarded();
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
  const [progress, setProgress] = useState<{ done: number; total: number; rules: boolean } | null>(
    null,
  );
  const troubles = useMemo(
    () => new Map(troubleOf(report).map((each) => [each.mod.name.toLowerCase(), each])),
    [report],
  );
  const [last, setLast] = useState<{
    result: TakeResult | null;
    kept: number;
    before: PatchChoices;
    after: PatchChoices;
    /** The rule the answer wrote, and the rule it replaced; taken back with the undo. */
    rule?: { id: string; previous: PairRule | null };
  } | null>(null);
  // The choices as they are now, for a batch that ends after the user went on.
  const latest = useRef(patchChoices);
  latest.current = patchChoices;
  if ((groups.length === 0 && hits.length === 0) || hidden) {
    return null;
  }
  const keepRule = (group: PairArea, mod: string | null) => {
    if (!remember) {
      return undefined;
    }
    const rule = ruleOf(group, mod);
    const previous = rules.find((each) => each.id === rule.id) ?? null;
    changeBook((now) => withRule(now, rule));
    return { id: rule.id, previous };
  };
  const takeRuleBack = (rule: { id: string; previous: PairRule | null } | undefined) => {
    if (rule !== undefined) {
      changeBook((now) =>
        rule.previous === null ? withoutRule(now, rule.id) : withRule(now, rule.previous),
      );
    }
  };
  // Your rules, applied to the open places of this scan in one batch: the
  // same careful function as an answer, one undo for all of it.
  const applyRules = (wanted: readonly RuleHit[]) =>
    guard.run(async () => {
      setBusy("rules");
      try {
        const before = patchChoices;
        const applied = await applyPairRules(api, takeEverySuggestion, {
          choices: before,
          hits: wanted,
          survey,
          worlds: report.map.worlds,
          modOf,
          onProgress: (done, total) => setProgress({ done, total, rules: true }),
        });
        const after =
          applied.choices === before ? before : withBatch(latest.current, before, applied.choices);
        setPatchChoices(after);
        setRuled(r.applied(applied.places, applied.kept));
        const result: TakeResult | null =
          applied.results.length === 0
            ? null
            : {
                choices: after,
                taken: applied.results.flatMap((each) => each.taken),
                left: applied.results.flatMap((each) => each.left),
              };
        setLast({ result, kept: applied.kept, before, after });
      } finally {
        setBusy(null);
        setProgress(null);
      }
    });
  const prefer = (group: PairArea, mod: string) =>
    guard.run(async () => {
      setBusy(group.key);
      try {
        const before = patchChoices;
        const result = await takeEverySuggestion(api, {
          choices: before,
          clusters: group.places,
          survey,
          worlds: report.map.worlds,
          keep: (cluster) => sideOfMod(cluster, mod, modOf),
          onProgress: (done, total) => setProgress({ done, total, rules: false }),
        });
        const after =
          result.choices === before ? before : withBatch(latest.current, before, result.choices);
        setPatchChoices(after);
        const rule = keepRule(group, mod);
        setRuled(null);
        setLast({ result: { ...result, choices: after }, kept: 0, before, after, rule });
      } finally {
        setBusy(null);
        setProgress(null);
      }
    });
  const keepBoth = (group: PairArea) => {
    const before = patchChoices;
    const after = keepBothAt(before, group.places);
    setPatchChoices(after);
    const rule = keepRule(group, null);
    setRuled(null);
    setLast({ result: null, kept: group.places.length, before, after, rule });
  };
  const shown = all ? groups : groups.slice(0, SHOWN);
  const where = (hit: RuleHit) =>
    r.where(hit.group.area.near, hit.group.area.key === "inside", hit.group.area.world);
  return (
    <section className="pair-questions" aria-label={s.pairsTitle(groups.length)}>
      {hits.length > 0 && (
        <section className="pair-rules" aria-label={r.title(hits.length)}>
          <header>
            <h3>
              {r.title(hits.length)} <InfoTip text={r.intro} />
            </h3>
            <button
              type="button"
              className="primary small"
              disabled={busy !== null}
              onClick={() => void applyRules(hits)}
            >
              {r.apply}
            </button>
          </header>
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
      <ActionFailure error={guard.error} lang={lang} />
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
        <h3>
          {s.pairsTitle(groups.length)} <InfoTip text={s.pairsIntro} />
        </h3>
        <button type="button" className="quiet small" onClick={() => setHidden(true)}>
          {s.hidePairs}
        </button>
      </header>
      {last !== null &&
        (last.result === null ? (
          last.kept > 0 && (
            <p role="status">
              {s.keptBoth(last.kept)}{" "}
              {sameChoices(patchChoices, last.after) && (
                <UndoButton
                  onClick={() => {
                    setPatchChoices(last.before);
                    takeRuleBack(last.rule);
                    setLast(null);
                  }}
                />
              )}
            </p>
          )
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
                    takeRuleBack(last.rule);
                    setLast(null);
                  }
                : null
            }
          />
        ))}
      {progress !== null && (
        <BatchProgress
          done={progress.done}
          total={progress.total}
          label={
            progress.rules
              ? w.rulesProgress(progress.done, progress.total)
              : w.takeProgress(progress.done, progress.total)
          }
        />
      )}
      <ul className="pair-cards">
        {shown.map((group) => {
          const [first, second] = group.mods;
          return (
            <li key={group.key} className="pair-card">
              <PairPicture report={report} group={group} />
              <div className="pair-card-mods">
                <PairMod name={first} trouble={troubles.get(first.toLowerCase())} />
                <Icon of={ArrowLeftRight} />
                <PairMod name={second} trouble={troubles.get(second.toLowerCase())} />
              </div>
              <p className="aside">
                {s.pairArea(group.area.near, group.area.key === "inside", group.area.world)} ·{" "}
                {s.pairCounts(group.places.length, group.passages)}
              </p>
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

/** One mod of a question: its name and its grade from the trouble report. */
export function PairMod({
  name,
  trouble,
}: {
  name: string;
  trouble: ReturnType<typeof troubleOf>[number] | undefined;
}) {
  const w = useWizardTexts();
  return (
    <span className="pair-card-mod" title={w.gradeOf(name)}>
      <strong>{name}</strong>
      <GradeChip trouble={trouble} />
    </span>
  );
}
