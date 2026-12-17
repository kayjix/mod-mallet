# 0121 UI building blocks: notices are rows, one icon set, one top bar

- Status: accepted; amended 2026-12-17 (see the last consequence)
- Date: 2026-12-16
- Read now: [The app around it](../features/app-shell.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: [ADR 0077](0077-one-ui-kit-for-every-page.md) (the kit gains its notice, menu, dropdown, disclosure, icon button and badge, and loses its two notes); [ADR 0070](0070-several-patches-that-say-what-they-decide.md) (back and forward and the patch selector leave the sidebar for a top bar)

## Context

The kit of ADR 0077 was built so that every page looks and works alike. By
December 2026 it no longer did. Two different components were called
`Note` (the kit's, and one in `spot-notes.tsx` that shrinks to a badge), and
about twenty one-off banners (`.wide-advice`, `.still-loaded`,
`.walk-warning`, `.patch-editing`, `.removal-confirm`, `.outcome`,
`.duel-applied`, `.taken-note` and others) each drew their own frame and
colour. Only one menu existed, unexported, in one file. A bare `<select>`
stood in ten files, a raw `<details>` with a hand-made ▾/▸ in twelve, and
four toggles were made by hand. Icons came from three hand-drawn sets and
from Unicode signs used as icons (arrows, chevrons, a warning sign, a pencil,
a tick, ⋯). Eighteen style files held hex colours. Six pages had no page
head. Back and forward were two bare arrows at the sidebar's foot, the patch
selector and the mod manager's line sat under them, and the sidebar was
doing the work of a page's frame.

## Decision

1. **Notices are rows, not banners.** What a page says about itself is one
   component, `Notice` (`ui/notice.tsx`), with the tones of the kit. It is a
   compact line at the head of what it is about; where room is short it is a
   single line with its buttons (`row`), or one line that opens (`summary`),
   or, in a card that must keep its height, a badge (`badge`). Several are
   gathered by `NoticeGroup` into "N notices". A page does not draw its own
   frame for a message; it uses `Notice`.
2. **One count per concept per screen.** A number (open spots, tasks, duels)
   is shown once on a screen; elsewhere on it the concept is a word or a
   link. A count is drawn by `Badge`/`Count`, never by hand.
3. **Optional actions go behind an overflow menu.** `OverflowMenu`
   (`ui/overflow-menu.tsx`, an ellipsis button; keyboard: Down opens, arrows,
   Home and End move, Enter picks, Escape closes) holds what is optional or
   said seldom, so that a head or card keeps one short line. The one
   action a page is for stays a button.
4. **Shared controls.** `Select` (a styled native list), `Disclosure` and
   `Accordion`, `IconButton` with its tooltip and name for a screen reader,
   `Badge`/`Count`. A page does not use a bare `<select>`, a raw `<details>`
   with its own mark, or a glyph in a button.
5. **One icon set: Lucide** (`lucide-react`, ISC license, pinned to an exact
   version) behind one wrapper, `Icon` (`ui/icon.tsx`). Unicode signs are not
   used as icons. The mallet logo and the mascot are art, not icons, and
   stay. Data drawings (the shapes of places on the map, severity marks,
   the arcs of dependencies, the compass, the score ring) are not icons and
   stay.
6. **Colours only from tokens.** A style file writes no hex colour; the
   palette, the colour-blind safe colours of the views, ink and light for dark
   views and the backdrops of the stage are tokens in `tokens.css`.
7. **The page's name lives in the top bar only (R1).** `PageHeader` is a slim
   row for a page's tabs and its state, drawn only where there are any; it
   has no title. A first tab does not repeat the page's name (the Mods page's
   first tab is *List*). A page's main action goes to the top bar's
   page-actions slot (`PageActions`, `ui/page-actions.tsx`), which the top bar
   owns.
8. **The shell has a top bar** (`topbar.tsx`), above the page and not in the
   logo's corner: back and forward as in a browser (Alt+Left and Alt+Right,
   the mouse's side buttons), a breadcrumb (page, place, spot, where known),
   the slot where the global search will sit, the patch decisions go to, the
   mod manager and where the scan stands. The sidebar keeps only the pages
   and the game's card.
9. **Names in the 3D views are one switch, T.** The toolbar of the 3D map views has
   it (corrected 2026-12-17: the interior and compare views draw no names and
   have no switch; see the book of 3D interaction); off, an object's name shows while the pointer is on it; on, every
   marked object is named. It is remembered for the window and the key can
   be set like the other keys of the views.

## Rules for every page (amended 2026-12-16, after the user's review)

- **R1** The page name appears only in the top bar (see 7).
- **R2** No explanatory text under or beside controls. An explanation is a
  tooltip or an ⓘ (`InfoTip`); option labels stay short.
- **R3** No banners: a notice is a slim `Notice` row and only when it matters;
  no hint is shown twice (left and right), no count twice.
- **R4** A page never scrolls as a whole. The shell is the window's height,
  `.content` is a column and `.page` takes the rest; a page lays itself out
  with flex or grid, 3D views and maps take what is left, and only a list, a
  table or a side panel whose job is to show more scrolls inside itself.
  Secondary parts are collapsed, behind `OverflowMenu`, or in tabs. It has to
  work at 1280x720 and at 1920x1080. `.page` keeps `overflow: auto` only as
  a fallback so that an unfinished page is never clipped; a page that needs it
  is a bug to fix by giving it an inner scroll region, not a design.

## Consequences

- A new message, menu or dropdown costs one line of a shared component, and
  looks like the others by construction.
- Migrating is mostly mechanical and keeps behaviour: `Note` became `Notice`
  (`compact` is `row`), a badge is the `badge` prop of the same component.
- A dependency is added to the app: `lucide-react` (MIT-compatible ISC
  license, tree-shaken, about 1 KB per icon used). It is not covered by
  `cargo deny`; the root lock file pins it.
- Sidebar tests lose the foot; the top bar has its own tests (`shell.test.ts`).
- The page's name is shown once, in the breadcrumb of the top bar.
- Page layouts are not redesigned here; later work uses these parts.
- 2026-12-17: the slot of item 8 holds the global search since 0.6.0 (Ctrl+K). The rules R1 to R4 were applied to the overview, Step by step, the Patch page and the Mods page (side panel); the final audit added a small glossary of words (spot, passage, duel, patch, winner) shown as tooltips on labels, which follows R2. The tasks count of item 2 is the overview badge, which counts what the list under *Next up* shows ([Overview, health and what is open](../features/overview-and-tasks.md)).

## Alternatives considered

- **Keep the hand-drawn icons and only unify the Unicode signs.** Three
  sets already disagreed in stroke and size, and every new icon meant new
  drawing; a maintained set removes that.
- **Build the dropdown from scratch (a listbox).** A native `<select>` under
  the app's frame keeps the keyboard, screen readers and the system list for
  free; a custom list would need all of it again.
- **Leave the patch selector in the sidebar.** It is a state of the whole
  window, not a way to a page; the sidebar is where the user goes, the top
  bar is where they see where they are.
