// Motion in the 3D views (ADR 0095): the camera's flights and the glow of
// located objects, still where the system asks for reduced motion. Pure
// apart from asking the system, so that a test can run it.

/** How long the camera flies to a new view, in milliseconds. */
export const FLIGHT_MS = 450;

/** Whether the system asks for reduced motion. */
export function reducedMotion(): boolean {
  try {
    return globalThis.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  } catch {
    return false;
  }
}

/** How far a flight has come after `elapsed` milliseconds, eased; at once where motion is reduced. */
export function flightShare(elapsed: number, still: boolean): number {
  const share = still ? 1 : Math.min(1, Math.max(0, elapsed / FLIGHT_MS));
  return share * (2 - share);
}

/**
 * The phase of the glow of located objects after `elapsed` milliseconds:
 * two glows a second, or steadily lit where motion is reduced.
 */
export function glowPhase(elapsed: number, still: boolean): number {
  return still ? Math.PI / 2 : (elapsed / 1000) * Math.PI * 4;
}
