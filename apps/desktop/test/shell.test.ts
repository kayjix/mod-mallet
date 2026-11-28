// Tests of the shell's consistency: every page has the same sidebar with the
// same foot (the patch decisions go to, and the mod manager's line), and no
// page draws its own copy of what the shell owns. The sidebar is rendered
// for real, page by page, through Vite's server-side loader, and its outline
// is compared with a file kept in the repository, so that a change that drops
// or moves a part fails here and has to be written down on purpose
// (UPDATE_SNAPSHOTS=1 npm test).

import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer, type ViteDevServer } from "vite";
import { sidebarFootParts, VIEWS } from "../src/views.ts";

const root = fileURLToPath(new URL("..", import.meta.url));
const srcDir = fileURLToPath(new URL("../src/", import.meta.url));
const snapshotFile = fileURLToPath(new URL("./snapshots/shell-outline.txt", import.meta.url));

interface Setup {
  askFirst: boolean;
  book: boolean;
  manager: boolean;
}
type RenderSidebar = (view: string, setup: Setup) => string;

let server: ViteDevServer;
let render: RenderSidebar;

before(async () => {
  server = await createServer({
    root,
    configFile: `${root}vite.config.ts`,
    appType: "custom",
    logLevel: "silent",
    server: { middlewareMode: true },
    optimizeDeps: { noDiscovery: true, include: [] },
  });
  const module = await server.ssrLoadModule("/test/support/render-sidebar.tsx");
  render = module.renderSidebar as RenderSidebar;
});

after(async () => {
  await server.close();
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

/** What the sidebar's foot holds, by class. */
function footOf(markup: string): string[] {
  const start = markup.indexOf('class="sidebar-foot"');
  assert.notEqual(start, -1, "the sidebar has a foot");
  const foot = markup.slice(start);
  return [
    foot.includes("editing-chip") ? "patch" : null,
    foot.includes("manager-status") ? "manager" : null,
  ].filter((part): part is string => part !== null);
}

describe("the sidebar on every page", () => {
  for (const view of VIEWS) {
    const first = view === "places";
    test(`${view}: the sidebar has its foot with the patch and the mod manager`, () => {
      const markup = render(view, { ...usual, askFirst: first });
      assert.match(markup, /<aside class="sidebar">/);
      assert.deepEqual(footOf(markup), sidebarFootParts(view, first));
      if (!first) {
        // The words the user reads, so a selector that is there in name only fails.
        assert.match(markup, /Decisions go to/);
        assert.match(markup, /<select/);
        assert.match(markup, /Mod Mallet Patch/);
        assert.match(markup, /Vortex/);
        assert.match(markup, /0\.10\.0/);
      }
    });
  }

  test("the foot is the same on every page but the first run", () => {
    const feet = VIEWS.filter((view) => view !== "places").map((view) =>
      footOf(render(view, usual)).join("+"),
    );
    assert.deepEqual(new Set(feet), new Set(["patch+manager"]));
  });

  test("the first run is the one exception: nothing is decided yet", () => {
    assert.deepEqual(sidebarFootParts("places", true), ["manager"]);
    assert.deepEqual(sidebarFootParts("overview", true), ["manager"]);
  });

  test("the patch comes above the mod manager on every page", () => {
    for (const view of VIEWS.filter((view) => view !== "places")) {
      const markup = render(view, usual);
      const foot = markup.slice(markup.indexOf('class="sidebar-foot"'));
      assert.ok(foot.indexOf("editing-chip") < foot.indexOf("manager-status"), view);
    }
  });

  test("the outline of the sidebar is as kept in the repository", () => {
    const lines = ["# The sidebar's parts, the same on every page. Written by shell.test.ts."];
    for (const view of VIEWS) {
      const first = view === "places";
      lines.push("", `## ${view}${first ? " (first run)" : ""}`);
      lines.push(...outline(render(view, { ...usual, askFirst: first })));
    }
    const text = `${lines.join("\n")}\n`;
    if (process.env.UPDATE_SNAPSHOTS === "1" || !existsSync(snapshotFile)) {
      writeFileSync(snapshotFile, text);
    }
    assert.equal(
      text,
      readFileSync(snapshotFile, "utf8"),
      "the sidebar changed: if that is meant, run the tests with UPDATE_SNAPSHOTS=1 and read the diff",
    );
  });
});

describe("pages do not draw what the shell owns", () => {
  const shellFiles = new Set(["sidebar.tsx", "editing-chip.tsx"]);
  const sources = readdirSync(srcDir)
    .filter((name) => /\.tsx?$/.test(name))
    .map((name) => ({ name, text: readFileSync(`${srcDir}${name}`, "utf8") }));
  const names = (list: { name: string }[]) => list.map((source) => source.name);

  test("only the sidebar uses the patch selector", () => {
    const users = sources.filter(
      (source) => !shellFiles.has(source.name) && /EditingChip|editing-chip/.test(source.text),
    );
    assert.deepEqual(names(users), []);
    const sidebar = sources.find((source) => source.name === "sidebar.tsx");
    assert.match(sidebar?.text ?? "", /<EditingChip \/>/);
  });

  test("no page words the patch selector itself", () => {
    const users = sources.filter(
      (source) =>
        !["editing-chip.tsx", "patch-texts.ts"].includes(source.name) &&
        /\.chipLabel\b|\.chipHint\b/.test(source.text),
    );
    assert.deepEqual(names(users), []);
  });

  test("a page does not make its own sidebar foot", () => {
    const users = sources.filter(
      (source) => source.name !== "sidebar.tsx" && /className="sidebar-foot"/.test(source.text),
    );
    assert.deepEqual(names(users), []);
  });
});
