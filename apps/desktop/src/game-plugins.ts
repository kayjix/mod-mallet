// The plugins of the games themselves, apart from any mod.

/**
 * Skyrim's own plugins and nothing of the other games: a subset of the
 * engine's lists (`Game::official_plugins` holds the plugins of every game,
 * among them the DLCs of Fallout and Oblivion), as this window has no game
 * at hand. For the other games it recognises only Creation Club files.
 */
const GAME_PLUGIN = new Set([
  "skyrim.esm",
  "update.esm",
  "dawnguard.esm",
  "hearthfires.esm",
  "dragonborn.esm",
  "skyrimvr.esm",
  "highrestexturepack01.esp",
  "highrestexturepack02.esp",
  "highrestexturepack03.esp",
  "enderal - forgotten stories.esm",
  "skyui_se.esp",
  "fallout4.esm",
  "fallout4_vr.esm",
  "dlcrobot.esm",
  "dlcworkshop01.esm",
  "dlcworkshop02.esm",
  "dlcworkshop03.esm",
  "dlccoast.esm",
  "dlcnukaworld.esm",
  "dlcultrahighresolution.esm",
  "falloutnv.esm",
  "deadmoney.esm",
  "honesthearts.esm",
  "oldworldblues.esm",
  "lonesomeroad.esm",
  "gunrunnersarsenal.esm",
  "caravanpack.esm",
  "classicpack.esm",
  "mercenarypack.esm",
  "tribalpack.esm",
  "fallout3.esm",
  "anchorage.esm",
  "thepitt.esm",
  "brokensteel.esm",
  "pointlookout.esm",
  "zeta.esm",
  "oblivion.esm",
  "knights.esp",
  "dlcshiveringisles.esp",
  "dlcbattlehorncastle.esp",
  "dlcfrostcrag.esp",
  "dlchorses.esp",
  "dlchorsearmor.esp",
  "dlcmehrunesrazor.esp",
  "dlcorrery.esp",
  "dlcspelltomes.esp",
  "dlcthievesden.esp",
  "dlcvilelair.esp",
  "altarespmain.esp",
  "altardeluxe.esp",
  "altargymnavigation.esp",
  "tamrielleveledregion.esp",
]);

/**
 * Creation Club content: `cc`, the author's letters, a three digit number
 * and a dash, then any name (`ccABCSSE001-Name.esl`,
 * `ccABCFO4001-Name(Black).esl`). A mod called `ccleaner.esp` or
 * `cc-fixes.esm` is not one.
 */
const CREATION_CLUB = /^cc[a-z]+[a-z0-9]*\d{3}-[^\\/]*\.es[lm]$/i;

/** Whether a plugin is one of the game's own. */
export function isGamePlugin(plugin: string): boolean {
  return GAME_PLUGIN.has(plugin.toLowerCase()) || CREATION_CLUB.test(plugin);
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
