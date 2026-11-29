// Renders the parts of the paths tools and the page of paths that say what
// a door without a path is and what a chosen repair means, as their tests
// need them: the real components with the real texts, on a small stand-in
// session. Loaded through Vite (`path-panels.test.ts`), because Node
// cannot read JSX by itself.

import { renderToStaticMarkup } from "react-dom/server";
import { SessionContext } from "../../src/Actions";
import { decisionsOf } from "../../src/decisions";
import type { PatchBook } from "../../src/generated/patch-book";
import type { Lang } from "../../src/i18n";
import { RepairChosen } from "../../src/PathsView";
import { DoorList, type DoorReference } from "../../src/path-edit-tools";
import type { OfferedDoor } from "../../src/path-tool-picks";
import { pathFixKey } from "../../src/paths-between";
import { pathsBetweenTexts } from "../../src/paths-between-texts";

const noop = () => {};

/** The mesh whose repair is chosen, and its choice. */
const MESH = "skyrim.esm:0001a2";
const CHOICE = {
  [pathFixKey(MESH)]: JSON.stringify({
    navmesh: MESH,
    location: { type: "exterior", world: "WindhelmWorld", x: 32, y: 9 },
    loser: "Palace.esp",
  }),
};

/**
 * A stand-in session: `book` whether the patches are read; the repair is in
 * the patch being edited, or, `foreign`, in a patch somebody else made.
 */
function session(lang: Lang, book: boolean, foreign = false) {
  const patches = foreign
    ? [
        { id: "p1", name: "Windhelm fixes", decisions: {} },
        { id: "p2", name: "Shared paths", decisions: CHOICE, foreign: true, author: "Somebody" },
      ]
    : [{ id: "p1", name: "Windhelm fixes", decisions: CHOICE }];
  const read = book ? ({ active: "p1", patches } as unknown as PatchBook) : null;
  return {
    lang,
    api: {},
    decided: decisionsOf({ choices: book ? CHOICE : {}, spots: new Map(), book: read }),
    ignored: new Set<string>(),
    book: read,
    setBook: noop,
    openPatch: noop,
    setPatchChoices: noop,
  };
}

/** What a test gives the list of doors. */
export interface DoorListSetup {
  offered: OfferedDoor[];
  total: number;
  chosen: OfferedDoor | null;
  reference: DoorReference | null;
  left: number;
}

/** The list of doors without a path, as markup. */
export function renderDoorList(lang: Lang, setup: DoorListSetup): string {
  return renderToStaticMarkup(
    // biome-ignore lint/suspicious/noExplicitAny: a stand-in session
    <SessionContext value={session(lang, true) as any}>
      <DoorList {...setup} busy={false} onAttach={noop} />
    </SessionContext>,
  );
}

/** The card's body once a repair is chosen, as markup; `book` whether the patches are read. */
export function renderRepairChosen(
  lang: Lang,
  book: boolean,
  shown: boolean,
  foreign = false,
): string {
  return renderToStaticMarkup(
    // biome-ignore lint/suspicious/noExplicitAny: a stand-in session
    <SessionContext value={session(lang, book, foreign) as any}>
      <RepairChosen navmesh={MESH} shown={shown} onUndecide={noop} t={pathsBetweenTexts[lang]} />
    </SessionContext>,
  );
}
