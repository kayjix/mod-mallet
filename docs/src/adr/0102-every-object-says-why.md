# 0102 Every object says why

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Map collisions](../features/map-collisions.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: ADR 0081 (what the shared decisions answer about an object), ADR 0070 (the book keeps a note beside the patches)

## Context

On a real setup, almost everything of JK's Sky Haven Temple was drawn red
(the patch hides it) and the user could not tell why. The tower bridge they
wanted to keep said only "Hidden on its own by the patch", and the
collisions' list showed one spot for that place although far more was red.

The decisions (ADR 0081) know what hides an object, but many objects are
hidden "on their own" (an `object:` choice), which says nothing about why.
The window hides objects on their own for several reasons: "Hide its N
objects within 10 m" around a spot, the magic wand taking things along, a
selection hidden at once, a pick hidden by hand, and the patch in the game
read back at the first start. Once hidden that way, an object no longer
said which spot it went with, and no collision might name it at all (its
partner's mod was removed since), so nothing in the list led to it.

## Decision

- **Provenance from the snapshot.** `provenanceOf(decisions, object)`
  (`provenance.ts`) tells for any object whether the patch hides, moves or
  keeps it and why: by its spot's decision, its pair's as a whole, merged
  doors, its passage as a whole, with what stood around a spot, together
  with another object, left from a decision taken back for another object,
  by hand, on its own without a note, or with no conflict left; the key of
  the choice, the patches that make it, the spot or passage it belongs to,
  whether its spot is pinned, and whether the decision is wider than the
  object (a pair's or a passage's).
- **Notes beside the decisions.** Where the window hides objects on their
  own for a reason, it keeps a note per object in the book
  (`PatchBook.hiddenWith`, by the window's key of the object): how
  (`hand`, `around`, `together`, `decision`), with what (the spot's or
  decision's key, or the object it went with), and, where known, the place
  and position. Like pins (ADR 0050) a note is no decision and is in no
  patch: it changes nothing in the game. An object whose own choice changes
  loses its note; the change that hides it again brings a new one.
- **Objects hidden before there were notes.** An object hidden on its own
  without a note, that no collision names, counts as hidden around the
  nearest spot within 40 m (the reach of "around") whose decision hides its
  mod there, and says it is "close to" that spot. Otherwise it is "Hidden,
  no conflict left".
- **The card.** Every object card in the 3D views starts with one line:
  a sign, the reason in a few words, the patch where it is not the one
  edited, and a "Go to conflict" sign that picks the spot or passage in the
  collisions' list (its place opens, the spot is marked, no filter hides
  it) and frames it in the view; from another page the collisions' page
  opens there. Below it, always in the same place, the one action that
  undoes the hiding: "Show it again", or, where a pair's or a passage's
  decision hid it, "Show only this one", which takes that decision back for
  this object alone and keeps everything else it hid hidden (with
  `decision` notes). Moving is offered only for what is shown.
- **The list.** Each place of the collisions' list (by region) carries a
  badge with the number of objects the patch hides there without a
  conflict, and a small group "Hidden without a conflict" to find each in
  the view and show it again. An object counts in a place by its note's
  place and position, or else where the open view holds it.

## Consequences

- A user can tell, for anything red, which decision hides it and get to it
  in one click, and can take a wide decision back for one object.
- The book grows by one note per object hidden on its own; notes are
  dropped as their objects are shown again.
- Objects hidden on their own before this change, far from any decided spot
  of their mod and outside the open view, have no place the window knows:
  their cards say "no conflict left", but the list cannot group them until
  the view that holds them is open.
- The reason of an object hidden before notes is told from where it
  stands; the card says "close to" rather than claiming it was hidden with
  that spot.

## Alternatives considered

- **Notes as keys among the decisions** (like `pin:`): every page that
  counts or lists decisions would have had to leave them out, and they
  would have travelled into patches passed on. A field of the book beside
  the patches keeps them out of every patch.
- **Asking the engine where every hidden object stands**, to group all of
  them by place: a new query over every plugin for what is mostly a list
  that grows with use; left for when the notes prove too few.
