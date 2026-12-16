import { TriangleAlert } from "lucide-react";
import { type ChangeEvent, useEffect, useMemo, useRef, useState } from "react";
import { ActionResult, type PatchAt, useAction, useSession } from "./Actions";
import { checkedDecisions, checkListOf } from "./game-check";
import { GameCheck } from "./game-check-list";
import type { BookPatch, PatchBook } from "./generated/patch-book";
import type { MapSpot, ObjectRef, RenderedReport } from "./generated/rendered-report";
import type { WrittenPatch } from "./generated/written-patch";
import { InfoTip } from "./info-tip";
import { MovesPanel } from "./move-controls";
import { PairReport } from "./PairReport";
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
import { usePatchCompactTexts } from "./patch-compact-texts";
import { entriesOf, modNamer, modsOf, type Target, type TouchedMod } from "./patch-entries";
import { EntryList } from "./patch-entry-list";
import { PatchHead } from "./patch-head";
import { writtenAgainst } from "./patch-housekeeping";
import { PatchNotices } from "./patch-notices";
import { WrittenNote } from "./patch-proofs";
import { type PatchTexts, patchTexts } from "./patch-texts";
import { rememberProofs } from "./path-repairs";
import { PathsPanel } from "./repair-paths";
import { Disclosure } from "./ui/disclosure";
import { Icon } from "./ui/icon";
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
  const [note, setNote] = useState<string | null>(null);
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
      setNote(p.loaded(manifest?.name || loaded.patch.name || file.name));
    } catch (error: unknown) {
      setNote(p.loadFailed(String(error)));
    }
  };

  return (
    <section className="patches">
      <div className="patches-columns">
        <aside className="patch-shelf" aria-label={p.shelf}>
          <h3>{p.shelf}</h3>
          <ul>
            {book.patches.map((patch) => (
              <ShelfRow
                key={patch.id}
                patch={patch}
                report={report}
                active={activePatch(book)?.id === patch.id}
                chosen={chosen?.id === patch.id}
                conflicts={
                  conflicts.filter(
                    (conflict) => conflict.first.id === patch.id || conflict.second.id === patch.id,
                  ).length
                }
                p={p}
                onChoose={() => setSelected(patch.id)}
              />
            ))}
          </ul>
          <div className="patch-shelf-buttons">
            <button type="button" title={p.newPatchHint} onClick={startPatch}>
              + {p.newPatch}
            </button>
            <button type="button" title={p.loadHint} onClick={() => loader.current?.click()}>
              {p.load}
            </button>
            <input
              ref={loader}
              type="file"
              accept=".zip,.7z,.rar"
              hidden
              onChange={(event) => void loadPatch(event)}
            />
          </div>
          {note !== null && (
            <p className="aside" role="status">
              {note}
            </p>
          )}
        </aside>
        <div className="patch-detail">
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
              <EmptyState>{p.emptyBook}</EmptyState>
            </>
          ) : (
            <PatchDetail
              key={chosen.id}
              report={report}
              book={book}
              patch={chosen}
              pairs={pairs}
              conflicts={conflicts.filter(
                (conflict) => conflict.first.id === chosen.id || conflict.second.id === chosen.id,
              )}
              entry={patchAt?.patch === chosen.id ? patchAt.entry : null}
              p={p}
              onChange={replace}
              onTake={replace}
              onRemoved={() => setSelected(null)}
              onDuplicated={setSelected}
            />
          )}
        </div>
      </div>
      <PairReport report={report} game={session.game} folded />
    </section>
  );
}

/** One patch on the shelf: its name, whose it is, where it stands. */
function ShelfRow({
  patch,
  report,
  active,
  chosen,
  conflicts,
  p,
  onChoose,
}: {
  patch: BookPatch;
  report: RenderedReport;
  active: boolean;
  chosen: boolean;
  conflicts: number;
  p: PatchTexts;
  onChoose: () => void;
}) {
  const state = patch.off === true ? "off-here" : stateOf(report, patch);
  const count = Object.keys(patch.decisions).length;
  return (
    <li>
      <button
        type="button"
        className={chosen ? "patch-shelf-row chosen" : "patch-shelf-row"}
        aria-current={chosen}
        onClick={onChoose}
      >
        <span className="patch-shelf-name">
          {patch.name}
          {active && (
            <span className="patch-chip active" title={p.activeHint}>
              {p.active}
            </span>
          )}
        </span>
        <span className="patch-shelf-line">
          {isForeign(patch) && patch.author ? `${p.by(patch.author)} · ` : ""}
          {p.decisions(count)} · <span className={`patch-state ${state}`}>{p.state[state]}</span>
          {conflicts > 0 && (
            <span className="patch-chip warn">
              {" "}
              <Icon of={TriangleAlert} /> {conflicts}
            </span>
          )}
        </span>
      </button>
    </li>
  );
}

interface PatchDetailProps {
  report: RenderedReport;
  book: PatchBook;
  patch: BookPatch;
  pairs: Pair[];
  conflicts: PatchConflict[];
  /** The entry to show and mark, when the user came back to it. */
  entry: string | null;
  p: PatchTexts;
  onChange: (book: PatchBook, undoText?: string) => void;
  onTake: (book: PatchBook) => void;
  onRemoved: () => void;
  onDuplicated: (id: string) => void;
}

/** One patch: what it does, where it stands, its mods, its disagreements and its decisions. */
function PatchDetail({
  report,
  book,
  patch,
  pairs,
  conflicts,
  entry,
  p,
  onChange,
  onTake,
  onRemoved,
  onDuplicated,
}: PatchDetailProps) {
  const session = useSession();
  const { api } = session;
  const action = useAction();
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
  // The decisions a visit in the game confirmed, with the day.
  const checked = useMemo(
    () => checkedDecisions(checkListOf(report, toWrite, ticked, modOf), patch),
    [report, toWrite, ticked, patch, modOf],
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
    void action.run({ type: "hide-objects", patch: toWrite });
  };
  const writeOnly = async () => {
    setWriteError(null);
    try {
      const made = await api.createPatch(toWrite);
      rememberProofs(made.pathProofs);
      setWritten(made);
      setOffered(true);
    } catch (error: unknown) {
      setWriteError(String(error));
    }
  };
  const others = book.patches.filter((other) => other.id !== patch.id && !isForeign(other));

  return (
    <article className="patch-card">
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
        {written !== null && <WrittenNote written={written} p={p} />}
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

      {mods.length > 0 && <ModList mods={mods} p={p} />}

      {conflicts.length > 0 && (
        <Conflicts
          book={book}
          patch={patch}
          conflicts={conflicts}
          spots={spots}
          p={p}
          onChange={change}
          onGo={(target, text) => goTo(target, here(null, text))}
        />
      )}

      <EntryList
        entries={entries}
        checked={checked}
        marked={entry}
        p={p}
        others={others}
        copyOnly={foreign}
        onTick={(keys, ticked) => change(withTicked(book, patch.id, keys, ticked))}
        onMove={(keys, to, copy) => change(withMoved(book, patch.id, to, keys, copy))}
        onGo={(target, item) => goTo(target, here(item.key, item.text))}
      />
      <AutoRepairs
        report={report}
        hidden={hidden}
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
      <MovesPanel inPatch={{ choices: ticked, note: p.inPatchNote }} />
      <PathsPanel inPatch={{ choices: ticked, note: p.inPatchNote }} />
      <GameCheck
        report={report}
        book={book}
        patch={patch}
        written={toWrite}
        ticked={ticked}
        offered={offered}
        editable={!foreign}
        onChange={change}
      />
    </article>
  );
}

/** The mods a patch is about, folded into a row of chips; those the game lacks or has switched off first. */
function ModList({ mods, p }: { mods: TouchedMod[]; p: PatchTexts }) {
  const c = usePatchCompactTexts();
  const [all, setAll] = useState(false);
  const shown = all ? mods : mods.slice(0, 16);
  const lacking = mods.filter((mod) => mod.state !== "loaded").length;
  return (
    <section className="patch-mods">
      <Disclosure
        title={
          <strong>
            {p.modsTitle} <InfoTip text={p.modsNote} />
          </strong>
        }
        aside={
          <>
            {mods.length}
            {lacking > 0 && <Chip tone="warning">{c.modsProblems(lacking)}</Chip>}
          </>
        }
      >
        <ul className="patch-mod-chips">
          {shown.map((mod) => (
            <li key={mod.mod}>
              <Chip
                tone={mod.state === "loaded" ? "neutral" : "warning"}
                title={
                  mod.state === "missing"
                    ? p.modMissing(mod.mod, mod.decisions)
                    : mod.state === "switched-off"
                      ? p.modOff(mod.mod, mod.decisions)
                      : p.modCount(mod.decisions)
                }
              >
                {mod.mod} · {mod.decisions}
              </Chip>
            </li>
          ))}
        </ul>
        {mods.length > shown.length && (
          <button type="button" className="small quiet" onClick={() => setAll(true)}>
            + {mods.length - shown.length}
          </button>
        )}
      </Disclosure>
    </section>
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
      <Disclosure
        title={
          <strong>
            {p.conflictsTitle} <InfoTip text={p.conflictNote} />
          </strong>
        }
        aside={<Chip tone="warning">{conflicts.length}</Chip>}
      >
        {conflicts.map((conflict) => {
          const other = conflict.first.id === patch.id ? conflict.second : conflict.first;
          return (
            <div className="patch-conflict" key={other.id}>
              <p>{p.conflict(conflict.first.name, conflict.second.name, conflict.places.length)}</p>
              <ul className="patch-conflict-places">
                {conflict.places.slice(0, 8).map((place) => {
                  const spot = spots.get(place.key);
                  const text = spot === undefined ? place.key : spot.objects;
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
                })}
              </ul>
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
      </Disclosure>
    </section>
  );
}

/**
 * The paths a patch repairs by itself (ADR 0070): where it hides something
 * characters walk on, the paths there are repaired when the patch is
 * written, place by place, unless turned off for a place.
 */
function AutoRepairs({
  report,
  hidden,
  decisions,
  editable,
  p,
  onTurn,
}: {
  report: RenderedReport;
  hidden: ObjectRef[];
  decisions: PatchChoices;
  editable: boolean;
  p: PatchTexts;
  onTurn: (key: string, off: boolean) => void;
}) {
  const areas = useMemo(() => repairAreasOf(report, hidden), [report, hidden]);
  if (areas.length === 0) {
    return null;
  }
  const off = areas.filter((area) => noRepairKey(area) in decisions).length;
  return (
    <section className="patch-group">
      <Disclosure
        title={
          <strong>
            {p.autoRepairTitle}{" "}
            <InfoTip text={`${p.autoRepairNote}\n${p.autoRepairSummary(areas.length, off)}`} />
          </strong>
        }
        aside={areas.length}
      >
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
      </Disclosure>
    </section>
  );
}
