// Tests that no user-facing text was saved twice-encoded: an umlaut read
// as Latin-1 and written back as UTF-8 shows as "Ã¤" instead of "ä".

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** A UTF-8 lead byte read as Latin-1, followed by a continuation byte. */
const TWICE_ENCODED = /[ÂÃ][\u0080-¿]|â€/;

function filesUnder(folder: string, wanted: (name: string) => boolean): string[] {
  const found: string[] = [];
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) {
      found.push(...filesUnder(path, wanted));
    } else if (wanted(entry.name)) {
      found.push(path);
    }
  }
  return found;
}

test("no text of the window or of the messages is encoded twice", () => {
  const here = import.meta.dirname;
  const files = [
    ...filesUnder(join(here, "..", "src"), (name) => /\.(ts|tsx)$/.test(name)),
    ...filesUnder(join(here, "..", "..", "..", "crates", "mallet-messages", "locales"), () => true),
  ];
  assert.ok(files.length > 10);
  const broken = files.filter((file) => TWICE_ENCODED.test(readFileSync(file, "utf8")));
  assert.deepEqual(broken, []);
});
