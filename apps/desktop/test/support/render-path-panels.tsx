// Renders the parts of the paths tools and the page of paths that say what
// a door without a path is and what a chosen repair means, as their tests
// need them: the real components with the real texts, on a small stand-in
// session. Loaded through Vite (`path-panels.test.ts`), because Node
// cannot read JSX by itself.

import { renderToStaticMarkup } from "react-dom/server";
import { SessionContext } from "../../src/Actions";
import type { Lang } from "../../src/i18n";
import { RepairChosen } from "../../src/PathsView";
import { DoorList, type DoorReference } from "../../src/path-edit-tools";
import type { OfferedDoor } from "../../src/path-tool-picks";
import { pathsBetweenTexts } from "../../src/paths-between-texts";

const noop = () => {};

function session(lang: Lang, book: boolean) {
  return {
    lang,
    api: {},
    decided: { choices: {} },
    ignored: new Set<string>(),
    book: book
      ? { active: "p1", patches: [{ id: "p1", name: "Windhelm fixes", decisions: {} }] }
      : null,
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
export function renderRepairChosen(lang: Lang, book: boolean, shown: boolean): string {
  return renderToStaticMarkup(
    // biome-ignore lint/suspicious/noExplicitAny: a stand-in session
    <SessionContext value={session(lang, book) as any}>
      <RepairChosen
        navmesh="skyrim.esm:0001a2"
        shown={shown}
        onUndecide={noop}
        t={pathsBetweenTexts[lang]}
      />
    </SessionContext>,
  );
}
