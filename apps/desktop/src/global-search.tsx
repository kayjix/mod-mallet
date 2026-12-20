// Search everywhere (package 6): the field in the top bar and the palette it
// opens (Ctrl+K). One query looks through places, mods, the game's things,
// objects, files and findings; the result list is for the keyboard, and
// opening a result goes to the page and the spot that deals with it.

import { Search } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { type Session, useSession } from "./Actions";
import { actionTexts } from "./action-texts";
import type { Catalogue } from "./generated/catalogue";
import type { FileHit } from "./generated/file-hit";
import type { ObjectHit } from "./generated/object-hit";
import { globalSearchTexts } from "./global-search-texts";
import { isGameCode } from "./hammer-game-scores";
import { openHammerGame } from "./hammer-game-store";
import { hammerGameTexts } from "./hammer-game-texts";
import {
  catalogueEntries,
  duelPaths,
  fileEntries,
  indexOf,
  objectEntries,
  routeOfFinding,
  SEARCH_KINDS,
  type SearchEntry,
  search,
} from "./search-index";
import { Icon } from "./ui/icon";
import "./global-search.css";

/** Puts `text` on the clipboard; whether it got there. */
async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

/** Takes the window to where a result leads. */
export function openResult(session: Session, entry: SearchEntry): void {
  const target = entry.target;
  switch (target.type) {
    case "place":
      session.openPlace?.(target.place);
      break;
    case "mod":
      session.showDependency?.({ mod: target.mod });
      break;
    case "spot":
      session.decideSpot(target.spot);
      break;
    case "duel":
      session.openCompare(target.duel);
      break;
    case "object-at":
      session.openPlace?.(target.place);
      break;
    case "file":
      if (target.mod !== null) {
        session.showDependency?.({ mod: target.mod });
      }
      // A file of no mod is copied by the palette itself, which says whether it worked.
      break;
    case "asset":
      session.openAsset?.(target.id);
      break;
    case "finding": {
      const route = routeOfFinding(target.finding, {
        spots: session.spots,
        pathConflicts: session.report?.pathConflicts,
        pathStacks: session.report?.pathStacks,
        unlaidPaths: session.report?.unlaidPaths,
        duels: session.report?.duels ?? [],
      });
      if (route.type === "spot") {
        session.decideSpot(route.spot);
      } else if (route.type === "paths") {
        session.showPaths?.(route.at);
      } else if (route.type === "duel") {
        session.openCompare(route.duel);
      } else {
        session.openView?.(route.view);
      }
      break;
    }
  }
}

/** The event another part of the window sends to open the search palette. */
const OPEN_SEARCH = "mallet:open-search";

/** How many search buttons are drawn; the top bar draws one on every page. */
let searchesShown = 0;

/**
 * Opens the search palette of the top bar, as Ctrl+K does. Says whether
 * there was one to open (the first run draws no top bar).
 */
export function openGlobalSearch(): boolean {
  if (searchesShown === 0) {
    return false;
  }
  window.dispatchEvent(new Event(OPEN_SEARCH));
  return true;
}

/** The search field of the top bar: a button that opens the palette, also by Ctrl+K. */
export function GlobalSearch() {
  const { lang } = useSession();
  const w = globalSearchTexts[lang];
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setOpen((was) => !was);
      }
    };
    const onAsked = () => setOpen(true);
    searchesShown += 1;
    window.addEventListener("keydown", onKey);
    window.addEventListener(OPEN_SEARCH, onAsked);
    return () => {
      searchesShown -= 1;
      window.removeEventListener("keydown", onKey);
      window.removeEventListener(OPEN_SEARCH, onAsked);
    };
  }, []);
  return (
    <>
      <button
        type="button"
        className="global-search-button"
        aria-haspopup="dialog"
        aria-keyshortcuts="Control+K"
        onClick={() => setOpen(true)}
      >
        <Icon of={Search} size={14} />
        <span className="global-search-label">{w.button}</span>
        <kbd>{w.shortcut}</kbd>
      </button>
      {/* Over the whole window, not inside the top bar, which may hide its slot. */}
      {open && createPortal(<SearchPalette onClose={() => setOpen(false)} />, document.body)}
    </>
  );
}

/** The things of the catalogue, read once for the palette; `[]` until they are. */
function useThings(): { entries: SearchEntry[]; loading: boolean } {
  const { api, lang, scannedAt } = useSession();
  const [catalogue, setCatalogue] = useState<Catalogue | null | "loading">("loading");
  useEffect(() => {
    let live = true;
    void scannedAt;
    api.catalogue(lang).then(
      (found) => live && setCatalogue(found),
      () => live && setCatalogue(null),
    );
    return () => {
      live = false;
    };
  }, [api, lang, scannedAt]);
  return useMemo(
    () =>
      catalogue === "loading"
        ? { entries: [], loading: true }
        : { entries: catalogue === null ? [] : catalogueEntries(catalogue), loading: false },
    [catalogue],
  );
}

/** Every interior cell of the setup by editor ID, read once; `[]` until then or where it cannot be read. */
function useInteriorCells(): string[] {
  const { api, scannedAt } = useSession();
  const [cells, setCells] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    void scannedAt;
    api.interiorCells().then(
      (found) => live && setCells(found ?? []),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [api, scannedAt]);
  return cells;
}

/** Objects and files of the whole setup found for `query`, as entries, and whether they are still being looked for. */
function useSetupHits(query: string): { entries: SearchEntry[]; busy: boolean } {
  const { api, scannedAt, report, mods } = useSession();
  const trimmed = query.trim();
  const [found, setFound] = useState<{ query: string; objects: ObjectHit[]; files: FileHit[] }>();
  // Reads the plugins of the setup once, so that the first letters typed do not wait for it.
  useEffect(() => {
    void scannedAt;
    void api.searchObjects("  ").catch(() => null);
  }, [api, scannedAt]);
  useEffect(() => {
    void scannedAt;
    if (trimmed.length < 2) {
      return;
    }
    let live = true;
    const timer = window.setTimeout(() => {
      Promise.all([
        api.searchObjects(trimmed).catch(() => null),
        api.searchFiles(trimmed).catch(() => null),
      ]).then(([objects, files]) => {
        if (live) {
          setFound({ query: trimmed, objects: objects ?? [], files: files ?? [] });
        }
      });
    }, 200);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [api, trimmed, scannedAt]);
  const entries = useMemo(() => {
    if (found === undefined || found.query !== trimmed) {
      return [];
    }
    const names = new Map([...mods.values()].map((info) => [info.mod.id, info.mod.name]));
    return [
      ...objectEntries(found.objects),
      ...fileEntries(found.files, {
        paths: duelPaths(report?.duels ?? []),
        modName: (folder) => names.get(folder) ?? null,
      }),
    ];
  }, [found, trimmed, report, mods]);
  return { entries, busy: trimmed.length >= 2 && found?.query !== trimmed };
}

function SearchPalette({ onClose }: { onClose: () => void }) {
  const session = useSession();
  const { lang, report } = session;
  const w = globalSearchTexts[lang];
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  // The path of a file without a mod, copied; the palette stays open to say so.
  const [copied, setCopied] = useState<string | null>(null);
  const [copyFailed, setCopyFailed] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const listId = useId();
  const things = useThings();
  const interiorCells = useInteriorCells();
  const setup = useSetupHits(query);
  const base = useMemo(
    () =>
      report === null || report === undefined
        ? []
        : indexOf({
            map: report.map,
            mods: report.mods,
            duels: report.duels,
            findings: report.findings,
            pathConflicts: report.pathConflicts,
            pathStacks: report.pathStacks,
            unlaidPaths: report.unlaidPaths,
            interiorCells,
          }),
    [report, interiorCells],
  );
  // The code word offers one hidden result, which opens the mini-game.
  const secret = isGameCode(query);
  const found = useMemo(
    () => (secret ? [] : search([...base, ...things.entries, ...setup.entries], query)),
    [base, things.entries, setup.entries, query, secret],
  );
  useEffect(() => {
    input.current?.focus();
  }, []);
  // The list changes under the cursor: start again at its top.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new query starts at the top
  useEffect(() => {
    setActive(0);
    setCopied(null);
    setCopyFailed(false);
  }, [query]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the list is looked at again when its results change
  useEffect(() => {
    list.current
      ?.querySelector<HTMLElement>('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [active, found]);
  const open = (entry: SearchEntry | undefined) => {
    if (entry !== undefined) {
      if (entry.target.type === "file" && entry.target.mod === null) {
        const path = entry.target.path;
        setCopyFailed(false);
        setCopied(null);
        void copyText(path).then((ok) => {
          setCopied(ok ? path : null);
          setCopyFailed(!ok);
        });
        return;
      }
      onClose();
      openResult(session, entry);
    }
  };
  const onKey = (event: React.KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((at) => (found.length === 0 ? 0 : (at + 1) % found.length));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((at) => (found.length === 0 ? 0 : (at - 1 + found.length) % found.length));
    } else if (event.key === "Home" && found.length > 0 && query === "") {
      setActive(0);
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (secret) {
        onClose();
        openHammerGame();
        return;
      }
      open(found[active]);
    }
  };
  const trimmed = query.trim();
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the backdrop only closes; the field handles the keys
    <div className="search-backdrop" onMouseDown={onClose}>
      <div
        className="search-palette"
        role="dialog"
        aria-modal="true"
        aria-label={w.label}
        onMouseDown={(event) => event.stopPropagation()}
        onKeyDown={onKey}
      >
        <div className="search-field">
          <Icon of={Search} size={16} />
          <input
            ref={input}
            type="text"
            role="combobox"
            aria-expanded={found.length > 0 || secret}
            aria-controls={listId}
            aria-activedescendant={
              secret
                ? `${listId}-secret`
                : found[active] === undefined
                  ? undefined
                  : `${listId}-${active}`
            }
            aria-autocomplete="list"
            placeholder={w.placeholder}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <div className="search-results" id={listId} role="listbox" aria-label={w.label} ref={list}>
          {secret && (
            // biome-ignore lint/a11y/useKeyWithClickEvents: Enter in the field opens it
            <div
              id={`${listId}-secret`}
              role="option"
              tabIndex={-1}
              aria-selected={true}
              className="search-result"
              onClick={() => {
                onClose();
                openHammerGame();
              }}
            >
              <span className="search-title">{hammerGameTexts[lang].searchTitle}</span>
              <span className="search-detail">{hammerGameTexts[lang].searchDetail}</span>
            </div>
          )}
          {SEARCH_KINDS.map((kind) => {
            const rows = found
              .map((entry, at) => ({ entry, at }))
              .filter(({ entry }) => entry.kind === kind);
            if (rows.length === 0) {
              return null;
            }
            return (
              <div key={kind}>
                <p className="search-group" aria-hidden="true">
                  {w.kinds[kind]}
                </p>
                {rows.map(({ entry, at }) => (
                  // The field keeps the focus and moves through the options by the keys.
                  // biome-ignore lint/a11y/useKeyWithClickEvents: Enter in the field opens the active result
                  <div
                    key={entry.id}
                    id={`${listId}-${at}`}
                    role="option"
                    tabIndex={-1}
                    aria-selected={at === active}
                    className="search-result"
                    onMouseMove={() => setActive(at)}
                    onClick={() => open(entry)}
                  >
                    <span className="search-title">{entry.title}</span>
                    {entry.detail !== "" && <span className="search-detail">{entry.detail}</span>}
                  </div>
                ))}
              </div>
            );
          })}
        </div>
        <p className="search-foot aside">
          {copyFailed
            ? actionTexts[lang].copyFailed
            : copied !== null
              ? w.copied(copied)
              : trimmed.length < 2
                ? w.hint
                : secret
                  ? w.keys
                  : things.loading
                    ? w.thingsLoading
                    : setup.busy
                      ? w.setupLoading
                      : found.length === 0
                        ? w.none(trimmed)
                        : w.keys}
        </p>
      </div>
    </div>
  );
}
