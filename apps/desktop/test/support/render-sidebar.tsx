// Renders the shell's sidebar for a page, as the test of the shell needs it:
// the real component with the real texts, on a small stand-in session. Loaded
// through Vite (`shell.test.ts`), because Node cannot read JSX by itself.

import { renderToStaticMarkup } from "react-dom/server";
import { SessionContext } from "../../src/Actions";
import { texts } from "../../src/i18n";
import { journeyTexts } from "../../src/journey-texts";
import { GameCard, ScanBox, Sidebar } from "../../src/sidebar";
import type { ViewName } from "../../src/views";

/** The state around the sidebar that a test may change. */
export interface Setup {
  /** The first run: nothing is read yet and the sidebar is switched off. */
  askFirst: boolean;
  /** Whether the user's patches have been read. */
  book: boolean;
  /** Whether a mod manager is on the machine. */
  manager: boolean;
}

const noop = () => {};

/** One page's sidebar, as markup. */
export function renderSidebar(view: ViewName, setup: Setup): string {
  const lang = "en";
  const t = texts[lang];
  const j = journeyTexts[lang];
  const session = {
    lang,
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
  const toolbox = setup.manager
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
  const games = { choice: { active: "skyrim-se" }, active: null, select: async () => {} };
  return renderToStaticMarkup(
    // biome-ignore lint/suspicious/noExplicitAny: a stand-in session
    <SessionContext value={session as any}>
      <Sidebar
        view={view}
        onView={noop}
        disabled={setup.askFirst}
        counts={null}
        health={null}
        report={null}
        link={null}
        // biome-ignore lint/suspicious/noExplicitAny: a stand-in toolbox
        toolbox={toolbox as any}
        t={t}
        j={j}
        steps={null}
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
              <ScanBox
                scannedAt={null}
                live={true}
                scanning={false}
                progress={null}
                onScan={noop}
                lang={lang}
                t={t}
              />
            )}
          </GameCard>
        }
      />
    </SessionContext>,
  );
}
