import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { actionTexts } from "./action-texts";
// The window's styles, in the order they cascade (ADR 0077); pages add their own.
import "./ui/tokens.css";
import "./ui/base.css";
import "./shell.css";
import "./ui/kit.css";
import "./task-list.css";
import "./duels.css";
import "./stage.css";
import "./compare.css";
import "./places.css";
import "./map.css";
import "./patch-page.css";
import "./tools.css";
import "./games.css";
import "./settings.css";
import "./collisions.css";
import "./journey.css";
import "./review.css";
import { type PatchAt, type RunControl, type Session, SessionContext } from "./Actions";
import { AllGames } from "./AllGames";
import { AchievementsHost } from "./achievements-host";
import type { Api, NamedPlaces } from "./api";
import { countFindings, duelsOnTasks, modsByName } from "./arrange";
import { CatalogueView } from "./Catalogue";
import { Collisions } from "./Collisions";
import { CompareView } from "./Compare";
import {
  choicesAtStart,
  chooseDuel,
  type HiddenWithNotes,
  snapshotOf,
  withHiddenWith,
  withLegacyDuels,
  worldOf,
} from "./decisions";
import type { DependencyTarget } from "./dependencies";
import { lastHealthOf, sameHealth } from "./game-health";
import { GameLacks } from "./game-lacks";
import { useGames } from "./games";
import type { LastHealth } from "./generated/game-choice";
import type { PatchBook } from "./generated/patch-book";
import type { RenderedLink } from "./generated/rendered-link";
import type { RenderedPlaces } from "./generated/rendered-places";
import type { MapSpot, RenderedReport } from "./generated/rendered-report";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import { healthOf } from "./health";
import { type Lang, rememberLang, type Texts, texts } from "./i18n";
import { journeyTexts } from "./journey-texts";
import { pageKeyOf } from "./key-bindings";
import { currentBindings } from "./key-settings";
import { LoadingMallet, LoadingScreen } from "./LoadingMallet";
import { MapView } from "./MapView";
import { ModsView } from "./ModsView";
import { keepMeasured, seedMeasured } from "./measured-kept";
import { noteArea } from "./model-uses";
import { proposeInBackground } from "./navmesh-automation";
import { Overview } from "./Overview";
import { reportFile } from "./PairReport";
import { PatchView } from "./PatchView";
import { PathsView } from "./PathsView";
import { PlaceFile } from "./PlaceFile";
import { Places } from "./Places";
import { type PatchChoices, withoutDecidedPins } from "./patch";
import { bookFromChoices, countedChoices, withChange } from "./patch-book";
import { checkPathsInBackground, rememberProofs } from "./path-repairs";
import { PinnedPage } from "./pinned-list";
import { pinTexts } from "./pins";
import type { PlaceRef } from "./place-file";
import { PreferencesHost } from "./preferences-ui";
import { Review } from "./Review";
import { runPanel } from "./run-panel";
import { SettingsView } from "./Settings";
import { scanStepLine, useScanProgress } from "./scan-progress";
import {
  findingChanges,
  initialRecheck,
  type RecheckMode,
  rememberRecheck,
  setChangePending,
  setFreshFindings,
  stepFor,
  type WatchStep,
} from "./setup-watch";
import { updatedNote, updateLine } from "./setup-watch-texts";
import { GameCard, ScanBox, Sidebar } from "./sidebar";
import { withWaiting } from "./switched-off";
import { ToolboxView } from "./Toolbox";
import { measuredPlaces } from "./take-suggestions-run";
import { TopBar } from "./topbar";
import { NotDrawnHere, UnrealPaks } from "./Unreal";
import { EmptyState, Notice } from "./ui/kit";
import type { ViewName } from "./views";

interface AppProps {
  api: Api;
  startLang: Lang;
}

/** How many places the history keeps to go back to. */
const HISTORY_LENGTH = 100;

/** Where the window is: a page, and what it opened at (ADR 0070). */
interface Place {
  view: ViewName;
  /** The spot the map shows. */
  focus?: MapSpot | null;
  /** The spot the collisions' worklist opens. */
  workSpot?: MapSpot | null;
  /** The passage the collisions open, by its key, with `workSpot` one of its spots. */
  workPassage?: string | null;
  /** The duel the assets page opens. */
  compareAt?: string | null;
  /** The pair of mods the collisions open. */
  pairAt?: [string, string] | null;
  /** The mod the map is filtered to. */
  mapMod?: string | null;
  /** Where the Mods page opens. */
  modsAt?: DependencyTarget | null;
  /** Whether the collisions open with only the pinned spots. */
  pinnedAsked?: boolean;
  /** The patch, and the entry of it, the patch page opens at. */
  patchAt?: PatchAt | null;
  /** The mesh or finding the page of paths opens at (ADR 0093). */
  pathsAt?: string | null;
  /** The place the place file opens at (package 6). */
  placeAt?: PlaceRef | null;
  /** The thing of the catalogue the catalogue opens at. */
  assetAt?: string | null;
  /** The entry of a patch this place was opened from, for the way back. */
  from?: PatchAt | null;
}

/** What failed, for the note at the top of the page: the scan, or something besides it. */
type Failed = "scan" | "load" | "confirm" | "save" | "aside";

/** The words that say what could not be done. */
function failureTitle(t: Texts, what: Failed): string {
  switch (what) {
    case "scan":
      return t.scanFailed;
    case "load":
      return t.failedLoad;
    case "confirm":
      return t.failedConfirm;
    case "save":
      return t.failedSave;
    case "aside":
      return t.failedAside;
  }
}

/** How often the window looks whether the setup changed, in milliseconds. */
const WATCH_EVERY = 5000;

/** How long what a re-check changed is marked, in milliseconds. */
const MARK_FOR = 8000;

/** How often the toolbox is looked at again, in milliseconds. */
const TOOLBOX_EVERY = 15000;

/** How long the patch's choices rest before they are saved, in milliseconds. */
const SAVE_CHOICES_AFTER = 400;

/** How long the score has to rest before it is kept for the page of all games, in milliseconds. */
const KEEP_HEALTH_AFTER = 1500;

export default function App({ api, startLang }: AppProps) {
  const [lang, setLang] = useState<Lang>(startLang);
  const [places, setPlaces] = useState<RenderedPlaces | null>(null);
  const [report, setReport] = useState<RenderedReport | null>(null);
  // What became of pins when their spots were decided, shown a moment.
  const [pinNote, setPinNote] = useState<number | null>(null);
  const pinNoteTimer = useRef<number | undefined>(undefined);
  const [link, setLink] = useState<RenderedLink | null>(null);
  const [ignored, setIgnoredList] = useState<Set<string>>(new Set());
  const [scanning, setScanning] = useState(false);
  const scanProgress = useScanProgress(api, scanning);
  const [changed, setChanged] = useState(false);
  const [failure, setFailureOf] = useState<{ what: Failed; error: string } | null>(null);
  const setFailure = useCallback(
    (what: Failed) => (error: unknown) => setFailureOf({ what, error: String(error) }),
    [],
  );
  const refuseWith = useCallback((reason: string) => setFailure("save")(reason), [setFailure]);
  const [toolbox, setToolbox] = useState<RenderedToolbox | null>(null);
  const [recheckMode, setRecheckMode] = useState<RecheckMode>(initialRecheck);
  // A part of the report is being read again, not the whole setup (ADR 0120).
  const [updating, setUpdating] = useState(false);
  // What the last re-check changed, for a few seconds.
  const [updated, setUpdated] = useState<{ added: number; gone: number } | null>(null);
  const games = useGames(api);
  // What the decisions depend on besides the book: the spots, passages and
  // switched-off mods of the report, and the findings set aside.
  const worldNow = useMemo(() => worldOf(report, ignored), [report, ignored]);
  const world = useRef(worldNow);
  world.current = worldNow;
  // The user's patches are kept in the settings (ADR 0070). Where none are
  // kept yet, the first is made once from the choices kept before there
  // were several patches, over what the patch in the game hides; later
  // scans keep what the user chose since.
  const [book, setBookNow] = useState<PatchBook | null>(null);
  const bookRef = useRef(book);
  bookRef.current = book;
  // What the settings keep: undefined until read, null if nothing.
  const [storedBook, setStoredBook] = useState<PatchBook | null | undefined>(undefined);
  const [storedChoices, setStoredChoices] = useState<PatchChoices | null | undefined>(undefined);
  // A failed read leaves them unread: a book made from nothing would
  // overwrite the stored one when it is saved.
  const readStored = useCallback(() => {
    api.patchBook().then(setStoredBook).catch(setFailure("load"));
    api.patchChoices().then(setStoredChoices).catch(setFailure("load"));
  }, [api, setFailure]);
  useEffect(() => readStored(), [readStored]);
  // A choice made while the book is not there is refused in words, and the read tried again.
  const refuseUnread = useCallback(() => {
    setFailure("save")(actionTexts[lang].bookUnread);
    if (storedBook === undefined || storedChoices === undefined) {
      readStored();
    }
  }, [lang, setFailure, storedBook, storedChoices, readStored]);
  // Saving waits until the patches rest a moment, and saves go out one
  // after the other, so that the last change is the one kept.
  const saveTimer = useRef<number | undefined>(undefined);
  const unsaved = useRef<PatchBook | null>(null);
  const saving = useRef<Promise<void>>(Promise.resolve());
  const saveBook = useCallback(() => {
    window.clearTimeout(saveTimer.current);
    const next = unsaved.current;
    if (next === null) {
      return;
    }
    unsaved.current = null;
    saving.current = saving.current.then(() => api.setPatchBook(next)).catch(setFailure("save"));
  }, [api, setFailure]);
  const setBook = useCallback(
    (next: PatchBook) => {
      bookRef.current = next;
      setBookNow(next);
      unsaved.current = next;
      window.clearTimeout(saveTimer.current);
      saveTimer.current = window.setTimeout(saveBook, SAVE_CHOICES_AFTER);
    },
    [saveBook],
  );
  // Changes the latest state of the book, also within one handler that has
  // changed it before (a pair rule kept with the choices it answers).
  const changeBook = useCallback(
    (change: (now: PatchBook) => PatchBook) => {
      const now = bookRef.current;
      if (now === null) {
        refuseUnread();
        return;
      }
      setBook(change(now));
    },
    [setBook, refuseUnread],
  );
  const setPatchChoices = useCallback(
    (wanted: PatchChoices, notes?: HiddenWithNotes) => {
      const now = bookRef.current;
      if (now === null) {
        refuseUnread();
        return;
      }
      // A pin marks a spot to solve later; once the spot is decided, the
      // pin has done its work and goes, with a short note (ADR 0050).
      const { choices: next, cleared } = withoutDecidedPins(wanted, world.current.spots);
      if (cleared > 0) {
        setPinNote(cleared);
        window.clearTimeout(pinNoteTimer.current);
        pinNoteTimer.current = window.setTimeout(() => setPinNote(null), 6000);
      }
      const before = countedChoices(now);
      setBook(withHiddenWith(withChange(now, before, next), before, next, notes));
    },
    [setBook, refuseUnread],
  );
  // What every page reads (ADR 0081): one snapshot of the decisions of the
  // patches that count, made once per change of the book or the report.
  // Decisions about mods that are switched off wait (ADR 0061): the pages
  // see the others, and what they change is kept together with them.
  const snapshot = useMemo(() => snapshotOf(book, worldNow), [book, worldNow]);
  const split = useMemo(
    () => ({ active: snapshot.decisions.choices, waiting: snapshot.waiting }),
    [snapshot],
  );
  const waitingRef = useRef(split.waiting);
  waitingRef.current = split.waiting;
  const setActiveChoices = useCallback(
    (wanted: PatchChoices, notes?: HiddenWithNotes) =>
      setPatchChoices(withWaiting(wanted, waitingRef.current), notes),
    [setPatchChoices],
  );
  // A change made just before the window closes is still kept.
  useEffect(() => {
    window.addEventListener("pagehide", saveBook);
    return () => window.removeEventListener("pagehide", saveBook);
  }, [saveBook]);
  // The file choices of duels are decisions of the patches like any other
  // (ADR 0081): every page reads them from the snapshot.
  const decisions = snapshot.decisions.duels;
  // Picks kept outside the patches before go into the first patch, once,
  // and leave the old place, so that they do not come back from there.
  const [legacyDuels, setLegacyDuels] = useState<Record<string, number> | null>(null);
  useEffect(() => {
    api.decisions().then(setLegacyDuels).catch(setFailure("load"));
  }, [api, setFailure]);
  useEffect(() => {
    if (book === null || legacyDuels === null || Object.keys(legacyDuels).length === 0) {
      return;
    }
    setBook(withLegacyDuels(book, legacyDuels));
    const ids = Object.keys(legacyDuels);
    setLegacyDuels({});
    void ids
      .reduce<Promise<unknown>>(
        (before, id) => before.then(() => api.setDecision(id, null)),
        Promise.resolve(),
      )
      .catch(setFailure("save"));
  }, [api, book, legacyDuels, setBook, setFailure]);
  // A file choice of a duel goes into the patch being edited (ADR 0070).
  const decide = useCallback(
    (id: string, side: number | null) => {
      const now = bookRef.current;
      if (now === null) {
        refuseUnread();
        return;
      }
      const before = countedChoices(now);
      setBook(withChange(now, before, chooseDuel(before, id, side)));
    },
    [setBook, refuseUnread],
  );
  const [ranking, setRankingList] = useState<string[]>([]);
  useEffect(() => {
    api.ranking().then(setRankingList).catch(setFailure("load"));
  }, [api, setFailure]);
  const setRanking = useCallback(
    (next: string[]) => {
      setRankingList(next);
      api.setRanking(next).then(setRankingList).catch(setFailure("save"));
    },
    [api, setFailure],
  );
  // Where the window is, and where it was, for going back (ADR 0070).
  const [history, setHistory] = useState<{ places: Place[]; at: number }>({
    places: [{ view: "overview" }],
    at: 0,
  });
  const place: Place = history.places[history.at] ?? { view: "overview" };
  const view = place.view;
  const focus = place.focus ?? null;
  const workSpot = place.workSpot ?? null;
  const workPassage = place.workPassage ?? null;
  const compareAt = place.compareAt ?? null;
  const pathsAt = place.pathsAt ?? null;
  const pairAt = place.pairAt ?? null;
  const mapMod = place.mapMod ?? null;
  const modsAt = place.modsAt ?? null;
  const pinnedAsked = place.pinnedAsked === true;
  const patchAt = place.patchAt ?? null;
  const placeAt = place.placeAt ?? null;
  const assetAt = place.assetAt ?? null;
  useEffect(() => {
    if (book !== null || storedBook === undefined) {
      return;
    }
    if (storedBook !== null) {
      setBookNow(storedBook);
      return;
    }
    if (storedChoices === undefined || report === null) {
      return;
    }
    // What the installed patch hides counts as decided; what the user chose
    // since, and kept, wins over it.
    setBook(bookFromChoices(choicesAtStart(report, ignored, storedChoices ?? null)));
  }, [book, storedBook, storedChoices, report, ignored, setBook]);
  const t = texts[lang];
  const j = journeyTexts[lang];

  const refreshToolbox = useCallback(() => {
    api
      .toolbox(lang)
      .then(setToolbox)
      .catch(() => {});
  }, [api, lang]);

  // The toolbox changes outside Mod Mallet: Vortex is started or closed,
  // a library is installed. It is looked at again now and then.
  useEffect(() => {
    refreshToolbox();
    const timer = setInterval(() => {
      if (!document.hidden) {
        refreshToolbox();
      }
    }, TOOLBOX_EVERY);
    return () => clearInterval(timer);
  }, [refreshToolbox]);

  const changeRecheck = (next: RecheckMode) => {
    setRecheckMode(next);
    rememberRecheck(next);
    if (next !== "ask") {
      setChangePending(false);
    }
  };

  useEffect(() => {
    document.documentElement.lang = lang;
    rememberLang(lang);
  }, [lang]);

  // When the app opens, and again in the new language whenever the language
  // changes: the places, the last scan and the state of the link.
  useEffect(() => {
    let outdated = false;
    const unlessOutdated =
      <T,>(apply: (value: T) => void) =>
      (value: T) => {
        if (!outdated) {
          apply(value);
        }
      };
    const failed = unlessOutdated(setFailure("load"));

    api.places(lang).then(unlessOutdated(setPlaces)).catch(failed);
    api
      .lastReport(lang)
      .then(async (last) => {
        if (last !== null) {
          await seedMeasured(api, last);
        }
        return last;
      })
      .then(unlessOutdated((last) => last !== null && setReport(last)))
      .catch(failed);
    api
      .managerLink(lang)
      .then(unlessOutdated(setLink))
      .catch(() => {});
    api
      .ignored()
      .then(unlessOutdated((ids: string[]) => setIgnoredList(new Set(ids))))
      .catch(setFailure("load"));
    return () => {
      outdated = true;
    };
  }, [api, lang, setFailure]);

  const refreshLink = useCallback(() => {
    api
      .managerLink(lang)
      .then(setLink)
      .catch(() => {});
  }, [api, lang]);

  const scanningNow = useRef(false);
  // Whether an automatic run is going: the watcher keeps out of its way.
  const runActive = useRef(false);
  // The findings of the report on show, to tell what a re-check changed.
  const shownIds = useRef<string[]>([]);
  const markTimer = useRef<number | undefined>(undefined);
  const shown = useRef<RenderedReport | null>(null);
  useEffect(() => {
    shown.current = report;
    shownIds.current = report?.findings.map((rendered) => rendered.finding.id) ?? [];
  }, [report]);
  // What was measured of the places outlives a restart for as long as the
  // setup looks the same.
  useEffect(() => keepMeasured(api), [api]);

  // Reads the setup again, all of it or the parts a change touches (ADR
  // 0120). The report on show stays until the new one is there.
  const check = useCallback(
    async (step: WatchStep & { kind: "scan" | "recheck" }) => {
      if (scanningNow.current) {
        return;
      }
      scanningNow.current = true;
      setScanning(true);
      setUpdating(step.kind === "recheck");
      setFailureOf(null);
      try {
        let next: RenderedReport;
        // Whether only parts were read again: after a failed re-check the whole setup is.
        let partial = step.kind === "recheck";
        if (step.kind === "recheck") {
          try {
            next = await api.recheck(step.parts, lang);
          } catch {
            partial = false;
            // Nothing to build on in this run, or something could not be
            // read: the whole setup it is.
            setUpdating(false);
            next = await api.scan(lang);
          }
        } else {
          next = await api.scan(lang);
        }
        const ids = next.findings.map((rendered) => rendered.finding.id);
        if (partial && shown.current !== null) {
          // What it read again does not change what was measured of the places.
          measuredPlaces.carry(shown.current, next);
        } else {
          await seedMeasured(api, next);
        }
        if (partial) {
          const changes = findingChanges(shownIds.current, ids);
          setFreshFindings(changes.added);
          setUpdated({ added: changes.added.size, gone: changes.gone.size });
          window.clearTimeout(markTimer.current);
          markTimer.current = window.setTimeout(() => {
            setFreshFindings(new Set());
            setUpdated(null);
          }, MARK_FOR);
        } else {
          setFreshFindings(new Set());
          setUpdated(null);
        }
        setReport(next);
        // The setup as it was when the check began is what this report is
        // from: what changed while it ran is noticed afterwards. After a
        // failed check the watcher keeps what it had.
        await api.watchRebase().catch(() => {});
      } catch (error: unknown) {
        setFailure("scan")(error);
      } finally {
        scanningNow.current = false;
        setScanning(false);
        setUpdating(false);
        setChanged(false);
        setChangePending(false);
        refreshLink();
      }
    },
    [api, lang, refreshLink, setFailure],
  );
  const scan = useCallback(() => check({ kind: "scan" }), [check]);
  /** What an automatic run does after the mod manager acted: the engine's own plan for what changed. */
  const checkChanged = useCallback(async (): Promise<"checked" | "settling" | "idle"> => {
    const poll = await api.watchPoll().catch(() => null);
    if (poll === null || poll.type === "idle") {
      return "idle";
    }
    if (poll.type === "settling") {
      return "settling";
    }
    const step = stepFor(poll, "auto");
    if (step.kind === "scan" || step.kind === "recheck") {
      setChanged(step.kind === "scan");
      await check(step);
      return "checked";
    }
    return "idle";
  }, [api, check]);

  // When the setup changed and has settled, for example because Vortex
  // deployed, the engine says how much of it to read again; in "automatic"
  // that is done at once, as a scan only reads and it is what the person
  // would do next anyway. With "ask" Mal says so; with "off" nothing happens.
  const confirmed = places?.confirmed === true;
  const watching = confirmed && recheckMode !== "off";
  useEffect(() => {
    if (!watching) {
      return;
    }
    const timer = setInterval(async () => {
      // An automatic run decides itself when to look (`run.checkChanged`).
      if (scanningNow.current || document.hidden || runActive.current) {
        return;
      }
      const poll = await api.watchPoll().catch(() => null);
      if (poll === null) {
        return;
      }
      const step = stepFor(poll, recheckMode);
      if (step.kind === "nudge") {
        setChangePending(true);
      } else if (step.kind === "scan" || step.kind === "recheck") {
        setChanged(step.kind === "scan");
        await check(step);
      }
    }, WATCH_EVERY);
    return () => clearInterval(timer);
  }, [api, watching, recheckMode, check]);

  // A setup changed while the app was closed: the report it opens with is
  // from before. Looked at once, when the last report has come.
  const checkedAtStart = useRef(false);
  useEffect(() => {
    if (checkedAtStart.current || !watching || report === null) {
      return;
    }
    checkedAtStart.current = true;
    api
      .setupChangedSince(report.scannedAt)
      .then(async (changedSince) => {
        if (!changedSince) {
          return;
        }
        if (recheckMode === "auto") {
          setChanged(true);
          await scan();
        } else {
          setChangePending(true);
        }
      })
      .catch(setFailure("load"));
  }, [api, watching, recheckMode, report, scan, setFailure]);

  const confirmPlaces = async (named: NamedPlaces, manager: string | null) => {
    try {
      setPlaces(await api.confirmPlaces(named, manager, lang));
      go("overview");
      await scan();
    } catch (error: unknown) {
      setFailure("confirm")(error);
    }
  };

  const setIgnored = useCallback(
    (id: string, aside: boolean) => {
      api
        .setIgnored(id, aside)
        .then((ids) => setIgnoredList(new Set(ids)))
        .catch(setFailure("aside"));
    },
    [api, setFailure],
  );

  // Going somewhere: a page and what it opens at, kept in the history so
  // that the user can go back the whole way (ADR 0070). Whatever another
  // page asked the page before to open with is forgotten.
  const navigate = useCallback((next: Place) => {
    setHistory(({ places: list, at }) => {
      const kept = list.slice(Math.max(0, at + 1 - HISTORY_LENGTH), at + 1);
      return { places: [...kept, next], at: kept.length };
    });
  }, []);
  const go = useCallback((next: ViewName) => navigate({ view: next }), [navigate]);
  // The sign of a run in the background opens the run where it is shown.
  const openRun = useCallback(() => {
    if (runPanel.get().tile === null) {
      go("review");
    } else {
      go("overview");
      runPanel.dispatch({ type: "open" });
    }
  }, [go]);
  const goBack = useCallback(
    () => setHistory(({ places: list, at }) => ({ places: list, at: Math.max(0, at - 1) })),
    [],
  );
  const goForward = useCallback(
    () =>
      setHistory(({ places: list, at }) => ({
        places: list,
        at: Math.min(list.length - 1, at + 1),
      })),
    [],
  );
  // The mouse's back and forward buttons and Alt+← / Alt+→ (or the keys
  // set in the settings) go back and forward, as in a browser.
  useEffect(() => {
    const onMouse = (event: MouseEvent) => {
      if (event.button === 3 || event.button === 4) {
        event.preventDefault();
        if (event.button === 3) {
          goBack();
        } else {
          goForward();
        }
      }
    };
    // As bound in the settings, and never while a move mode is open,
    // whose Alt+arrows make small steps (ADR 0104).
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (event.defaultPrevented || target?.closest("input, select, textarea") != null) {
        return;
      }
      const action = pageKeyOf(currentBindings(), event, "window");
      if (action === "window.back") {
        event.preventDefault();
        goBack();
      } else if (action === "window.forward") {
        event.preventDefault();
        goForward();
      }
    };
    window.addEventListener("mouseup", onMouse);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mouseup", onMouse);
      window.removeEventListener("keydown", onKey);
    };
  }, [goBack, goForward]);

  const showPinned = useCallback(
    () => navigate({ view: "collisions", pinnedAsked: true }),
    [navigate],
  );

  const showPatch = useCallback(() => go("patch"), [go]);
  const openPatch = useCallback(
    (at: PatchAt) => navigate({ view: "patch", patchAt: at }),
    [navigate],
  );

  const openCompare = useCallback(
    (duel: string | null, from?: PatchAt) =>
      navigate({ view: "assets", compareAt: duel, from: from ?? null }),
    [navigate],
  );

  const showPaths = useCallback(
    (at: string | null, from?: PatchAt) =>
      navigate({ view: "paths", pathsAt: at, from: from ?? null }),
    [navigate],
  );

  const showOnMap = useCallback(
    (spot: MapSpot, from?: PatchAt) => navigate({ view: "map", focus: spot, from: from ?? null }),
    [navigate],
  );

  const showToolbox = useCallback(() => go("toolbox"), [go]);

  const openPlace = useCallback(
    (at: PlaceRef, from?: PatchAt) => navigate({ view: "place", placeAt: at, from: from ?? null }),
    [navigate],
  );
  const openAsset = useCallback(
    (id: string) => navigate({ view: "catalogue", assetAt: id }),
    [navigate],
  );
  const showPinList = useCallback(() => go("pinned"), [go]);

  const showDependency = useCallback(
    (target: DependencyTarget) => navigate({ view: "mods", modsAt: { ...target } }),
    [navigate],
  );

  const showModOnMap = useCallback(
    (mod: string) => navigate({ view: "map", mapMod: mod }),
    [navigate],
  );

  const decideSpot = useCallback(
    (spot: MapSpot, from?: PatchAt) =>
      navigate({ view: "collisions", workSpot: spot, from: from ?? null }),
    [navigate],
  );

  const decidePassage = useCallback(
    (spot: MapSpot, passage: string) =>
      navigate({ view: "collisions", workSpot: spot, workPassage: passage }),
    [navigate],
  );

  const openPair = useCallback(
    (first: string, second: string, from?: PatchAt) =>
      navigate({ view: "collisions", pairAt: [first, second], from: from ?? null }),
    [navigate],
  );

  // Creating the patch also writes the report of what it does next to it
  // (ADR 0050), from the decisions as they are at that moment.
  const reportNow = useRef({ report, ignored, patchChoices: split.active, lang });
  reportNow.current = { report, ignored, patchChoices: split.active, lang };
  const game = games.choice?.active ?? "";
  const sessionApi = useMemo<Api>(
    () => ({
      ...api,
      // What the 3D views and the place file read is remembered, so that an
      // asset can say where it is used (package 6).
      areaObjects: async (...args) => {
        const found = await api.areaObjects(...args);
        noteArea(found, false);
        return found;
      },
      interiorObjects: async (cell) => {
        const found = await api.interiorObjects(cell);
        noteArea(found, true);
        return found;
      },
      createPatch: async (objects) => {
        const written = await api.createPatch(objects);
        rememberProofs(written.pathProofs);
        const now = reportNow.current;
        if (now.report !== null) {
          await api
            .savePatchReport(
              reportFile(now.report, now.ignored, now.patchChoices ?? {}, game, now.lang),
            )
            .catch(setFailure("save"));
        }
        return written;
      },
    }),
    [api, game, setFailure],
  );
  // Every broken place between mods is checked in full in the background
  // after each scan, so that the page of paths and Step by step know which
  // repairs are safe without opening each place; then every place that has
  // none gets the generator's proposal with its quality tier.
  useEffect(() => {
    if (report !== null) {
      checkPathsInBackground(api, report);
      void proposeInBackground(api, report);
    }
  }, [api, report]);
  const scannedAt = report?.scannedAt ?? null;
  const liveNow = useRef<{ session: Session; report: RenderedReport | null } | null>(null);
  const runControl = useMemo<RunControl>(
    () => ({
      live: () => liveNow.current as { session: Session; report: RenderedReport | null },
      active: () => runActive.current,
      setActive: (on) => {
        runActive.current = on;
      },
      checkChanged,
    }),
    [checkChanged],
  );
  const session = useMemo<Session>(
    () => ({
      api: sessionApi,
      scannedAt,
      lang,
      game,
      lacks: report?.game.lacks ?? [],
      t,
      rescan: scan,
      run: runControl,
      linkChanged: refreshLink,
      reportFailure: refuseWith,
      ignored,
      setIgnored,
      mods: modsByName(report?.mods ?? []),
      loadOrder: report?.loadOrder ?? [],
      pathConflicts: report?.pathConflicts ?? [],
      doorMergesRefused: report?.doorMergesRefused ?? [],
      spots: worldNow.spots,
      decided: snapshot.decisions,
      showOnMap,
      decideSpot,
      decidePassage,
      patchChoices: split.active,
      setPatchChoices: setActiveChoices,
      waiting: split.waiting,
      showReview: () => go("review"),
      showMods: () => go("mods"),
      showPatch,
      openPatch,
      decisions,
      decide,
      ranking,
      setRanking,
      openCompare,
      openPair,
      pairAt,
      showModOnMap,
      mapMod,
      showDependency,
      showToolbox,
      showPaths,
      pathsAt,
      toolbox,
      showPinned,
      pinnedAsked,
      book,
      setBook,
      changeBook,
      patchAt,
      report,
      openPlace,
      openAsset,
      showPinList,
      openView: go,
    }),
    [
      sessionApi,
      scannedAt,
      lang,
      game,
      t,
      scan,
      refreshLink,
      refuseWith,
      ignored,
      setIgnored,
      report,
      showOnMap,
      decideSpot,
      decidePassage,
      split,
      worldNow,
      snapshot,
      setActiveChoices,
      go,
      showPatch,
      openPatch,
      decisions,
      decide,
      ranking,
      setRanking,
      openCompare,
      openPair,
      pairAt,
      showModOnMap,
      mapMod,
      showDependency,
      showToolbox,
      showPaths,
      pathsAt,
      toolbox,
      showPinned,
      pinnedAsked,
      book,
      setBook,
      changeBook,
      patchAt,
      openPlace,
      openAsset,
      showPinList,
      runControl,
    ],
  );
  liveNow.current = { session, report };
  const counts = useMemo(
    () =>
      report === null
        ? null
        : countFindings(report.findings, ignored, duelsOnTasks(report.duels, decisions)),
    [report, ignored, decisions],
  );
  const health = useMemo(
    () => (report === null ? null : healthOf(report, ignored, split.active)),
    [report, ignored, split],
  );
  // The score of the game in use is kept with its settings, so that the
  // page of all games shows it while another game is in use (ADR 0048).
  // It is weighed with the decisions, so it waits for the book; and it is
  // written once the score rests, not at every step of a change.
  const keptHealth = useRef<LastHealth | null | undefined>(undefined);
  const activeGame = games.active;
  useEffect(() => {
    if (report === null || health === null || book === null || activeGame === null) {
      return;
    }
    const next = lastHealthOf(health, report.scannedAt);
    const kept = keptHealth.current === undefined ? activeGame.lastHealth : keptHealth.current;
    if (sameHealth(kept, next)) {
      return;
    }
    const timer = window.setTimeout(() => {
      keptHealth.current = next;
      api.setLastHealth(next).catch(() => {
        // Only shown on the page of all games; the next change tries again.
        keptHealth.current = kept ?? null;
      });
    }, KEEP_HEALTH_AFTER);
    return () => window.clearTimeout(timer);
  }, [api, report, health, book, activeGame]);

  // The games that have a score, for the achievements (the one in use counts once it has a report).
  const scannedGames = (games.choice?.games ?? []).filter(
    (known) => known.lastHealth != null || (known.id === activeGame?.id && report !== null),
  ).length;

  // Nothing is read before the user has seen where Mod Mallet looks.
  const askFirst = places !== null && !places.confirmed;
  const current: ViewName = askFirst ? "places" : view;

  return (
    <SessionContext value={session}>
      <PreferencesHost report={askFirst ? null : report} />
      <AchievementsHost
        report={askFirst ? null : report}
        health={health?.score ?? null}
        games={scannedGames}
        game={game}
      />
      <div className="shell">
        <Sidebar
          view={current}
          onView={go}
          disabled={askFirst}
          counts={counts}
          health={health}
          report={report}
          toolbox={toolbox}
          t={t}
          j={j}
          gameCard={
            <GameCard
              games={games}
              current={current === "overview"}
              disabled={askFirst}
              onOpen={() => go("overview")}
              t={t}
              j={j}
              lang={lang}
            >
              {!askFirst && (
                <ScanBox
                  scanning={scanning}
                  progress={scanProgress}
                  onScan={scan}
                  lang={lang}
                  t={t}
                />
              )}
            </GameCard>
          }
        />
        <div className="shell-main">
          {!askFirst && (
            <TopBar
              place={place}
              canBack={history.at > 0}
              canForward={history.at < history.places.length - 1}
              onBack={goBack}
              onForward={goForward}
              from={place.from ?? null}
              onReturn={openPatch}
              toolbox={toolbox}
              link={link}
              onOpenToolbox={showToolbox}
              scannedAt={report?.scannedAt ?? null}
              scanning={scanning}
              live={recheckMode === "auto"}
              onOpenRun={openRun}
            />
          )}
          <main className="content" data-view={current}>
            {/* The sidebar says where the user is; only the first run needs a title. */}
            {current === "places" && (
              <header className="pagehead">
                <h1>{t.placesTitleFirst}</h1>
              </header>
            )}

            {scanning && report !== null && (
              <p className="progress" role="status">
                <span className="bar" aria-hidden="true" />
                <LoadingMallet size={34} />
                {updating
                  ? updateLine(scanProgress, lang)
                  : changed
                    ? t.changedRescanning
                    : scanProgress === null
                      ? t.scanningNote
                      : scanStepLine(scanProgress, lang)}
              </p>
            )}
            {updated !== null && !scanning && (updated.added > 0 || updated.gone > 0) && (
              <Notice tone="ok" role="status">
                <p>{updatedNote(updated, lang)}</p>
              </Notice>
            )}
            {pinNote !== null && (
              <Notice tone="ok" role="status">
                <p>{pinTexts[lang].cleared(pinNote)}</p>
              </Notice>
            )}
            {games.error !== null && (
              <Notice
                tone="danger"
                role="alert"
                actions={
                  <button type="button" onClick={games.retry}>
                    {actionTexts[lang].unknown.retry}
                  </button>
                }
              >
                <p>{actionTexts[lang].gamesFailed(games.error)}</p>
              </Notice>
            )}
            {failure !== null && (
              <Notice tone="danger" role="alert">
                <p>
                  <strong>{failureTitle(t, failure.what)}:</strong> {failure.error}
                </p>
              </Notice>
            )}

            <div className="page">
              {current === "places" && places !== null ? (
                <Places places={places} t={t} busy={scanning} onConfirm={confirmPlaces} />
              ) : current === "games" ? (
                <AllGames
                  games={games}
                  report={report}
                  health={health}
                  scanning={scanning}
                  onScan={scan}
                  onOpen={go}
                />
              ) : current === "overview" ? (
                <Overview
                  games={games}
                  report={report}
                  health={health}
                  toolbox={toolbox}
                  scanning={scanning}
                  onScan={scan}
                  onOpen={go}
                />
              ) : current === "toolbox" ? (
                <ToolboxView toolbox={toolbox} refresh={refreshToolbox} />
              ) : current === "settings" ? (
                <SettingsView
                  places={places}
                  busy={scanning}
                  onConfirmPlaces={confirmPlaces}
                  onLang={setLang}
                  recheck={recheckMode}
                  onRecheck={changeRecheck}
                />
              ) : report === null && scanning ? (
                // The first scan: nothing to show yet but that Mod Mallet works.
                <LoadingScreen
                  title={t.scanning}
                  note={scanProgress === null ? t.scanningNote : scanStepLine(scanProgress, lang)}
                />
              ) : report === null ? (
                places !== null && (
                  <EmptyState
                    action={
                      <button type="button" className="primary" onClick={scan}>
                        {t.scan}
                      </button>
                    }
                  >
                    {t.noScanYet}
                  </EmptyState>
                )
              ) : current === "review" ? (
                <Review report={report} game={games.choice?.active ?? ""} onOpen={go} />
              ) : report.game.unrealVisuals &&
                (current === "collisions" || current === "assets" || current === "catalogue") ? (
                <NotDrawnHere page={current} />
              ) : current === "collisions" ? (
                <Collisions report={report} start={workSpot} startPassage={workPassage} />
              ) : current === "assets" ? (
                <CompareView report={report} start={compareAt} />
              ) : current === "paths" ? (
                <PathsView report={report} start={pathsAt} />
              ) : current === "catalogue" && (report.game.lacks ?? []).includes("catalogue") ? (
                <GameLacks lack="catalogue" />
              ) : current === "catalogue" ? (
                <CatalogueView scannedAt={report.scannedAt} start={assetAt} />
              ) : current === "patch" && (report.game.lacks ?? []).includes("patches") ? (
                <GameLacks lack="patches" />
              ) : current === "patch" ? (
                <PatchView report={report} />
              ) : current === "place" ? (
                <PlaceFile report={report} place={placeAt} />
              ) : current === "pinned" ? (
                <PinnedPage />
              ) : current === "map" ? (
                <MapView map={report.map} headlines={headlinesOf(report)} focus={focus} />
              ) : (
                <>
                  <UnrealPaks paks={report.unrealPaks ?? []} />
                  <ModsView
                    mods={report.mods}
                    findings={report.findings}
                    duels={report.duels}
                    report={report}
                    loadOrder={report.loadOrder}
                    missingMasters={report.missingMasters}
                    at={modsAt}
                  />
                </>
              )}
            </div>
          </main>
        </div>
      </div>
    </SessionContext>
  );
}

function headlinesOf(report: RenderedReport): Map<string, string> {
  return new Map(report.findings.map((rendered) => [rendered.finding.id, rendered.headline]));
}
