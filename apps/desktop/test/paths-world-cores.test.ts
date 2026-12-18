// Tests the cores choice of "Mallet your world" in the settings: half unless
// the user chose, "all" never by guess, and damaged kept text is the default.

import assert from "node:assert/strict";
import { test } from "node:test";
import { CORES, DEFAULT_CORES, parseCores, worldCores } from "../src/paths-world-cores.ts";
import { pathsWorldCoresTexts } from "../src/paths-world-cores-texts.ts";

test("nothing chosen is half of the cores", () => {
  assert.equal(DEFAULT_CORES, "half");
  assert.equal(parseCores(null), "half");
  assert.equal(worldCores.get(), "half");
});

test("a choice that was kept reads again, and only a real choice does", () => {
  for (const cores of CORES) {
    assert.equal(parseCores(cores), cores);
  }
  for (const text of ["", "ALL", "2", "many", "{}", " all"]) {
    assert.equal(parseCores(text), "half", text);
  }
});

test("the choices are few, half and all, in that order", () => {
  assert.deepEqual([...CORES], ["few", "half", "all"]);
});

test("a change of the default is told to everything that shows it", () => {
  let told = 0;
  const stop = worldCores.subscribe(() => {
    told += 1;
  });
  worldCores.set("few");
  worldCores.set("few");
  assert.equal(worldCores.get(), "few");
  assert.equal(told, 1);
  worldCores.set("half");
  stop();
  assert.equal(told, 2);
});

test("the settings say it in both languages", () => {
  for (const t of [pathsWorldCoresTexts.en, pathsWorldCoresTexts.de]) {
    assert.ok(t.label.length > 0 && t.note.length > 0);
  }
});
