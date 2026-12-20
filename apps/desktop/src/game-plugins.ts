// The plugins of the games themselves, apart from any mod.

/**
 * The games' own masters: the names of the engine's list of official
 * plugins (`Game::official_plugins`), not a looser `dlc*` family.
 */
const GAME_PLUGIN =
  /^(skyrim|update|dawnguard|hearthfires|dragonborn|fallout4|dlcrobot|dlcworkshop0[123]|dlccoast|dlcnukaworld|dlcultrahighresolution|oblivion|fallout3|falloutnv)\.esm$/i;

/**
 * Creation Club content: `cc`, its author's letters, a three digit number,
 * then the name (`ccXXXSSE001-Name.esl`). A mod called `ccleaner.esp` or
 * `cc-fixes.esm` is not one.
 */
const CREATION_CLUB = /^cc[a-z]{2,8}\d{3}[\w\- ]*\.es[lm]$/i;

/** Whether a plugin is one of the game's own. */
export function isGamePlugin(plugin: string): boolean {
  return GAME_PLUGIN.test(plugin) || CREATION_CLUB.test(plugin);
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
