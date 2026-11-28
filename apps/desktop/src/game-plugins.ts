// The plugins of the games themselves, apart from any mod.

const GAME_PLUGIN =
  /^(skyrim|update|dawnguard|hearthfires|dragonborn|fallout4|dlc\w*|oblivion|fallout3|falloutnv)\.esm$|^cc\w*\.es[lm]$/i;

/** Whether a plugin is one of the game's own. */
export function isGamePlugin(plugin: string): boolean {
  return GAME_PLUGIN.test(plugin);
}

/**
 * Whether a placed object is the game's own: placed by one of the game's
 * plugins, whether or not a mod moved it since (ADR 0032). Keeping a side
 * or a passage never hides it; the other mod and the game's quests may
 * count on it, and hiding would take it from the game, not from the mod.
 */
export function isTheGamesOwn(object: { plugin: string }): boolean {
  return isGamePlugin(object.plugin);
}
