import assert from "node:assert/strict";
import { test } from "node:test";
import { isGamePlugin } from "../src/game-plugins.ts";

test("the games' own plugins are recognised", () => {
  for (const name of ["Skyrim.esm", "Update.esm", "DLCRobot.esm", "dlcworkshop02.esm"]) {
    assert.equal(isGamePlugin(name), true, name);
  }
  assert.equal(isGamePlugin("ccabc001-Sample.esl"), true);
  assert.equal(isGamePlugin("ccxyzsse012-Thing.esm"), true);
});

test("look-alikes of a mod are not the game's", () => {
  for (const name of [
    "dlc-fixes.esm",
    "dlcsomething.esm",
    "ccleaner.esp",
    "cc-fixes.esm",
    "Village.esp",
  ]) {
    assert.equal(isGamePlugin(name), false, name);
  }
});

test("DLC of other games and real Creation Club names are recognised", () => {
  for (const name of [
    "DeadMoney.esm",
    "Anchorage.esm",
    "DLCFrostcrag.esp",
    "Knights.esp",
    "SkyrimVR.esm",
    "ccBGSFO4001-PipBoy(Black).esl",
    "ccBGSSSE037-Curios.esl",
  ]) {
    assert.equal(isGamePlugin(name), true, name);
  }
});
