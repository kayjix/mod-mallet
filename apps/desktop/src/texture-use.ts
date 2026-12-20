// Which textures a layer may let go of when it frees some of its blocks.

/** The paths in `freed` that none of the paths in `kept` still names. */
export function unusedTextures(freed: Iterable<string>, kept: Iterable<string>): string[] {
  const still = new Set(kept);
  const found = new Set<string>();
  for (const path of freed) {
    if (!still.has(path)) {
      found.add(path);
    }
  }
  return [...found];
}
