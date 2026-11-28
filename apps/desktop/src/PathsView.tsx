// The page of paths between mods (ADR 0093): the navigation meshes where
// the version the game uses undoes an earlier mod's, each looked at in the
// paths mode of the 3D view, with what a repair would do, and "Repair" or
// "Leave" decided like any other decision (ADR 0081).

import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { CopyButton, useDecisions, useSession } from "./Actions";
import { EditingChip } from "./editing-chip";
import type { AreaObjects } from "./generated/area-objects";
import type { PathFixCheck } from "./generated/path-fix-check";
import type { MapSpot, PathConflict, RenderedReport } from "./generated/rendered-report";
import { InteriorView } from "./InteriorView";
import { useWorldPicture } from "./MapView";
import { MapView3D } from "./MapView3D";
import type { Picked } from "./map-places";
import { openPathConflicts, type PathDecision } from "./paths-between";
import { type PathsBetweenTexts, pathsBetweenTexts } from "./paths-between-texts";
import type { PathsOverlay } from "./paths-layer";
import { usePathsMode, withPaths } from "./paths-mode";
import { reachTexts } from "./reach-texts";
import { Chip, EmptyState, LoadingLine, Note, PageHeader } from "./ui/kit";
import { ExtraViewTools } from "./view-tool-control";
import "./paths-between.css";

/** Nothing lit up or left out in the view: the page is about paths. */
const NO_KEYS = new Set<string>();

/** How far from the place the camera comes, in cells. */
const CLOSE = 0.9;

/** The page, opened at a mesh or at the first mesh of a finding if `start` names one. */
export function PathsView({ report, start }: { report: RenderedReport; start: string | null }) {
  const { lang, ignored } = useSession();
  const { decisions } = useDecisions();
  const t = pathsBetweenTexts[lang];
  const conflicts = useMemo(
    () => (report.pathConflicts ?? []).filter((conflict) => !ignored.has(conflict.finding)),
    [report, ignored],
  );
  const open = openPathConflicts(report, decisions.choices, ignored).length;
  const first =
    conflicts.find(
      (conflict) =>
        conflict.navmesh.toLowerCase() === start?.toLowerCase() || conflict.finding === start,
    ) ??
    conflicts[0] ??
    null;
  const firstMesh = first?.navmesh ?? null;
  const [chosen, setChosen] = useState<string | null>(firstMesh);
  // Opened again at another mesh or finding: show that one.
  useEffect(() => {
    if (start !== null && firstMesh !== null) {
      setChosen(firstMesh);
    }
  }, [start, firstMesh]);
  const shown = conflicts.find((conflict) => conflict.navmesh === chosen) ?? null;

  if (conflicts.length === 0) {
    return <EmptyState>{t.empty}</EmptyState>;
  }
  return (
    <div className="paths-page">
      <PageHeader status={t.status(conflicts.length, open)} actions={<EditingChip />} />
      <div className="paths-columns">
        <ul className="paths-list" aria-label={t.listLabel}>
          {conflicts.map((conflict) => (
            <ConflictRow
              key={conflict.navmesh}
              conflict={conflict}
              current={conflict.navmesh === chosen}
              decision={decisions.pathDecision(conflict.navmesh)}
              onPick={() => setChosen(conflict.navmesh)}
              t={t}
            />
          ))}
        </ul>
        {shown === null ? (
          <p className="aside">{t.pick}</p>
        ) : (
          <ConflictPanel key={shown.navmesh} report={report} conflict={shown} t={t} />
        )}
      </div>
    </div>
  );
}

/** One mesh in the list. */
function ConflictRow({
  conflict,
  current,
  decision,
  onPick,
  t,
}: {
  conflict: PathConflict;
  current: boolean;
  decision: PathDecision | undefined;
  onPick: () => void;
  t: PathsBetweenTexts;
}) {
  return (
    <li>
      <button
        type="button"
        className="paths-row"
        aria-current={current ? "true" : undefined}
        onClick={onPick}
      >
        <span className="paths-row-place">{conflict.place}</span>
        <span className="paths-row-who">{t.wins(conflict.winner, conflict.losers)}</span>
        <span className="paths-row-chips">
          {conflict.doorsCutOff > 0 && (
            <Chip tone="warning" icon>
              {t.doorsCut(conflict.doorsCutOff)}
            </Chip>
          )}
          {decision === undefined ? (
            <Chip>{t.open}</Chip>
          ) : decision.type === "repair" ? (
            <Chip tone="ok" icon>
              {t.chosenRepair}
            </Chip>
          ) : (
            <Chip>{t.chosenLeave}</Chip>
          )}
        </span>
      </button>
    </li>
  );
}

/** What is wrong at one mesh, what a repair would do, and the decision. */
function ConflictPanel({
  report,
  conflict,
  t,
}: {
  report: RenderedReport;
  conflict: PathConflict;
  t: PathsBetweenTexts;
}) {
  const { api } = useSession();
  const { decisions, setChoices } = useDecisions();
  const [check, setCheck] = useState<PathFixCheck | null | "working">("working");
  useEffect(() => {
    let current = true;
    setCheck("working");
    api
      .pathFix(conflict.navmesh, conflict.location)
      .then((found) => {
        if (current) {
          setCheck(found);
        }
      })
      .catch(() => {
        if (current) {
          setCheck(null);
        }
      });
    return () => {
      current = false;
    };
  }, [api, conflict.navmesh, conflict.location]);

  const decision = decisions.pathDecision(conflict.navmesh);
  const found = typeof check === "object" ? check : null;
  const fix = found?.fix ?? null;
  const loser =
    fix !== null && (fix.type === "take-back" || fix.type === "doors")
      ? fix.loser
      : (conflict.losers.at(-1) ?? "");
  const repairable = fix !== null && fix.type !== "refused";
  const decide = (next: PathDecision | null) =>
    setChoices(decisions.decidePath(conflict.navmesh, next));
  const repair = () =>
    decide({
      type: "repair",
      choice: { navmesh: conflict.navmesh, location: conflict.location, loser },
    });
  const overlay = useMemo<PathsOverlay | null>(
    () => (found === null ? null : { removed: found.removed, added: found.added }),
    [found],
  );
  const loserAdded = conflict.losers.at(-1) ?? "";
  const console =
    conflict.location.type === "exterior"
      ? `cow ${conflict.location.world} ${conflict.location.x} ${conflict.location.y}`
      : `coc ${conflict.location.cell}`;

  return (
    <section className="paths-panel" aria-label={conflict.place}>
      <h2 className="paths-place">{conflict.place}</h2>
      <p>{t.now(conflict.winner, conflict.losers)}</p>
      {conflict.doorsCutOff > 0 && (
        <p className="paths-doors-now">{t.nowDoors(conflict.doorsCutOff, loserAdded)}</p>
      )}

      {check === "working" ? (
        <LoadingLine text={t.checking} />
      ) : found === null || fix === null ? (
        <Note tone="danger">
          <p>{t.failed}</p>
        </Note>
      ) : fix.type === "refused" ? (
        <Note tone="info">
          <p>
            <strong>{t.refused}</strong> {t.reasons[fix.reason.type]}{" "}
            {fix.reason.type === "independent" && t.independent(fix.reason.losers)}
            {fix.reason.type === "links-would-break" && t.links(fix.reason.count)}
          </p>
          {fix.reason.type !== "nothing-lost" && <p>{t.byHand}</p>}
        </Note>
      ) : (
        <Note tone="info">
          <p>
            {fix.type === "take-back"
              ? t.takeBack(fix.loser, found.winner)
              : t.doors(fix.doors.length, fix.loser, found.winner)}
            {fix.type === "take-back" &&
              fix.doorsKeptOut.length > 0 &&
              ` ${t.keptOut(fix.doorsKeptOut.length, found.winner)}`}
          </p>
          <Consequences check={found} loser={fix.loser} t={t} />
        </Note>
      )}

      <div className="paths-decide">
        {decision === undefined ? (
          <>
            <button type="button" className="primary" disabled={!repairable} onClick={repair}>
              {t.repair}
            </button>
            <button type="button" onClick={() => decide({ type: "leave" })}>
              {t.leave}
            </button>
          </>
        ) : (
          <>
            <p className="aside">{decision.type === "repair" ? t.decidedRepair : t.decidedLeave}</p>
            <button type="button" className="small quiet" onClick={() => decide(null)}>
              {t.undecide}
            </button>
          </>
        )}
      </div>

      <PathsStage
        report={report}
        conflict={conflict}
        overlay={overlay}
        check={found}
        legend={
          found !== null && fix !== null && fix.type !== "refused" ? (
            <p className="paths-legend">
              {fix.type === "doors" ? (
                <span data-colour="added">{t.legendDoors}</span>
              ) : (
                <>
                  <span data-colour="removed">{t.legendRemoved(found.winner)}</span>
                  <span data-colour="added">{t.legendAdded(fix.loser)}</span>
                </>
              )}
            </p>
          ) : null
        }
      />

      <div className="console">
        <span className="aside">{t.inGame}</span> <code className="command">{console}</code>
        <CopyButton text={console} />
      </div>
    </section>
  );
}

/** What the repair changes for doors and the places characters walk to. */
function Consequences({
  check,
  loser,
  t,
}: {
  check: PathFixCheck;
  loser: string;
  t: PathsBetweenTexts;
}) {
  const { lang } = useSession();
  const r = reachTexts[lang];
  return (
    <ul className="paths-consequences">
      {check.doors.map((door) => {
        const name = door.name ? t.quoted(door.name) : t.aDoor;
        return (
          <li key={`${door.door.plugin}:${door.door.localId}`} data-good={door.through}>
            {door.through ? t.doorThrough(name) : t.doorStill(name)}
          </li>
        );
      })}
      {check.reach.map((change) => {
        const what = r.what(change.destination);
        const text =
          change.outcome === "gone"
            ? t.gone(what, loser)
            : change.outcome === "cut-off"
              ? r.cutOff(what)
              : r.longer(
                  what,
                  change.from === null || change.from === undefined ? "" : r.what(change.from),
                  change.before?.metres ?? 0,
                  change.after?.metres ?? null,
                );
        return (
          <li
            key={`${change.destination.object.plugin}:${change.destination.object.localId}`}
            data-good="false"
          >
            {text}
          </li>
        );
      })}
      {check.reach.length === 0 && <li data-good="true">{t.nothingElse}</li>}
    </ul>
  );
}

/** The place in 3D, in the paths mode, with the repair drawn over it. */
function PathsStage({
  report,
  conflict,
  overlay,
  check,
  legend,
}: {
  report: RenderedReport;
  conflict: PathConflict;
  overlay: PathsOverlay | null;
  check: PathFixCheck | null;
  legend: ReactNode;
}) {
  const [area, setArea] = useState<AreaObjects | null>(null);
  const onArea = useCallback((next: AreaObjects | null) => setArea(next), []);
  const { decisions } = useDecisions();
  const location = conflict.location;
  const interior = location.type === "interior";
  const pathsMode = usePathsMode({
    area,
    interior,
    hidden: decisions.hiddenObjects,
    spots: [],
  });
  const paths = useMemo(() => withPaths(pathsMode.overlay, overlay), [pathsMode.overlay, overlay]);
  const centre = middleOf(check);
  const worldName = location.type === "exterior" ? location.world : undefined;
  const world = report.map.worlds.find(
    (candidate) =>
      candidate.name === worldName ||
      (worldName !== undefined && (candidate.children ?? []).includes(worldName)),
  );
  const picture = useWorldPicture(world?.terrain ? world.name : undefined);
  const spot = useMemo<MapSpot>(
    () => ({
      console: "",
      finding: conflict.finding,
      location:
        location.type === "exterior"
          ? { type: "exterior", world: location.world, x: location.x, y: location.y }
          : { type: "interior", cell: location.cell },
      objects: "",
      position: centre,
    }),
    [conflict.finding, location, centre],
  );
  const picked = useMemo<Picked>(() => ({ type: "spot", spot }), [spot]);
  const [hover, setHover] = useState<Picked | null>(null);
  const legendShown = (
    <>
      {legend}
      {pathsMode.legend}
    </>
  );

  if (location.type === "interior") {
    return (
      <div className="paths-stage">
        <ExtraViewTools
          tools={[pathsMode.spec]}
          paths={{ paths: pathsMode.paths, show: pathsMode.show }}
        >
          <InteriorView
            key={location.cell}
            cell={location.cell}
            centre={centre}
            focus={NO_KEYS}
            hidden={NO_KEYS}
            plain={false}
            onArea={onArea}
            tools={pathsMode.tool}
            paths={paths}
          >
            {legendShown}
          </InteriorView>
        </ExtraViewTools>
      </div>
    );
  }
  if (world === undefined || !world.terrain) {
    return null;
  }
  return (
    <div className="paths-stage">
      <ExtraViewTools
        tools={[pathsMode.spec]}
        paths={{ paths: pathsMode.paths, show: pathsMode.show }}
      >
        <MapView3D
          key={world.name}
          world={world}
          terrain={world.terrain}
          picture={picture}
          owner={-1}
          showCells={false}
          markers={[]}
          spots={[]}
          picked={picked}
          hover={hover}
          onPick={() => undefined}
          onHover={setHover}
          spotDistance={CLOSE}
          plain={false}
          onArea={onArea}
          tools={pathsMode.tool}
          paths={paths}
        >
          {legendShown}
        </MapView3D>
      </ExtraViewTools>
    </div>
  );
}

/** The middle of what the repair changes, to look at; null before the check. */
function middleOf(check: PathFixCheck | null): [number, number, number] | null {
  const corners = [...(check?.removed ?? []), ...(check?.added ?? [])].flat();
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce(
    (total, corner) => [total[0] + corner[0], total[1] + corner[1], total[2] + corner[2]],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}
