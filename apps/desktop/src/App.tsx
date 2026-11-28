import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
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
import { type PatchAt, type Session, SessionContext, useSession } from "./Actions";
import { AllGames, useGameArt } from "./AllGames";
import type { Api, NamedPlaces } from "./api";
import { type Counts, countFindings, duelsOnTasks, modsByName } from "./arrange";
import { CatalogueView } from "./Catalogue";
import { Collisions } from "./Collisions";
import { CompareView } from "./Compare";
import { catalogueTexts } from "./catalogue-texts";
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
import { EditingChip } from "./editing-chip";
import { lastHealthOf, sameHealth } from "./game-health";
import { GameLacks } from "./game-lacks";
import { type Games, useGames } from "./games";
import type { LastHealth } from "./generated/game-choice";
import type { PatchBook } from "./generated/patch-book";
import type { RenderedLink } from "./generated/rendered-link";
import type { RenderedPlaces } from "./generated/rendered-places";
import type { MapSpot, RenderedReport } from "./generated/rendered-report";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import type { ScanProgress } from "./generated/scan-progress";
import { type Health, healthOf } from "./health";
import { initialLive, type Lang, rememberLang, rememberLive, type Texts, texts } from "./i18n";
import { type JourneyTexts, journeyTexts } from "./journey-texts";
import { pageKeyOf } from "./key-bindings";
import { currentBindings } from "./key-settings";
import { LoadingMallet, LoadingScreen } from "./LoadingMallet";
import { Mallet } from "./Mallet";
import { MapView } from "./MapView";
import { ModsView } from "./ModsView";
import { NavSteps } from "./nav-bar";
import { Overview, openFileDuels } from "./Overview";
import { reportFile } from "./PairReport";
import { PatchView } from "./PatchView";
import { PathsView } from "./PathsView";
import { Places } from "./Places";
import { type PatchChoices, withoutDecidedPins } from "./patch";
import { bookFromChoices, countedChoices, withChange } from "./patch-book";
import { openPathConflicts } from "./paths-between";
import { pathsBetweenTexts } from "./paths-between-texts";
import { pinTexts } from "./pins";
import { PreferencesHost } from "./preferences-ui";
import { Review } from "./Review";
import { useReviewTexts } from "./review-texts";
import { SettingsView } from "./Settings";
import { ScanProgressView, scanStepLine, useScanProgress } from "./scan-progress";
import { scanTexts } from "./scan-texts";
import { withWaiting } from "./switched-off";
import { TasksPage } from "./Tasks";
import { ToolboxView } from "./Toolbox";
import { NotDrawnHere, UnrealPaks } from "./Unreal";
import { EmptyState, Note } from "./ui/kit";

interface AppProps {
  api: Api;
  startLang: Lang;
}

/**
 * The pages of the window (ADR 0048): all games, and the pages of the game
 * in use, starting with its overview. Assets is the home of the duels
 * about files, with the comparison stage and the ranking.
 */
type ViewName =
  | "games"
  | "overview"
  | "review"
  | "tasks"
  | "collisions"
  | "patch"
  | "map"
  | "assets"
  | "paths"
  | "catalogue"
  | "mods"
  | "toolbox"
  | "settings"
  | "places";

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
  const [toolbox, setToolbox] = useState<RenderedToolbox | null>(null);
  const [liveWanted, setLiveWanted] = useState(initialLive);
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
  useEffect(() => {
    api
      .patchBook()
      .then(setStoredBook)
      .catch(() => setStoredBook(null));
    api
      .patchChoices()
      .then(setStoredChoices)
      .catch(() => setStoredChoices(null));
  }, [api]);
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
      setBookNow(next);
      unsaved.current = next;
      window.clearTimeout(saveTimer.current);
      saveTimer.current = window.setTimeout(saveBook, SAVE_CHOICES_AFTER);
    },
    [saveBook],
  );
  const setPatchChoices = useCallback(
    (wanted: PatchChoices, notes?: HiddenWithNotes) => {
      const now = bookRef.current;
      if (now === null) {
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
    [setBook],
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
    api
      .decisions()
      .then(setLegacyDuels)
      .catch(() => setLegacyDuels({}));
  }, [api]);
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
      .catch(() => {});
  }, [api, book, legacyDuels, setBook]);
  // A file choice of a duel goes into the patch being edited (ADR 0070).
  const decide = useCallback(
    (id: string, side: number | null) => {
      const now = bookRef.current;
      if (now !== null) {
        const before = countedChoices(now);
        setBook(withChange(now, before, chooseDuel(before, id, side)));
      }
    },
    [setBook],
  );
  const [ranking, setRankingList] = useState<string[]>([]);
  useEffect(() => {
    api
      .ranking()
      .then(setRankingList)
      .catch(() => {});
  }, [api]);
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

  const changeLive = (next: boolean) => {
    setLiveWanted(next);
    rememberLive(next);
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
      .then(unlessOutdated((last) => last !== null && setReport(last)))
      .catch(failed);
    api
      .managerLink(lang)
      .then(unlessOutdated(setLink))
      .catch(() => {});
    api
      .ignored()
      .then(unlessOutdated((ids: string[]) => setIgnoredList(new Set(ids))))
      .catch(() => {});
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

  // What the setup looked like at the last scan, to notice a change.
  const fingerprint = useRef<string | null>(null);
  const scanningNow = useRef(false);

  const scan = useCallback(async () => {
    if (scanningNow.current) {
      return;
    }
    scanningNow.current = true;
    setScanning(true);
    setFailureOf(null);
    try {
      fingerprint.current = await api.setupFingerprint().catch(() => null);
      setReport(await api.scan(lang));
    } catch (error: unknown) {
      setFailure("scan")(error);
    } finally {
      scanningNow.current = false;
      setScanning(false);
      setChanged(false);
      refreshLink();
    }
  }, [api, lang, refreshLink, setFailure]);

  // Live: when a file the scan starts from changes, for example because
  // Vortex deployed, scan again. A scan only reads, so it is safe to do
  // without asking; it is what the person would do next anyway.
  const confirmed = places?.confirmed === true;
  const live = confirmed && liveWanted;
  useEffect(() => {
    if (!live) {
      return;
    }
    const timer = setInterval(async () => {
      if (scanningNow.current || document.hidden) {
        return;
      }
      const now = await api.setupFingerprint().catch(() => null);
      if (now === null) {
        return;
      }
      if (fingerprint.current === null) {
        fingerprint.current = now;
      } else if (now !== fingerprint.current) {
        setChanged(true);
        await scan();
      }
    }, WATCH_EVERY);
    return () => clearInterval(timer);
  }, [api, live, scan]);

  // A setup changed while the app was closed: the report it opens with is
  // from before. Looked at once, when the last report has come.
  const checkedAtStart = useRef(false);
  useEffect(() => {
    if (checkedAtStart.current || !live || report === null) {
      return;
    }
    checkedAtStart.current = true;
    api
      .setupChangedSince(report.scannedAt)
      .then(async (changedSince) => {
        if (changedSince) {
          setChanged(true);
          await scan();
        }
      })
      .catch(() => {});
  }, [api, live, report, scan]);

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
      createPatch: async (objects) => {
        const path = await api.createPatch(objects);
        const now = reportNow.current;
        if (now.report !== null) {
          await api
            .savePatchReport(
              reportFile(now.report, now.ignored, now.patchChoices ?? {}, game, now.lang),
            )
            .catch(() => {});
        }
        return path;
      },
    }),
    [api, game],
  );
  const scannedAt = report?.scannedAt ?? null;
  const session = useMemo<Session>(
    () => ({
      api: sessionApi,
      scannedAt,
      lang,
      game,
      lacks: report?.game.lacks ?? [],
      t,
      rescan: scan,
      linkChanged: refreshLink,
      ignored,
      setIgnored,
      mods: modsByName(report?.mods ?? []),
      loadOrder: report?.loadOrder ?? [],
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
      patchAt,
    }),
    [
      sessionApi,
      scannedAt,
      lang,
      game,
      t,
      scan,
      refreshLink,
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
      patchAt,
    ],
  );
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

  // Nothing is read before the user has seen where Mod Mallet looks.
  const askFirst = places !== null && !places.confirmed;
  const current: ViewName = askFirst ? "places" : view;

  return (
    <SessionContext value={session}>
      <PreferencesHost report={askFirst ? null : report} />
      <div className="shell">
        <Sidebar
          view={current}
          onView={go}
          disabled={askFirst}
          counts={counts}
          health={health}
          report={report}
          link={link}
          toolbox={toolbox}
          t={t}
          j={j}
          editing={
            report !== null &&
            (current === "collisions" ||
              current === "review" ||
              current === "assets" ||
              current === "map") ? (
              <EditingChip />
            ) : null
          }
          steps={
            <NavSteps
              lang={lang}
              canBack={history.at > 0}
              canForward={history.at < history.places.length - 1}
              onBack={goBack}
              onForward={goForward}
              from={place.from ?? null}
              onReturn={openPatch}
            />
          }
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
                  scannedAt={report?.scannedAt ?? null}
                  live={live}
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
              {changed ? t.changedRescanning : t.scanningNote}
            </p>
          )}
          {pinNote !== null && (
            <Note tone="ok" role="status">
              <p>{pinTexts[lang].cleared(pinNote)}</p>
            </Note>
          )}
          {failure !== null && (
            <Note tone="danger" role="alert">
              <p>
                <strong>{failureTitle(t, failure.what)}:</strong> {failure.error}
              </p>
            </Note>
          )}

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
              live={liveWanted}
              onLive={changeLive}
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
            <CatalogueView scannedAt={report.scannedAt} />
          ) : current === "patch" && (report.game.lacks ?? []).includes("patches") ? (
            <GameLacks lack="patches" />
          ) : current === "patch" ? (
            <PatchView report={report} />
          ) : current === "map" ? (
            <MapView map={report.map} headlines={headlinesOf(report)} focus={focus} />
          ) : current === "mods" ? (
            <>
              <UnrealPaks paks={report.unrealPaks ?? []} />
              <ModsView
                mods={report.mods}
                findings={report.findings}
                loadOrder={report.loadOrder}
                missingMasters={report.missingMasters}
                at={modsAt}
              />
            </>
          ) : (
            <TasksPage report={report} />
          )}
        </main>
      </div>
    </SessionContext>
  );
}

function headlinesOf(report: RenderedReport): Map<string, string> {
  return new Map(report.findings.map((rendered) => [rendered.finding.id, rendered.headline]));
}

interface NavEntry {
  name: ViewName;
  label: string;
  icon: ReactNode;
  /** A number, or a dot for something waiting without a count. */
  badge?: number | "dot" | null;
  /** What the badge means, for a dot. */
  badgeLabel?: string;
}

interface SidebarProps {
  view: ViewName;
  onView: (view: ViewName) => void;
  disabled: boolean;
  counts: Counts | null;
  health: Health | null;
  report: RenderedReport | null;
  link: RenderedLink | null;
  toolbox: RenderedToolbox | null;
  t: Texts;
  j: JourneyTexts;
  /** The game in use, with scanning. */
  gameCard: ReactNode;
  /** Which patch decisions go to, on the pages where something is decided (ADR 0070), at the foot. */
  editing: ReactNode;
  /** Back and forward (ADR 0070), above the toolbox. */
  steps: ReactNode;
}

/**
 * The way to every page (ADR 0048): back to all games, the game in use,
 * its pages, and the toolbox and settings beside them. Each badge counts
 * what its page lists first, so that the numbers agree.
 */
function Sidebar({
  view,
  onView,
  disabled,
  counts,
  health,
  report,
  link,
  toolbox,
  t,
  j,
  gameCard,
  editing,
  steps,
}: SidebarProps) {
  const reviewTexts = useReviewTexts();
  const { decisions, decided, ignored, lang } = useSession();
  const c = catalogueTexts[lang];
  const assets = report === null ? null : openFileDuels(report, decisions);
  // Two kinds of collisions side by side (ADR 0054): placed objects on the
  // map, and files of mods for the same thing.
  const game: NavEntry[] = [
    { name: "overview", label: j.navOverview, icon: <IconOverview /> },
    { name: "review", label: reviewTexts.nav, icon: <IconReview /> },
    { name: "tasks", label: t.viewTasks, icon: <IconTasks />, badge: counts?.tasks },
    {
      name: "collisions",
      label: c.navMapCollisions,
      icon: <IconCollisions />,
      badge: health?.spots.open,
    },
    { name: "assets", label: c.navAssetCollisions, icon: <IconAssets />, badge: assets },
    ...(report !== null && (report.pathConflicts ?? []).length > 0
      ? [
          {
            name: "paths" as const,
            label: pathsBetweenTexts[lang].nav,
            icon: <IconPaths />,
            badge: openPathConflicts(report, decided.choices, ignored).length,
          },
        ]
      : []),
    {
      name: "patch",
      label: t.viewPatch,
      icon: <IconPatch />,
      badge: (health?.spots.waiting ?? 0) > 0 ? "dot" : null,
      badgeLabel: health === null ? undefined : j.spotsWaiting(health.spots.waiting),
    },
    { name: "map", label: t.viewMap, icon: <IconMap /> },
    { name: "catalogue", label: c.nav, icon: <IconCatalogue /> },
    { name: "mods", label: t.viewMods, icon: <IconMods /> },
  ];
  const beside: NavEntry[] = [
    { name: "toolbox", label: t.viewToolbox, icon: <IconToolbox />, badge: toolbox?.attention },
    { name: "settings", label: t.viewSettings, icon: <IconSettings /> },
  ];
  const navButton = (item: NavEntry) => (
    <button
      type="button"
      key={item.name}
      className="nav-item"
      aria-current={view === item.name ? "page" : undefined}
      disabled={disabled}
      onClick={() => onView(item.name)}
    >
      {item.icon}
      <span className="nav-label">{item.label}</span>
      {item.badge === "dot" ? (
        <span
          className="badge-dot"
          role="img"
          aria-label={item.badgeLabel}
          title={item.badgeLabel}
        />
      ) : (
        item.badge != null && item.badge > 0 && <span className="badge">{item.badge}</span>
      )}
    </button>
  );

  return (
    <aside className="sidebar">
      <div className="brand">
        <Mallet />
        {/* The name leads to the start page with all games; the logo is only for fun. */}
        <button
          type="button"
          className="brand-name brand-home"
          aria-current={view === "games" ? "page" : undefined}
          title={j.brandHint}
          disabled={disabled}
          onClick={() => onView("games")}
        >
          Mod Mallet
        </button>
      </div>
      {gameCard}
      <nav>{game.map(navButton)}</nav>
      <div className="nav-bottom">
        {steps}
        <nav>{beside.map(navButton)}</nav>
      </div>
      <div className="sidebar-foot">
        {editing}
        <ManagerStatus
          toolbox={toolbox}
          link={link}
          disabled={disabled}
          onOpen={() => onView("toolbox")}
          t={t}
        />
      </div>
    </aside>
  );
}

interface GameCardProps {
  games: Games;
  /** Whether the overview is the page shown. */
  current: boolean;
  disabled: boolean;
  onOpen: () => void;
  t: Texts;
  j: JourneyTexts;
  lang: Lang;
  /** Scanning, below the game's name. */
  children: ReactNode;
}

/** The game in use: its picture and name, which lead to its overview, and scanning. */
function GameCard({ games, current, disabled, onOpen, t, j, lang, children }: GameCardProps) {
  const activeId = games.choice?.active;
  const art = useGameArt(activeId === undefined ? [] : [activeId]);
  const picture = activeId === undefined ? undefined : art[activeId];
  const name = t.games.find((game) => game.id === activeId)?.name ?? "";
  const quip = activeId === undefined ? undefined : scanTexts[lang].quips[activeId];
  return (
    <div className="side-game">
      <button
        type="button"
        className="side-game-head"
        aria-current={current ? "page" : undefined}
        title={j.gameCardHint}
        disabled={disabled || activeId === undefined}
        onClick={onOpen}
      >
        <span
          className="side-game-art"
          style={picture === undefined ? undefined : { backgroundImage: `url(${picture})` }}
          aria-hidden="true"
        >
          {picture === undefined && name.slice(0, 1)}
        </span>
        <span className="side-game-words">
          <span className="brand-tagline">{scanTexts[lang].hammeringOn}</span>
          <span className="side-game-name">{name}</span>
          {quip !== undefined && <span className="side-game-quip">{quip}</span>}
        </span>
      </button>
      {children}
    </div>
  );
}

interface ScanBoxProps {
  scannedAt: number | null;
  live: boolean;
  scanning: boolean;
  /** Where the running scan stands, if it has said. */
  progress: ScanProgress | null;
  onScan: () => void;
  lang: Lang;
  t: Texts;
}

/** The scan button, where a running scan stands, when the last scan was, and whether Mod Mallet scans by itself. */
function ScanBox({ scannedAt, live, scanning, progress, onScan, lang, t }: ScanBoxProps) {
  return (
    <div className="scan-box">
      <button type="button" className="primary scan-button" onClick={onScan} disabled={scanning}>
        {scanning && <LoadingMallet size={26} className="loading-inline" />}
        {scanning ? t.scanning : t.scan}
      </button>
      {scanning && progress !== null && <ScanProgressView progress={progress} lang={lang} />}
      {scannedAt !== null && !(scanning && progress !== null) && (
        <span className="scan-when" title={new Date(scannedAt * 1000).toLocaleString(lang)}>
          {t.lastScan}:{" "}
          {new Date(scannedAt * 1000).toLocaleString(lang, {
            dateStyle: "short",
            timeStyle: "short",
          })}
        </span>
      )}
      {live && (
        <span className="live-dot" title={t.liveNote}>
          {t.liveShort}
        </span>
      )}
    </div>
  );
}

interface ManagerStatusProps {
  toolbox: RenderedToolbox | null;
  link: RenderedLink | null;
  disabled: boolean;
  onOpen: () => void;
  t: Texts;
}

/**
 * The mod manager at a glance: whether it runs, and how Mod Mallet's link
 * into it stands. Whichever tool of the toolbox is a mod manager is shown,
 * so another manager needs no change here.
 */
function ManagerStatus({ toolbox, link, disabled, onOpen, t }: ManagerStatusProps) {
  const manager = toolbox?.tools.find((tool) => tool.tool.group === "mod-manager");
  if (manager === undefined) {
    return null;
  }
  const bridge = toolbox?.tools.find((tool) => tool.tool.group === "manager-link");
  const running = manager.tool.state === "ready";
  const state =
    manager.tool.state === "missing"
      ? t.managerMissing
      : running
        ? t.managerRunning
        : t.managerOffline;
  let linkLine: string | null = null;
  let tone: "ok" | "warning" | "muted" = running ? "ok" : "warning";
  if (bridge !== undefined && manager.tool.state !== "missing") {
    if (bridge.tool.state === "missing") {
      linkLine = t.managerLinkMissing;
      tone = "warning";
    } else if (link?.restartNeeded) {
      linkLine = t.managerLinkRestart;
      tone = "warning";
    } else if (bridge.tool.state === "outdated") {
      linkLine = t.managerLinkOutdated;
      tone = "warning";
    } else if (running) {
      linkLine = t.managerLinkReady(bridge.tool.version ?? null);
    }
  }
  if (manager.tool.state === "missing") {
    tone = "muted";
  }
  return (
    <button
      type="button"
      className="manager-status side-card"
      data-tone={tone}
      title={link?.message}
      disabled={disabled}
      onClick={onOpen}
    >
      <span className="manager-dot" aria-hidden="true" />
      <span className="manager-text">
        <span>
          <strong>{manager.name}</strong> · {state}
        </span>
        {linkLine !== null && <span className="manager-link">{linkLine}</span>}
      </span>
    </button>
  );
}

// Icons of the sidebar: simple strokes in the text colour.

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

function IconTasks() {
  return (
    <Icon>
      <path d="M9 6h11M9 12h11M9 18h11" />
      <path d="M4 6l1 1 2-2M4 12l1 1 2-2M4 18l1 1 2-2" />
    </Icon>
  );
}

function IconCollisions() {
  return (
    <Icon>
      <rect x="3" y="7" width="10" height="10" rx="1" />
      <rect x="11" y="4" width="10" height="10" rx="1" />
    </Icon>
  );
}

function IconPatch() {
  return (
    <Icon>
      <path d="M14 4l6 6-10 10H4v-6z" />
      <path d="M12 6l6 6" />
    </Icon>
  );
}

function IconMap() {
  return (
    <Icon>
      <path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2z" />
      <path d="M9 4v14M15 6v14" />
    </Icon>
  );
}

function IconAssets() {
  return (
    <Icon>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <circle cx="9" cy="10" r="2" />
      <path d="M21 16l-5-5-9 9" />
    </Icon>
  );
}

function IconPaths() {
  return (
    <Icon>
      <circle cx="6" cy="18" r="2" />
      <circle cx="18" cy="6" r="2" />
      <path d="M8 18h4a3 3 0 0 0 3-3v-1a3 3 0 0 1 3-3" />
      <path d="M6 16V9a3 3 0 0 1 3-3h7" />
    </Icon>
  );
}

function IconCatalogue() {
  return (
    <Icon>
      <path d="M5 4h4v16H5zM10 4h4v16h-4z" />
      <path d="M15.5 5l3.8-1 3 15.5-3.8 1z" />
    </Icon>
  );
}

function IconMods() {
  return (
    <Icon>
      <path d="M12 3l8 4-8 4-8-4z" />
      <path d="M4 12l8 4 8-4M4 17l8 4 8-4" />
    </Icon>
  );
}

function IconReview() {
  return (
    <Icon>
      <path d="M4 6h9M4 12h7M4 18h9" />
      <path d="M16 9l4 3-4 3" />
    </Icon>
  );
}

function IconOverview() {
  return (
    <Icon>
      <rect x="3" y="3" width="8" height="8" rx="1.5" />
      <rect x="13" y="3" width="8" height="5" rx="1.5" />
      <rect x="13" y="10" width="8" height="11" rx="1.5" />
      <rect x="3" y="13" width="8" height="8" rx="1.5" />
    </Icon>
  );
}

function IconToolbox() {
  return (
    <Icon>
      <rect x="3" y="8" width="18" height="12" rx="1.5" />
      <path d="M9 8V5h6v3M3 13h18M10 13v2h4v-2" />
    </Icon>
  );
}

function IconSettings() {
  return (
    <Icon>
      <circle cx="12" cy="12" r="3" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4" />
    </Icon>
  );
}
