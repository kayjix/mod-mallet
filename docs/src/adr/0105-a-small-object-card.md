# 0105 A small object card

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Working in the 3D views](../features/3d-interaction.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: ADR 0102 (the card's layout), ADR 0069 (how the place of an action is told)

## Context

The card of an object picked in a 3D view had grown with every feature:
name, "Version from", "Number in that plugin" and the model path, the
reason, the hide button, a sentence of what hiding does, warnings with
bullet points, who uses a piece of furniture, whether characters can get
there, what hiding it would stop, the collisions it is in, the magic wand's
selection and, last, a paragraph about how picking works. For a piece of
furniture that was 26 lines and over 600 px; the card hid the view it was
about. Two things were hard to find in it: the actions moved depending on
which notes were shown, and the number of the object, the one detail a
modder looks up, sat in a row of its own.

## Decision

- **Head.** The name; the object's number in its plugin as a small ID in
  the corner, in the same row; the plugin it comes from as one quiet line.
  Who placed it and the model path are behind the ⓘ of that line.
- **Short lines, longer text behind ⓘ.** A line is a sign and a few words
  (`CardLine` in `object-card.tsx`). Where there is more to say, a small ⓘ
  at its end opens the longer text below the line. Every explanation and
  note follows this: what the place is for and what hiding it stops, how it
  is placed, what hiding does, how picking works, what the paths check
  counted. "Who uses it" stays open: it is what decides.
- **Warnings keep their sign and a short line.** "The game may miss it",
  "The game needs this object", "Part of the game itself" and "Waits for a
  switched-off mod" are always on the card with their own sign (a
  triangle, a padlock); the reasons and the bullet points are behind the ⓘ.
  Nothing a warning says is dropped.
- **Reach is a sign and a phrase** ("Characters can get there", "Nearest
  path 12 m away", "Not reachable at the new place"): a tick, a triangle or
  a cross by its shape and a colour. The full sentence and the count of
  hidden objects that went into the check are behind its ⓘ.
- **Actions in fixed places.** One row under the reason: hide or show it
  again, then move (and putting it back), and the ⓘ of what these do at
  the end. While the answer about what ties the object is awaited, or where
  the game cannot do without it, the hide button stands there disabled, so
  nothing moves when the answer comes. The way to the conflict stays at the
  right end of the reason's line (ADR 0102).
- **The collisions' "Show notes" switch stays.** It decides how the notes
  of the collisions' panel (walkways, repairs, what a door's choice
  changes) are shown, not the object's card; the card no longer has a
  setting to find.
- **A click on what is hidden without a conflict makes it glow.** The sign
  of a place in the collisions' list (ADR 0102), and the heading of its
  group, make those objects glow in the 3D view for a moment, as the locate
  button does for one object, and then the view is as it was. Where the
  view does not hold them, an arrow points to where they stand.
- **The paths legend fits its box.** Its class `paths-legend` was also the
  paths page's legend, whose rule made the legend of the 3D view wrap into
  columns and scroll sideways. It is called `paths-mode-legend` now; what is
  too long wraps, and the name of a mod is cut with its full name as the
  tooltip.

## Consequences

- A furniture card has 10 lines instead of 26 (308 px instead of 603), a
  plain object's 5 instead of 14 (164 px instead of 341); the view stays
  visible.
- Nothing was removed: every text is still there one click away, and a
  warning is always seen.
- A card has a few ⓘ instead of paragraphs; a user who wants everything
  opens each.

## Alternatives considered

- **Reading all notes through the "Show notes" switch**: the switch belongs
  to another panel and would have had to follow the card around; a ⓘ at the
  line it explains needs no setting.
- **A tooltip instead of an inline text for the ⓘ**: the warnings carry
  lists, and a tooltip cannot be read while one acts.
