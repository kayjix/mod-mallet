import { createContext, useContext, useEffect, useState } from "react";
import { linkRepair } from "./action-outcomes";
import type { Api } from "./api";
import { type Decisions, type HiddenWithNotes, withLeftOnPurpose } from "./decisions";
import type { DependencyTarget } from "./dependencies";
import type { PatchBook } from "./generated/patch-book";
import type { RenderedLink } from "./generated/rendered-link";
import type { RenderedOutcome } from "./generated/rendered-outcome";
import type {
  Action,
  GameLack,
  LoadedPlugin,
  MapSpot,
  ModInfo,
  PathConflict,
  RefusedDoorMerge,
  RenderedReport,
} from "./generated/rendered-report";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import type { Lang, Texts } from "./i18n";
import { InfoTip } from "./info-tip";
import type { PatchChoices } from "./patch";
import type { PlaceRef } from "./place-file";
import type { Waiting } from "./switched-off";
import { toolboxTexts } from "./toolbox-texts";
import { Notice } from "./ui/notice";
import type { ViewName } from "./views";

/**
 * What Step by step's automatic run needs of the window around it: the run
 * outlives its page, so it reads the session and report as they are now, and
 * it asks the window to look at what the mod manager changed instead of
 * scanning everything.
 */
export interface RunControl {
  /** The session and the report on show right now, not those of the last render of a page. */
  live: () => { session: Session; report: RenderedReport | null };
  /** Whether a run is going; the setup watcher is quiet while one is. */
  active: () => boolean;
  /** Says that a run began or ended. */
  setActive: (on: boolean) => void;
  /**
   * Looks at what changed since the last report and reads as little of it
   * again as the engine says is needed: "checked" once it did, "settling"
   * while changes still go on, "idle" when nothing changed.
   */
  checkChanged: () => Promise<"checked" | "settling" | "idle">;
}

/** What the components of a report need from the window around them. */
export interface Session {
  /**
   * When the report shown was made (Unix seconds), `null` before the
   * first scan. The 3D views read the setup anew when it changes, as the
   * engine forgets what it kept for them at every scan.
   */
  scannedAt: number | null;
  /** Switches to the collisions, showing only the spots pinned to solve later. */
  showPinned: () => void;
  /** Whether the collisions are to open with only the pinned spots. */
  pinnedAsked: boolean;
  api: Api;
  lang: Lang;
  /** The game in use, by its identity; empty until known. */
  game: string;
  /** The parts of Mod Mallet that do not apply to the game in use (ADR 0078). */
  lacks: GameLack[];
  t: Texts;
  /** Scans again, for after an action was finished in the mod manager. */
  rescan: () => void;
  /** The window's side of the automatic run; absent where there is none. */
  run?: RunControl;
  /** Tells the window that the state of the link may have changed. */
  linkChanged: () => void;
  /** Says in the window that something could not be done; absent where there is no window note. */
  reportFailure?: (reason: string) => void;
  /** The findings the user has set aside, by identity. */
  ignored: Set<string>;
  /** Sets a finding aside or brings it back. */
  setIgnored: (id: string, ignored: boolean) => void;
  /** The mods of the report, by the name findings use for them. */
  mods: Map<string, ModInfo>;
  /**
   * The active plugins of the report in load order, for what switching a
   * mod off would leave behind. Absent where the window has no report.
   */
  loadOrder?: LoadedPlugin[];
  /**
   * The meshes between mods of the report, for where a task about paths
   * stands once they are decided on the Paths page (ADR 0097).
   */
  pathConflicts?: PathConflict[];
  /** The doors merged by hand that the scan no longer merges, to take apart. */
  doorMergesRefused?: RefusedDoorMerge[];
  /** The spots of each finding about placed objects, by finding. */
  spots: Map<string, MapSpot[]>;
  /**
   * Switches to the map and shows a spot there; `from` is the entry of a
   * patch the user came from, for the way back (ADR 0070).
   */
  showOnMap: (spot: MapSpot, from?: PatchAt) => void;
  /** Switches to the collisions' worklist and opens a spot there. */
  decideSpot: (spot: MapSpot, from?: PatchAt) => void;
  /**
   * Switches to the collisions and opens the passage (ADR 0072) with this
   * key in its one view, at its spot `spot` (ADR 0080).
   */
  decidePassage: (spot: MapSpot, passage: string) => void;
  /** What the patch is to hide, per collision; shared by all views. */
  patchChoices: PatchChoices;
  /**
   * What every page asks about the decisions (ADR 0081): what is hidden and
   * why, what is decided, and the choices with objects hidden or shown
   * again. One snapshot per change of the choices.
   */
  decided: Decisions;
  /** Replaces the patch's choice. */
  setPatchChoices: (choices: PatchChoices, notes?: HiddenWithNotes) => void;
  /** Switches to the patch view. */
  showPatch: () => void;
  /** Switches to the patch view, at a patch and an entry of it (ADR 0070). */
  openPatch: (at: PatchAt) => void;
  /** The user's patches (ADR 0070); null until read. */
  book: PatchBook | null;
  /** Replaces the user's patches, and keeps them. */
  setBook: (book: PatchBook) => void;
  /** Changes the latest state of the book, also after a change made in the same handler. */
  changeBook: (change: (book: PatchBook) => PatchBook) => void;
  /** The patch and entry the patch page is to open at, until the user goes elsewhere. */
  patchAt: PatchAt | null;
  /** The tools the setup has, once looked at; null until then. */
  toolbox: RenderedToolbox | null;
  /** The decisions that wait for mods that are switched off (ADR 0061). */
  waiting?: Waiting;
  /** Switches to the guided review of the collisions, where clear suggestions are taken at once. */
  showReview?: () => void;
  /** The side picked in each decided duel, by duel. */
  decisions: Record<string, number>;
  /** Remembers the side picked in a duel, or forgets it with null. */
  decide: (id: string, side: number | null) => void;
  /** The mods in the order the user prefers them, the favourite first. */
  ranking: string[];
  /** Keeps a new order of preference. */
  setRanking: (ranking: string[]) => void;
  /** Switches to the assets page, the comparison of two mods' files, at one duel if given. */
  openCompare: (duel: string | null, from?: PatchAt) => void;
  /**
   * Switches to the collisions' pairs of mods and opens the pair of two
   * mods there, by the names the mod manager shows for them (ADR 0048).
   */
  openPair: (first: string, second: string, from?: PatchAt) => void;
  /** The pair the collisions are to open with, until the user goes elsewhere. */
  pairAt: [string, string] | null;
  /** Switches to the map, filtered to what one mod places, by its name. */
  showModOnMap: (mod: string) => void;
  /** The mod the map is to be filtered to, until the user goes elsewhere. */
  mapMod: string | null;
  /**
   * Switches to the toolbox, for a tool that does what Mod Mallet cannot,
   * such as the Creation Kit repairing navigation meshes. Absent where the
   * window has no toolbox to go to.
   */
  showToolbox?: () => void;
  /**
   * Switches to the page of paths between mods (ADR 0093), at one mesh or
   * at the first mesh of a finding if given. Absent where the window has
   * no such page.
   */
  showPaths?: (at: string | null, from?: PatchAt) => void;
  /** The mesh or finding the page of paths is to open at, until the user goes elsewhere. */
  pathsAt?: string | null;
  /** Switches to the mods page. Absent where the window has none to go to. */
  showMods?: () => void;
  /**
   * Switches to the Mods page, at a mod's page or at a plugin in the
   * dependency diagram (ADR 0068). Absent where the window has no Mods page.
   */
  showDependency?: (target: DependencyTarget) => void;
  /** The report the window shows; null before the first scan. */
  report?: RenderedReport | null;
  /** Switches to the place file of a place (package 6). */
  openPlace?: (place: PlaceRef, from?: PatchAt) => void;
  /** Switches to the catalogue, at a thing by its identity. */
  openAsset?: (id: string) => void;
  /** Switches to the list of pinned spots. */
  showPinList?: () => void;
  /** Switches to a page without anything it opens at. */
  openView?: (view: ViewName) => void;
}

/** An entry of a patch, as the patch page opens at it and the way back names it. */
export interface PatchAt {
  /** The patch, by its identity. */
  patch: string;
  /** The entry, by its key on the patch page; null for the patch as a whole. */
  entry: string | null;
  /** The patch's name and the entry in words, for the way back. */
  label: string;
}

export const SessionContext = createContext<Session | null>(null);

export function useSession(): Session {
  const session = useContext(SessionContext);
  if (session === null) {
    throw new Error("no session: the component is used outside the app");
  }
  return session;
}

/**
 * The decisions every page reads (ADR 0081), and their change. A page keys
 * what it works out from them on the snapshot, so that it redraws whenever
 * a decision changes, on whichever page.
 */
export function useDecisions(): {
  decisions: Decisions;
  /** Changes the choices; `notes` say why objects hidden on their own were hidden (ADR 0102). */
  setChoices: (choices: PatchChoices, notes?: HiddenWithNotes) => void;
  /** Leaves parts as they are where they still collide (ADR 0080), by their keys. */
  leaveOnPurpose: (keys: string[]) => void;
} {
  const { decided, setPatchChoices, book, setBook } = useSession();
  return {
    decisions: decided,
    setChoices: setPatchChoices,
    leaveOnPurpose: (keys) => {
      if (book !== null) {
        setBook(withLeftOnPurpose(book, keys));
      }
    },
  };
}

/** An action as one finding sees it: how to start it and what became of it. */
export interface ActionState {
  busy: boolean;
  /** Whether anything happened that the user should read. */
  touched: boolean;
  outcome: RenderedOutcome | null;
  /** Why the link is needed, when the action failed for lack of it. */
  linkExplanation: string | null;
  /** What installing the link did. */
  linkNote: string | null;
  run: (action: Action) => Promise<void>;
  installLink: () => Promise<void>;
}

/**
 * Hands actions to the mod manager and keeps what became of them.
 *
 * Mod Mallet changes nothing itself. If the link to the mod manager is
 * missing, the user is told what it is and can install it from here.
 * Nothing is installed without that click.
 */
export function useAction(): ActionState {
  const { api, lang, linkChanged } = useSession();
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<RenderedOutcome | null>(null);
  const [linkExplanation, setLinkExplanation] = useState<string | null>(null);
  const [linkNote, setLinkNote] = useState<string | null>(null);

  const run = async (action: Action) => {
    setBusy(true);
    setLinkNote(null);
    setLinkExplanation(null);
    try {
      const result = await api.runAction(action, lang);
      setOutcome(result);
      if (result.outcome.status === "link-missing") {
        setLinkExplanation((await api.managerLink(lang)).explanation);
      }
    } catch (error: unknown) {
      setOutcome({ outcome: { status: "failed" }, message: String(error) });
    } finally {
      setBusy(false);
      linkChanged();
    }
  };

  const installLink = async () => {
    setBusy(true);
    try {
      setLinkNote(await api.installManagerLink(lang));
      setOutcome(null);
      setLinkExplanation(null);
    } catch (error: unknown) {
      setLinkNote(String(error));
    } finally {
      setBusy(false);
      linkChanged();
    }
  };

  return {
    busy,
    touched: outcome !== null || linkExplanation !== null || linkNote !== null,
    outcome,
    linkExplanation,
    linkNote,
    run,
    installLink,
  };
}

/** What became of an action, below the finding it belongs to. */
export function ActionResult({ state }: { state: ActionState }) {
  const { t, rescan } = useSession();
  const { outcome, linkExplanation, linkNote, busy, installLink } = state;
  // The missing link and what it means are one notice with one action.
  const merged = outcome?.outcome.status === "link-missing" && linkExplanation !== null;

  return (
    <>
      {outcome !== null && !merged && (
        <Notice
          tone={outcome.outcome.status === "started" ? "ok" : "info"}
          role="status"
          className="outcome"
        >
          <p className="outcome-text">{outcome.message}</p>
          {outcome.outcome.status === "started" && (
            <button type="button" onClick={rescan}>
              {t.rescan}
            </button>
          )}
          <LinkRepairButton status={outcome.outcome.status} busy={busy} />
        </Notice>
      )}
      {merged && outcome !== null && linkExplanation !== null && (
        <Notice
          tone="info"
          role="status"
          className="outcome"
          actions={
            <button type="button" onClick={installLink} disabled={busy}>
              {t.installLink}
            </button>
          }
        >
          <p className="outcome-text">
            {outcome.message} <InfoTip text={linkExplanation} />
          </p>
        </Notice>
      )}
      {linkNote !== null && (
        <Notice tone="info" role="status" className="outcome">
          <p className="outcome-text">{linkNote}</p>
        </Notice>
      )}
    </>
  );
}

/** A button that puts a text on the clipboard and says so. */
export function CopyButton({ text }: { text: string }) {
  const { t } = useSession();
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // Without a clipboard the command can still be selected by hand.
    }
  };
  return (
    <button type="button" className="small" onClick={copy}>
      {copied ? t.copied : t.copy}
    </button>
  );
}

/** The update or restart that `status` calls for, as a button with what became of it. */
export function LinkRepairButton({ status, busy }: { status: string; busy: boolean }) {
  const { api, lang, linkChanged } = useSession();
  const texts = toolboxTexts[lang];
  const [link, setLink] = useState<RenderedLink | null>(null);
  const [working, setWorking] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    if (status !== "unsupported") {
      return;
    }
    let live = true;
    api
      .managerLink(lang)
      .then((found) => live && setLink(found))
      .catch(() => live && setLink(null));
    return () => {
      live = false;
    };
  }, [api, lang, status]);

  const repair = link === null ? null : linkRepair(status, link);
  if (repair === null && note === null) {
    return null;
  }
  const attempt = async (work: () => Promise<string>) => {
    setWorking(true);
    try {
      setNote(await work());
    } catch (error: unknown) {
      setNote(String(error));
    } finally {
      setWorking(false);
      linkChanged();
    }
  };
  return (
    <span className="link-repair">
      {repair === "update" && (
        <button
          type="button"
          className="small"
          disabled={busy || working}
          onClick={() =>
            void attempt(async () => {
              const done = await api.installManagerLink(lang);
              // Asked again for the step that follows: the restart that loads it.
              setLink(await api.managerLink(lang).catch(() => null));
              return done;
            })
          }
        >
          {texts.updateLink}
        </button>
      )}
      {repair === "restart" && (
        <button
          type="button"
          className="small"
          title={texts.restartHint}
          disabled={busy || working}
          onClick={() =>
            void attempt(async () => {
              await api.restartManager();
              // Vortex takes a few seconds before the new extension answers.
              setLink(null);
              return texts.restartedVortex;
            })
          }
        >
          {texts.restartVortex}
        </button>
      )}
      {note !== null && <span className="aside">{note}</span>}
    </span>
  );
}
