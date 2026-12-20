// Tests of taking names out of the diagnostics package.

import assert from "node:assert/strict";
import { test } from "node:test";
import { diagnosticsPackage, redact } from "../src/debug-redact.ts";

test("the user's name leaves a path and the folders are cut short", () => {
  assert.equal(
    redact("opened C:\\Users\\Moritz\\AppData\\Local\\mod-mallet\\logs\\mod-mallet.log now"),
    "opened C:\\Users\\<user>\\…\\mod-mallet.log now",
  );
  assert.equal(redact("C:\\Users\\Moritz\\"), "C:\\Users\\<user>\\");
});

test("the user's name leaves a path written with slashes or doubled backslashes", () => {
  assert.equal(redact("C:/Users/Moritz/Documents/x.json"), "C:\\Users\\<user>\\…\\<file>.json");
  assert.equal(redact('{"p":"C:\\\\Users\\\\Moritz\\\\a.log"}').includes("Moritz"), false);
});

test("a path on another drive keeps the drive and the last part", () => {
  assert.equal(
    redact("F:\\SteamLibrary\\steamapps\\common\\Skyrim Special Edition"),
    "F:\\…\\<name>",
  );
  assert.equal(redact("missing: D:\\mods\\Cool Mod\\Cool Mod.esp"), "missing: D:\\…\\<plugin>.esp");
});

test("a path stops before the characters that end it in a sentence", () => {
  assert.equal(redact("(see D:\\a\\b.log), then"), "(see D:\\…\\<file>.log), then");
});

test("plugins and archives named in a sentence lose their names", () => {
  assert.equal(
    redact("Plugin Foo.esp needs Bar.ESM and Baz.bsa"),
    "Plugin <plugin>.esp needs <plugin>.esm and <archive>.bsa",
  );
});

test("names in quotes go, words of codes and keys of JSON stay", () => {
  assert.equal(redact('mod "Some Great Mod" is off'), 'mod "<name>" is off');
  assert.equal(redact("mod 'Another One'"), "mod '<name>'");
  assert.equal(
    redact('request {"id":"1a1e","action":"install-archive","mod":"Nice Mod"}'),
    'request {"id":"1a1e","action":"install-archive","mod":"<name>"}',
  );
});

test("values after a key such as mod= are names", () => {
  assert.equal(redact("deploy mod=SkyUI_5 plugin=x"), "deploy mod=<mod> plugin=<plugin>");
});

test("nothing is changed in a text without names", () => {
  const plain = "2026-11-15T20:22:55.123Z  INFO re-checked the setup findings=4 elapsed_ms=12";
  assert.equal(redact(plain), plain);
  assert.equal(redact(redact("C:\\Users\\a\\b\\c.nif")), redact("C:\\Users\\a\\b\\c.nif"));
});

test("the package says versions and counts and carries no names", () => {
  const text = diagnosticsPackage({
    appVersion: "0.8.1",
    os: "windows x86_64",
    game: "Skyrim Special Edition",
    gameVersion: "1.6.1170",
    extensionInstalled: "0.13.1",
    extensionRunning: null,
    mods: 12,
    plugins: 30,
    findings: 4,
    cacheBytes: 2048,
    cacheAgeSecs: 60,
    problems: [
      {
        source: "app",
        level: "warn",
        time: "2026-12-17T10:00:00Z",
        text: "cannot read C:\\Users\\Moritz\\x\\Foo.esp",
      },
    ],
    appLog: ["2026-12-17T10:00:00Z  WARN cannot read C:\\Users\\Moritz\\x\\Foo.esp"],
    extensionLog: null,
  });
  assert.match(text, /Mod Mallet: 0\.8\.1/);
  assert.match(text, /Counts: 12 mods, 30 plugins, 4 findings/);
  assert.match(text, /installed 0\.13\.1, running no/);
  assert.match(text, /Last problems \(1\)/);
  assert.equal(text.includes("Moritz"), false);
  assert.equal(text.includes("Foo"), false);
  assert.equal(text.includes("Vortex extension log"), false);
});

test("the user's name leaves a Linux home path", () => {
  const text = redact("read /home/moritz/.local/share/mod-mallet/cache.sqlite");
  assert.equal(text.includes("moritz"), false);
  assert.ok(text.includes("/home/<user>"));
});

test("only the files Mod Mallet writes keep their names", () => {
  assert.equal(
    redact("C:\\Users\\Moritz\\x\\SkyUI_Config.ini and D:\\a\\Cool.dll"),
    "C:\\Users\\<user>\\…\\<file>.ini and D:\\…\\<file>.dll",
  );
  assert.equal(
    redact("read SkyUI_Config.ini, Cool.json and notes.txt"),
    "read <file>.ini, <file>.json and <file>.txt",
  );
  assert.equal(
    redact("C:\\Users\\Moritz\\AppData\\Local\\mod-mallet\\logs\\mod-mallet.log"),
    "C:\\Users\\<user>\\…\\mod-mallet.log",
  );
  const own = "read settings.json, cache-fallout4.sqlite, extension.log, Plugins.txt";
  assert.equal(redact(own), own);
  assert.equal(redact("see D:\\a\\mod-mallet.log.ini"), "see D:\\…\\<file>.ini");
});
