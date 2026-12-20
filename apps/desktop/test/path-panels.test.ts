// Tests what someone who never opened a modding tool reads about paths in
// the 3D views and on the page of paths: what a door without a path is,
// its name as a player reads it with the editor's name only beside it, how
// far it is, and the next step once one is chosen; and, once a repair is
// chosen, that it is kept in the patch and reaches the game only when the
// patch is written, with the way there. The components are rendered for
// real through Vite's server-side loader, in both languages.

import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer, type ViteDevServer } from "vite";
import type { OfferedDoor } from "../src/path-tool-picks.ts";
import type { DoorListSetup } from "./support/render-path-panels.tsx";

const root = fileURLToPath(new URL("..", import.meta.url));

type Lang = "en" | "de";
let server: ViteDevServer;
let doorList: (lang: Lang, setup: DoorListSetup) => string;
let repairChosen: (lang: Lang, book: boolean, foreign?: boolean) => string;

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
  const module = await server.ssrLoadModule("/test/support/render-path-panels.tsx");
  doorList = module.renderDoorList;
  repairChosen = module.renderRepairChosen;
});

after(async () => {
  await server?.close();
  rmSync(cacheDir, { recursive: true, force: true });
});

/** The words of markup, without its tags. */
function words(markup: string): string {
  return markup
    .replace(/<[^>]+>/g, " ")
    .replace(/&quot;/g, '"')
    .replace(/&#x27;/g, "'")
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ")
    .trim();
}

const door = (localId: number, x: number, name: string | null): OfferedDoor => ({
  door: { plugin: "Skyrim.esm", localId },
  name,
  position: [x, 0, 0],
});
const named = door(1, 700, "Palace of the Kings");
const internal = door(2, 1400, "WHIntDoor01");
const unnamed = door(3, 2100, null);

describe("the doors without a path", () => {
  const setup: DoorListSetup = {
    offered: [named, internal, unnamed],
    total: 7,
    chosen: null,
    reference: { point: [0, 0, 0], from: "view" },
    left: 0,
  };

  test("say what they are and what a click does", () => {
    const text = words(doorList("en", setup));
    assert.match(text, /Doors without a path/);
    assert.match(text, /No path leads to these doors, so characters cannot walk through them\./);
    assert.match(text, /Click one to see it in the view\./);
    assert.match(text, /The 3 nearest of 7\./);
  });

  test("name a door as a player reads it, the editor's name only beside it, with its distance", () => {
    const markup = doorList("en", setup);
    const names = [...markup.matchAll(/class="path-edit-door-name">([^<]*)</g)].map((m) => m[1]);
    assert.deepEqual(names, ["Palace of the Kings", "Door", "Door"]);
    const asides = [...markup.matchAll(/class="path-edit-door-aside">([^<]*)</g)].map((m) => m[1]);
    assert.deepEqual(asides, ["10 m away", "WHIntDoor01 · 20 m away", "30 m away"]);
    assert.match(markup, /title="Measured from the middle of the view\."/);
  });

  test("offer nothing to do until one is chosen", () => {
    const markup = doorList("en", setup);
    assert.doesNotMatch(markup, /Attach this door/);
    assert.equal([...markup.matchAll(/aria-pressed="true"/g)].length, 0);
  });

  test("under the door chosen: where it is shown, what it means, and the next step", () => {
    const markup = doorList("en", { ...setup, chosen: internal });
    assert.equal([...markup.matchAll(/aria-pressed="true"/g)].length, 1);
    const text = words(markup);
    assert.match(text, /Ringed in blue in the view\./);
    assert.match(text, /Many doors are meant to stay shut/);
    assert.match(text, /Attach this door/);
    assert.match(text, /Leave it/);
    // The next step stands right under the door chosen, not under another.
    const chosenRow = markup.slice(markup.indexOf('data-chosen="true"'));
    assert.ok(chosenRow.indexOf("WHIntDoor01") < chosenRow.indexOf("Attach this door"));
  });

  test("distances from what is picked say so", () => {
    const markup = doorList("en", { ...setup, reference: { point: [0, 0, 0], from: "pick" } });
    assert.match(markup, /title="Measured from what you picked\."/);
  });

  test("doors left as they are can be shown again", () => {
    const text = words(doorList("en", { ...setup, left: 2 }));
    assert.match(text, /2 doors left as they are\. Show again/);
  });

  test("are in German too", () => {
    const text = words(doorList("de", { ...setup, chosen: named }));
    assert.match(text, /Türen ohne Weg/);
    assert.match(text, /Zu diesen Türen führt kein Weg/);
    assert.match(text, /10 m entfernt/);
    assert.match(text, /Tür/);
    assert.match(text, /Diese Tür anschließen/);
    assert.match(text, /So lassen/);
  });
});

describe("a repair chosen on the page of paths", () => {
  test("says it is repaired and comes into the game with the patch, and sends nowhere", () => {
    const markup = repairChosen("en", true);
    assert.match(words(markup), /Repaired: comes into the game with the patch/);
    assert.doesNotMatch(words(markup), /Write the patch/);
    assert.match(markup, /data-tone="ok"/);
  });

  test("keeps where it is kept and when the game gets it in the tooltip", () => {
    const markup = repairChosen("en", true);
    assert.match(markup, /Repair chosen\. It is kept in the patch “Windhelm fixes”/);
    assert.match(markup, /Nothing changes in the game yet/);
  });

  test("offers deciding again and a quiet link to the patch", () => {
    const markup = repairChosen("en", true);
    assert.match(markup, /Decide again/);
    assert.match(markup, /In the patch/);
  });

  test("without the patches read, it has no link to a patch", () => {
    const text = words(repairChosen("en", false));
    assert.match(text, /Decide again/);
    assert.doesNotMatch(text, /In the patch/);
  });

  test("kept in a patch somebody else made, it names that patch and has no link", () => {
    const markup = repairChosen("en", true, true);
    assert.match(words(markup), /Repaired: comes into the game with the patch “Shared paths”/);
    assert.doesNotMatch(markup, /Windhelm fixes/);
    assert.doesNotMatch(words(markup), /In the patch/);
    assert.match(words(markup), /Decide again/);
  });

  test("in German too", () => {
    const markup = repairChosen("de", true);
    assert.match(words(markup), /Repariert: kommt mit dem Patch ins Spiel/);
    assert.match(markup, /Im Spiel ändert sich noch nichts/);
    assert.match(words(markup), /Im Patch/);
  });
});
