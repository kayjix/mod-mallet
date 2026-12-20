// The dark palette is written twice in tokens.css (for the system's dark mode
// and for the chosen one), as a media query cannot be shared with a selector.
// This keeps the two copies the same.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = readFileSync(new URL("../src/ui/tokens.css", import.meta.url), "utf8");

/** The declarations of every block opened by `selector`, in order, one string per block. */
function blocksOf(selector: string): string[] {
  const found: string[] = [];
  let from = 0;
  for (;;) {
    const at = css.indexOf(selector, from);
    if (at < 0) {
      return found;
    }
    const open = css.indexOf("{", at);
    const close = css.indexOf("}", open);
    found.push(
      css
        .slice(open + 1, close)
        .split("\n")
        .map((line) => line.trim())
        .filter((line) => line !== "")
        .join("\n"),
    );
    from = close;
  }
}

test("the system's dark palette and the chosen one say the same", () => {
  const system = blocksOf(':root:not([data-theme="light"])');
  const chosen = blocksOf(':root[data-theme="dark"]');
  assert.ok(system.length >= 2 && chosen.length >= 2);
  for (const [index, block] of system.entries()) {
    const other = chosen[index] ?? "";
    // The chosen one also says which colour scheme it is.
    const same = other
      .split("\n")
      .filter((line) => !line.startsWith("color-scheme"))
      .join("\n");
    const own = block
      .split("\n")
      .filter((line) => !line.startsWith("color-scheme"))
      .join("\n");
    assert.equal(same, own, `block ${index}`);
  }
});
