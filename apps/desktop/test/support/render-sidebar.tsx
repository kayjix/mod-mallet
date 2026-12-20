// Renders the shell's sidebar and top bar for a page, as the test of the shell
// needs them: the real components with the real texts, on a small stand-in
// session. Loaded through Vite (`shell.test.ts`), because Node cannot read JSX
// by itself.

import { renderToStaticMarkup } from "react-dom/server";
import { SessionContext } from "../../src/Actions";
import { texts } from "../../src/i18n";
import { journeyTexts } from "../../src/journey-texts";
import { GameCard, ScanBox, Sidebar } from "../../src/sidebar";
import { TopBar } from "../../src/topbar";
import type { ViewName } from "../../src/views";

/** The state around the shell that a test may change. */
export interface Setup {
  /** The first run: nothing is read yet and the sidebar is switched off. */
  askFirst: boolean;
  /** Whether the user's patches have been read. */
  book: boolean;
  /** Whether a mod manager is on the machine. */
  manager: boolean;
}

const noop = () => {};

const lang = "en";
const t = texts[lang];
const j = journeyTexts[lang];

/** The stand-in session of the tests. */
function sessionOf(setup: Setup) {
  return {
    lang,
    t,
    api: { gameArt: async () => null },
    decisions: {},
    decided: { choices: {} },
    ignored: new Set<string>(),
    book: setup.book
      ? {
          active: "p1",
          patches: [{ id: "p1", name: "Mod Mallet Patch", decisions: {} }],
        }
      : null,
    setBook: noop,
    openPatch: noop,
  };
}

/** The toolbox of the tests: a mod manager with its link, or none. */
function toolboxOf(setup: Setup) {
  return setup.manager
    ? {
        attention: 0,
        tools: [
          {
            name: "Vortex",
            tool: { id: "vortex", group: "mod-manager", state: "ready", need: "required" },
          },
          {
            name: "Mod Mallet link",
            tool: {
              id: "vortex-link",
              group: "manager-link",
              state: "ready",
              need: "optional",
              version: "0.10.0",
            },
          },
        ],
      }
    : null;
}

/** One page's sidebar, as markup. */
export function renderSidebar(view: ViewName, setup: Setup): string {
  const games = {
    choice: { active: "skyrim-se" },
    active: null,
    select: async () => {},
    retry: () => {},
  };
  return renderToStaticMarkup(
    // biome-ignore lint/suspicious/noExplicitAny: a stand-in session
    <SessionContext value={sessionOf(setup) as any}>
      <Sidebar
        view={view}
        onView={noop}
        disabled={setup.askFirst}
        counts={null}
        health={null}
        report={null}
        // biome-ignore lint/suspicious/noExplicitAny: a stand-in toolbox
        toolbox={toolboxOf(setup) as any}
        t={t}
        j={j}
        gameCard={
          <GameCard
            // biome-ignore lint/suspicious/noExplicitAny: a stand-in game list
            games={games as any}
            current={view === "overview"}
            disabled={setup.askFirst}
            onOpen={noop}
            t={t}
            j={j}
            lang={lang}
          >
            {!setup.askFirst && (
              <ScanBox scanning={false} progress={null} onScan={noop} lang={lang} t={t} />
            )}
          </GameCard>
        }
      />
    </SessionContext>,
  );
}

/** One page's top bar, as markup. */
export function renderTopBar(view: ViewName, setup: Setup): string {
  return renderToStaticMarkup(
    // biome-ignore lint/suspicious/noExplicitAny: a stand-in session
    <SessionContext value={sessionOf(setup) as any}>
      <TopBar
        place={{ view }}
        canBack={true}
        canForward={false}
        onBack={noop}
        onForward={noop}
        from={null}
        onReturn={noop}
        // biome-ignore lint/suspicious/noExplicitAny: a stand-in toolbox
        toolbox={toolboxOf(setup) as any}
        link={null}
        onOpenToolbox={noop}
        scannedAt={1_700_000_000}
        scanning={false}
        live={true}
      />
    </SessionContext>,
  );
}
