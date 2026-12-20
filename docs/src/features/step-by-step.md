# Step by step

Scope: The wizard around it (the bar of steps with its progress, the two cards of the start), the start (which patch, which mode), the guided review through installation, assets, world map, collisions and report with its questions per pair of mods and area, the automatic run and its journal, what each step says is at stake, how collisions are decided by side with pictures, and the world map step.

Decisions this book replaces as the place to read: [0050](../adr/0050-a-guided-review-through-the-homes.md), [0080](../adr/0080-collisions-decided-by-side-with-the-pictures.md), [0083](../adr/0083-step-by-step-says-what-is-at-stake.md), [0116](../adr/0116-automatic-decisions-and-patch-housekeeping.md).

Related books: [Map collisions](map-collisions.md) (what a spot, a passage and a decision are), [Working in the 3D views](3d-interaction.md), [Overview and next up](overview-and-tasks.md), [Asset collisions and the catalogue](assets-and-catalogue.md), [Decisions, patches and the plugins Mod Mallet writes](patches-and-written-plugins.md).

## What it is for

Someone who has installed a few hundred mods does not know where to start.
Step by step leads them through their setup in an order that makes sense:
is everything installed and complete, which mods bring the same files,
where on the map mods build over each other, what stays at each of those
places, and what the patch then does. They can stop at any point and carry
on later. The review owns nothing: it shows the rows of the other pages and
writes the same decisions, so what is decided here shows everywhere else,
and the other way round.

For the user this page is "fix my Skyrim". It asks first which patch the
work goes into and how to go through it: *Guided*, where the user decides
every question, grouped per pair of mods and area so that a large setup
asks a few dozen questions instead of hundreds of spots, or *Automatic*,
where Mod Mallet runs every step in order and takes what is safe, after a
warning the user accepts, and one button takes the whole run back.

## How it works now

The page is `Review.tsx`; the steps other than collisions are in
`review-steps.tsx`, the report in `review-report.tsx`. Texts are in
`review-texts.ts`, `review-step-texts.ts` and `collision-step-texts.ts`;
those of the start, the pair questions and the automatic run in
`step-modes-texts.ts`. Step by step is a wizard: the parts it is made of are in `wizard.tsx` (`WizardBar`, `ChoiceCard`, `BatchProgress`), their texts in `wizard-texts.ts` and the pictures of the pair questions in `pair-picture.tsx`.

### The start: which patch, which mode (ADR 0116)

The start is two pages of two large cards each (`wizard.tsx`), under a bar of three steps, *Patch*, *How*, *Go*, whose line fills as the user goes on. A card is a button with a large icon (Lucide), a title and one sentence; the chosen one is marked in words as well as in colour. The patch page offers *Your patch now: ‹name›* (with what it holds and where it stands, and the patch notes under it) and *Start a new patch*; a click on a card goes on. The mode page offers *Guided* and *Automatic*; a click only chooses, the sentence of the choice opens below it, and for Automatic the warning with its tick, and *Back* returns to the patch. *Fix my Skyrim* on the overview asks for this start again even in a window that went through it already, with Automatic chosen (`askForAutomatic`, `takeReviewIntent` in `review-start.tsx`); the warning has to be ticked all the same.

- **Which patch** (`PatchChoice`, `review-start.tsx`): the patch being
  edited by name, what it holds counted by its keys (spots decided, objects
  hidden by hand, objects moved, paths repaired, file choices;
  `holdingsOf`), whether it is in the game, switched off or not installed,
  and the notes of [patch housekeeping](patches-and-written-plugins.md)
  (plugins after it, a setup changed since it was written; *Write it again*
  opens the patch page): each one sentence in player words with its one
  button, the plugin names and what changed behind an ⓘ (`details` of
  `Notice`), the two gathered into "2 things need you" (`careOf` in
  `patch-care-of.ts`). *Work on «name»* keeps it; *Start a new patch*
  makes an empty one, "Fix my Skyrim", the one being edited.
- **Which mode** (`ModeChoice`): *Guided* ("Go through it with me") and
  *Automatic*. Automatic says what it takes and shows one warning sentence ("Mod Mallet
  decides for you here, and nothing it writes has been tried in the game
  yet."); behind its ⓘ: keep a save from before the run, then (1) the game may not look
  the way you want, (2) decisions taken for you may cause problems, and
  (3) the run can be taken back while a sort stays. *Start the
  automatic run* is enabled only once "I understand, and I choose to let
  Mod Mallet decide" is ticked; that click starts the run.
- The start is asked once per game per window (`startedIn`): coming back
  from another page goes straight on. The mode is remembered with the step
  (`mode` in `mallet.review.<game>`); an automatic run never starts on its
  own when the page opens. A line above the steps, "‹patch› · Guided",
  has *Change*, which asks again.

### Guided: one question per pair of mods and area

- **Pair rules.** Under the questions a tick *Remember this answer as a
  rule for this area* (on by default). Answering *Prefer X* or *Keep both*
  keeps a rule in the patch book (`pairRules`: the two mods, the mod kept
  or none, the region by the question's area key, the world and city for
  people; `pair-rules.ts`). After a new scan, a rule whose pair and area
  have open places (even one) shows in a block above the questions: *N rules
  of yours apply*, with the rule in words, the open places, *Apply* per rule,
  *Apply the rules* for all and *Forget rule*. Applying is the same careful
  function as the answer (`takeEverySuggestion` with the side given), one
  undo for all. A rule is no decision and changes nothing until applied;
  a rule whose preferred mod is no longer one of the two does not apply.
  Both the questions and the automatic run apply rules through `applyPairRules` (`pair-rules-run.ts`), so a rule means the same in both.

- **Groups** (`pairAreas`, `pair-areas.ts`): the open places of the
  collisions step by the two mods that build there (by the mod manager's
  names, so a mod's several plugins are one side; a mod's plugins against
  each other are no question) and the area: around the nearest city or
  town marker of the place's world (`areaOf`), in a world without one the
  world, and all interiors together as "inside". Only groups of at least
  two places are asked about; the largest first, six shown, then *Show N
  more*.
- **The panel** sits above the collisions step (`PairQuestions`,
  `pair-questions.tsx`), one card per pair: a snapshot of the largest place the two mods share (`pair-picture.tsx`: the Map page's own drawing of the world, zoomed on that place with the pair's places marked in the colours of their kind, drawn once the card comes near the view and not draggable; inside a building a sign with the room's name, where there is no map a sign saying so), the two mods' names each with its grade from the trouble report (`GradeChip`: fine, minor, notable, severe; a mod without an entry is fine), "around Whiterun · 23 places, 11 where both build the same", with *Prefer A
  here*, *Prefer B here*, *Decide place by place* (opens the largest place
  of the group) and *Keep both*. *Hide the questions* closes it for the
  visit.
- **An answer** for a mod runs `takeEverySuggestion` over the group's
  places with the user's side as the side to keep (`keep`, `sideOfMod`):
  the same careful rule as *Take suggestions*, so only what may go is
  hidden, and places where characters walk, only tied parts could go,
  nothing may go or stacked doors are open stay open and are listed. The
  result line (`TakenNote`) has one *Undo*. While an answer or the rules are carried out, a progress line says "Looking at place 3 of 12…" (`BatchProgress`, from `onProgress` of `takeEverySuggestion`). *Keep both* sets every open
  spot of the group to keep both (`keepBothAt`).

### Automatic (`automatic-run.tsx`, `automatic-plan.ts`)

**Fix my Skyrim, end to end.** The overview's button opens this page in
Automatic; after the warning is ticked the run goes: the mod trouble report
(a few questions, below), the run with its progress per step, the report
before and after with the health score, and the in-game check list. Every
answer is carried out inside the run, so the one *Undo this run* takes
answers and decisions back together.

**The questions before the run** (`automatic-questions.ts`, shown by
`automatic-questions.tsx`): what Mod Mallet cannot decide alone and the
user can in a moment, **at most ten on any setup** (`MAX_QUESTIONS`), by
kind and in this order, each kind with a share (`QUOTA`: 3 mods, 4 pairs,
1 game's version, 1 moving apart, 1 paths) and room a kind does not use
going to the others, pairs first:

- **Mods that make trouble** (the trouble report's grades *severe* and
  *notable*, the worst first): *Remove* (the run asks Vortex to switch the
  mod off, with the request that switches it on again as its undo; without
  the Vortex link the mod is listed as left), *Slim down* (`takeWay` with
  *trim*, the same careful function as the Mods page: its objects hidden
  where it collides, its changes to paths taken back) or *Keep* (the
  default).
- **Hard pairs**: the pairs of mods and areas (as in Guided) with at least
  two places that have no clear side, most such places first, as a card
  with the snapshot of the largest shared place: *Prefer A*, *Prefer B*,
  *Keep both*, *Decide later* (the default). An answer is kept as a pair
  rule of its region (`ruleOf`) in the patch book; the places step applies
  it with the same function Guided uses (`applyPairRules`). Pairs a rule
  already answers are not asked.
- **The game's version**: places with a suggested side where bringing back
  the game's own version of every object either mod changed
  (`passageRestores` for the game) goes beyond the safe default below.
  *Bring back* or *Leave* (default).
- **Moving apart**: for the largest open collisions outside that can be
  moved (overlap or touch, `listApartQuestions`, six asked of the engine),
  the best variant as a question only: *Move apart* records its moves,
  *Leave* is the default. A move is never recorded without the answer.
- **Paths rated okay** (below): *Build* or *Leave* (default).

Nothing is asked where nothing is open; the run then starts at once. A
question the user answered earlier is not asked again (`answered`).
*Not now* closes the list without a run. The list scrolls inside; the
buttons stay in view.

The run goes through eleven steps in the order the analysis set out, each
from the latest report and choices, and marks each *running*, *done*,
*nothing to do* or *left for you* with a line or two:

1. **Ready check**: the Vortex link installed, answering and current
   (`managerLink`), not Mod Organizer; Base Object Swapper. Without the
   link the run decides only what goes into the patch and lists every
   request it would have made ("Vortex is to be asked, and the link is not
   running").
2. **What must be solved first**: `versions.*`, `crashes.*` and an
   extender plugin that does not fit the game, listed.
3. **Clean up what is gone**: a switched-off mod still in the game (its
   `Deploy`, or `DisablePlugins` where no other plugin builds on it), and a
   load order the game rewrote (its `DisablePlugins`: Vortex agrees with the
   game). Handed over in one call, one deployment if any asked for it,
   then the run waits for the next scan.
4. **Installers** and 5. **Whole mods**: never taken; listed ("Vortex's
   installer asks you", "Keep or remove a whole mod: your call").
6. **Load order**: one `SortPlugins`. 7. **Files**: duels about faces
   alone where every finding's rule loads the same face plugin after the
   record's winner, and duels whose suggestion is "built on", each through
   `resolveDuel` without deploying, then one deployment; then the run waits
   for the scan. Other duels are listed as a matter of taste.
8. **Places**: first the user's pair rules whose pair and area have open places (`applyPairRules`; a rule is "said" by starting the run, so no separate click), then `takeEverySuggestion` over every open place left, with what was
   measured in this window (kept on disk beside it, `measured-kept.ts`, so
   a restart does not measure again); the rest is "left for you in Guided".
   `decidePlaces` (`automatic-steps.ts`) does all of it, so that a script
   can run it. **The game's version has a safe default**
   (`automaticHooks.gameVersion` = `safeGameVersion`, `game-version.ts`):
   where a place is decided for a side and that side's parts stand on, hang
   from or are set into an object of the game that the other side changed
   and swapped for another base object, that object comes back as the game
   would have it without the other mod (a `restore:` choice, as ADR 0117).
   A version that only moves the object, or switches it off, is never taken
   without the question above.
9. **Paths**: the patch repairs the paths over what it hides by itself;
   paths between mods are repaired through `automaticHooks.repairPaths`,
   which is the Paths page's *Repair all safe* (`repairAllSafe` in
   `path-repairs.ts`): the step keeps every repair ticked in advance there
   as a `pathfix:` decision and says how many. **Generated paths** (ADR
   0118, 0119; `navmesh-automation.ts`): after each scan, in the
   background and after the check of the paths between mods, every place
   without paths and, where something regenerates a conflict region (a small
   interface, `region-regeneration.ts`, set to the relay check),
   every broken region without a safe repair gets a proposal with the
   generator's quality tier and its number of new meshes. The run takes the
   ones rated *good* with nothing lost (the same choices *Repair all safe*
   ticks in advance, `repairAllSafeAndGood`), asks about *okay* ones as a
   question before the run, and never takes *experimental* ones.
10. **Write and install the patch**: as the patch page does it, with what
    it is written against recorded; then the run waits for the scan,
    switches the patch on where Vortex left it off, and keeps its plugins
    last where others load after them. Without the link or Base Object
    Swapper (where it hides something) the patch is not installed and the
    step says so.
11. **Check**: the health score before and after, kept with the run. Under
    the report the in-game check list of the patch (`GameCheck`, as on the
    patch page, offered open) says where to look in the game, with a
    console command each.

The run shows a progress bar over its steps ("4 of 11 steps") and, while it looks at the places (the rules' places first, then the rest), one for them as well. Waiting for Vortex is 3 s; then, with the live link to the window's run controls, the run asks the engine every 2 s what changed and reads only that again (ADR 0120, [Scan, findings and knowledge](scan-and-findings.md)), for up to 4 minutes (`SCAN_WAIT_MS`, Vortex's deployments take two to three) and gives up after 45 s without a sign of change (`IDLE_GIVE_UP_MS`: nothing changed, nothing to read). Only if changes went on and the engine never said they settled, or without the run controls, it reads the whole setup again and waits for that result. **The run lives on while the user looks at other pages.** It reads the window's live state, not the page it started on, a run that is going keeps the setup watcher quiet, and its steps, report and errors are kept outside the page (`run-state.ts`), so coming back shows the run as it is, or as it ended meanwhile. A line says "A run is going on. It continues while you look at other pages." **A step that fails stops the run**: the error is shown ("The run stopped early: …"), what was done so far is journaled and can be undone. The report under the steps shows the score "Health 47 →
71", how many requests were not carried out, and what was left, grouped
by why, with *Go on in Guided*. Left items also include paths between mods that are still broken, repairs that the read-back did not prove, and places the user found *not fine* in the game; each item has *Go there* to its page. The in-game check list shows only once the patch is in the game; before, the report says "The patch is not in the game yet. Install it first, then check it there." with a way to the patch page.

### The journal (`run-journal.ts`)

Each run is kept in the patch book (`runs`, the last ten): the decisions
it changed in its patch, with `had`, `before`, `after` and `removed`
(`decisionsDiff` of the patch before and after), and every request with
its outcome and the request that takes it back (`undoOf`:
`DisablePlugins` ↔ `EnablePlugins`, `LoadAfter` → `RemoveLoadAfter`,
`LoadLast` → `StopLoadLast`, `FileOverrides` with the lists swapped; a
patch installed for the first time is switched off, its mod found by name
when the undo runs). *Undo this run* puts back every decision the patch
still holds as the run left it, keeps those the user changed since (and
says how many), and hands the way back of every request Vortex took to it,
the last first. *Undo this run* asks first, and takes back decisions the run unticked, its pair rules (an older rule of the pair comes back) and the result shown. A sort and a deployment have no way back, and the line
says so; where the run updated a patch that was already installed, it
says to write the patch again. The run is marked undone.

### Steps and progress

- **The rules R1 to R3 of a run** (what it says it does now, closing never stops it, a tile or step reopens the run that works) are written in [Overview and next up](overview-and-tasks.md) and hold for the Automatic run here: its working step shows the phase with a count (the places as "Deciding places: 12 of 40", which replaces the second bar that used to show it; a file duel "3 of 7"; the write-and-install step the engine's phases), *Stop* ends it after its step, and the *Running* sign in the top bar leads back to this page while it works.

- The steps are the bar of the wizard (`WizardBar`), each with its number or a tick, the open count beside it and the current step marked; a line under the bar fills as steps are done. Five steps in this order (`REVIEW_STEPS`): **Installation**, **Assets**,
  **World map**, **Collisions**, **Report** (German *Installation*,
  *Assets*, *Weltkarte*, *Kollisionen*, *Bericht*). The page is called
  *Step by step* (*Schritt für Schritt*).
- **What is open** per step: the installation counts its open findings; the
  assets the file duels without a decision; the collisions the places with
  at least one open spot, said as "N places open" with a pointer text that
  Map collisions and the sidebar count the spots, so their number is higher. The world map and the report have no count.
- **A step is done** (✓, `review-progress.ts`) when its count is 0; the
  world map once the user left it with *Next step*; the report, which has
  no next step, once it was shown. A step with nothing open shows ✓ from
  the start.
- **What is remembered** per game in the window's storage
  (`mallet.review.<game>`): the step, the steps seen, and the place the
  collisions step shows. A stored step `order` (the old load order step)
  opens the installation; an unknown step starts afresh. Measured places
  are kept per scan while the window is open (`MeasuredPlaces`), so
  leaving the page does not forget them; a new scan starts afresh. The
  undo history and notes live only while the page is open.
- Steps inside the review are not places of the window's history; *Back*
  goes to the page before the review.
- The page is the second entry in the sidebar, under the overview. The
  overview's banner carries *Fix my Skyrim*, which opens it in Automatic, and a quiet "Carry on with Step by step: Assets" (the stored step) once something is stored; the start page has "Step by step" or "Continue: Assets".

### Installation

- **Who does what**, as three tiles: *Mod Mallet decides* (finds what
  clashes and asks; on its own it changes nothing), *Vortex carries it out*
  (or Mod Organizer 2, where the mods come from it), *The game shows it*.
- What the step checks and why, then four numbers: mods switched on of all
  (opens Mods), mods with a newer version (opens Mods), plugins loaded, and
  things to fix here.
- Two groups of finding rows (`FindingRow` from `Tasks.tsx`, the first 8 of each,
  then *To what is open*, which opens the overview's list): **Mods and installers**, and **Plugins and their
  order** ("Vortex sets the order. Mod Mallet only says where it matters").
  The second holds the kinds in `ORDER_KINDS`: LOOT's notes and warnings,
  incompatible plugins, generated plugins out of date, plugins to clean,
  identical records, contained plugins, an unknown load order, navigation
  meshes another plugin undoes and doors cut off. Collisions, asset findings
  and notes are left out.

### Assets

- What an asset collision is, how many file duels are decided, and the main
  button *Open Asset collisions*.
- **The biggest ones**: up to 6 open duels (`BIGGEST`) by the number of
  files they disagree about, each as a card with a picture of the first
  pictured file in each version (the one in the game marked "in the game
  now"), the topics, the suggested side, and *Compare*, which opens the
  duel on the Asset collisions page.

### World map

- The Map page's own flat map (`Grid` and `useWorldPicture` from
  `MapView.tsx`): the game's picture of the land, clipped to the land,
  over the relief drawn from the heights; without a picture the relief
  alone. The view (pan and zoom) is kept per world while the user moves
  around in it.
- **A point per place** of the collisions step, coloured by its worst kind;
  decided places are small and green and drawn under the open ones. Zoomed
  out, one mark per cell, green only when the whole cell is decided.
- **Worlds** are tabs, each with its open places, in the order the scan
  lists the worlds (the main world first), shown only when more than one
  world has places.
- **Inside**: places in interiors (and in worlds the map does not know) as a
  list: the readable cell name (`readableCell`: "SightlessPit03" becomes
  "Sightless Pit 03"), the two mods, the kind and whether decided, open
  ones first; 6 rows (`INSIDE_ROWS`), then *Show all*.
- A point or a row opens that place in the collisions step. *Open the big
  map* goes to the Map page.

### Collisions: places and sections

- **Places** (`review-clusters.ts`): every passage of the scan (see
  [Map collisions](map-collisions.md)) is a place of its own, first, in the
  scan's order. The remaining spots are grouped by their two plugins and
  worldspace or cell; spots within 2,048 units (about 30 m) of each other
  are joined, chained (`CLUSTER_GAP`); interior spots without a position
  always join. These places are sorted by their worst kind, then the most
  spots. The order does not change as places are decided.
- **Structures** (`segments.ts`, `AreaLayer.connected`): from the parts of
  each spot, the parts of the same mod whose model boxes, as placed, come
  within 4 units (about 6 cm), link by link, within the place's radius plus
  2,048 units. From something built a structure grows only through built
  parts, from clutter only through clutter, never through trees, rocks,
  landscape or effects. Clutter is a `clutter` folder or anything whose
  longest side is under 24 units (about 35 cm). Decor of the same mod
  (clutter, small plants, not trees) touching the structure comes along
  but is not grown from. *The same mod* is the one that placed a part, or,
  for an object of the game, the one whose version wins.
- **Sections** are the structures around the spots, joined where they share
  a part. In a passage they keep only the passage's parts and the decor
  resting on them; the passage's parts no spot reaches are one more
  section.
- **Size** of a side: its parts and the room of their model boxes as placed
  (each side of a box at least one unit).

### Collisions: deciding

- **What a part's fate would be** (`fateOf` in `passage-choices.ts`, the
  one rule of Map collisions' passages too): *the game's own* (an object
  the game places, also where a mod moved it: `isTheGamesOwn`, the same
  rule as for keeping a passage's version in Map collisions; it is the
  same before the sections are read, once they are, for *Take
  suggestions* and for a click in the views), *locked* (the game cannot do without it, or the scan marks
  it as not hideable and nothing else is known), *walked on* (paths of the
  characters lie on it), *careful* (tied in), else it *goes*.
- **Keeping a side** hides the other side's parts that *go*
  (`decisions.keepSide`: the kept side's parts are shown again, the others
  hidden on their own as `object:` choices, every spot of the place or
  section set to the losing plugin, or to keep both). A spot whose choice
  would hide a part that stays (careful, walked on or needed: a spot's
  choice hides every hideable part of that plugin there, `spotsHiding`) is
  left as it was; the place then shows as partly decided, and the part is
  named as a leftover. *Hide anyway* also hides careful and walked-on
  parts. The game's own and locked parts are
  never hidden. There is no choice key for a place or a passage: it is
  decided through its spots and objects.
- **Before deciding**, the step asks the game's ties of the parts
  (`objectAnchors`) and where characters walk on them (`useWalkedOn`); the
  keep buttons wait for both ("Looking at what the game needs here…").
- **Suggestion by size** (`suggest.ts`): a side is suggested when it takes
  at least 20 times the room of the other (`VOLUME_RATIO`), or has at least
  20 times the parts and 5 times the room (`PART_RATIO`, `SUPPORT_RATIO`).
  Before a place is measured, a passage uses the scan's counts and room.
  No suggestion when a side has no parts.
- **A section's summary**: only one mod builds there; one builds more (the
  suggested side, else a side with at least 1.5 times the room, `BIGGER`);
  or both build alike. Its recommended action keeps that side; where
  neither side can lose anything it is *Keep both here*; without a reason
  both sides are offered alike.
- **Leftovers** (`leftoversOf`): after a decision, parts of the side given
  up that are still standing where the other's stand (they were needed,
  walked on or kept by hand) are named in one line, and the step stays at
  the place. *Keep both for those* changes no choice; it puts them into the
  book's `leftOnPurpose` list (with the decisions, in no patch) so that the
  line goes, on this machine and any other.
- **Measure open places** reads each open place not yet measured, one after
  another, with an `AreaLayer` of its own, waits up to 20 seconds for its
  models and finds its sections. What it measured is kept for the window
  (`measuredPlaces` in `take-suggestions-run.tsx`) and Map collisions uses
  it too. **Take suggestions** is the same function as Map collisions'
  (`takeSuggestions` in `take-suggestions.ts`, described in
  [Map collisions](map-collisions.md)): every open place with a clear
  suggestion (by size from its sections, a passage not measured yet from
  the scan's sizes, or the scan's spare copy where every spot is the same
  model twice, also shown on that side's column) is decided, hiding only
  what may go; a place with stacked doors still open (merged in the door
  panel), where characters walk on what would go, or where only tied
  parts or nothing could go, is left open; tied and needed parts stay with their spots
  open; spots and parts decided by hand stay as they are; the game's own
  objects never go. A line says what was decided and what was left and
  why, and lists the places left to the user; one *Undo* takes the whole
  batch back.
- Pins and undo are tools in the view's bar; a pin is no decision (see
  [Map collisions](map-collisions.md)). When a pinned spot is decided
  anywhere, its pin goes and a short note says so.

### Report

- **Forecast against real**: the line under the health before and after says "Forecast: about ‹X›. Real: ‹Y›." The forecast is the one the overview showed as *After one click*, made again from the setup when the run starts (`forecastOf`, `rememberForecast`; see [Overview](overview-and-tasks.md)), in the background so that the run starts at once, and kept with the run's id so that the report pairs it with exactly that run; the last run's line in the start card shows it too. Where the real score ended below the forecast, the places the run was careful with are the usual reason.

- Four numbers: places decided (with their passages, as in the
  collisions step), asset collisions decided of all (both counted among
  the duels about files, as the assets step counts them), things to fix
  in the installation, objects the patch hides. The first three lead to
  their steps.
- **What the patch does**, pair by pair of mods: places decided, which mod
  is kept where, how many parts are hidden, each place with *Go there*.
- **Still open**: open places, asset collisions, things to fix, pinned
  spots (opens Map collisions filtered to pinned).
- **Try it in the game**: up to 8 decided places, each with what should now
  stand there and its console command (`cow …` / `coc …`) to copy.
- **The full report** with every part's name (`PairReport`) on request,
  with *Save as a file*. Whenever a patch is created, the same report is
  written as `Mod Mallet Patch - report.txt` into Mod Mallet's own folder
  beside the patch (`save_patch_report`). It names mods of which, after the
  decisions, no more than 15 % and no more than 30 objects are left ("You
  might not need these any more", naming the mod manager the mods come
  from, Vortex or Mod Organizer 2), from the `mods.collides-widely`
  findings, never for mods with interiors of their own.

## What the user sees

**Opening the page** the first time in a window: "Which patch do you want
to work on?" with the current patch and *Start a new patch*, then "How do
you want to go through it?" with the two cards, Automatic's warning and its
tick. Afterwards the line "‹patch› · Guided  Change" sits above the steps.

**Guided** is the page described below, with the questions per pair of
mods above the collisions step.

**Automatic** shows the eleven steps as a numbered list with their state
and lines, "Waiting for Vortex and the next scan…" while it waits, then
"Before and after", what is left, *Go on in Guided*, and a note "Last
automatic run: ‹date› · Health 47 → 71" with *Undo this run*.


**The row of steps** across the top: a number or ✓ per step and "N open"
where something is open. On its right, in the collisions step, *Measure
open places (N)* and *Take suggestions (N)* with one ⓘ. Under each step,
*‹ Step back: X* and *Next step: X ›*; the report ends with *Start again
from the first step*.

**The collisions step**, top to bottom:

1. *‹ Previous place*, "Passage 4 of 90 · 9 of 90 places decided" (or
   "Place …"), *Next place ›*; previous and next wrap round and include
   decided places.
2. The pair "A ⟷ B", the number of spots and sections, the console
   command, the state, and *Open in Map collisions ↗* (the same place in
   Map collisions' one view; *Back* returns here). A passage's summary is
   one line that opens; stacked doors show the door panel of Map
   collisions.
3. **Three views through one camera** (`CompareStage3D.tsx`): *Now*, *Only
   A*, *Only B*. The first mod's parts are blue, the second's orange
   (Okabe–Ito); what the patch hides is red and see-through. With the
   markings off, nothing is tinted and what is hidden is left out. Drag
   turns all three, the right button or Shift and a drag pans, the wheel
   zooms. A click on an object hides it or shows it again at once, with a
   note and undo; the game's own and needed parts say they stay. Other
   mods that build there are named under the views and can be picked out.
   The bar has trees, places where characters do something, markings, the
   pin, undo, the camera, the magic wand and the picked badge. A click
   picks the object (Shift and Ctrl add or remove, the wand takes what
   belongs with it) and opens the shared object card with *What is going
   on here?* and *Hide* / *Show again* for the whole pick; there is no
   move mode and no ring of tools.
4. **Sections**, each with its summary, the worst kind, *Show* (the rest
   dimmed, the camera framing it, from above beyond 24 parts), the
   recommended action, *Other choices* with a pin, and its parts.
5. **The decision bar** (`decision-bar.tsx`, the same bar as in Map
   collisions): *Keep X* · *Both* · *Keep Y* · *Original game* (X kept and its own parts that may go hidden too), the tooltip of *Keep X* saying
   "Keep X's here" (or "Keep X's version here" for a passage) or why it is
   suggested; it is disabled while the game's needs are asked or where
   keeping it would hide nothing it may.
   **A column per mod** below it, in its colour: "111 of 117 Lux Via parts go" with *Show
   these*, badges that open with their reasons, *Show which* and *Hide …
   anyway* (tied in, walked on, stays, resting on it goes too or stays, the
   game's own), and *Hide single parts of X here*, which opens the part
   list.
6. **The part list** (`part-list.tsx`, `part-groups.ts`): parts by mod, then
   by name with "×N", each with its kind from its model's folder (door,
   furniture, light, plant, rock, effect, small things, building) and what
   is known (needed, the game's own, tied in, rests on another, walked on).
   Rows are picked like files (click, Ctrl, Shift) and hidden or shown
   together; each row locates its parts, and pointing at it lights them in
   the views.

## Rules and limits

- **Automatic never starts by itself.** Only its start button, after the
  warning is ticked, starts a run, and that click covers that run only. It
  never runs a Vortex installer, never decides a whole mod, never repairs
  paths between mods or chooses the game's version of a passage unless the
  part that owns that choice says what is safe (the hooks), and never
  downloads anything.
- **Automatic uses the buttons' own functions**: the findings' actions,
  `resolveDuel`, `takeEverySuggestion` and the patch page's install. What
  counts as safe is one list (`automatic-plan.ts`), tested.
- **Places not measured** are decided only where the scan's passage sizes
  or spare copies suggest a side; *Measure open places* in Guided finds
  more.
- **A pair question** groups by the nearest city or town; places between
  two towns go to the nearer one, and all interiors of a pair are one
  group.

- The review is a path through the homes, not a home: it never decides
  anything another page cannot, and shows their rows.
- A place is found by distance alone; two unrelated buildings of the same
  two mods within 30 m are one place, and its sections keep them apart.
- Sections are known only once the place's models are read; until then the
  view shows the spot's own parts.
- The suggestion's ratios are a first guess. A suggestion is offered, never
  taken without a click.
- A part's kind is a guess from its folder; a mod that keeps its models in
  a folder of its own name shows no kind.
- More than two mods at a place stay a fallback: the others are named and
  can be picked out, but columns are for the pair.
- The load order has no step of its own: the mod manager sets it, and the
  engine does not read which plugin wins which record.
- Leaving a part on purpose cannot be undone in the window yet; the list
  only grows.

## Not tried yet, and open

- Keeping a side of a passage here does not bring back the objects of the
  game the other side changed, as Map collisions does (ADR 0117), and
  *Original game* here hides parts one by one only for the first side and
  does not bring back objects of the game. A decision made without
  asking never keeps the game's version: the run checks `mayKeepWithoutAsking` where it brings a game version back.
- **Nothing of the automatic run has met a real Vortex** (extension
  0.13.x, see [Mod managers and actions](mod-managers-and-actions.md)); it
  was run in the browser against the sample setup without a link. How long
  a run takes on a real setup, and whether 4 minutes are enough to wait for
  Vortex's deployment, is not known. The progress bar for the places moves per place, but asking the game about each one after another can still be slow on a big setup.
- A pair rule names mods by the names the load order gives, so a renamed
  mod loses its rules. Rules are not decisions: *Undo this run* leaves the
  rules an answer made in the patch book.
- **Not yet run on a real setup:** how many questions a big setup really
  asks (the cap is ten), how long the proposals of generated paths take in
  the background after a scan (each place without paths is a check of one to
  four seconds, at most twenty places, once per scan, not kept between
  scans), and whether the safe default of the game's version is right in
  every case; nothing of it was tried in the game. A mod to remove is a
  request to Vortex that has no `Deploy` of its own: the run waits for the
  next scan, as for other requests.
- The run's journal keeps the request of an install by the patch's name,
  not its contents; undoing a run that updated an installed patch leaves
  writing it again to the user.
- Its line after a pair answer says "decided as suggested", the words of
  *Take suggestions*, though the side was the user's.

- The world map step's real map pictures were checked only with the
  game's pictures by a test in Rust and with sample data in the browser; a
  place is drawn at its first spot's position, not the middle of the place.
- Measured places are forgotten when the window closes or the setup is
  scanned again.
- An object of the game that a mod moved stays where the mod put it when
  the other mod is kept; putting it back where the game had it would be a
  move, which no decision offers yet.
- What still looks like bugs (2026-11-28):
  - The report's "parts hidden" counts only spot parts and passages; it
    can differ from the collisions step. The full report groups places
    without passages (`clustersOf`), so its places differ from the step's.

## How it came to be

- 2026-11-19: A guided review *Go through it* with five steps and a report
  (installation, load order, assets, world map, collisions), structures of
  one mod grown from the spots, three views through one camera, places and
  segments, the suggestion by size, pins, and the paths over what would go
  ([0050](../adr/0050-a-guided-review-through-the-homes.md)).
- 2026-11-22: Passages became the first places of the collisions step,
  with their sections bounded to the passage ([0072](../adr/0072-passages-where-two-mods-build-the-same.md)).
- 2026-11-22: The collisions step laid out by side with the pictures:
  no step head, a column per mod, badges instead of paragraphs, part lists
  picked like files, leftovers said in one line ([0080](../adr/0080-collisions-decided-by-side-with-the-pictures.md));
  amended 2026-11-26 so that parts left on purpose are kept in the book
  instead of the window's storage.
- 2026-11-22: The review reads and writes through the shared decisions
  ([0081](../adr/0081-one-source-of-truth-for-decisions.md)).
- 2026-11-25: Renamed *Step by step*; the load order joined the
  installation, leaving five steps; each step says what is at stake; the
  world map step became a map of the places; sections guide with one
  recommended action ([0083](../adr/0083-step-by-step-says-what-is-at-stake.md)).
  ADR 0050's separate load order step and its list of worldspaces no longer
  hold.
- 2026-11-28: The world map step draws the Map page's own map, with tabs
  per world and the interiors as a list; the map keeps the user's pan and
  zoom per world instead of fitting again on every hover (commits
  `1f7e839`, `68ed226`; no decision record of its own).
- Changed from ADR 0050 without a record: *Measure the open places* skips
  places already measured.
- 2026-11-28: Fixes after this book was written: the report gets its ✓
  once shown; it counts decided asset collisions among the same duels as
  the open ones and decides places with their passages; measured places
  are kept while the window is open; objects of the game a mod moved are
  the game's own everywhere in the step; the note on mods not needed any
  more names Mod Organizer 2 where the mods come from it.
- 2026-11-28: The step's fate of a part and *Take suggestions* use the
  same function as a passage decided in Map collisions; *Take suggestions*
  also honours what the scan marks as not hideable among a passage's parts
  that no spot names.
- 2026-11-29: *Take suggestions* became one function shared with Map
  collisions (`take-suggestions.ts`), which a guided flow can call: it
  also takes a passage not measured yet and spare copies, leaves tied and
  walked-on places to the user, keeps decisions made by hand, and says
  what it left and why. Keeping a side leaves a spot open where its choice
  would hide a part that stays.
- 2026-11-29: The collisions step's count says "places", and why it is
  lower than the spots counted in Map collisions and the sidebar.
- 2026-11-29: Step by step asks which patch and which mode; Guided asks
  one question per pair of mods and area; Automatic runs every step after a
  warning, takes only what is safe through the buttons' functions, and
  keeps a journal that *Undo this run* takes back ([0116](../adr/0116-automatic-decisions-and-patch-housekeeping.md)).
- 2026-12-16: Answers to pair questions are kept as rules with a region in
  the patch book and offered again after a scan.
- 2026-11-29: Places to build paths for (ADR 0118) join *Repair all safe*,
  never ticked in advance; the automatic paths step still never keeps them (changed 2026-12-17: it keeps those rated good).
- 2026-12-17: "Fix my Skyrim" end to end: at most ten questions before the run (mods that make trouble: remove, slim down or keep; hard pairs with pictures, kept as rules and applied by the run; the game's version; moving apart; paths rated okay), the safe default for the game's version, generated paths rated good in the run's paths step with *okay* asked and *experimental* never taken, the in-game check list under the report, and an end-to-end test of the run's decisions against a made-up setup (`test/automatic-run.test.ts`).
- 2026-12-16: bug round: the note after *Take suggestions* lists only the places still open; a pair's answer says "as you chose", not "as suggested".
- 2026-12-16: Step by step became a wizard: a bar of steps with progress, the patch and the mode as two large cards each, pair questions as cards with a snapshot of the largest shared place and the trouble grade of each mod, progress inside *Take suggestions*, the pair rules and the run, and the automatic run applies the user's pair rules before the other places. *Fix my Skyrim* on the overview opens it in Automatic.
- 2026-12-16: The bar has *Original game* as its fourth segment, as in Map collisions.
- 2026-12-16: The per-column keep buttons and the separate *Keep both here* button are one decision bar above the columns, as in Map collisions (plan 7.4); the stacked doors use the same bar.
- **2026-12-16**: the page has no head and fits the window: the steps' bar carries the mode chip, the step body scrolls inside itself and the way between steps stays in view; the purposes and intros of the steps are ⓘ ([0121](../adr/0121-ui-building-blocks.md)).
- 2026-12-17: review fixes: a run's pair rules are kept in the journal and *Undo this run* takes them back too (an older rule of the pair comes back); after answers that remove mods through Vortex the run reads the new scan (findings, book, ignored), never the report of its start.
- 2026-12-17: final audit: *Take suggestions* and the run leave spots pinned to solve later open; a batch that ends after the user decided elsewhere keeps that decision (`withBatch`); an undone pair answer takes its rule back, *Apply my rules* shows its own result with an undo; relays rated *good* are in the run's paths repair.
- 2026-12-17: final audit, the run: it lives on while the user looks at other pages (it reads the window's live state, and a run that is going keeps the setup watcher quiet); after Vortex acted it asks the engine what changed and reads only that again (ADR 0120) instead of a full scan; a failing step stops the run, is shown, and what was done is still journaled and can be undone; undo asks first, takes back unticked decisions too and clears the result; moving apart by answer keeps both at the moved objects' spots; paths still broken, repairs read back (proofs) and places the user found not fine in the game are listed as left, each item opening its page; the in-game list shows only once the patch is in the game; the report's open places and the patch have a way to go there.
- 2026-12-17: final audit, the run: its steps, report and errors are kept outside the page, so coming back to Step by step shows the run as it is (or as it ended while the user was away), not an empty page.
- 2026-12-17: the three-view stage has the magic wand, picking and the shared object card with *What is going on here?*; a click picks instead of hiding at once, and *Hide* / *Show again* on the card applies to the whole pick (`onPickMany`).
- 2026-12-17: brought up to date with 0.7.x: how the run waits (re-check in parts, 4 minutes, 45 s idle), what the report lists as left, undo and failure, the extension version, and the open points (nothing of Step by step was tried in the game).
- 2026-12-17: notices from one mould: the patch notes and Automatic's warning are one sentence each with their names behind an ⓘ; the report's pairs use `Disclosure` instead of a raw `<details>`.
- 2026-12-17: notices from one mould, the step pages: the walk warning, the leftovers, the section note and a side's effect are one sentence with at most one button (the rest behind the overflow menu) and the mod and part names behind an ⓘ.
- 2026-12-17: the run's report shows the forecast made when it started next to the real health after it (package 10b; the forecast is described in [Overview and next up](overview-and-tasks.md)).
- 2026-12-17: leftovers of the notices (package 24): Automatic's warning is one sentence (the advice to keep a save moved into its details), the patch page's notices carry their details (`staleDetails`, `notLastDetails`), the texts of the collisions step are in `collision-step-words.ts` without React and tested (the hook stays in `collision-step-texts.ts`), and the run starts at once with its forecast finished in the background (it no longer touches the screen of a run that has ended). The Step by step pages before the run (mode, ways, start) were checked at 1280x720 and 1920x1080: no page scrolls; the report step after a run was checked by reading only.
- 2026-12-18: the report step (Report, the last of the Guided steps, which an Automatic run's *Continue guided* leads to) carries the *not fine in the game* mark beside a place (`useNotFineInGame`, `NotFineSign`, as the other pages do), seen live in the sample setup. The Automatic run's own panel is a different page from the report step. Both were measured in the sample setup after an Automatic run at 1280x720 and 1920x1080: the page does not scroll; the run's panel (`review-body`, whose `overflow-y: auto` applies to every step panel) and the report step's body scroll inside themselves with the way between the steps in view, nothing overlaps or leaves its box.
- 2026-12-18: the report step's *not fine in the game* mark did not show in the sample setup because it looked a decision up by the key of the report's spots, while a collision decided as a whole is kept under the key of its finding; the report now goes by the place (`reportMark` in `review-report-marks.ts`, tested): a place the patch changes and that was not fine gets the sign, and the pair's title carries it too, since the places are behind the pair's closed list. The step panels were measured at 1280x720 and 1920x1080 in the sample setup and now fit without scrolling as a whole: the run's result is two columns (the steps, the report) that scroll inside themselves, the install step's findings, the assets step's duels, the world map's list of interiors and the report's three columns (what the patch does, what is open, what to try) scroll inside with the tiles in view, the map is as high as the window allows (`mapMost`). Below 1000 px wide the steps stack and the body scrolls as before.
- 2026-12-18: the Collisions step fits the window too (from 1000 px wide): the three views fill the left and the pair's questions, the decision bar, the two sides and the sections stand in a column on the right (`review-collision-top`, `review-collision-rest`) whose lower part scrolls inside itself where the window is low (1280x720); at 1920x1080 nothing scrolls. The stage's height now comes from CSS (420 px unless a page sets it). The Collisions page's mark for a place not fine in the game goes by the place as well as by the spots' keys, so a whole-collision decision shows it too (checked in the sample setup for the report step; the sample had no place of its own in the Collisions list then, see the 2026-12-18 line on the sample's game check).
- 2026-12-18: the report step shows the green *checked in the game* tick beside a place the patch changes and that was found fine, by the place (`reportChecked`, `useCheckedPlaces`), as it shows the not-fine sign; seen live in the sample setup after marking a place *Passt* in the patch's game check list.
- 2026-12-18: the sample setup now has a first patch with a game check list (`dev/sample-book.ts`: the Old Town / Texture Pack collision and the doubled docks decided as a whole, two paths repaired, three places found fine, two not fine, the rest not yet checked), so the report step's tick and sign (pair title, places in the opened pair) show live; measured at 1280x720 and 1920x1080: the page does not scroll, the report step scrolls inside itself, nothing overlaps. `useActiveChecks` no longer reads the report of a game before its first scan (it has no mods, which threw when a patch existed).
- 2026-12-18: the sample's results of the game check take their changes text from the engine's own check list after each scan (`dev/sample-seal.ts`), so a change of the sample's spots or decisions cannot leave a mark standing on a stale text; the Collisions list gives a place name at least 84 px beside a long status and a mark (the status gives way, down to 40 px, with its tooltip).
- **2026-12-20** (P3): the run's patch step is *left for you* with its own line when Vortex did not take the install (it used to say *done* and "written"); *Undo this run* counts what could not be taken back (a request Vortex refused, an install whose mod was not found) and says so instead of only "taken back"; an answer that is neither *both* nor a named mod makes no pair rule (it used to prefer an empty name); a multi-plugin switch-off in the clean-up is left with its own reason (*switching it off takes several plugins with it*), any other unexpected action as *look at it on its page*, and a refused door merge (`doors.merge-refused`, counted by no step) is listed as left with its own reason (*merging these doors was refused*); the patch is marked written in the book only once Vortex took the install (a refused install leaves it unwritten); after a failed re-check the full scan seeds what was measured of the places (it carried the old measurement over); `mayKeepWithoutAsking` is now checked where the run brings a game version back, so the run never keeps the game's version without the user.
- **2026-12-20** (plan 3 package P12b): a run asked for while there is no book or no patch says so (*The run did not start...*) instead of ending without a word; the places a run left open count one each in the *left for you* total (they counted as one item together); the run and the install mark use the shared `isHandedOn` (`action-outcomes.ts`), so *deploying* counts as taken everywhere. The patch's *written* mark was already set only after the mod manager took the install (package P3).
- **2026-12-20** (plan 3 package P17): Automatic says *The paths could not be repaired just now* when the repair of paths fails (it said nothing and only counted what was left); a slimming that changed nothing is not counted as done; in the review, picking several objects of which none belongs to the two mods says so (it said *stays: the game needs it*); a place outside the worlds the map shows is listed under *Other places* and no longer under *Inside*; a version of an object taken back counts as a decision about an object in what a patch holds; the take-suggestions result no longer promises the game's own objects among the staying parts (it never listed them).
- **2026-12-20** (plan 3 package F1): the Automatic run shows its phase and counts under the working step, has a *Stop* that ends it after the step it is in, and cannot be started a second time while it works; see R1 to R3 in [Overview and next up](overview-and-tasks.md).
