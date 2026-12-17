// Everything the patch page has to say about itself, in one slim group
// (ADR 0121, package 7.9): the setup changed since the patch was written,
// plugins that load after it, objects the installed version lacks, Base
// Object Swapper missing, decisions that wait, patches in the game that Mod
// Mallet does not list, old mods. "3 notices", opened by a click, each with
// its button on its own line.

import type { ReactNode } from "react";
import { ActionResult, useAction, useSession } from "./Actions";
import type { BookPatch, PatchBook } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { choicesOf, matchKey, openSpots, type Pair, spotsByKey } from "./patch";
import { installedName, withLoaded } from "./patch-book";
import { careOf } from "./patch-care";
import { usePatchCareTexts } from "./patch-care-texts";
import { usePatchPageTexts } from "./patch-page-texts";
import type { PatchTexts } from "./patch-texts";
import { NOTHING_WAITS } from "./switched-off";
import { switchedOffTexts } from "./switched-off-texts";
import { Notice, NoticeGroup, type Tone } from "./ui/kit";

/** Base Object Swapper's page, for when it is missing. */
const SWAPPER_PAGE = "https://www.nexusmods.com/skyrimspecialedition/mods/60805";

/** The old mods of moves and paths, written before patches were mods of their own. */
const OLD_MODS = ["Mod Mallet - Moves", "Mod Mallet - Paths"];

/** One notice of the group. */
export interface NoticeItem {
  key: string;
  tone: Tone;
  body: ReactNode;
  /** What lies behind the sentence: names and numbers, opened on demand. */
  details?: string;
  action?: ReactNode;
}

/** Whether a group of these starts open: where one is a warning, nothing to be careful about hides. */
export function startsOpen(items: readonly Pick<NoticeItem, "tone">[]): boolean {
  return items.some((item) => item.tone === "warning" || item.tone === "danger");
}

/**
 * The notices of the page: those about the whole setup, and those about
 * `patch` where there is one. `busy` keeps the buttons that write the patch
 * from being pressed while it cannot be, `missing` is how many decided
 * objects the installed version lacks.
 */
export function PatchNotices({
  report,
  book,
  patch,
  pairs,
  p,
  busy,
  missing,
  onWriteAgain,
  onTake,
}: {
  report: RenderedReport;
  book: PatchBook;
  patch: BookPatch | undefined;
  pairs: Pair[];
  p: PatchTexts;
  busy: boolean;
  missing: number;
  onWriteAgain: () => void;
  onTake: (book: PatchBook) => void;
}) {
  const session = useSession();
  const action = useAction();
  const c = usePatchCareTexts();
  const page = usePatchPageTexts();
  const paused = session.waiting ?? NOTHING_WAITS;
  const off = switchedOffTexts[session.lang];
  const items: NoticeItem[] = [];

  if (patch !== undefined) {
    const care = careOf(report, patch, c);
    if (missing > 0 && patch.off !== true) {
      items.push({ key: "differs", tone: "warning", body: <p>{p.differs(missing)}</p> });
    }
    if (care.stale !== null) {
      items.push({
        key: "stale",
        tone: "warning",
        body: <p>{care.stale}</p>,
        details: care.staleDetails ?? undefined,
        action: (
          <button type="button" title={c.writeAgainHint} disabled={busy} onClick={onWriteAgain}>
            {c.writeAgain}
          </button>
        ),
      });
    }
    const { last } = care;
    if (last !== null) {
      items.push({
        key: "last",
        tone: "warning",
        body: <p>{care.notLast}</p>,
        details: care.notLastDetails ?? undefined,
        action: (
          <button
            type="button"
            title={c.loadLastHint}
            disabled={busy || action.busy}
            onClick={() => void action.run(last)}
          >
            {c.loadLast}
          </button>
        ),
      });
    }
  }
  if (!report.objectSwapper) {
    items.push({
      key: "swapper",
      tone: "warning",
      body: (
        <p>
          {page.swapperShort} <InfoTip text={p.needsSwapper} />
        </p>
      ),
      action: (
        <button type="button" onClick={() => session.api.openPage(SWAPPER_PAGE)}>
          {session.t.openPage}
        </button>
      ),
    });
  }
  if (paused.decisions > 0 || paused.installed > 0 || paused.stillLoaded.length > 0) {
    items.push({
      key: "paused",
      tone: "neutral",
      body: (
        <p>
          {page.pausedShort}{" "}
          <InfoTip
            text={[
              ...(paused.decisions > 0
                ? [off.waiting(paused.decisions, paused.mods), off.waitingNote]
                : []),
              ...(paused.installed > 0
                ? [off.installed(paused.installed, paused.installedPlugins), off.installedNote]
                : []),
              ...(paused.stillLoaded.length > 0 ? [off.stillLoaded(paused.stillLoaded)] : []),
            ].join("\n")}
          />
        </p>
      ),
    });
  }
  const open = openSpots(pairs, session.patchChoices);
  const firstOpen = open.keys[0] === undefined ? undefined : spotsByKey(report).get(open.keys[0]);
  if (firstOpen !== undefined) {
    items.push({
      key: "open",
      tone: "info",
      body: <p>{p.open(open.keys.length, open.pairs)}</p>,
      action: (
        <button type="button" className="small" onClick={() => session.decideSpot(firstOpen)}>
          {p.toCollisions}
        </button>
      ),
    });
  }
  const known = new Set(book.patches.map((each) => installedName(report, each).toLowerCase()));
  for (const installed of (report.installedPatch?.patches ?? []).filter(
    (each) => !known.has(each.patch.name.toLowerCase()),
  )) {
    const objects = installed.patch.parts.flatMap((part) => part.objects);
    items.push({
      key: `unknown:${installed.patch.name}`,
      tone: "info",
      body: (
        <p>
          {page.unknownShort}{" "}
          <InfoTip text={p.unknownInstalled(installed.patch.name, objects.length)} />
        </p>
      ),
      action: (
        <button
          type="button"
          className="small"
          onClick={() =>
            onTake(
              withLoaded(book, {
                archive: installed.provider?.name ?? installed.patch.name,
                name: installed.patch.name,
                author: installed.patch.author ?? null,
                version: installed.patch.version ?? null,
                decisions: choicesOf(pairs, new Set(objects.map(matchKey)), objects),
              }).book,
            )
          }
        >
          {p.takeInstalled}
        </button>
      ),
    });
  }
  for (const info of report.mods.filter(
    (each) =>
      each.enabled &&
      OLD_MODS.some(
        (name) =>
          each.mod.name.toLowerCase().replace(/\.zip$/, "") === name.toLowerCase() ||
          each.mod.id.toLowerCase().replace(/\.zip$/, "") === name.toLowerCase(),
      ),
  )) {
    items.push({
      key: `old:${info.mod.id}`,
      tone: "warning",
      body: (
        <p>
          {page.oldModShort} <InfoTip text={p.oldMod(info.mod.name)} />
        </p>
      ),
      action: (
        <button
          type="button"
          className="small"
          disabled={action.busy}
          onClick={() => action.run({ type: "disable-mod", mod: info.mod })}
        >
          {p.switchOldOff}
        </button>
      ),
    });
  }

  return (
    <div className="patch-notices">
      <NoticeGroup count={items.length} startOpen={startsOpen(items)}>
        {items.map((item) => (
          <Notice key={item.key} tone={item.tone} row details={item.details} actions={item.action}>
            {item.body}
          </Notice>
        ))}
      </NoticeGroup>
      <ActionResult state={action} />
    </div>
  );
}
