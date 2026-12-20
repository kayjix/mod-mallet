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

/** What of a block names textures: the surfaces of its land and its objects. */
export interface TexturedBlock {
  land: readonly { texture: string | null }[] | string;
  objects: readonly { texture: string | null }[] | string;
}

/** The texture paths the surfaces of a loaded block name. */
export function texturesOf(entry: TexturedBlock): string[] {
  const found: string[] = [];
  for (const surfaces of [entry.land, entry.objects]) {
    if (typeof surfaces !== "string") {
      for (const surface of surfaces) {
        if (surface.texture !== null) {
          found.push(surface.texture);
        }
      }
    }
  }
  return found;
}

/**
 * The textures a layer deletes when it frees `freed` blocks and keeps
 * `kept` ones: those only the freed blocks name, and only where they are
 * made (not still loading, nor missing). The layer deletes each from the
 * GPU and from its own table.
 */
export function texturesToDelete<T extends object>(
  textures: ReadonlyMap<string, T | "loading" | "missing">,
  freed: Iterable<TexturedBlock>,
  kept: Iterable<TexturedBlock>,
): { path: string; texture: T }[] {
  const named = (blocks: Iterable<TexturedBlock>) => [...blocks].flatMap(texturesOf);
  const found: { path: string; texture: T }[] = [];
  for (const path of unusedTextures(named(freed), named(kept))) {
    const texture = textures.get(path);
    if (texture !== undefined && texture !== "loading" && texture !== "missing") {
      found.push({ path, texture });
    }
  }
  return found;
}
