// Tests of the line that names the cleaning tool under a finding, with
// made-up toolboxes of a Vortex and a Mod Organizer setup.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { RenderedTool, RenderedToolbox } from "../src/generated/rendered-toolbox.ts";
import { toolHint } from "../src/tool-hint-text.ts";

function tool(id: string, name: string, state: RenderedTool["tool"]["state"]): RenderedTool {
  return {
    name,
    needLabel: "",
    purpose: "",
    stateLabel: "",
    tool: { id, need: "optional", state },
  };
}

const toolbox = (tools: RenderedTool[]): RenderedToolbox => ({ attention: 0, tools });

test("under Vortex the hint names the cleaning tool Vortex lists", () => {
  const box = toolbox([
    tool("vortex", "Vortex", "ready"),
    tool("xedit-clean", "SSEEdit Quick Auto Clean", "ready"),
  ]);
  const hint = toolHint("plugins.needs-cleaning", box, "en");
  assert.match(hint ?? "", /"SSEEdit Quick Auto Clean" is among your tools in Vortex/);
});

test("under Vortex without the tool it says to add it in Vortex", () => {
  const box = toolbox([tool("vortex", "Vortex", "stopped")]);
  assert.match(toolHint("plugins.identical-records", box, "en") ?? "", /add it in Vortex/);
});

test("under Mod Organizer the hint speaks of Mod Organizer, never of Vortex", () => {
  // Mod Organizer's toolbox has no line for Vortex and no tools it lists.
  const box = toolbox([tool("skse", "SKSE", "ready"), tool("seven-zip", "7-Zip", "ready")]);
  for (const lang of ["en", "de"] as const) {
    const hint = toolHint("plugins.needs-cleaning", box, lang) ?? "";
    assert.match(hint, /Mod Organizer/);
    assert.doesNotMatch(hint, /Vortex/);
  }
});

test("other findings get no hint", () => {
  const box = toolbox([tool("vortex", "Vortex", "ready")]);
  assert.equal(toolHint("plugins.missing-master", box, "en"), null);
  assert.equal(toolHint("plugins.needs-cleaning", null, "en"), null);
});
