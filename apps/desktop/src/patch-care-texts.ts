// The texts of keeping an installed patch working (ADR 0116): switched on,
// loaded last, written again when the setup changed.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface PatchCareTexts {
  /** Plugins load after the patch's own and could undo them. */
  notLast: (count: number, names: string) => string;
  loadLast: string;
  loadLastHint: string;
  /** The setup changed since the patch was written. */
  stale: string;
  staleAdded: (count: number) => string;
  staleRemoved: (count: number) => string;
  staleMoved: (count: number) => string;
  staleMod: (name: string, was: string | null, now: string | null) => string;
  writeAgain: string;
  writeAgainHint: string;
}

const list = (names: string[]) =>
  names.length > 3 ? `${names.slice(0, 3).join(", ")} …` : names.join(", ");

const en: PatchCareTexts = {
  notLast: (count, names) =>
    `${count === 1 ? "1 plugin loads" : `${count} plugins load`} after this patch's own (${names}). What they change in the same places would undo the patch's moves and repaired paths.`,
  loadLast: "Load the patch last",
  loadLastHint:
    "Vortex gets rules to load the patch's plugins after every other plugin, except those that DynDOLOD and similar tools made from the whole load order, and sorts again. You can remove the rules in Vortex's plugin list.",
  stale: "Your setup changed since this patch was written:",
  staleAdded: (count) => (count === 1 ? "1 plugin added" : `${count} plugins added`),
  staleRemoved: (count) => (count === 1 ? "1 plugin gone" : `${count} plugins gone`),
  staleMoved: (count) =>
    count === 1 ? "1 plugin loads elsewhere" : `${count} plugins load elsewhere`,
  staleMod: (name, was, now) =>
    now === null
      ? `${name} is gone`
      : `${name} is now ${now}${was === null ? "" : ` (was ${was})`}`,
  writeAgain: "Write it again",
  writeAgainHint:
    "Its plugins copy what the game had when it was written; written again, they start from your setup as it is now. Your decisions stay as they are.",
};

const de: PatchCareTexts = {
  notLast: (count, names) =>
    `${count === 1 ? "1 Plugin lädt" : `${count} Plugins laden`} nach den Plugins dieses Patches (${names}). Was sie an denselben Stellen ändern, würde die Verschiebungen und reparierten Wege des Patches rückgängig machen.`,
  loadLast: "Patch zuletzt laden",
  loadLastHint:
    "Vortex bekommt Regeln, die Plugins des Patches nach jedem anderen Plugin zu laden, außer denen, die DynDOLOD und ähnliche Werkzeuge aus der ganzen Ladereihenfolge gemacht haben, und sortiert neu. Die Regeln kannst du in Vortex' Plugin-Liste wieder entfernen.",
  stale: "Dein Setup hat sich geändert, seit dieser Patch geschrieben wurde:",
  staleAdded: (count) => (count === 1 ? "1 Plugin dazugekommen" : `${count} Plugins dazugekommen`),
  staleRemoved: (count) => (count === 1 ? "1 Plugin weg" : `${count} Plugins weg`),
  staleMoved: (count) =>
    count === 1 ? "1 Plugin lädt an anderer Stelle" : `${count} Plugins laden an anderer Stelle`,
  staleMod: (name, was, now) =>
    now === null
      ? `${name} ist weg`
      : `${name} ist jetzt ${now}${was === null ? "" : ` (war ${was})`}`,
  writeAgain: "Neu schreiben",
  writeAgainHint:
    "Seine Plugins kopieren, was das Spiel beim Schreiben hatte; neu geschrieben, gehen sie von deinem Setup aus, wie es jetzt ist. Deine Entscheidungen bleiben, wie sie sind.",
};

export const patchCareTexts: Record<Lang, PatchCareTexts> = { en, de };

/** The texts in the window's language. */
export function usePatchCareTexts(): PatchCareTexts {
  return patchCareTexts[useSession().lang];
}

/** Up to three names, then an ellipsis. */
export const someNames = list;
