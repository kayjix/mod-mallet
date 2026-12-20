// The key by which collisions name an object.

/** The key by which collisions name an object. */
export const objectKey = (plugin: string, localId: number) => `${plugin.toLowerCase()}:${localId}`;
