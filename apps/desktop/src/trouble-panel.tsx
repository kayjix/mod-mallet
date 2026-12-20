// The trouble report of one mod and the three ways out of it, in the
// expanded mod of the Mods page: its numbers, where it collides
// (a heat map), the mods it meets at many places, and remove / trim / let
// it win, each with a preview of what it does before it is taken.

import { useMemo, useRef, useState } from "react";
import { ActionFailure } from "./action-failure";
import "./trouble.css";
import { ActionResult, useAction, useSession } from "./Actions";
import { activePatch } from "./book";
import type { ModTrouble, PairTrouble, RenderedReport } from "./generated/rendered-report";
import { ChainPreview, useChain } from "./removal-panel";
import type { Cluster } from "./review-clusters";
import { sameChoices, withBatch } from "./take-suggestions";
import { measuredPlaces, TakenNote, takeEverySuggestion } from "./take-suggestions-run";
import {
  brokenPathsAt,
  pairsOfMod,
  placesOfMod,
  pluginMods,
  previewWay,
  type Way,
} from "./trouble";
import { takeWay, type WayResult } from "./trouble-run";
import { useTroubleTexts } from "./trouble-texts";
import type { Tone } from "./ui/kit";
import { Chip, UndoButton } from "./ui/kit";
import { useGuarded } from "./use-guarded";

/** The tone of a grade's chip. */
export const GRADE_TONE: Record<ModTrouble["grade"], Tone> = {
  fine: "ok",
  minor: "neutral",
  notable: "warning",
  severe: "danger",
};

/** A mod's grade as a chip. */
export function GradeChip({ trouble }: { trouble: ModTrouble | undefined }) {
  const x = useTroubleTexts();
  const grade = trouble?.grade ?? "fine";
  return (
    <Chip tone={GRADE_TONE[grade]} title={trouble === undefined ? undefined : x.reason(trouble)}>
      {x.grade[grade]}
    </Chip>
  );
}

/** Where a hotspot lies, in words. */
function whereOf(
  x: ReturnType<typeof useTroubleTexts>,
  location: ModTrouble["hotspots"][number]["location"],
): string {
  return location.type === "interior"
    ? location.cell
    : x.cell(location.world, location.x, location.y);
}

/**
 * The hotspots as a heat map: every cell of the world outside as a dot,
 * north up, its size and colour by how many collisions lie there. Closed
 * spaces are listed, as they have no place on the map.
 */
export function HeatMap({ trouble }: { trouble: ModTrouble }) {
  const x = useTroubleTexts();
  const outside = trouble.hotspots.filter((hot) => hot.location.type === "exterior");
  const cells = outside.flatMap((hot) =>
    hot.location.type === "exterior" ? [{ at: hot.location, spots: hot.spots }] : [],
  );
  const most = Math.max(1, ...trouble.hotspots.map((hot) => hot.spots));
  const xs = cells.map((cell) => cell.at.x);
  const ys = cells.map((cell) => cell.at.y);
  const [left, right] = [Math.min(...xs, 0), Math.max(...xs, 1)];
  const [low, high] = [Math.min(...ys, 0), Math.max(...ys, 1)];
  const scale = (value: number, from: number, to: number, size: number) =>
    to === from ? size / 2 : 8 + ((value - from) / (to - from)) * (size - 16);
  return (
    <div className="trouble-heat">
      <h4>{x.hotspotsTitle}</h4>
      {cells.length > 0 && (
        <svg viewBox="0 0 240 150" role="img" aria-label={x.hotspotsTitle}>
          {cells.map((cell) => {
            const heat = cell.spots / most;
            return (
              <circle
                key={`${cell.at.world}:${cell.at.x}:${cell.at.y}`}
                cx={scale(cell.at.x, left, right, 240)}
                cy={150 - scale(cell.at.y, low, high, 150)}
                r={3 + 7 * heat}
                style={{ opacity: 0.35 + 0.65 * heat }}
              >
                <title>{x.hotspot(x.cell(cell.at.world, cell.at.x, cell.at.y), cell.spots)}</title>
              </circle>
            );
          })}
        </svg>
      )}
      <ul>
        {trouble.hotspots.slice(0, 6).map((hot) => (
          <li key={whereOf(x, hot.location)}>
            <span
              className="trouble-bar"
              style={{ width: `${Math.max(6, (100 * hot.spots) / most)}%` }}
            />
            <span>{x.hotspot(whereOf(x, hot.location), hot.spots)}</span>
          </li>
        ))}
      </ul>
      {trouble.hotspots.length > 6 && (
        <p className="aside">{x.moreHotspots(trouble.hotspots.length - 6)}</p>
      )}
    </div>
  );
}

/** The numbers of a mod's report. */
function Numbers({ trouble }: { trouble: ModTrouble }) {
  const x = useTroubleTexts();
  const rows: [string, string | number][] = [
    [x.numbers.spots, trouble.spots],
    [x.numbers.otherMods, trouble.otherMods],
    [x.numbers.regions, trouble.regions],
    [x.numbers.interiors, trouble.interiors],
    [x.numbers.brokenPaths, trouble.brokenPaths],
    [x.numbers.overridden, trouble.overriddenRecords],
    [x.numbers.lostFiles, trouble.lostFiles],
    [x.numbers.share, trouble.placed === 0 ? "–" : x.shareOf(trouble.inConflict, trouble.placed)],
  ];
  return (
    <dl className="trouble-numbers">
      {rows.map(([label, value]) => (
        <div key={label} data-zero={value === 0}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The pairs a mod meets at many places, each leading to the pair's decisions. */
function Pairs({ pairs, modId }: { pairs: PairTrouble[]; modId: string }) {
  const x = useTroubleTexts();
  const { openPair } = useSession();
  if (pairs.length === 0) {
    return null;
  }
  return (
    <div className="trouble-pairs">
      <h4>{x.pairsTitle}</h4>
      <ul>
        {pairs.slice(0, 6).map((pair) => {
          const [own, other] = pair.mods[0].id === modId ? pair.mods : [pair.mods[1], pair.mods[0]];
          return (
            <li key={`${pair.mods[0].id}|${pair.mods[1].id}`}>
              <span>{x.pair(other.name, pair.spots, pair.regions, pair.passages)}</span>
              <button
                type="button"
                className="small"
                onClick={() => openPair(own.name, other.name)}
              >
                {x.askPair}
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Removing the mod: the chain of what it leaves behind first, then switching it off in the mod manager. */
function RemoveWay({ trouble }: { trouble: ModTrouble }) {
  const x = useTroubleTexts();
  const action = useAction();
  const [asking, setAsking] = useState(false);
  const chain = useChain(trouble.mod.id);
  return (
    <section className="trouble-way" data-way="remove">
      <h4>{x.remove.title}</h4>
      <p>{x.remove.text}</p>
      {asking ? (
        <div role="alertdialog" aria-label={x.removeAsk(trouble.mod.name)}>
          <p>{x.removeAsk(trouble.mod.name)}</p>
          <ChainPreview mod={trouble.mod.name} chain={chain} />
          <span className="trouble-buttons">
            <button
              type="button"
              className="primary"
              disabled={action.busy}
              onClick={() => {
                setAsking(false);
                void action.run({ type: "disable-mod", mod: trouble.mod });
              }}
            >
              {x.removeConfirm}
            </button>
            <button type="button" onClick={() => setAsking(false)}>
              {x.cancel}
            </button>
          </span>
        </div>
      ) : (
        <button type="button" disabled={action.busy} onClick={() => setAsking(true)}>
          {x.remove.button}
        </button>
      )}
      <ActionResult state={action} />
    </section>
  );
}

/** Trimming the mod or letting it win: a preview, then one batch of decisions in the patch, with one undo. */
function PatchWay({
  way,
  trouble,
  report,
  clusters,
}: {
  way: Way;
  trouble: ModTrouble;
  report: RenderedReport;
  clusters: readonly Cluster[];
}) {
  const x = useTroubleTexts();
  const { api, lang, patchChoices, setPatchChoices, book } = useSession();
  const latest = useRef(patchChoices);
  latest.current = patchChoices;
  const modOf = useMemo(() => pluginMods(report), [report]);
  const places = useMemo(
    () => placesOfMod(clusters, trouble.mod.id, modOf),
    [clusters, trouble.mod.id, modOf],
  );
  const preview = useMemo(() => previewWay(way, places, modOf), [way, places, modOf]);
  const paths = useMemo(
    () => (way === "trim" ? brokenPathsAt(report, trouble.plugins, null).length : 0),
    [way, report, trouble.plugins],
  );
  const [asking, setAsking] = useState(false);
  const guard = useGuarded();
  const busy = guard.busy;
  const [done, setDone] = useState<{
    result: WayResult;
    before: typeof patchChoices;
    after: typeof patchChoices;
  } | null>(null);
  const patch = (book === null ? undefined : activePatch(book))?.name ?? "";
  const text = x[way];
  const take = () =>
    guard.run(async () => {
      const before = patchChoices;
      const result = await takeWay(
        api,
        {
          way,
          report,
          plugins: trouble.plugins,
          places,
          choices: before,
          survey: measuredPlaces.of(report),
        },
        takeEverySuggestion,
      );
      const after =
        result.choices === before ? before : withBatch(latest.current, before, result.choices);
      setPatchChoices(after);
      setDone({ result: { ...result, choices: after }, before, after });
      setAsking(false);
    });
  return (
    <section className="trouble-way" data-way={way}>
      <h4>{text.title}</h4>
      <p>{text.text}</p>
      {preview.places === 0 && preview.doors === 0 && paths === 0 ? (
        <p className="aside">{x.noPlaces}</p>
      ) : asking ? (
        <div className="trouble-preview" role="alertdialog" aria-label={text.title}>
          <p>{x.preview(way, trouble.mod.name, preview)}</p>
          {preview.losing.length > 0 && (
            <p>
              {x.previewLosing(
                preview.losing
                  .slice(0, 6)
                  .map((each) => `${each.mod} (${each.objects})`)
                  .join(", "),
              )}
            </p>
          )}
          {paths > 0 && <p>{x.previewPaths(paths)}</p>}
          {preview.doors > 0 && <p>{x.previewDoors(preview.doors)}</p>}
          <p className="aside">{x.keepsRest}</p>
          {patch !== "" && <p className="aside">{x.intoPatch(patch)}</p>}
          {busy && <p role="status">{x.taking}</p>}
          <span className="trouble-buttons">
            <button type="button" className="primary" disabled={busy} onClick={() => void take()}>
              {x.take[way]}
            </button>
            <button type="button" disabled={busy} onClick={() => setAsking(false)}>
              {x.cancel}
            </button>
          </span>
        </div>
      ) : (
        <button type="button" disabled={busy} onClick={() => setAsking(true)}>
          {text.button}
        </button>
      )}
      <ActionFailure error={guard.error} lang={lang} />
      {done !== null && (
        <div role="status" className="trouble-done">
          {done.result.result.taken.length === 0 ? (
            <p>{x.nothingToDo}</p>
          ) : (
            <p>
              {x.done(
                way,
                done.result.result.taken.length,
                done.result.result.taken.reduce((sum, taken) => sum + taken.gone.length, 0),
                done.result.paths.length,
              )}
            </p>
          )}
          {done.result.pathsLeft > 0 && <p>{x.pathsLeft(done.result.pathsLeft)}</p>}
          <TakenNote
            result={done.result.result}
            labelOf={() => null}
            onGo={() => undefined}
            onUndo={null}
          />
          {sameChoices(patchChoices, done.after) && (
            <UndoButton
              onClick={() => {
                setPatchChoices(done.before);
                setDone(null);
              }}
            />
          )}
        </div>
      )}
    </section>
  );
}

/** The three ways out of a troublemaker: remove it, trim it, let it win. */
export function TroubleWays({
  report,
  trouble,
  clusters,
}: {
  report: RenderedReport;
  trouble: ModTrouble;
  clusters: readonly Cluster[];
}) {
  return (
    <div className="trouble-way-grid">
      <RemoveWay trouble={trouble} />
      <PatchWay way="trim" trouble={trouble} report={report} clusters={clusters} />
      <PatchWay way="win" trouble={trouble} report={report} clusters={clusters} />
    </div>
  );
}

/**
 * The trouble report of the mod `modId` and its three ways, in the
 * expanded mod. Nothing where the scan has nothing to report.
 */
export function TroubleSection({
  report,
  trouble,
  clusters,
}: {
  report: RenderedReport;
  trouble: ModTrouble | undefined;
  clusters: readonly Cluster[];
}) {
  const x = useTroubleTexts();
  const { showModOnMap } = useSession();
  if (trouble === undefined) {
    return null;
  }
  const pairs = pairsOfMod(report, trouble.mod.id);
  const showWays = trouble.grade !== "fine";
  return (
    <div className="mod-section trouble-report" data-grade={trouble.grade}>
      <h3>
        {x.title} <GradeChip trouble={trouble} />
      </h3>
      <p className="trouble-reason">{x.reason(trouble)}</p>
      <Numbers trouble={trouble} />
      {trouble.partners.length > 0 && (
        <p className="trouble-partners">
          <strong>{x.partnersTitle}</strong>{" "}
          {trouble.partners.map((partner) => x.partner(partner.mod.name, partner.spots)).join(", ")}
        </p>
      )}
      {trouble.hotspots.length > 0 && (
        <div>
          <HeatMap trouble={trouble} />
          <button
            type="button"
            className="small quiet"
            onClick={() => showModOnMap(trouble.mod.name)}
          >
            {trouble.mod.name} ↗
          </button>
        </div>
      )}
      <Pairs pairs={pairs} modId={trouble.mod.id} />
      {showWays && (
        <div className="trouble-ways">
          <h4>{x.waysTitle}</h4>
          <p className="aside">{x.waysIntro}</p>
          <TroubleWays trouble={trouble} report={report} clusters={clusters} />
        </div>
      )}
    </div>
  );
}
