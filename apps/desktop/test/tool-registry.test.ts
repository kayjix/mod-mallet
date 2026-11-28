// Tests of the registry of tools other code adds to the 3D views (ADR
// 0095). Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { type RegisteredTool, registeredTools, registerViewTool } from "../src/tool-registry.ts";

const tool = (id: string, order: number, said = id): RegisteredTool => ({
  id,
  target: "paths",
  order,
  label: () => said,
  icon: () => null,
  run: () => said,
});

test("tools stand in their order and an id registered again replaces the tool", () => {
  const takeOutB = registerViewTool(tool("test.b", 20));
  const takeOutA = registerViewTool(tool("test.a", 10));
  assert.deepEqual(
    registeredTools("paths").map((one) => one.id),
    ["test.a", "test.b"],
  );
  assert.deepEqual(registeredTools("objects"), []);
  // The tool once it is built takes the placeholder's place.
  const takeOutBuilt = registerViewTool(tool("test.a", 10, "built"));
  assert.equal(registeredTools("paths")[0]?.label("en"), "built");
  // Taking out the replaced one leaves the new one.
  takeOutA();
  assert.equal(registeredTools("paths").length, 2);
  takeOutBuilt();
  takeOutB();
  assert.deepEqual(registeredTools("paths"), []);
});
