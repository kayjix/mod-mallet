// Texts of the page of paths between mods (ADR 0093, 0097): kept apart
// from `i18n.ts`, as every page of that plan does.

import type { Lang } from "./i18n";
import type { LostCounts } from "./paths-between";

/** Why a mesh is not repaired, by the reason's type (`PathFixRefusal`). */
type Reasons = Record<
  | "unsupported-game"
  | "not-read"
  | "nothing-lost"
  | "independent"
  | "no-base"
  | "winner-changed"
  | "override-changes-paths"
  | "links-would-break"
  | "repaired-over-hidden"
  | "not-copied"
  | "same-place"
  | "blocked"
  | "objects-not-read"
  | "not-joined"
  | "too-large"
  | "restores-nothing"
  | "would-lose"
  | "neighbour-taken"
  | "setup-changed",
  string
>;

/** A lost place's sort, for words: a door, a seat or bed or work place, a spot. */
export type LostSort = "door" | "furniture" | "spot";

export interface PathsBetweenTexts {
  /** The page in the sidebar. */
  nav: string;
  /** Nothing to show. */
  empty: string;
  /** The lists, for a screen reader, and their headings. */
  listLabel: string;
  worksHint: string;
  /** Near a named place of the map. */
  near: (name: string) => string;
  /** What is lost, in one line. */
  lostLine: (counts: LostCounts, doorsCutOff: number) => string;
  /** Who breaks whose paths, in a row of the list. */
  over: (winner: string, loser: string) => string;
  /** The state, as a chip. */
  chipRepairable: string;
  chosenRepair: string;
  chosenLeave: string;
  /** The place's paths are laid anew in the patch: the region is kept as its repair. */
  chosenLaid: string;
  chipPatch: string;
  /** The scan found a repair without looking at what stands there; the full check runs when the place is opened. */
  chipMaybe: string;
  chipMaybeHint: string;
  /** Mod Mallet's installed plugin of paths repairs it. */
  chipRepaired: string;
  /** What the game does now. */
  cause: (winner: string, loser: string) => string;
  /** The problem of a place in one short line; the cause is its tooltip. */
  replaced: (winner: string, loser: string) => string;
  /** What can be done, in one short line; the long sentence is its tooltip. */
  takeBackShort: (loser: string) => string;
  graftShort: (loser: string) => string;
  doorsShort: (count: number) => string;
  repairedShort: (loser: string) => string;
  /** One lost place: how, and what. */
  lostItem: (how: "door-unused" | "cut-off" | "gone", what: string, count: number) => string;
  /** A place without a name a player reads, by its sort. */
  someThing: Record<LostSort, string>;
  /** A name in quotation marks. */
  quoted: (name: string) => string;
  /** Doors cut off where the paths around were not read. */
  nowDoors: (count: number, loser: string) => string;
  /** The panel of a mesh that still works, that is repaired, that was not checked. */
  worksPanel: (winner: string, loser: string) => string;
  repairedPanel: (plugin: string, loser: string) => string;
  uncheckedPanel: string;
  nothingToDo: string;
  /** While the engine checks. */
  checking: string;
  failed: string;
  /** Pick a place in the list. */
  pick: string;
  /** The repair that would be made. */
  takeBack: (loser: string, winner: string) => string;
  keptOut: (count: number, winner: string) => string;
  doors: (count: number, loser: string, winner: string) => string;
  /** The graft: the loser's own paths added to the winner's. */
  graft: (loser: string, winner: string) => string;
  graftDetails: (triangles: number, restored: number, doors: number) => string;
  graftLeftOut: (count: number, loser: string) => string;
  graftNeighbours: (count: number) => string;
  /** Places the graft would cost. */
  lose: (count: number) => string;
  /** The colours of the view. */
  legendRemoved: (winner: string) => string;
  legendAdded: (loser: string) => string;
  legendDoors: string;
  legendLost: string;
  /** The same where a move took some of the lost places to where characters reach them. */
  legendLostMoved: (reached: number) => string;
  /** What happens to the doors with the repair. */
  doorThrough: (name: string) => string;
  doorStill: (name: string) => string;
  /** A short mark on a door characters reach only by swimming, with its hint. */
  swimmingMark: string;
  swimmingHint: string;
  /** A door without a name. */
  aDoor: string;
  /** A place characters walked to that the loser's paths no longer reach. */
  gone: (what: string, loser: string) => string;
  /** Nothing else changes for the places around. */
  nothingElse: string;
  /** Why Mod Mallet does not repair it here. */
  notRepaired: string;
  reasons: Reasons;
  /** What to do instead, where Mod Mallet does not repair it. */
  nextPatch: (winner: string, loser: string) => string;
  nextLater: string;
  /** Opens the view below on the paths, with the doors lost offered to the path tools (ADR 0098). */
  fixByHand: string;
  /** Several mods changed it independently. */
  independent: (losers: string[]) => string;
  /** Links that would break. */
  links: (count: number) => string;
  /** The buttons. */
  repair: string;
  leave: string;
  undecide: string;
  /** Said once decided. */
  decidedLeave: string;
  /**
   * Once the repair is chosen: where it is kept (`patch` the patch's name,
   * null where none is known), that nothing changes in the game yet, and
   * what the view keeps showing.
   */
  repairKept: (patch: string | null, edited: boolean) => string;
  repairNotYet: string;
  /** A repair that comes from a patch somebody else made, loaded here. */
  repairKeptForeign: (patch: string) => string;
  repairForeignNotYet: string;
  /** Opens the patch page at this repair, to write and install the patch. */
  writePatch: string;
  writePatchHint: string;
  /** Where in the game. */
  inGame: string;
  /** The head of a card once its repair is chosen. */
  repairedHead: (foreignPatch: string | null) => string;
  /** The quiet link from a repaired card to its patch. */
  seePatch: string;
  /** Opens and closes the rest of a long sentence. */
  /** The line that lists every lost thing of a place. */
  allProblems: (count: number) => string;
  /** The filter chips above the list. */
  filterLabel: string;
  filters: Record<"broken" | "stacked" | "unlaid" | "repaired" | "unchecked" | "works", string>;
  /** The switch of the view, and its two sides. */
  viewLabel: string;
  viewGame: string;
  viewRepair: string;
  viewGameHint: string;
  viewRepairHint: string;
  /** The eye of the bar: what it does while the repair is drawn, and while it is not. */
  eyeHide: string;
  eyeShow: string;
  /** The tooltip of the repair's legend entry. */
  legendRepairHint: string;
  /** Details of the repair the check found, folded. */
  repairDetails: string;
  /** Where nothing is repaired safely, in one sentence. */
  cannotRepair: string;
  /** The tooltip of the console command. */
  copyHint: string;
  /** A finding's way to this page. */
  openFromTask: string;
  /** The chip of a place whose full check found a safe repair. */
  chipSuggested: string;
  chipSuggestedHint: string;
  /** The chip of a repair the scan read back and found holding. */
  chipRepairedHint: string;
  /** The chip of a repair the scan read back and found holding only in part. */
  chipRepairedPart: string;
  /** The chip of a repair the scan could not read back. */
  chipRepairedUnproven: string;
  repairedProven: string;
  repairedStill: string;
  repairedUnchecked: string;
  /** Above a repair the check found safe. */
  suggested: string;
  /** How many doors go onto the piece of path that now lies where the old one lay. */
  doorsMoved: (count: number) => string;
  /** How many of the lost places a repair reaches again. */
  restoresLine: (restored: number, lost: number) => string;
  /** What reading the written patch back proved. */
  proofProven: (restored: number, still: number) => string;
  /** Why reading the written patch back did not prove the repair. */
  proofFailed: (
    why: "not-written" | "not-as-planned" | "not-checked" | "loses" | "nothing",
    count: number,
  ) => string;
  allButton: (count: number) => string;
  allHint: string;
  allChecking: string;
  allHeading: string;
  allIntro: string;
  allKind: Record<"take-back" | "graft" | "doors" | "build", string>;
  /** The places to build paths for (ADR 0118), a group of the list of their own. */
  allBuildHeading: (count: number) => string;
  allBuildHint: string;
  /** The button where nothing is safe to repair but places to build paths for are listed. */
  allBuildButton: (count: number) => string;
  allRestores: (restored: number, lost: number) => string;
  /** An offer that writes the same paths as the one at `place`. */
  allShares: (place: string) => string;
  allLookFirst: string;
  allLook: string;
  allKeep: (count: number, patch: string | null) => string;
  allCancel: string;
  allKept: (count: number, patch: string | null) => string;
}

const en: PathsBetweenTexts = {
  nav: "Paths",
  empty: "No mod undoes the paths of another here. Characters walk where the mods meant them to.",
  listLabel: "Places where one mod replaces the paths of another",
  worksHint:
    "Another mod’s paths are used in these places, but characters still reach every door, bed and place. Nothing to do.",
  near: (name) => `near ${name}`,
  lostLine: (counts, doorsCutOff) => {
    const parts: string[] = [];
    if (counts.doors > 0) {
      parts.push(counts.doors === 1 ? "1 door" : `${counts.doors} doors`);
    }
    if (counts.furniture > 0) {
      parts.push(
        counts.furniture === 1
          ? "1 seat, bed or work place"
          : `${counts.furniture} seats, beds or work places`,
      );
    }
    if (counts.spots > 0) {
      parts.push(counts.spots === 1 ? "1 spot" : `${counts.spots} spots`);
    }
    if (parts.length === 0 && doorsCutOff > 0) {
      parts.push(doorsCutOff === 1 ? "1 door" : `${doorsCutOff} doors`);
    }
    return parts.length === 0 ? "" : `Lost: ${parts.join(", ")}`;
  },
  over: (winner, loser) => `${winner} over ${loser}`,
  replaced: (winner, loser) => `${winner} replaces ${loser}’s paths`,
  takeBackShort: (loser) => `Repair: bring back ${loser}’s paths`,
  graftShort: (loser) => `Repair: graft ${loser}’s paths in`,
  doorsShort: (count) =>
    count === 1 ? "Repair: connect 1 door again" : `Repair: connect ${count} doors again`,
  repairedShort: (loser) => `Repaired: ${loser}’s paths are back`,
  chipRepairable: "Can be repaired",
  chosenRepair: "Repair chosen",
  chosenLeave: "Accepted",
  chosenLaid: "Laid anew",
  chipPatch: "Needs a patch",
  chipMaybe: "May be repairable",
  chipMaybeHint:
    "The scan found a repair without looking at what stands there. Open the place: Mod Mallet then checks it with every object around and says whether it can be repaired.",
  chipRepaired: "Repaired",
  cause: (winner, loser) =>
    `${loser} changed the paths characters walk on here. ${winner} replaces them with its own version, made without ${loser}, and the game uses only that one.`,
  lostItem: (how, what, count) => {
    const times = count > 1 ? ` (${count}×)` : "";
    switch (how) {
      case "door-unused":
        return `Characters no longer walk through ${what}${times}.`;
      case "cut-off":
        return `No way leads to ${what}${times} any more.`;
      case "gone":
        return `The ground in front of ${what}${times} is gone: characters can no longer get to it.`;
    }
  },
  someThing: {
    door: "a door",
    furniture: "a seat, bed or work place",
    spot: "a spot where people stand",
  },
  quoted: (name) => `“${name}”`,
  nowDoors: (count, loser) =>
    count === 1
      ? `Characters can no longer use 1 door ${loser} added. Only you can still open it.`
      : `Characters can no longer use ${count} doors ${loser} added. Only you can still open them.`,
  worksPanel: (winner, loser) =>
    `${winner} replaces ${loser}’s paths here, but characters still reach every door, bed and place they reached with ${loser}’s.`,
  repairedPanel: (plugin, loser) =>
    `Your patch’s plugin of paths, ${plugin}, brings ${loser}’s paths back here.`,
  uncheckedPanel:
    "Mod Mallet could not follow the paths here, so it cannot tell whether anything is lost.",
  nothingToDo: "Nothing to do.",
  checking: "Mod Mallet checks whether this can be repaired safely…",
  failed: "This place could not be read.",
  pick: "Open a place in the list to see it here.",
  takeBack: (loser, winner) =>
    `Repair: bring back ${loser}’s paths. ${winner} only carries the game’s paths here, unchanged, so nothing of ${winner} is lost.`,
  keptOut: (count, winner) =>
    count === 1
      ? `1 door ${winner} took out of the paths stays out.`
      : `${count} doors ${winner} took out of the paths stay out.`,
  doors: (count, loser, winner) =>
    count === 1
      ? `Repair: connect 1 door of ${loser} to ${winner}’s paths again. Nothing else changes.`
      : `Repair: connect ${count} doors of ${loser} to ${winner}’s paths again. Nothing else changes.`,
  graft: (loser, winner) =>
    `Repair: graft ${loser}’s paths into ${winner}’s. Where ${winner} has no paths, ${loser}’s come back and are joined to ${winner}’s; ${winner}’s own paths stay as they are.`,
  graftDetails: (triangles, restored, doors) =>
    `${[
      triangles === 1 ? "1 piece of path is added" : `${triangles} pieces of path are added`,
      restored === 1
        ? "1 lost place is reached again"
        : `${restored} lost places are reached again`,
      ...(doors > 0 ? [doors === 1 ? "1 door comes along" : `${doors} doors come along`] : []),
    ].join(", ")}.`,
  graftLeftOut: (count, loser) =>
    count === 1
      ? `1 piece of ${loser}’s paths is left out: where the other mod has paths of its own, something now stands, or it would lead nowhere.`
      : `${count} pieces of ${loser}’s paths are left out: where the other mod has paths of its own, something now stands, or they would lead nowhere.`,
  graftNeighbours: (count) =>
    count === 1
      ? "The paths of 1 place next to it change too, so that they still join."
      : `The paths of ${count} places next to it change too, so that they still join.`,
  lose: (count) => (count === 1 ? "(1 place)" : `(${count} places)`),
  legendRemoved: (winner) => `${winner}’s paths the repair takes away`,
  legendAdded: (loser) => `${loser}’s paths it brings back`,
  legendDoors: "Where characters step through the door",
  legendLost: "What is lost",
  legendLostMoved: (reached) =>
    reached === 1
      ? "What is lost (1 place is reached again where it was moved to)"
      : `What is lost (${reached} places are reached again where they were moved to)`,
  doorThrough: (name) => `Characters reach the door ${name} again and walk through it.`,
  doorStill: (name) => `Characters still do not use the door ${name}.`,
  swimmingMark: "only by swimming",
  swimmingHint: "The way there leads through water: characters swim, which counts as reaching it.",
  aDoor: "without a name",
  gone: (what, loser) =>
    `${capital(what)} is no longer on the paths: ${loser} took the paths there away, probably for something it built.`,
  nothingElse: "Characters still reach every other place they go to nearby.",
  notRepaired: "Mod Mallet cannot repair this safely:",
  reasons: {
    "unsupported-game": "Mod Mallet writes plugins only for Skyrim Special Edition and Enderal.",
    "not-read": "The paths of this place could not be read.",
    "nothing-lost": "the paths the game uses already have what the other mod changed.",
    independent: "several mods changed these paths without each other.",
    "no-base": "Mod Mallet found no version of these paths that both mods were made from.",
    "winner-changed":
      "both mods changed these paths, each in its own way, and joining them means deciding what stands where.",
    "override-changes-paths":
      "the later mod really changes the paths there, and bringing the earlier mod’s paths back would undo what it built.",
    "setup-changed":
      "the setup changed since this repair was chosen, and it no longer fits the paths as they are now. Choose it again.",
    "links-would-break":
      "the other mod’s paths would no longer join the paths of the places around.",
    "repaired-over-hidden":
      "your patch already repairs these paths around something it hides; that repair is kept.",
    "not-copied": "the place cannot be copied into a plugin.",
    "same-place":
      "both mods laid the paths of the same spot, each in its own way, and joining them means deciding what stands where.",
    blocked: "the other mod’s paths lie where things of other mods now stand.",
    "objects-not-read":
      "Mod Mallet could not read everything that stands around the other mod’s paths, so it cannot tell whether they would run through something.",
    "not-joined": "the other mod’s paths would not meet the paths the game uses anywhere.",
    "too-large": "the paths would get more pieces than the game can count.",
    "restores-nothing":
      "with the other mod’s paths grafted in or its doors connected again, characters would still not reach what is lost.",
    "would-lose": "the repair would cost characters places they reach today",
    "neighbour-taken":
      "your patch already changes the paths next to it in another repair; that repair is kept.",
  },
  nextPatch: (winner, loser) =>
    `Look on the pages of ${loser} and ${winner} for a patch that makes them work together, and install it. The next scan shows whether it helped.`,
  nextLater:
    "Or mend the paths here yourself: pick pieces of path in the view and connect them, block them, fill a gap or attach a door.",
  fixByHand: "Fix with the path tools",
  independent: (losers) => `They are: ${list(losers)}.`,
  links: (count) =>
    count === 1
      ? "1 join to the paths around would break."
      : `${count} joins to the paths around would break.`,
  repair: "Repair",
  leave: "Accept as it is",
  undecide: "Decide again",
  decidedLeave: "Accepted: left as the game has it.",
  repairKept: (patch, edited) =>
    patch === null
      ? "Repair chosen. It is kept in the patch you are editing."
      : edited
        ? `Repair chosen. It is kept in the patch “${patch}”, the one you are editing.`
        : `Repair chosen. It is kept in your patch “${patch}”.`,
  repairKeptForeign: (patch) => `Repair chosen in the patch “${patch}”, which you loaded.`,
  repairForeignNotYet:
    "It reaches the game with that patch once it is written and installed. “Decide again” unticks it there, and you decide this place yourself.",
  repairNotYet:
    "Nothing changes in the game yet: the paths come back when you write the patch and install it, on the patch page.",
  writePatch: "Write the patch",
  writePatchHint: "Opens the patch page at this repair, where the patch is written and installed.",
  inGame: "To see it in the game, open the console with ~ and enter:",
  repairedHead: (foreignPatch) =>
    foreignPatch === null
      ? "Repaired: comes into the game with the patch"
      : `Repaired: comes into the game with the patch “${foreignPatch}”`,
  seePatch: "In the patch",
  allProblems: (count) => `All problems (${count})`,
  filterLabel: "Show",
  filters: {
    broken: "Broken",
    stacked: "Laid over each other",
    unlaid: "Without paths",
    repaired: "Repaired",
    unchecked: "Not checked",
    works: "Still working",
  },
  viewLabel: "What the view shows",
  viewGame: "As in the game now",
  viewRepair: "With the repair",
  viewGameHint:
    "Shows the place as the game has it today: its own paths and objects, without the repair and without the patch.",
  viewRepairHint:
    "Shows the place as the patch makes it: with the repair, hidden objects gone, moved ones at their new spot.",
  eyeHide: "Hide the repair: shows the place as the game has it today",
  eyeShow: "Show the repair again",
  legendRepairHint: "Click to keep it lit.",
  repairDetails: "Details of the repair",
  cannotRepair: "Mod Mallet cannot repair this safely.",
  copyHint: "To see it in the game, open the console with ~ and enter this.",
  openFromTask: "Look at the paths",
  chipSuggested: "Repair suggested",
  chipSuggestedHint:
    "Mod Mallet checked this place with everything that stands there: a repair brings something lost back and costs characters nothing. Open the place to see it.",
  chipRepairedHint:
    "The scan read the repair back: characters reach everything the other mod’s paths led them to.",
  chipRepairedPart: "Repaired in part",
  chipRepairedUnproven: "Repaired, not checked",
  repairedProven:
    "The scan read the repair back: characters reach every door, bed and place the other mod’s paths led them to.",
  repairedStill: "The scan read the repair back. These places are still lost:",
  repairedUnchecked:
    "The scan could not read the repair back, so Mod Mallet cannot tell whether it holds.",
  suggested:
    "Suggested: checked with everything that stands there, and proved on the paths around.",
  doorsMoved: (count) =>
    count === 1
      ? "1 door goes onto the piece of path that now lies where the old one lay; characters walk through it there."
      : `${count} doors go onto the pieces of path that now lie where the old ones lay; characters walk through them there.`,
  restoresLine: (restored, lost) =>
    restored === lost
      ? restored === 1
        ? "Characters reach the lost place again."
        : `Characters reach all ${restored} lost places again.`
      : `Characters reach ${restored} of the ${lost} lost places again.`,
  proofProven: (restored, still) =>
    `Read back from the written patch: characters reach ${
      restored === 1 ? "1 lost place" : `${restored} lost places`
    } again${still === 0 ? "" : still === 1 ? " (1 stays lost)" : ` (${still} stay lost)`}, and nothing they reach today is lost.`,
  proofFailed: (why, count) => {
    switch (why) {
      case "not-written":
        return "Read back from the written patch: this repair is not in it. The patch page says why.";
      case "not-as-planned":
        return "Read back from the written patch: the paths did not come out as planned, so the repair was left out.";
      case "not-checked":
        return "Read back from the written patch: the paths came out as planned, but Mod Mallet could not check whether characters reach the lost places again.";
      case "loses":
        return count === 1
          ? "Read back from the written patch: the repair would cost characters 1 place they reach today. Decide again."
          : `Read back from the written patch: the repair would cost characters ${count} places they reach today. Decide again.`;
      case "nothing":
        return "Read back from the written patch: characters still reach nothing that is lost here.";
    }
  },
  allButton: (count) =>
    count === 1 ? "Repair the 1 safe place" : `Repair all ${count} safe places`,
  allHint:
    "Lists every repair Mod Mallet checked and found safe, to keep in your patch with one click.",
  allChecking: "Mod Mallet checks every broken place for a safe repair…",
  allHeading: "Repair all safe places",
  allIntro:
    "Each repair below was checked with everything that stands there and proved on the paths around: characters reach something lost again and lose nothing they reach today. Untick what you would rather look at first.",
  allKind: {
    "take-back": "bring the paths back",
    graft: "graft the paths in",
    doors: "connect doors again",
    build: "build paths",
  },
  allBuildHeading: (count) =>
    count === 1 ? "Build paths: 1 place" : `Build paths: the ${count} largest places`,
  allBuildHint:
    "Here mods placed things without paths, or paths could not be repaired. Mod Mallet builds paths for each place ahead and rates the result good, okay or experimental. Good ones are ticked, the others you look at first. What you tick is built again and checked when the patch is written.",
  allBuildButton: (count) =>
    count === 1
      ? "Look at 1 place to build paths for"
      : `Look at ${count} places to build paths for`,
  allRestores: (restored, lost) =>
    restored === lost
      ? restored === 1
        ? "reaches the lost place again"
        : `reaches all ${restored} lost places again`
      : `reaches ${restored} of ${lost} lost places again`,
  allShares: (place) =>
    `Changes the same paths as the repair at ${place}: only one of the two can go into a patch.`,
  allLookFirst: "Look at it first: the check could not name a lost place it brings back.",
  allLook: "Look at it",
  allKeep: (count, patch) => {
    const what = count === 1 ? "1 repair" : `${count} repairs`;
    return patch === null ? `Keep ${what} in the patch` : `Keep ${what} in “${patch}”`;
  },
  allCancel: "Cancel",
  allKept: (count, patch) =>
    `${count === 1 ? "1 repair" : `${count} repairs`} kept in ${
      patch === null ? "the patch" : `“${patch}”`
    }. Nothing changes in the game until you write the patch and install it.`,
};

const de: PathsBetweenTexts = {
  nav: "Wege",
  empty:
    "Keine Mod macht hier die Wege einer anderen rückgängig. Figuren gehen, wo die Mods es wollen.",
  listLabel: "Orte, an denen eine Mod die Wege einer anderen ersetzt",
  worksHint:
    "An diesen Orten gelten die Wege einer anderen Mod, aber Figuren erreichen weiter jede Tür, jedes Bett und jeden Ort. Nichts zu tun.",
  near: (name) => `bei ${name}`,
  lostLine: (counts, doorsCutOff) => {
    const parts: string[] = [];
    if (counts.doors > 0) {
      parts.push(counts.doors === 1 ? "1 Tür" : `${counts.doors} Türen`);
    }
    if (counts.furniture > 0) {
      parts.push(
        counts.furniture === 1
          ? "1 Sitz, Bett oder Arbeitsplatz"
          : `${counts.furniture} Sitze, Betten oder Arbeitsplätze`,
      );
    }
    if (counts.spots > 0) {
      parts.push(counts.spots === 1 ? "1 Stelle" : `${counts.spots} Stellen`);
    }
    if (parts.length === 0 && doorsCutOff > 0) {
      parts.push(doorsCutOff === 1 ? "1 Tür" : `${doorsCutOff} Türen`);
    }
    return parts.length === 0 ? "" : `Verloren: ${parts.join(", ")}`;
  },
  over: (winner, loser) => `${winner} über ${loser}`,
  replaced: (winner, loser) => `${winner} ersetzt die Wege von ${loser}`,
  takeBackShort: (loser) => `Reparatur: Wege von ${loser} zurückholen`,
  graftShort: (loser) => `Reparatur: Wege von ${loser} einfügen`,
  doorsShort: (count) =>
    count === 1
      ? "Reparatur: 1 Tür wieder anschließen"
      : `Reparatur: ${count} Türen wieder anschließen`,
  repairedShort: (loser) => `Repariert: Wege von ${loser} sind zurück`,
  chipRepairable: "Reparierbar",
  chosenRepair: "Reparatur gewählt",
  chosenLeave: "Hingenommen",
  chosenLaid: "Neu gelegt",
  chipPatch: "Braucht einen Patch",
  chipMaybe: "Vielleicht reparierbar",
  chipMaybeHint:
    "Der Scan hat eine Reparatur gefunden, ohne anzusehen, was dort steht. Öffne den Ort: Dann prüft Mod Mallet sie mit allen Objekten ringsum und sagt, ob sie sich reparieren lässt.",
  chipRepaired: "Repariert",
  cause: (winner, loser) =>
    `${loser} hat hier die Wege geändert, auf denen Figuren laufen. ${winner} ersetzt sie durch eine eigene Fassung, die ohne ${loser} gemacht wurde, und das Spiel nutzt nur diese.`,
  lostItem: (how, what, count) => {
    const times = count > 1 ? ` (${count}×)` : "";
    switch (how) {
      case "door-unused":
        return `Figuren gehen nicht mehr durch ${what}${times}.`;
      case "cut-off":
        return `Kein Weg führt mehr zu ${dative(what)}${times}.`;
      case "gone":
        return `Der Boden vor ${dative(what)}${times} fehlt: Figuren kommen nicht mehr heran.`;
    }
  },
  someThing: {
    door: "eine Tür",
    furniture: "einen Sitz, ein Bett oder einen Arbeitsplatz",
    spot: "eine Stelle, an der Leute stehen",
  },
  quoted: (name) => `„${name}“`,
  nowDoors: (count, loser) =>
    count === 1
      ? `Figuren können 1 Tür, die ${loser} hinzufügt, nicht mehr benutzen. Nur du kannst sie noch öffnen.`
      : `Figuren können ${count} Türen, die ${loser} hinzufügt, nicht mehr benutzen. Nur du kannst sie noch öffnen.`,
  worksPanel: (winner, loser) =>
    `${winner} ersetzt hier die Wege von ${loser}, aber Figuren erreichen weiter jede Tür, jedes Bett und jeden Ort, die sie mit den Wegen von ${loser} erreicht haben.`,
  repairedPanel: (plugin, loser) =>
    `Das Wege-Plugin deines Patches, ${plugin}, holt hier die Wege von ${loser} zurück.`,
  uncheckedPanel:
    "Mod Mallet konnte den Wegen hier nicht folgen und kann daher nicht sagen, ob etwas verloren ist.",
  nothingToDo: "Nichts zu tun.",
  checking: "Mod Mallet prüft, ob sich das sicher reparieren lässt …",
  failed: "Dieser Ort ließ sich nicht lesen.",
  pick: "Öffne einen Ort in der Liste, um ihn hier zu sehen.",
  takeBack: (loser, winner) =>
    `Reparatur: die Wege von ${loser} zurückholen. ${winner} bringt hier nur die Wege des Spiels mit, unverändert, deshalb geht von ${winner} nichts verloren.`,
  keptOut: (count, winner) =>
    count === 1
      ? `1 Tür, die ${winner} aus den Wegen genommen hat, bleibt draußen.`
      : `${count} Türen, die ${winner} aus den Wegen genommen hat, bleiben draußen.`,
  doors: (count, loser, winner) =>
    count === 1
      ? `Reparatur: 1 Tür von ${loser} wieder an die Wege von ${winner} anschließen. Sonst ändert sich nichts.`
      : `Reparatur: ${count} Türen von ${loser} wieder an die Wege von ${winner} anschließen. Sonst ändert sich nichts.`,
  graft: (loser, winner) =>
    `Reparatur: die Wege von ${loser} in die von ${winner} einsetzen. Wo ${winner} keine Wege hat, kommen die von ${loser} zurück und werden an die von ${winner} angeschlossen; die eigenen Wege von ${winner} bleiben, wie sie sind.`,
  graftDetails: (triangles, restored, doors) =>
    `${[
      triangles === 1 ? "1 Wegstück kommt hinzu" : `${triangles} Wegstücke kommen hinzu`,
      restored === 1
        ? "1 verlorener Ort wird wieder erreicht"
        : `${restored} verlorene Orte werden wieder erreicht`,
      ...(doors > 0 ? [doors === 1 ? "1 Tür kommt mit" : `${doors} Türen kommen mit`] : []),
    ].join(", ")}.`,
  graftLeftOut: (count, loser) =>
    count === 1
      ? `1 Wegstück von ${loser} bleibt draußen: wo die andere Mod eigene Wege hat, jetzt etwas steht oder es nirgends hinführen würde.`
      : `${count} Wegstücke von ${loser} bleiben draußen: wo die andere Mod eigene Wege hat, jetzt etwas steht oder sie nirgends hinführen würden.`,
  graftNeighbours: (count) =>
    count === 1
      ? "Die Wege von 1 Ort daneben ändern sich mit, damit sie weiter anschließen."
      : `Die Wege von ${count} Orten daneben ändern sich mit, damit sie weiter anschließen.`,
  lose: (count) => (count === 1 ? "(1 Ort)" : `(${count} Orte)`),
  legendRemoved: (winner) => `Wege von ${winner}, die die Reparatur wegnimmt`,
  legendAdded: (loser) => `Wege von ${loser}, die sie zurückholt`,
  legendDoors: "Wo Figuren durch die Tür gehen",
  legendLost: "Was verloren ist",
  legendLostMoved: (reached) =>
    reached === 1
      ? "Was verloren ist (1 Ort wird dort, wohin er verschoben wurde, wieder erreicht)"
      : `Was verloren ist (${reached} Orte werden dort, wohin sie verschoben wurden, wieder erreicht)`,
  doorThrough: (name) => `Figuren erreichen die Tür ${name} wieder und gehen hindurch.`,
  doorStill: (name) => `Figuren benutzen die Tür ${name} weiterhin nicht.`,
  swimmingMark: "nur schwimmend",
  swimmingHint: "Der Weg dorthin führt durch Wasser: Figuren schwimmen, das zählt als erreicht.",
  aDoor: "ohne Namen",
  gone: (what, loser) =>
    `${capital(what)} liegt nicht mehr auf den Wegen: ${loser} hat die Wege dort weggenommen, wohl für etwas, das es dort baut.`,
  nothingElse: "Figuren erreichen weiter alle anderen Orte in der Nähe, zu denen sie gehen.",
  notRepaired: "Mod Mallet kann das nicht sicher reparieren:",
  reasons: {
    "unsupported-game": "Mod Mallet schreibt Plugins nur für Skyrim Special Edition und Enderal.",
    "not-read": "Die Wege dieses Orts ließen sich nicht lesen.",
    "nothing-lost": "Die Wege, die das Spiel nutzt, haben schon, was die andere Mod geändert hat.",
    independent: "Mehrere Mods haben diese Wege ohne einander geändert.",
    "no-base": "Mod Mallet hat keine Fassung dieser Wege gefunden, von der beide Mods ausgehen.",
    "winner-changed":
      "Beide Mods haben diese Wege geändert, jede auf ihre Art, und sie zusammenzuführen heißt zu entscheiden, was wo steht.",
    "override-changes-paths":
      "Die spätere Mod verändert die Wege dort wirklich, und die früheren Wege zurückzuholen würde zunichtemachen, was sie gebaut hat.",
    "setup-changed":
      "Die Einrichtung hat sich geändert, seit diese Reparatur gewählt wurde, und sie passt nicht mehr zu den Wegen, wie sie jetzt sind. Wähle sie noch einmal.",
    "links-would-break":
      "Die Wege der anderen Mod würden nicht mehr an die Wege der Orte ringsum anschließen.",
    "repaired-over-hidden":
      "Dein Patch repariert diese Wege schon um etwas, das er versteckt; diese Reparatur bleibt.",
    "not-copied": "Der Ort lässt sich nicht in ein Plugin übernehmen.",
    "same-place":
      "Beide Mods haben die Wege derselben Stelle gelegt, jede auf ihre Art, und sie zusammenzuführen heißt zu entscheiden, was wo steht.",
    blocked: "Die Wege der anderen Mod liegen dort, wo jetzt Dinge anderer Mods stehen.",
    "objects-not-read":
      "Mod Mallet konnte nicht alles lesen, was um die Wege der anderen Mod steht, und kann deshalb nicht sagen, ob sie durch etwas hindurchführen würden.",
    "not-joined":
      "Die Wege der anderen Mod würden nirgends an die Wege stoßen, die das Spiel nutzt.",
    "too-large": "Die Wege bekämen mehr Stücke, als das Spiel zählen kann.",
    "restores-nothing":
      "Auch mit den eingesetzten Wegen oder wieder angeschlossenen Türen der anderen Mod würden Figuren nicht erreichen, was verloren ist.",
    "would-lose": "Die Reparatur würde Figuren Orte kosten, die sie heute erreichen",
    "neighbour-taken":
      "Dein Patch ändert die Wege daneben schon in einer anderen Reparatur; diese bleibt.",
  },
  nextPatch: (winner, loser) =>
    `Such auf den Seiten von ${loser} und ${winner} nach einem Patch, der beide zusammen arbeiten lässt, und installiere ihn. Der nächste Scan zeigt, ob es geholfen hat.`,
  nextLater:
    "Oder flicke die Wege hier selbst: Wähle Wegstücke in der Ansicht und verbinde sie, sperre sie, fülle eine Lücke oder schließe eine Tür an.",
  fixByHand: "Mit den Wege-Werkzeugen beheben",
  independent: (losers) => `Es sind: ${list(losers, "und")}.`,
  links: (count) =>
    count === 1
      ? "1 Anschluss an die Wege ringsum ginge verloren."
      : `${count} Anschlüsse an die Wege ringsum gingen verloren.`,
  repair: "Reparieren",
  leave: "So hinnehmen",
  undecide: "Neu entscheiden",
  decidedLeave: "Hingenommen: so gelassen, wie das Spiel es hat.",
  repairKept: (patch, edited) =>
    patch === null
      ? "Reparatur gewählt. Sie steht in dem Patch, den du bearbeitest."
      : edited
        ? `Reparatur gewählt. Sie steht im Patch „${patch}“, den du bearbeitest.`
        : `Reparatur gewählt. Sie steht in deinem Patch „${patch}“.`,
  repairKeptForeign: (patch) => `Reparatur gewählt im Patch „${patch}“, den du geladen hast.`,
  repairForeignNotYet:
    "Sie kommt mit diesem Patch ins Spiel, sobald er geschrieben und installiert ist. „Neu entscheiden“ wählt sie dort ab, und du entscheidest diesen Ort selbst.",
  repairNotYet:
    "Im Spiel ändert sich noch nichts: Die Wege kommen zurück, wenn du den Patch auf der Patch-Seite schreibst und installierst.",
  writePatch: "Patch schreiben",
  writePatchHint:
    "Öffnet die Patch-Seite bei dieser Reparatur; dort wird der Patch geschrieben und installiert.",
  inGame: "Um es im Spiel zu sehen, öffne die Konsole mit ^ und gib ein:",
  repairedHead: (foreignPatch) =>
    foreignPatch === null
      ? "Repariert: kommt mit dem Patch ins Spiel"
      : `Repariert: kommt mit dem Patch „${foreignPatch}“ ins Spiel`,
  seePatch: "Im Patch",
  allProblems: (count) => `Alle Probleme (${count})`,
  filterLabel: "Anzeigen",
  filters: {
    broken: "Kaputt",
    stacked: "Übereinander",
    unlaid: "Ohne Wege",
    repaired: "Repariert",
    unchecked: "Nicht geprüft",
    works: "Funktioniert",
  },
  viewLabel: "Was die Ansicht zeigt",
  viewGame: "So ist es im Spiel",
  viewRepair: "Mit Reparatur",
  viewGameHint:
    "Zeigt den Ort so, wie das Spiel ihn heute hat: mit seinen eigenen Wegen und Objekten, ohne Reparatur und ohne den Patch.",
  viewRepairHint:
    "Zeigt den Ort so, wie der Patch ihn macht: mit der Reparatur, versteckte Objekte weg, verschobene an ihrem neuen Platz.",
  eyeHide: "Reparatur ausblenden: zeigt den Ort so, wie das Spiel ihn heute hat",
  eyeShow: "Reparatur wieder einblenden",
  legendRepairHint: "Klick, damit sie hervorgehoben bleibt.",
  repairDetails: "Einzelheiten der Reparatur",
  cannotRepair: "Mod Mallet kann das nicht sicher reparieren.",
  copyHint: "Um es im Spiel zu sehen, öffne die Konsole mit ^ und gib das ein.",
  openFromTask: "Wege ansehen",
  chipSuggested: "Reparatur vorgeschlagen",
  chipSuggestedHint:
    "Mod Mallet hat diese Stelle mit allem geprüft, was dort steht: Eine Reparatur bringt Verlorenes zurück und kostet die Figuren nichts. Öffne die Stelle, um sie zu sehen.",
  chipRepairedHint:
    "Der Scan hat die Reparatur zurückgelesen: Die Figuren erreichen alles, wohin die Wege der anderen Mod sie geführt haben.",
  chipRepairedPart: "Teilweise repariert",
  chipRepairedUnproven: "Repariert, nicht geprüft",
  repairedProven:
    "Der Scan hat die Reparatur zurückgelesen: Die Figuren erreichen jede Tür, jedes Bett und jeden Platz, wohin die Wege der anderen Mod sie geführt haben.",
  repairedStill: "Der Scan hat die Reparatur zurückgelesen. Diese Stellen sind noch verloren:",
  repairedUnchecked:
    "Der Scan konnte die Reparatur nicht zurücklesen, darum kann Mod Mallet nicht sagen, ob sie hält.",
  suggested:
    "Vorgeschlagen: geprüft mit allem, was dort steht, und auf den Wegen ringsum bewiesen.",
  doorsMoved: (count) =>
    count === 1
      ? "1 Tür kommt auf das Wegstück, das jetzt dort liegt, wo das alte lag; die Figuren gehen dort hindurch."
      : `${count} Türen kommen auf die Wegstücke, die jetzt dort liegen, wo die alten lagen; die Figuren gehen dort hindurch.`,
  restoresLine: (restored, lost) =>
    restored === lost
      ? restored === 1
        ? "Die Figuren erreichen die verlorene Stelle wieder."
        : `Die Figuren erreichen alle ${restored} verlorenen Stellen wieder.`
      : `Die Figuren erreichen ${restored} der ${lost} verlorenen Stellen wieder.`,
  proofProven: (restored, still) =>
    `Aus dem geschriebenen Patch zurückgelesen: Die Figuren erreichen ${
      restored === 1 ? "1 verlorene Stelle" : `${restored} verlorene Stellen`
    } wieder${still === 0 ? "" : still === 1 ? " (1 bleibt verloren)" : ` (${still} bleiben verloren)`}, und nichts, was sie heute erreichen, geht verloren.`,
  proofFailed: (why, count) => {
    switch (why) {
      case "not-written":
        return "Aus dem geschriebenen Patch zurückgelesen: Diese Reparatur ist nicht darin. Die Seite des Patches sagt, warum.";
      case "not-as-planned":
        return "Aus dem geschriebenen Patch zurückgelesen: Die Wege sind nicht wie geplant herausgekommen, darum blieb die Reparatur draußen.";
      case "not-checked":
        return "Aus dem geschriebenen Patch zurückgelesen: Die Wege sind wie geplant herausgekommen, aber Mod Mallet konnte nicht prüfen, ob die Figuren die verlorenen Stellen wieder erreichen.";
      case "loses":
        return count === 1
          ? "Aus dem geschriebenen Patch zurückgelesen: Die Reparatur würde die Figuren 1 Stelle kosten, die sie heute erreichen. Entscheide neu."
          : `Aus dem geschriebenen Patch zurückgelesen: Die Reparatur würde die Figuren ${count} Stellen kosten, die sie heute erreichen. Entscheide neu.`;
      case "nothing":
        return "Aus dem geschriebenen Patch zurückgelesen: Die Figuren erreichen hier noch nichts von dem, was verloren ist.";
    }
  },
  allButton: (count) =>
    count === 1 ? "Die 1 sichere Stelle reparieren" : `Alle ${count} sicheren Stellen reparieren`,
  allHint:
    "Listet jede Reparatur, die Mod Mallet geprüft und sicher gefunden hat, um sie mit einem Klick in deinem Patch zu behalten.",
  allChecking: "Mod Mallet prüft jede kaputte Stelle auf eine sichere Reparatur…",
  allHeading: "Alle sicheren Stellen reparieren",
  allIntro:
    "Jede Reparatur hier wurde mit allem geprüft, was dort steht, und auf den Wegen ringsum bewiesen: Die Figuren erreichen Verlorenes wieder und verlieren nichts, was sie heute erreichen. Nimm den Haken weg, wo du lieber erst selbst hinsiehst.",
  allKind: {
    "take-back": "Wege zurückholen",
    graft: "Wege einfügen",
    doors: "Türen wieder anschließen",
    build: "Wege bauen",
  },
  allBuildHeading: (count) =>
    count === 1 ? "Wege bauen: 1 Ort" : `Wege bauen: die ${count} größten Orte`,
  allBuildHint:
    "Hier haben Mods Dinge ohne Wege aufgestellt, oder Wege ließen sich nicht reparieren. Mod Mallet berechnet die Wege für jeden Ort vorab und bewertet das Ergebnis als gut, ordentlich oder Versuch. Gute sind angehakt, bei den anderen siehst du zuerst hin. Was du anhakst, wird beim Schreiben des Patches neu gebaut und geprüft.",
  allBuildButton: (count) =>
    count === 1
      ? "1 Ort ansehen, um dort Wege zu bauen"
      : `${count} Orte ansehen, um dort Wege zu bauen`,
  allRestores: (restored, lost) =>
    restored === lost
      ? restored === 1
        ? "erreicht die verlorene Stelle wieder"
        : `erreicht alle ${restored} verlorenen Stellen wieder`
      : `erreicht ${restored} von ${lost} verlorenen Stellen wieder`,
  allShares: (place) =>
    `Ändert dieselben Wege wie die Reparatur bei ${place}: Nur eine der beiden passt in einen Patch.`,
  allLookFirst:
    "Sieh sie dir erst an: Die Prüfung konnte keine verlorene Stelle nennen, die sie zurückbringt.",
  allLook: "Ansehen",
  allKeep: (count, patch) => {
    const what = count === 1 ? "1 Reparatur" : `${count} Reparaturen`;
    return patch === null ? `${what} im Patch behalten` : `${what} in „${patch}“ behalten`;
  },
  allCancel: "Abbrechen",
  allKept: (count, patch) =>
    `${count === 1 ? "1 Reparatur" : `${count} Reparaturen`} in ${
      patch === null ? "dem Patch" : `„${patch}“`
    } behalten. Im Spiel ändert sich nichts, bis du den Patch schreibst und installierst.`,
};

/** Names as a list in words: "A", "A and B", "A, B and C". */
function list(names: string[], and = "and"): string {
  if (names.length <= 1) {
    return names[0] ?? "";
  }
  return `${names.slice(0, -1).join(", ")} ${and} ${names.at(-1) ?? ""}`;
}

/** The first letter in capitals. */
function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** A German object of `someThing` after "zu" or "vor": "eine Tür" as "einer Tür". */
function dative(what: string): string {
  return what
    .replace(/^eine Tür$/u, "einer Tür")
    .replace(
      /^einen Sitz, ein Bett oder einen Arbeitsplatz$/u,
      "einem Sitz, einem Bett oder einem Arbeitsplatz",
    )
    .replace(/^eine Stelle, an der Leute stehen$/u, "einer Stelle, an der Leute stehen");
}

export const pathsBetweenTexts: Record<Lang, PathsBetweenTexts> = { en, de };
