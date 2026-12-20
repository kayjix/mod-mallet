import { type ChangeEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ActionResult, type PatchAt, useAction, useSession } from "./Actions";
import { takeCheckListIntent } from "./check-list-intent";
import { checkedDecisions, checkListOf } from "./game-check";
import { GameCheck } from "./game-check-list";
import { TEST_PLACES } from "./game-check-tests";
import type { BookPatch, PatchBook } from "./generated/patch-book";
import type { MapSpot, RenderedReport } from "./generated/rendered-report";
import type { WrittenPatch } from "./generated/written-patch";
import { InfoTip } from "./info-tip";
import { MovesPanel } from "./move-controls";
import { PairReport } from "./PairReport";
import { patchReport } from "./pair-report";
import { matchKey, objectsOf, type Pair, type PatchChoices, pairsOf, spotsByKey } from "./patch";
import {
  activePatch,
  conflictsOf,
  decisionsOfObjects,
  duelsOf,
  installedName,
  installedObjectsOf,
  isForeign,
  noRepairKey,
  type PatchConflict,
  patchMod,
  type RepairArea,
  repairAreasOf,
  stateOf,
  tickedOf,
  withDuplicate,
  withLoaded,
  withMoved,
  withNewPatch,
  withoutPatch,
  withPatch,
  withRenamed,
  withTicked,
  writtenPatch,
} from "./patch-book";
import { PatchClashesLine } from "./patch-clashes";
import { usePatchCompactTexts } from "./patch-compact-texts";
import { entriesOf, modNamer, modsOf, type Target } from "./patch-entries";
import { EntryList } from "./patch-entry-list";
import { PatchHead, type PatchOption } from "./patch-head";
import { writtenAgainst } from "./patch-housekeeping";
import { PatchNotices } from "./patch-notices";
import { usePatchPageTexts } from "./patch-page-texts";
import { WrittenNote } from "./patch-proofs";
import { type PatchTexts, patchTexts } from "./patch-texts";
import { PatchTiles } from "./patch-tile-list";
import { chosenTile, rememberTile, type TileId, tilesOf, wantedTile } from "./patch-tiles";
import { rememberProofs } from "./path-repairs";
import { PathsPanel } from "./repair-paths";
import { proofSummary } from "./repair-proofs";
import { CappedList } from "./ui/pager";
import "./patches.css";
import "./patch-compact.css";
import "./wide-advice.css";
import { Chip, EmptyState, Notice, UndoButton } from "./ui/kit";

/**
 * The user's patches (ADR 0070): on the left each patch with where it
 * stands, on the right the chosen one with what it does, the mods it is
 * about, where it disagrees with another, and every decision in words,
 * each leading to where it was decided. The page makes no decisions about
 * the game of its own; installing and switching on or off are actions on
 * the user's click.
 */
export function PatchView({ report }: { report: RenderedReport }) {
  const session = useSession();
  const { t, api, ignored, book, setBook, patchAt, lang } = session;
  const p = patchTexts[lang];
  const pairs = useMemo(() => pairsOf(report, ignored), [report, ignored]);
  const [selected, setSelected] = useState<string | null>(patchAt?.patch ?? null);
  useEffect(() => {
    if (patchAt !== null) {
      setSelected(patchAt.patch);
    }
  }, [patchAt]);
  const [note, setNote] = useState<{ tone: "ok" | "danger"; text: string } | null>(null);
  const [undo, setUndo] = useState<{ text: string; book: PatchBook } | null>(null);
  const loader = useRef<HTMLInputElement>(null);
  const conflicts = useMemo(() => (book === null ? [] : conflictsOf(book, pairs)), [book, pairs]);

  if (book === null) {
    return <EmptyState>{t.nothingHere}</EmptyState>;
  }
  const chosen =
    book.patches.find((patch) => patch.id === selected) ?? activePatch(book) ?? book.patches[0];

  const replace = (next: PatchBook, undoText?: string) => {
    if (undoText !== undefined) {
      setUndo({ text: undoText, book });
    }
    setBook(next);
  };
  const startPatch = () => {
    const { book: next, id } = withNewPatch(book, p.newPatchName);
    replace(next);
    setSelected(id);
  };
  const choose = (id: string) => {
    setNote(null);
    setSelected(id);
  };
  const loadPatch = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (file === undefined) {
      return;
    }
    try {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      const loaded = await api.loadPatchArchive(file.name, bytes);
      const manifest = loaded.manifest ?? null;
      const { book: next, id } = withLoaded(book, {
        archive: loaded.archive,
        name: manifest?.name || loaded.patch.name || file.name.replace(/\.[^.]+$/, ""),
        author: manifest?.author ?? loaded.patch.author ?? null,
        version: manifest?.version ?? loaded.patch.version ?? null,
        decisions:
          manifest?.decisions ??
          decisionsOfObjects(loaded.patch.parts.flatMap((part) => part.objects)),
      });
      replace(next);
      setSelected(id);
      setNote({ tone: "ok", text: p.loaded(manifest?.name || loaded.patch.name || file.name) });
    } catch (error: unknown) {
      setNote({ tone: "danger", text: p.loadFailed(String(error)) });
    }
  };
  const options: PatchOption[] = book.patches.map((patch) => ({
    id: patch.id,
    label: optionLabel(patch, conflicts, p),
  }));

  return (
    <section className="patches">
      <input
        ref={loader}
        type="file"
        accept=".zip,.7z,.rar"
        hidden
        onChange={(event) => void loadPatch(event)}
      />
      {undo !== null && (
        <Notice
          tone="ok"
          role="status"
          row
          actions={
            <UndoButton
              onClick={() => {
                setBook(undo.book);
                setUndo(null);
              }}
            />
          }
        >
          <p>{undo.text}</p>
        </Notice>
      )}
      {note !== null && (
        <Notice tone={note.tone} role={note.tone === "ok" ? "status" : "alert"} row>
          <p>{note.text}</p>
        </Notice>
      )}
      {chosen === undefined ? (
        <>
          <PatchNotices
            report={report}
            book={book}
            patch={undefined}
            pairs={pairs}
            p={p}
            busy
            missing={0}
            onWriteAgain={() => undefined}
            onTake={replace}
          />
          <EmptyState
            action={
              <span className="relief-object-buttons">
                <button
                  type="button"
                  className="primary"
                  title={p.newPatchHint}
                  onClick={startPatch}
                >
                  {p.newPatch}
                </button>
                <button type="button" title={p.loadHint} onClick={() => loader.current?.click()}>
                  {p.load}
                </button>
              </span>
            }
          >
            {p.emptyBook}
          </EmptyState>
        </>
      ) : (
        <PatchDetail
          key={chosen.id}
          report={report}
          book={book}
          patch={chosen}
          pairs={pairs}
          options={options}
          conflicts={conflicts.filter(
            (conflict) => conflict.first.id === chosen.id || conflict.second.id === chosen.id,
          )}
          entry={patchAt?.patch === chosen.id ? patchAt.entry : null}
          p={p}
          onChange={replace}
          onTake={replace}
          onChoose={choose}
          onNew={startPatch}
          onLoad={() => loader.current?.click()}
          onRemoved={() => setSelected(null)}
          onDuplicated={setSelected}
        />
      )}
    </section>
  );
}

/** One patch in the selector: its name, whether it is the one being edited, and where it disagrees. */
function optionLabel(patch: BookPatch, conflicts: PatchConflict[], p: PatchTexts): string {
  const disagreeing = conflicts.filter(
    (conflict) => conflict.first.id === patch.id || conflict.second.id === patch.id,
  ).length;
  const by = isForeign(patch) && patch.author ? ` · ${p.by(patch.author)}` : "";
  return `${patch.name}${by}${disagreeing > 0 ? ` · ⚠ ${disagreeing}` : ""}`;
}

interface PatchDetailProps {
  report: RenderedReport;
  book: PatchBook;
  patch: BookPatch;
  pairs: Pair[];
  options: PatchOption[];
  conflicts: PatchConflict[];
  /** The entry to show and mark, when the user came back to it. */
  entry: string | null;
  p: PatchTexts;
  onChange: (book: PatchBook, undoText?: string) => void;
  onTake: (book: PatchBook) => void;
  onChoose: (id: string) => void;
  onNew: () => void;
  onLoad: () => void;
  onRemoved: () => void;
  onDuplicated: (id: string) => void;
}

/** One patch: its status on top, what is in it as tiles on the left, the chosen tile's list on the right. */
function PatchDetail({
  report,
  book,
  patch,
  pairs,
  options,
  conflicts,
  entry,
  p,
  onChange,
  onTake,
  onChoose,
  onNew,
  onLoad,
  onRemoved,
  onDuplicated,
}: PatchDetailProps) {
  const session = useSession();
  const { api } = session;
  const action = useAction();
  const page = usePatchPageTexts();
  const c = usePatchCompactTexts();
  const [asking, setAsking] = useState<"remove" | "forget" | null>(null);
  const [written, setWritten] = useState<WrittenPatch | null>(null);
  const [writeError, setWriteError] = useState<string | null>(null);
  // Set when the patch was just written or installed: the check list opens.
  const [offered, setOffered] = useState(false);
  const modOf = useMemo(() => modNamer(report), [report]);
  const spots = useMemo(() => spotsByKey(report), [report]);
  const entries = useMemo(
    () => entriesOf(patch, { report, pairs, spots, p, modOf }),
    [patch, report, pairs, spots, p, modOf],
  );
  const mods = useMemo(() => modsOf(patch.decisions, report, modOf), [patch, report, modOf]);
  const toWrite = useMemo(
    () => writtenPatch(report, pairs, patch, (plugin) => modOf(plugin)),
    [report, pairs, patch, modOf],
  );
  const foreign = isForeign(patch);
  const active = activePatch(book)?.id === patch.id;
  const state = stateOf(report, patch);
  const mod = patchMod(report, installedName(report, patch));
  const ticked = useMemo(() => tickedOf(patch), [patch]);
  const hidden = objectsOf(pairs, ticked);
  const checkRows = useMemo(
    () => checkListOf(report, toWrite, ticked, modOf),
    [report, toWrite, ticked, modOf],
  );
  // The decisions a visit in the game confirmed, with the day.
  const checked = useMemo(() => checkedDecisions(checkRows, patch), [checkRows, patch]);
  const areas = useMemo(() => repairAreasOf(report, hidden), [report, hidden]);
  const reportPairs = useMemo(
    () => patchReport(report, session.ignored, session.patchChoices, session.game).pairs.length,
    [report, session.ignored, session.patchChoices, session.game],
  );
  const installed = new Set(installedObjectsOf(report, patch).map(matchKey));
  const missing =
    state === "in-game" ? hidden.filter((object) => !installed.has(matchKey(object))).length : 0;
  const moved = toWrite.moves?.moves.length ?? 0;
  const paths =
    (toWrite.repairs?.places.filter((place) => place.every !== true && place.navmeshes.length > 0)
      .length ?? 0) + (toWrite.repairs?.between?.length ?? 0);
  // The paths of merged doors re-attached to the kept ones (ADR 0088).
  const doorPaths =
    toWrite.repairs?.places.reduce((sum, place) => sum + (place.doors?.length ?? 0), 0) ?? 0;
  const files = duelsOf(tickedOf(patch)).length;
  const count = Object.keys(patch.decisions).length;
  const doesSomething =
    toWrite.parts.some((part) => part.objects.length > 0) ||
    moved > 0 ||
    paths > 0 ||
    doorPaths > 0;
  const does = p.does(hidden.length, moved, paths, files, doorPaths);

  // The tiles, and the one shown: the one the user came back to, else the one
  // chosen last for this patch, else the first that holds something.
  const groupOfEntry = (key: string | null) => entries.find((each) => each.key === key)?.group;
  const [wanted, setWanted] = useState<TileId | null>(() =>
    wantedTile(groupOfEntry(entry), patch.id),
  );
  const patchId = patch.id;
  // The page follows when it is asked to show another entry (of this patch,
  // or of another if the page is reused for it), not only when it opens.
  const entriesNow = useRef(entries);
  entriesNow.current = entries;
  const asked = useRef({ entry, patchId });
  useEffect(() => {
    if (asked.current.entry === entry && asked.current.patchId === patchId) {
      return;
    }
    asked.current = { entry, patchId };
    setWanted(wantedTile(entriesNow.current.find((each) => each.key === entry)?.group, patchId));
  }, [entry, patchId]);
  const pick = useCallback(
    (id: TileId) => {
      setWanted(id);
      rememberTile(patchId, id);
    },
    [patchId],
  );
  useEffect(() => {
    if (takeCheckListIntent()) {
      pick("check");
    }
  }, [pick]);
  const inGroup = (group: TileId) => entries.filter((each) => each.group === group);
  const proofs = written === null ? 0 : Math.max(1, proofSummary(written).total);
  const tiles = tilesOf({
    collisions: inGroup("collisions").length,
    objects: inGroup("objects").length,
    moves: inGroup("moves").length,
    paths: inGroup("paths").length,
    repairs: areas.length,
    files: inGroup("files").length,
    other: inGroup("other").length,
    conflicts: conflicts.length,
    check: checkRows.length + TEST_PLACES.length,
    report: reportPairs,
    written: proofs,
  });
  const tile = chosenTile(wanted, tiles);
  const lacking = mods.filter((each) => each.state !== "loaded").length;

  const change = (next: PatchBook, undoText?: string) => onChange(next, undoText);
  const here = (key: string | null, text: string): PatchAt => ({
    patch: patch.id,
    entry: key,
    label: `${p.patchLabel(patch.name)}: ${text.length > 60 ? `${text.slice(0, 57)}…` : text}`,
  });
  const goTo = (target: Target, from: PatchAt) => {
    switch (target.kind) {
      case "spot":
        session.decideSpot(target.spot, from);
        break;
      case "map":
        session.showOnMap(target.spot, from);
        break;
      case "pair":
        session.openPair(target.mods[0], target.mods[1], from);
        break;
      case "duel":
        session.openCompare(target.id, from);
        break;
      case "paths":
        session.showPaths?.(target.navmesh, from);
        break;
    }
  };
  const switchTo = (off: boolean) => {
    change(withPatch(book, patch.id, (each) => ({ ...each, off })));
    if (mod !== null && mod.enabled === off) {
      const ref = { id: mod.id, name: mod.name, source: mod.source };
      void action.run(off ? { type: "disable-mod", mod: ref } : { type: "enable-mod", mod: ref });
    }
  };
  // Writes and installs it, remembering what it is written against, so
  // that a later change of the setup can say "write it again" (ADR 0116).
  const install = () => {
    const written = writtenAgainst(
      report,
      toWrite.manifest?.mods ?? [],
      moved > 0 || paths > 0 || doorPaths > 0,
      Date.now(),
    );
    change(withPatch(book, patch.id, (each) => ({ ...each, written })));
    setOffered(true);
    pick("check");
    void action.run({ type: "hide-objects", patch: toWrite });
  };
  const writeOnly = async () => {
    setWriteError(null);
    try {
      const made = await api.createPatch(toWrite);
      rememberProofs(made.pathProofs);
      setWritten(made);
      setOffered(true);
      pick("written");
    } catch (error: unknown) {
      setWriteError(String(error));
    }
  };
  const others = book.patches.filter((other) => other.id !== patch.id && !isForeign(other));
  const modLines = mods
    .slice(0, 40)
    .map((each) => `${each.mod} · ${page.modState[each.state]} · ${p.modCount(each.decisions)}`);
  if (mods.length > modLines.length) {
    modLines.push(`+ ${mods.length - modLines.length}`);
  }

  const panel = (() => {
    switch (tile) {
      case "collisions":
      case "objects":
      case "moves":
      case "paths":
      case "files":
      case "other":
        return (
          <>
            <EntryList
              key={tile}
              entries={inGroup(tile)}
              checked={checked}
              marked={entry}
              p={p}
              others={others}
              copyOnly={foreign}
              onTick={(keys, on) => change(withTicked(book, patch.id, keys, on))}
              onMove={(keys, to, copy) => change(withMoved(book, patch.id, to, keys, copy))}
              onGo={(target, item) => goTo(target, here(item.key, item.text))}
            />
            {tile === "moves" && <MovesPanel inPatch={{ choices: ticked, note: p.inPatchNote }} />}
            {tile === "paths" && <PathsPanel inPatch={{ choices: ticked, note: p.inPatchNote }} />}
          </>
        );
      case "repairs":
        return (
          <AutoRepairs
            report={report}
            areas={areas}
            decisions={patch.decisions}
            editable={!foreign}
            p={p}
            onTurn={(key, off) =>
              change(
                withPatch(book, patch.id, (each) => {
                  if (off) {
                    each.decisions[key] = "off";
                  } else {
                    delete each.decisions[key];
                  }
                  return each;
                }),
              )
            }
          />
        );
      case "conflicts":
        return (
          <Conflicts
            book={book}
            patch={patch}
            conflicts={conflicts}
            spots={spots}
            p={p}
            onChange={change}
            onGo={(target, text) => goTo(target, here(null, text))}
          />
        );
      case "check":
        return (
          <GameCheck
            report={report}
            book={book}
            patch={patch}
            written={toWrite}
            ticked={ticked}
            offered={offered}
            editable={!foreign}
            bare
            onChange={change}
          />
        );
      case "written":
        return written === null ? null : <WrittenNote written={written} p={p} />;
      default:
        return <PairReport report={report} game={session.game} bare />;
    }
  })();

  return (
    <div className="patch-page">
      <PatchHead
        patch={patch}
        p={p}
        state={state}
        modName={mod?.name ?? null}
        active={active}
        foreign={foreign}
        does={does}
        doesSomething={doesSomething}
        busy={action.busy}
        count={count}
        stats={{ hidden: hidden.length, moved, paths, files }}
        options={options}
        onChoose={onChoose}
        actions={{
          onInstall: install,
          onSwitch: switchTo,
          onEdit: () => change({ ...book, active: patch.id }),
          onDuplicate: () => {
            const copy = withDuplicate(book, patch.id, p.copyName(patch.name));
            change(copy.book);
            onDuplicated(copy.id);
          },
          onMakeOwn: () =>
            change(
              withPatch(book, patch.id, (each) => ({ ...each, foreign: false, author: null })),
            ),
          onWriteOnly: () => void writeOnly(),
          onRename: (name) => change(withRenamed(book, report, patch.id, name)),
          onForget: () => setAsking("forget"),
          onRemove: () => setAsking("remove"),
          onNew,
          onLoad,
        }}
      >
        {asking !== null && (
          <Notice tone="warning" role="alertdialog">
            <p>
              {asking === "forget"
                ? p.confirmForget(count)
                : p.confirmRemove(patch.name, count, state === "in-game")}
            </p>
            <span className="relief-object-buttons">
              <button
                type="button"
                className="danger primary"
                onClick={() => {
                  if (asking === "forget") {
                    change(
                      withPatch(book, patch.id, (each) => ({
                        ...each,
                        decisions: {},
                        unticked: [],
                      })),
                      p.forgotten,
                    );
                  } else {
                    change(withoutPatch(book, patch.id), p.removed(patch.name));
                    onRemoved();
                  }
                  setAsking(null);
                }}
              >
                {asking === "forget" ? p.forget : p.remove}
              </button>
              <button type="button" onClick={() => setAsking(null)}>
                {p.cancel}
              </button>
            </span>
          </Notice>
        )}
        {writeError !== null && (
          <Notice tone="danger" role="alert">
            <p>{writeError}</p>
          </Notice>
        )}
      </PatchHead>

      <PatchNotices
        report={report}
        book={book}
        patch={patch}
        pairs={pairs}
        p={p}
        busy={action.busy || !doesSomething}
        missing={missing}
        onWriteAgain={install}
        onTake={onTake}
      />
      <ActionResult state={action} />

      <div className="patch-body">
        <div className="patch-side">
          <PatchTiles
            tiles={tiles}
            value={tile}
            labels={page.tiles}
            label={page.tilesLabel}
            panelId="patch-panel"
            warning={conflicts.length > 0 ? "conflicts" : null}
            onChange={pick}
          />
          {mods.length > 0 && (
            <p className="patch-mods-line">
              <span>{page.modsLine(mods.length)}</span>
              <InfoTip text={`${p.modsNote}\n${modLines.join("\n")}`} />
              {lacking > 0 && <Chip tone="warning">{c.modsProblems(lacking)}</Chip>}
            </p>
          )}
          <PatchClashesLine patch={toWrite} />
        </div>
        <div className="patch-panel" id="patch-panel" role="tabpanel">
          {panel ?? <EmptyState>{page.emptyPanel}</EmptyState>}
        </div>
      </div>
    </div>
  );
}

/** Where this patch disagrees with others, with a way to keep one side. */
function Conflicts({
  book,
  patch,
  conflicts,
  spots,
  p,
  onChange,
  onGo,
}: {
  book: PatchBook;
  patch: BookPatch;
  conflicts: PatchConflict[];
  spots: Map<string, MapSpot>;
  p: PatchTexts;
  onChange: (book: PatchBook) => void;
  onGo: (target: Target, text: string) => void;
}) {
  /** The book with `loser` agreeing with `winner` at every place of a conflict. */
  const keep = (conflict: PatchConflict, winner: BookPatch) => {
    const loser = winner.id === conflict.first.id ? conflict.second : conflict.first;
    return withPatch(book, loser.id, (each) => {
      for (const place of conflict.places) {
        each.decisions[place.key] = winner.id === conflict.first.id ? place.first : place.second;
      }
      return each;
    });
  };
  return (
    <section className="patch-conflicts">
      <p className="patch-panel-tip">
        <InfoTip text={p.conflictNote} />
      </p>
      {conflicts.map((conflict) => {
        const other = conflict.first.id === patch.id ? conflict.second : conflict.first;
        return (
          <div className="patch-conflict" key={other.id}>
            <p>{p.conflict(conflict.first.name, conflict.second.name, conflict.places.length)}</p>
            <CappedList
              className="patch-conflict-places"
              items={conflict.places}
              size={8}
              render={(place) => {
                const spot = spots.get(place.key);
                const text = spot === undefined ? p.conflictPlaceGone : spot.objects;
                return (
                  <li key={place.key}>
                    {spot === undefined ? (
                      <span>{text}</span>
                    ) : (
                      <button
                        type="button"
                        className="link"
                        onClick={() => onGo({ kind: "spot", spot }, text)}
                      >
                        {text}
                      </button>
                    )}
                  </li>
                );
              }}
            />
            <span className="relief-object-buttons">
              {[conflict.first, conflict.second].map((winner) => {
                const loser = winner.id === conflict.first.id ? conflict.second : conflict.first;
                return isForeign(loser) ? null : (
                  <button
                    type="button"
                    className="small"
                    key={winner.id}
                    title={p.keepHint(loser.name)}
                    onClick={() => onChange(keep(conflict, winner))}
                  >
                    {p.keep(winner.name)}
                  </button>
                );
              })}
            </span>
            {(isForeign(conflict.first) || isForeign(conflict.second)) && (
              <p className="aside">
                {p.foreignConflict(
                  isForeign(conflict.first) ? conflict.first.name : conflict.second.name,
                )}
              </p>
            )}
          </div>
        );
      })}
    </section>
  );
}

/**
 * The paths a patch repairs by itself (ADR 0070): where it hides something
 * characters walk on, the paths there are repaired when the patch is
 * written, place by place, unless turned off for a place.
 */
function AutoRepairs({
  areas,
  decisions,
  editable,
  p,
  onTurn,
}: {
  report: RenderedReport;
  areas: RepairArea[];
  decisions: PatchChoices;
  editable: boolean;
  p: PatchTexts;
  onTurn: (key: string, off: boolean) => void;
}) {
  const off = areas.filter((area) => noRepairKey(area) in decisions).length;
  return (
    <section className="patch-group">
      <p className="patch-panel-tip">
        <InfoTip text={`${p.autoRepairNote}\n${p.autoRepairSummary(areas.length, off)}`} />
      </p>
      <CappedList
        className="patch-entries"
        items={areas}
        size={10}
        render={(area) => {
          const key = noRepairKey(area);
          const repaired = !(key in decisions);
          return (
            <li key={area.key} className={repaired ? "patch-entry" : "patch-entry unticked"}>
              <input
                type="checkbox"
                checked={repaired}
                disabled={!editable}
                aria-label={area.label}
                title={p.autoRepairTick}
                onChange={(event) => onTurn(key, !event.target.checked)}
              />
              <span className="patch-entry-text">{area.label}</span>
              <span className="patch-entry-where">{p.objectsHere(area.objects)}</span>
              <span />
            </li>
          );
        }}
      />
    </section>
  );
}
