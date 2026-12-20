// Tests of the shell's consistency: every page has the same sidebar (pages
// and the game's card, nothing else) and the same top bar (back and forward,
// the breadcrumb, the patch decisions go to, the mod manager and the scan),
// and no page draws its own copy of what the shell owns. The shell is
// rendered for real, page by page, through Vite's server-side loader, and
// the sidebar's outline is compared with a file kept in the repository, so
// that a change that drops or moves a part fails here and has to be written
// down on purpose (UPDATE_SNAPSHOTS=1 npm test).

import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer, type ViteDevServer } from "vite";
import { VIEWS } from "../src/views.ts";

const root = fileURLToPath(new URL("..", import.meta.url));
const srcDir = fileURLToPath(new URL("../src/", import.meta.url));
const snapshotFile = fileURLToPath(new URL("./snapshots/shell-outline.txt", import.meta.url));

interface Setup {
  askFirst: boolean;
  book: boolean;
  manager: boolean;
}
type Render = (view: string, setup: Setup) => string;

let server: ViteDevServer;
let render: Render;
let renderTop: Render;

const cacheDir = mkdtempSync(join(tmpdir(), "mallet-vite-"));

before(async () => {
  server = await createServer({
    root,
    configFile: `${root}vite.config.ts`,
    appType: "custom",
    logLevel: "silent",
    server: { middlewareMode: true },
    optimizeDeps: { noDiscovery: true, include: [] },
    // A cache of its own: two test files start a server at once, and on
    // Windows renaming the shared `node_modules/.vite` folder fails
    // (EPERM) while the other holds it.
    cacheDir,
  });
  const module = await server.ssrLoadModule("/test/support/render-sidebar.tsx");
  render = module.renderSidebar as Render;
  renderTop = module.renderTopBar as Render;
});

after(async () => {
  await server?.close();
  rmSync(cacheDir, { recursive: true, force: true });
});

const usual: Setup = { askFirst: false, book: true, manager: true };

/** The outline of markup: the parts of the sidebar, not its words. */
function outline(markup: string): string[] {
  const lines: string[] = [];
  for (const match of markup.matchAll(/<(aside|nav|div|button|select)\b([^>]*)>/g)) {
    const tag = match[1] ?? "";
    const className = /class="([^"]*)"/.exec(match[2] ?? "")?.[1];
    if (className === undefined && tag !== "nav" && tag !== "aside") {
      continue;
    }
    if (tag === "button" && className === "nav-item") {
      continue;
    }
    lines.push(`${tag}${className === undefined ? "" : `.${className.split(" ").join(".")}`}`);
  }
  return lines;
}

describe("the sidebar on every page", () => {
  for (const view of VIEWS) {
    const first = view === "places";
    test(`${view}: the sidebar holds the pages and the game's card, and nothing of the top bar`, () => {
      const markup = render(view, { ...usual, askFirst: first });
      assert.match(markup, /<aside class="sidebar">/);
      assert.doesNotMatch(markup, /editing-chip|manager-status|sidebar-foot|nav-steps|<select/);
    });
  }

  test("the outline of the sidebar is as kept in the repository", () => {
    const lines = ["# The sidebar's parts, the same on every page. Written by shell.test.ts."];
    for (const view of VIEWS) {
      const first = view === "places";
      lines.push("", `## ${view}${first ? " (first run)" : ""}`);
      lines.push(...outline(render(view, { ...usual, askFirst: first })));
    }
    const text = `${lines.join("\n")}\n`;
    if (process.env.UPDATE_SNAPSHOTS === "1") {
      writeFileSync(snapshotFile, text);
    }
    // A missing file is a failure, not something to write and then match.
    assert.ok(
      existsSync(snapshotFile),
      "the sidebar's outline is missing: UPDATE_SNAPSHOTS=1 writes it",
    );
    assert.equal(
      text,
      readFileSync(snapshotFile, "utf8"),
      "the sidebar changed: if that is meant, run the tests with UPDATE_SNAPSHOTS=1 and read the diff",
    );
  });
});

describe("the top bar on every page but the first run", () => {
  for (const view of VIEWS.filter((view) => view !== "places")) {
    test(`${view}: back, forward, breadcrumb, patch, mod manager and scan`, () => {
      const markup = renderTop(view, usual);
      assert.match(markup, /<header class="topbar">/);
      assert.match(markup, /aria-label="Back"/);
      assert.match(markup, /aria-label="Forward"/);
      assert.match(markup, /class="breadcrumb"/);
      assert.match(markup, /data-slot="global-search"/);
      assert.match(markup, /data-slot="page-actions"/);
      // The words the user reads, so a selector that is there in name only fails.
      assert.match(markup, /Decisions go to/);
      assert.match(markup, /<select/);
      assert.match(markup, /Mod Mallet Patch/);
      assert.match(markup, /Vortex/);
      assert.match(markup, /Last scan/);
    });
  }

  test("the patch comes before the mod manager, and both after the search's room", () => {
    for (const view of VIEWS.filter((view) => view !== "places")) {
      const markup = renderTop(view, usual);
      const search = markup.indexOf("global-search");
      const chip = markup.indexOf("editing-chip");
      const manager = markup.indexOf("manager-status");
      assert.ok(search >= 0 && chip >= 0 && manager >= 0, `all three are drawn: ${view}`);
      assert.ok(search < chip, view);
      assert.ok(chip < manager, view);
    }
  });

  test("without a mod manager there is no line for it", () => {
    assert.doesNotMatch(renderTop("overview", { ...usual, manager: false }), /manager-status/);
  });
});

describe("the page's name lives in the top bar only", () => {
  const kit = readFileSync(`${srcDir}ui/kit.tsx`, "utf8");

  test("the page header draws no title", () => {
    const from = kit.indexOf("export function PageHeader");
    const to = kit.indexOf("export interface Choice");
    assert.ok(from >= 0 && to > from, "the markers of the page header's source are found");
    const header = kit.slice(from, to);
    assert.ok(header.length > 20);
    assert.doesNotMatch(header, /<h1/);
    assert.doesNotMatch(header, /usePageTitle/);
  });

  test("a page's actions go to the top bar's slot", () => {
    assert.match(kit, /<PageActions>/);
  });
});

describe("pages do not draw what the shell owns", () => {
  const shellFiles = new Set(["topbar.tsx", "editing-chip.tsx"]);
  const sources = readdirSync(srcDir)
    .filter((name) => /\.tsx?$/.test(name))
    .map((name) => ({ name, text: readFileSync(`${srcDir}${name}`, "utf8") }));
  const names = (list: { name: string }[]) => list.map((source) => source.name);

  test("only the top bar uses the patch selector", () => {
    const users = sources.filter(
      (source) => !shellFiles.has(source.name) && /EditingChip|editing-chip/.test(source.text),
    );
    assert.deepEqual(names(users), []);
    const bar = sources.find((source) => source.name === "topbar.tsx");
    assert.match(bar?.text ?? "", /<EditingChip \/>/);
  });

  test("no page words the patch selector itself", () => {
    const users = sources.filter(
      (source) =>
        !["editing-chip.tsx", "patch-texts.ts"].includes(source.name) &&
        /\.chipLabel\b|\.chipHint\b/.test(source.text),
    );
    assert.deepEqual(names(users), []);
  });

  test("a page does not make its own top bar or back button", () => {
    const users = sources.filter(
      (source) =>
        !["topbar.tsx", "nav-bar.tsx"].includes(source.name) &&
        /className="topbar"|<NavSteps/.test(source.text),
    );
    assert.deepEqual(names(users), []);
  });
});
