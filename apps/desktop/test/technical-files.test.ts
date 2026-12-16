// Tests of which technical files a clear rule decides, and when a whole
// duel is settled by them. Mods and files are made up.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { FileComparison } from "../src/generated/file-comparison.ts";
import type { DuelFile, ModDuel } from "../src/generated/rendered-report.ts";
import { duelVerdict, fileVerdict, isTechnicalFile } from "../src/technical-files.ts";

const mod = (id: string) => ({ source: "vortex", id, name: id });

const duel: ModDuel = {
  id: "duel:mod:vortex:a|mod:vortex:b",
  findings: [],
  resolutions: [],
  sides: [
    { name: "A", mod: mod("a") },
    { name: "B", mod: mod("b") },
  ],
  topics: [{ topic: "files", count: 2, winning: 1 }],
};

const file = (path: string, technical?: DuelFile["technical"]): DuelFile => ({
  path,
  topic: "files",
  technical,
});

function dlls(a: boolean | null, b: boolean | null): FileComparison {
  return {
    path: "skse/plugins/x.dll",
    versions: [
      { archive: null, provider: mod("a"), size: 1, staged: false, fitsGame: a },
      { archive: null, provider: mod("b"), size: 2, staged: false, fitsGame: b },
    ],
  };
}

test("scripts, menu texts, settings and DLLs are technical; sounds and pictures are not", () => {
  for (const path of [
    "scripts/a.pex",
    "interface/translations/a_english.txt",
    "mcm/config/a/config.json",
    "skse/plugins/a.dll",
    "interface/a.swf",
  ]) {
    assert.equal(isTechnicalFile(path), true, path);
  }
  for (const path of ["sound/fx/a.xwm", "textures/a.dds", "meshes/a.nif", "docs/a.png"]) {
    assert.equal(isTechnicalFile(path), false, path);
  }
});

test("a file with the same bytes in both mods has nothing to decide", () => {
  const same: FileComparison = {
    path: "a.json",
    versions: [
      { archive: null, provider: mod("a"), size: 1, staged: false },
      { archive: null, provider: mod("b"), size: 1, staged: false, sameAs: 0 },
    ],
  };
  assert.deepEqual(fileVerdict(duel, file("a.json"), same), { kind: "identical" });
});

test("the engine's rule decides a menu text", () => {
  const verdict = fileVerdict(
    duel,
    file("interface/translations/a_english.txt", { rule: "menu-text", side: 0 }),
    null,
  );
  assert.deepEqual(verdict, { kind: "rule", rule: "menu-text", side: 0 });
});

test("the DLL the script extender accepts wins; if both or neither fit, it stays open", () => {
  const dll = file("skse/plugins/x.dll");
  assert.deepEqual(fileVerdict(duel, dll, dlls(false, true)), { kind: "dll", side: 1 });
  assert.deepEqual(fileVerdict(duel, dll, dlls(true, false)), { kind: "dll", side: 0 });
  assert.deepEqual(fileVerdict(duel, dll, dlls(true, true)), { kind: "open", recommend: 1 });
  assert.deepEqual(fileVerdict(duel, dll, dlls(null, true)), { kind: "open", recommend: 1 });
});

test("a duel is settled only when every file is technical, known and the rules agree", () => {
  const menu = file("interface/translations/a_english.txt", { rule: "menu-text", side: 1 });
  const script = file("scripts/a.pex", { rule: "script", side: 1 });
  const verdict = duelVerdict(duel, [menu, script], []);
  assert.deepEqual(verdict, { kind: "decided", side: 1, reasons: ["menu-text", "script"] });
  // One file the duel is about is not listed.
  assert.deepEqual(
    duelVerdict({ ...duel, topics: [{ topic: "files", count: 3 }] }, [menu, script], []),
    {
      kind: "open",
    },
  );
  // The rules disagree.
  const other = file("scripts/b.pex", { rule: "script", side: 0 });
  assert.deepEqual(duelVerdict(duel, [menu, other], []), { kind: "open" });
  // A sound is a matter of taste.
  assert.deepEqual(duelVerdict(duel, [menu, file("sound/a.xwm")], []), { kind: "open" });
});
