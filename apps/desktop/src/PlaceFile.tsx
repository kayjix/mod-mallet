// The place file (package 6): one page per place, a cell outside or an
// interior, that gathers everything going on there: collisions and doors,
// paths, the game's version and moves, which meshes win, and what was found
// in the game. Each item has its fix beside it, made by the component that
// owns that decision elsewhere (the decisions, the paths' repair, the duel's
// decision); nothing is decided differently here.

import { useEffect, useMemo, useState } from "react";
import { CopyButton, useDecisions, useSession } from "./Actions";
import { DuelDecision } from "./Compare";
import { duelNames, useFindings } from "./Duels";
import { testPlaceTexts } from "./game-check-tests-texts";
import { dayOf } from "./game-check-texts";
import type { AreaObject } from "./generated/area-objects";
import type { MapSpot, PathConflict, RenderedReport } from "./generated/rendered-report";
import { openGlobalSearch } from "./global-search";
import { reportSpots } from "./health";
import { InfoTip } from "./info-tip";
import { LoadingLine } from "./LoadingMallet";
import { askForMapMode } from "./map-mode";
import { CELL } from "./map-places";
import { CM_PER_UNIT } from "./moves";
import { chooseSpot, pinsOf } from "./patch";
import { isBuilt } from "./path-builds";
import { isProven, usePathChecks, useProof, withOffers } from "./path-repairs";
import { pathFixKey } from "./paths-between";
import { placeArea, relayBuild } from "./paths-relay";
import { PinButton } from "./pins";
import {
  cellAt,
  decisionSource,
  duelsAtModels,
  isQuiet,
  objectOfModels,
  openCount,
  type PlaceFile as PlaceFileData,
  type PlaceRef,
  type PlaceSpot,
  placeFileOf,
  spotAtObject,
  takeBackSpot,
} from "./place-file";
import { placeFileTexts } from "./place-file-texts";
import { RelayPaths } from "./relay-paths";
import { withRestores } from "./restores";
import { Badge } from "./ui/controls";
import { Disclosure } from "./ui/disclosure";
import { EmptyState, PageHeader } from "./ui/kit";
import "./place-file.css";

/** The place a page is opened at: nothing, or a cell. */
export function PlaceFile({ report, place }: { report: RenderedReport; place: PlaceRef | null }) {
  const { patchChoices, decided, book, ignored } = useSession();
  const p = placeFileTexts[useSession().lang];
  // The spots as Map collisions and the overview count them: once each, and
  // none of a finding set aside.
  const input = useMemo(
    () => ({
      spots: reportSpots(report, ignored, patchChoices).map((each) => each.spot),
      pathConflicts: report.pathConflicts?.filter((each) => !ignored.has(each.finding)),
      pathStacks: report.pathStacks?.filter((each) => !ignored.has(each.finding)),
      unlaidPaths: report.unlaidPaths?.filter((each) => !ignored.has(each.finding)),
      choices: patchChoices,
      decisionOf: (spot: Parameters<typeof decided.decisionOf>[0]) => decided.decisionOf(spot),
    }),
    [report, ignored, patchChoices, decided],
  );
  if (place === null) {
    return <Pick />;
  }
  return <Here report={report} place={place} input={input} book={book} title={p.nav} />;
}

type Input = Omit<Parameters<typeof placeFileOf>[0], "place" | "book" | "mainWorld" | "pins">;

/** Without a place: a short prompt and the way to the search. */
function Pick() {
  const { lang } = useSession();
  const p = placeFileTexts[lang];
  return (
    <>
      <PageHeader />
      <div className="place-file">
        <EmptyState
          action={
            <button type="button" className="primary" onClick={() => openGlobalSearch()}>
              {p.pickSearch}
            </button>
          }
        >
          {p.pickShort} <InfoTip text={p.pick} />
        </EmptyState>
      </div>
    </>
  );
}

/** The objects standing at a place, read once; `undefined` while reading, `null` where they cannot be. */
function usePlaceObjects(place: PlaceRef): AreaObject[] | null | undefined {
  const { api, scannedAt } = useSession();
  const [objects, setObjects] = useState<AreaObject[] | null | undefined>(undefined);
  const id = JSON.stringify(place);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the place's text stands for the place
  useEffect(() => {
    let live = true;
    setObjects(undefined);
    const read =
      place.type === "interior"
        ? api.interiorObjects(place.cell)
        : api.areaObjects(place.world, (place.x + 0.5) * CELL, (place.y + 0.5) * CELL, 2200);
    read.then(
      (found) =>
        live &&
        setObjects(
          found === null
            ? null
            : place.type === "interior"
              ? found.objects
              : found.objects.filter(
                  (object) =>
                    cellAt(object.position[0]) === place.x &&
                    cellAt(object.position[1]) === place.y,
                ),
        ),
      () => live && setObjects(null),
    );
    return () => {
      live = false;
    };
  }, [api, id, scannedAt]);
  return objects;
}

/** Where "Show on map" and "Show in 3D" lead: the map, in its relief for the second. */
function useShowOnMap(): { onMap: (spot: MapSpot) => void; in3d: (spot: MapSpot) => void } {
  const { showOnMap } = useSession();
  return {
    onMap: (spot) => showOnMap(spot),
    in3d: (spot) => {
      askForMapMode("relief");
      showOnMap(spot);
    },
  };
}

/** The two buttons that show an item of the page on the map. */
function ShowButtons({ spot }: { spot: MapSpot | null }) {
  const { lang } = useSession();
  const p = placeFileTexts[lang];
  const show = useShowOnMap();
  if (spot === null) {
    return null;
  }
  return (
    <>
      <button type="button" className="small quiet" onClick={() => show.onMap(spot)}>
        {p.showOnMap}
      </button>
      <button type="button" className="small quiet" onClick={() => show.in3d(spot)}>
        {p.showIn3d}
      </button>
    </>
  );
}

function Here({
  report,
  place,
  input,
  book,
  title,
}: {
  report: RenderedReport;
  place: PlaceRef;
  input: Input;
  book: ReturnType<typeof useSession>["book"];
  title: string;
}) {
  const { lang, patchChoices } = useSession();
  const show = useShowOnMap();
  const pins = useMemo(() => pinsOf(patchChoices), [patchChoices]);
  const p = placeFileTexts[lang];
  const mainWorld =
    report.map.worlds.find((world) => world.name === "Tamriel")?.name ??
    report.map.worlds[0]?.name ??
    "Tamriel";
  const file = useMemo(
    () => placeFileOf({ ...input, place, book, mainWorld, pins }),
    [input, place, book, mainWorld, pins],
  );
  const objects = usePlaceObjects(place);
  const open = openCount(file, patchChoices);
  const first = file.spots[0] ?? file.doors[0];
  return (
    <>
      <PageHeader
        actions={
          first !== undefined && (
            <button type="button" onClick={() => show.in3d(first.spot)}>
              {p.lookIn3d}
            </button>
          )
        }
      />
      <div className="place-file" data-title={title}>
        <header className="place-head">
          <h2>{file.label}</h2>
          <Badge tone={open > 0 ? "warning" : "ok"}>{open > 0 ? p.open(open) : p.allDone}</Badge>
          {file.results.some(({ check }) => !check.fine) && (
            <Badge
              tone="danger"
              title={
                file.results.find(({ check }) => !check.fine && check.note)?.check.note ?? undefined
              }
            >
              {p.notFine}
            </Badge>
          )}
          <span className="place-console">
            <span className="aside">{p.console}</span>{" "}
            <code className="command">{file.command}</code>
            <CopyButton text={file.command} />
          </span>
        </header>
        {isQuiet(file) && (
          <p>
            {p.quiet} <InfoTip text={p.quietHint} />
          </p>
        )}
        <SpotSection title={p.collisions} entries={file.spots} />
        <SpotSection title={p.doors} entries={file.doors} />
        <PathSection file={file} report={report} />
        <ChangeSection file={file} objects={objects} />
        <AssetSection report={report} objects={objects} place={place} />
        <ResultSection file={file} />
      </div>
    </>
  );
}

function SpotSection({ title, entries }: { title: string; entries: PlaceSpot[] }) {
  if (entries.length === 0) {
    return null;
  }
  const open = entries.filter((entry) => !entry.decided).length;
  return (
    <Disclosure
      defaultOpen={open > 0}
      className="place-section"
      title={title}
      aside={<Count n={entries.length} open={open} />}
    >
      <ul className="place-rows">
        {entries.map((entry) => (
          <SpotRow key={entry.key ?? entry.spot.objects} entry={entry} />
        ))}
      </ul>
    </Disclosure>
  );
}

/** How many there are, and how many of them are open. */
function Count({ n, open }: { n: number; open: number }) {
  return (
    <>
      <Badge>{n}</Badge>
      {open > 0 && <Badge tone="warning">{open}</Badge>}
    </>
  );
}

function SpotRow({ entry }: { entry: PlaceSpot }) {
  const { lang, patchChoices, setPatchChoices, decideSpot } = useSession();
  const p = placeFileTexts[lang];
  const { spot, key } = entry;
  const source = decisionSource(patchChoices, spot);
  return (
    <li className="place-row" data-state={entry.decided ? "decided" : "open"}>
      <div className="place-row-main">
        <strong>{spot.objects}</strong>
        <Badge tone={entry.decided ? "ok" : "warning"}>
          {entry.decided ? p.decided : p.undecided}
        </Badge>
        <span className="aside">
          {[...new Set((spot.parts ?? []).map((part) => part.plugin))].join(" · ")}
        </span>
      </div>
      <span className="place-row-actions">
        {!entry.decided && (
          <button type="button" className="small primary" onClick={() => decideSpot(spot)}>
            {p.decideHere}
          </button>
        )}
        {!entry.decided && entry.suggested !== null && key !== null && (
          <button
            type="button"
            className="small"
            title={p.takeSuggestionHint}
            onClick={() => setPatchChoices(chooseSpot(patchChoices, key, entry.suggested))}
          >
            {p.takeSuggestion(entry.suggested)}
          </button>
        )}
        {source !== null && (
          <button
            type="button"
            className="small quiet"
            title={source === "spot" ? undefined : p.undoSource(source)}
            onClick={() => setPatchChoices(takeBackSpot(patchChoices, spot))}
          >
            {p.undo}
          </button>
        )}
        {!entry.decided && key !== null && <PinButton keys={[key]} />}
        <ShowButtons spot={spot} />
      </span>
    </li>
  );
}

function PathSection({ file, report }: { file: PlaceFileData; report: RenderedReport }) {
  const { lang, patchChoices } = useSession();
  const p = placeFileTexts[lang];
  const total = file.conflicts.length + file.stacks.length + file.unlaid.length;
  const area = placeArea(file);
  const laidAnew = area !== null && isBuilt(patchChoices, relayBuild(area));
  if (total === 0 && area === null) {
    return null;
  }
  return (
    <Disclosure
      defaultOpen
      className="place-section"
      title={p.paths}
      aside={total > 0 ? <Badge>{total}</Badge> : undefined}
    >
      <ul className="place-rows">
        {file.conflicts.map((conflict, index) => (
          <ConflictRow
            key={conflict.navmesh}
            conflict={conflict}
            report={report}
            title={p.pathsAt(file.label, file.conflicts.length > 1 ? index + 1 : null)}
            laidAnew={laidAnew}
          />
        ))}
        {file.stacks.map((stack) => (
          <PathLinkRow
            key={`${stack.first}|${stack.second}|${stack.finding}`}
            text={p.stacked(stack.first, stack.second)}
            at={stack.finding}
          />
        ))}
        {file.unlaid.map((unlaid) => (
          <PathLinkRow
            key={`${unlaid.plugin}|${unlaid.finding}`}
            text={p.unlaid(unlaid.objects.length)}
            at={unlaid.finding}
          />
        ))}
      </ul>
      {area !== null && <RelayPaths area={area} />}
    </Disclosure>
  );
}

function PathLinkRow({ text, at }: { text: string; at: string }) {
  const { lang, showPaths } = useSession();
  const p = placeFileTexts[lang];
  return (
    <li className="place-row">
      <div className="place-row-main">{text}</div>
      <span className="place-row-actions">
        <button type="button" className="small" onClick={() => showPaths?.(at)}>
          {p.openPaths}
        </button>
      </span>
    </li>
  );
}

function ConflictRow({
  conflict,
  report,
  title,
  laidAnew,
}: {
  conflict: PathConflict;
  report: RenderedReport;
  /** What the row is called: the place, never the mesh's internal key. */
  title: string;
  /** Whether the paths of the whole place are kept as laid anew, which replace this repair. */
  laidAnew: boolean;
}) {
  const { lang, showPaths, patchChoices, setPatchChoices } = useSession();
  const { decisions: decided } = useDecisions();
  const p = placeFileTexts[lang];
  const checks = usePathChecks(report);
  const proof = useProof(conflict.navmesh);
  const decision = decided.pathDecision(conflict.navmesh);
  const broken = conflict.state?.type === "broken";
  const offer = (checks.result?.offers ?? []).find(
    (each) => each.decision.key === pathFixKey(conflict.navmesh) && each.safety.type === "safe",
  );
  return (
    <li className="place-row" data-state={decision !== undefined || !broken ? "decided" : "open"}>
      <div className="place-row-main">
        <strong title={conflict.navmesh}>{title}</strong>
        <Badge tone={broken ? "warning" : "neutral"}>{broken ? p.brokenPath : p.worksPath}</Badge>
        {broken && <span className="aside">{p.brokenWithDoors(conflict.doorsCutOff)}</span>}
        {laidAnew && broken && <span className="aside">{p.replacedByRelay}</span>}
        {decision?.type === "repair" && (
          <span className="aside">
            {p.repairChosen}
            {proof !== undefined && isProven(proof) ? ` · ${p.proven}` : ""}
          </span>
        )}
        {decision?.type === "leave" && <span className="aside">{p.leftAsIs}</span>}
      </div>
      <span className="place-row-actions">
        {broken && decision === undefined && offer !== undefined && (
          <button
            type="button"
            className="small primary"
            title={p.repairSafeHint}
            onClick={() => setPatchChoices(withOffers(patchChoices, [offer]))}
          >
            {p.repairSafe}
          </button>
        )}
        {broken && decision === undefined && (
          <button
            type="button"
            className="small"
            onClick={() => setPatchChoices(decided.decidePath(conflict.navmesh, { type: "leave" }))}
          >
            {p.leave}
          </button>
        )}
        {decision !== undefined && (
          <button
            type="button"
            className="small quiet"
            onClick={() => setPatchChoices(decided.decidePath(conflict.navmesh, null))}
          >
            {p.undo}
          </button>
        )}
        <button type="button" className="small quiet" onClick={() => showPaths?.(conflict.navmesh)}>
          {p.openPaths}
        </button>
      </span>
    </li>
  );
}

/** Spells an object by what is known of it: its name at the place, else its plugin and number. */
function nameOfObject(
  object: { plugin: string; localId: number },
  at: AreaObject[] | null | undefined,
) {
  const found = at?.find(
    (each) =>
      each.id.localId === object.localId &&
      each.id.plugin.toLowerCase() === object.plugin.toLowerCase(),
  );
  return found?.name ?? `${object.plugin} ${object.localId.toString(16).toUpperCase()}`;
}

function ChangeSection({
  file,
  objects,
}: {
  file: PlaceFileData;
  objects: AreaObject[] | null | undefined;
}) {
  const { lang, patchChoices, setPatchChoices } = useSession();
  const { decisions } = useDecisions();
  const p = placeFileTexts[lang];
  const count = file.moves.length + file.restores.length;
  return (
    <Disclosure
      defaultOpen={count > 0}
      className="place-section"
      title={p.changes}
      aside={<Badge>{count}</Badge>}
    >
      {count === 0 && <p className="aside">{p.noChanges}</p>}
      <ul className="place-rows">
        {file.moves.map(({ object, move }) => {
          const metres = (Math.hypot(move.dx, move.dy, move.dz) * CM_PER_UNIT) / 100;
          return (
            <li key={`${object.plugin}|${object.localId}`} className="place-row">
              <div className="place-row-main" title={p.movedHint}>
                {p.moved(nameOfObject(object, objects), `${metres.toFixed(2)} m`)}
              </div>
              <span className="place-row-actions">
                <button
                  type="button"
                  className="small quiet"
                  onClick={() => setPatchChoices(decisions.move([{ object, move: null }]))}
                >
                  {p.undoMove}
                </button>
                <ShowButtons
                  spot={spotAtObject(file.place, {
                    name: nameOfObject(object, objects),
                    position: move.at,
                  })}
                />
              </span>
            </li>
          );
        })}
        {file.restores.map(({ object, restore }) => (
          <li key={`r|${object.plugin}|${object.localId}`} className="place-row">
            <div className="place-row-main">
              {p.takenBack(
                restore.name === "" ? nameOfObject(object, objects) : restore.name,
                restore.from,
              )}
            </div>
            <span className="place-row-actions">
              <button
                type="button"
                className="small quiet"
                onClick={() =>
                  setPatchChoices(withRestores(patchChoices, [{ object, restore: null }]))
                }
              >
                {p.undoTakeBack}
              </button>
              <ShowButtons
                spot={spotAtObject(file.place, {
                  name: restore.name === "" ? nameOfObject(object, objects) : restore.name,
                  position: restore.at,
                })}
              />
            </span>
          </li>
        ))}
      </ul>
      <p className="aside">{p.howToChange}</p>
    </Disclosure>
  );
}

function AssetSection({
  report,
  objects,
  place,
}: {
  report: RenderedReport;
  objects: AreaObject[] | null | undefined;
  place: PlaceRef;
}) {
  const { lang, mods, decisions, openCompare } = useSession();
  const p = placeFileTexts[lang];
  const byId = useFindings(report.findings);
  const duels = useMemo(
    () =>
      duelsAtModels(
        report.duels,
        (objects ?? []).map((object) => object.model),
      ),
    [report.duels, objects],
  );
  const models = new Set((objects ?? []).map((object) => object.model.toLowerCase())).size;
  return (
    <Disclosure
      defaultOpen={duels.length > 0}
      className="place-section"
      title={p.assets}
      aside={objects === undefined ? undefined : <Badge>{duels.length}</Badge>}
    >
      {objects === undefined ? (
        <LoadingLine text={p.assetsReading} />
      ) : (
        <>
          <p className="aside">
            {p.assetsCount(models)} {p.assetsHint}
          </p>
          {duels.length === 0 && <p>{p.assetsNone}</p>}
          <ul className="place-rows">
            {duels.map(({ rendered, files }) => {
              const names = duelNames(rendered.duel, mods);
              const side = decisions[rendered.duel.id];
              return (
                <li key={rendered.duel.id} className="place-duel">
                  <div className="place-row-main">
                    <strong>
                      {names[0]} / {names[1]}
                    </strong>
                    <Badge tone={side === undefined ? "warning" : "ok"}>
                      {side === undefined ? p.duelOpen : p.duelWins(names[side] ?? "")}
                    </Badge>
                    <span className="aside">
                      {files.map((file) => file.split("/").pop()).join(", ")}
                    </span>
                    <button
                      type="button"
                      className="small quiet"
                      onClick={() => openCompare(rendered.duel.id)}
                    >
                      {p.openCompare}
                    </button>
                    <ShowButtons spot={spotOfDuel(place, objects, files)} />
                  </div>
                  <DuelDecision rendered={rendered} byId={byId} />
                </li>
              );
            })}
          </ul>
        </>
      )}
    </Disclosure>
  );
}

/** Where one of the objects that uses the files of a duel stands, as the map can show it. */
function spotOfDuel(
  place: PlaceRef,
  objects: AreaObject[] | null | undefined,
  files: readonly string[],
): MapSpot | null {
  const object = objectOfModels(objects, files);
  return object === undefined
    ? null
    : spotAtObject(place, { name: object.name ?? object.model, position: object.position });
}

function ResultSection({ file }: { file: PlaceFileData }) {
  const { lang, openPatch } = useSession();
  const p = placeFileTexts[lang];
  return (
    <Disclosure
      defaultOpen={file.results.length > 0}
      className="place-section"
      title={p.results}
      aside={<Badge>{file.results.length}</Badge>}
    >
      {file.results.length === 0 && <p className="aside">{p.resultsNone}</p>}
      <ul className="place-rows">
        {file.results.map(({ patch, check, test }) => (
          <li key={`${patch.id}${test ?? ""}`} className="place-row">
            <div className="place-row-main">
              <strong>{patch.name}</strong>
              {test !== undefined && (
                <span className="aside">{testPlaceTexts[lang].name[test]}</span>
              )}
              <Badge tone={check.fine ? "ok" : "danger"}>{check.fine ? p.fine : p.notFine}</Badge>
              <span className="aside">
                {p.checkedOn(dayOf(check.at, lang))}
                {check.note ? ` · ${check.note}` : ""}
              </span>
            </div>
            <span className="place-row-actions">
              <button
                type="button"
                className="small quiet"
                onClick={() => openPatch({ patch: patch.id, entry: null, label: patch.name })}
              >
                {p.openPatch}
              </button>
            </span>
          </li>
        ))}
      </ul>
    </Disclosure>
  );
}
