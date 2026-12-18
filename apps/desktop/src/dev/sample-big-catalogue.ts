// A catalogue of the size a large real setup has (about 25,000 things),
// shown with `?bigcatalogue` in the address of the sample: made up, so that
// the Assets page can be looked at and timed with as many rows as the real
// one. Every name is made up.

import type { Catalogue, CatalogueItem } from "../generated/catalogue";

/** Whether the sample's catalogue is the big one. */
export const SAMPLE_BIG_CATALOGUE =
  typeof window !== "undefined" && new URLSearchParams(window.location.search).has("bigcatalogue");

/** How many things the big catalogue adds. */
const BIG_COUNT = 25000;

const CATEGORIES: CatalogueItem["category"][] = [
  "sword",
  "dagger",
  "war-axe",
  "bow",
  "head",
  "body",
  "hands",
  "feet",
  "shield",
  "jewellery",
  "character",
  "book",
  "potion",
  "ingredient",
  "misc",
  "container",
  "furniture",
  "door",
  "activator",
  "light",
];

const WORDS = [
  "Aurelian",
  "Brightwater",
  "Cinder",
  "Dawnbreaker",
  "Ebon",
  "Frostbound",
  "Gilded",
  "Hollow",
  "Ivory",
  "Jade",
  "Knotted",
  "Lunar",
  "Mossy",
  "Northern",
  "Obsidian",
  "Pale",
  "Quiet",
  "Rusted",
  "Silver",
  "Thorn",
];

const KINDS = ["Blade", "Cuirass", "Helm", "Ring", "Flask", "Tome", "Crate", "Lantern", "Door"];

/** The plugins of the made-up mods the things come from. */
const PLUGINS = Array.from({ length: 40 }, (_, at) => `big mod ${at + 1}.esp`);

/** The made-up things, in the order the engine sorts them (by name). */
export function bigCatalogue(base: Catalogue): Catalogue {
  const items: CatalogueItem[] = [...base.items];
  for (let at = 0; at < BIG_COUNT; at += 1) {
    const plugin = PLUGINS[at % PLUGINS.length] ?? "big mod 1.esp";
    const category = CATEGORIES[((at * 2654435761) % 2147483647) % CATEGORIES.length] ?? "misc";
    const name = `${WORDS[at % WORDS.length]} ${KINDS[((at * 40503) % 65521) % KINDS.length]} ${at}`;
    items.push({
      id: `${plugin}/${(0x800 + at).toString(16).padStart(8, "0")}`,
      category,
      name,
      editorId: name.replace(/[^A-Za-z0-9]/g, ""),
      plugin,
      models: [`meshes/big/${at}.nif`],
      material: at % 3 === 0 ? "Steel" : at % 3 === 1 ? "Iron" : undefined,
      race: category === "character" ? ["Nord", "Breton", "Imperial"][at % 3] : undefined,
    });
  }
  items.sort((a, b) => (a.name ?? "").localeCompare(b.name ?? ""));
  return {
    ...base,
    items,
    sources: [
      ...base.sources,
      ...PLUGINS.map((plugin, at) => ({
        plugin,
        origin: "mod" as const,
        mod: { source: "vortex", id: `Big Mod ${at + 1}-1234-1-0`, name: `Big Mod ${at + 1}` },
      })),
    ],
  };
}
