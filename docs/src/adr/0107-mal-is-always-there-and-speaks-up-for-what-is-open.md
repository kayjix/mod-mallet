# 0107 Mal is always there, and speaks up for what is still open

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [The app around it](../features/app-shell.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: ADR 0086 (Mal waited in the corner only while a favourite did)

## Context

Mal the Rubber Mallet (ADR 0086) appeared only while a preference learned
from the decisions had conflicts it would decide, so most of the time
there was no Mal. The user wants Mal as a small companion that is simply
there, and a place to say what is still open: after a bigger decision some
paths are broken or some places can no longer be reached, a patch with
decisions is not yet in the game, the setup changed and a scan is due.
These things sit in several pages and are easy to overlook; each needs a
decision or a manual step of the user's. A mascot that is always there
must not become a nag: the vision's "plain words, a little charm" means it
never stands in the way of the work, and some users will not want it at
all.

## Decision

**Present.** Mal is in the corner of the window by default, whether or not
there is something to say. How present it is the user chooses, per window,
and the choice is kept in the browser storage of the window like the theme
and the live scan:

- *always there* (the default);
- *only with something to say*: Mal shows while a favourite or a nudge is
  waiting, and while its panel is open or the result of applying a
  preference is shown, so that nothing the user looks at disappears;
- *hidden*: Mal does not show at all, except to show the result of applying
  a preference the user asked for in the settings.

Clicking Mal opens its panel; the small menu of the panel (⋯) has
"Hide Mal…", which asks once between the second and third choice ("Only
show me when there is something to say", "Hide me completely", "Keep me
here") and says that Settings brings Mal back. Settings → General has the
same three choices. The moves of Mal (ADR 0086) stay as they were: not
while the user works, not with reduced motion.

**Nudges.** Mal names what is open in one short sentence each, with a
button that goes there and "Not now". They come from a pure selector over
the report and the decisions (`open-items.ts`), nothing is decided or
written by it:

- *paths*: meshes between mods that the scan found broken (ADR 0097) where
  nobody decided or set aside, counted in places that lost their way
  (doors cut off where the paths were not read); the button opens the page
  of paths at the first;
- *patch*: a patch of the user's own, switched on, that does something
  (hides objects, moves them, repairs or edits paths) and is not in the
  game, or is in the game but lacks hidden objects of the decisions
  (ADR 0070); the button opens the patch. Switched-off patches are the
  user's word and loaded ones are somebody else's, and are not named;
- *rescan*: the setup changed since the report was made (the fingerprint of
  the setup differs), shown only where live scanning is off, since with it
  on the window scans by itself; the button scans again.

At most three nudges show at once, the most pressing first (paths, patch,
rescan). "Not now" puts a nudge aside until it is worse (a different count)
or the window starts again; nothing is kept. The favourites of ADR 0086 are
shown below the nudges, one at a time as before. The badge counts nudges
and favourites together. Nothing blocks: no dialog, no sound, no focus
taken except where the user clicks Mal.

## Consequences

- What is open after a decision is in one place the user does not need to
  remember to look at, and a click goes there.
- The window polls the setup fingerprint every 10 seconds while live
  scanning is off (the same cheap call the live scan makes every 5).
- The meaning of "lost their way" is the scan's: what the installed patch
  did to the paths shows after the next scan, not before. Seeing at once
  what a decision in the window costs the paths would need the paths
  diagnosis to run over the decisions, which this record does not do.
- The choice of how present Mal is belongs to the window, not to the game
  or the user's settings file, so it is not part of what is shared or
  saved with a game.

## Alternatives considered

- **Mal as a banner or a toast for each item.** Louder, and the user found
  even a waiting card annoying (ADR 0086). A badge and a panel that is
  opened on purpose are enough.
- **Only a hide switch in the settings.** The user wants to be able to
  send Mal away where it is annoying, so the way is in Mal's own menu, and
  the settings are the way back.
- **Putting the open items on the overview.** The task page and the
  overview already list findings; these are the consequences of the user's
  own decisions, which no page owns.
