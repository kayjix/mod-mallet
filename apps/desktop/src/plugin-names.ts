// How the interface writes the name of a plugin and the number of an
// object. One place, so that every page spells them the same way.

/** A plugin's name without its extension. */
export const pluginName = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

/** An object's number in the plugin that places it: six capital hex digits. */
export const objectHex = (object: { localId: number }) =>
  object.localId.toString(16).toUpperCase().padStart(6, "0");
