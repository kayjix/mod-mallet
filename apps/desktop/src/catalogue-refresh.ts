// Reading a thing's versions again after a choice was put into the game
// (ADR 0054). Vortex answers once it has the file overrides, and deploys
// afterwards; until it has, the versions read as before. So they are read
// again a few times, a little apart, until the choice shows or the waits
// run out. Only reads.

/** How long to wait before each reading after a choice, in milliseconds. */
export const REFRESH_DELAYS: readonly number[] = [0, 1500, 5000, 15000];

/**
 * Reads with `read` after each of `delays` (waited with `wait`), handing
 * each result to `show`, until `settled` says the choice shows or the
 * delays run out; stops early when `live` says nobody is looking any more.
 * A reading that fails is skipped.
 */
export async function refreshAfterChoice<T>(
  read: () => Promise<T>,
  show: (found: T) => void,
  settled: (found: T) => boolean,
  live: () => boolean,
  wait: (ms: number) => Promise<void>,
  delays: readonly number[] = REFRESH_DELAYS,
): Promise<void> {
  for (const delay of delays) {
    await wait(delay);
    if (!live()) {
      return;
    }
    let found: T;
    try {
      found = await read();
    } catch {
      continue;
    }
    if (!live()) {
      return;
    }
    show(found);
    if (settled(found)) {
      return;
    }
  }
}
