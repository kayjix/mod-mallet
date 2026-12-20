// What writing and installing a patch reports while it runs, made up for the
// browser preview and slow enough to be seen: the phases of the real engine,
// with counts where the real one has them.

import type { PatchProgress } from "../generated/patch-progress";

const listeners = new Set<(progress: PatchProgress) => void>();

/** Calls `listener` with every report of a simulated patch. */
export function onSamplePatchProgress(listener: (progress: PatchProgress) => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const send = (phase: PatchProgress["phase"], done = 0, of = 0) => {
  for (const listener of listeners) {
    listener({ phase, done, of });
  }
};

/** Writes the plugins and reads the paths back, as `create_patch` does. */
export async function simulateWriting(): Promise<void> {
  send("moves");
  await sleep(900);
  send("paths", 0, 4);
  await sleep(1200);
  const repairs = 43;
  for (let done = 0; done <= repairs; done += 3) {
    send("read-back", done, repairs);
    await sleep(350);
  }
  send("archive");
  await sleep(700);
}

/** The whole of the install action: writing, then asking Vortex and waiting for it. */
export async function simulateInstall(): Promise<void> {
  await simulateWriting();
  send("asking");
  await sleep(1200);
  send("installing");
  await sleep(4500);
}
