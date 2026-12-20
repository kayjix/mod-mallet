// What was measured of the places, kept on disk for as long as the setup
// looks the same, so that a restart or a scan that found nothing new does
// not measure again (ADR 0120).

import type { Api } from "./api";
import type { RenderedReport } from "./generated/rendered-report";
import { parseMeasured } from "./measured-shape";
import { measuredPlaces } from "./take-suggestions-run";

const NAMESPACE = "measured";
const KEY = "survey";

/** Keeps every new measurement on disk. Returns what stops it. */
export function keepMeasured(api: Api): () => void {
  measuredPlaces.onChange = (places) => {
    // Only a convenience: where it cannot be kept, the places are measured again next time.
    api.keptPut(NAMESPACE, KEY, JSON.stringify([...places])).catch((error: unknown) => {
      console.warn("what was measured could not be kept", error);
    });
  };
  return () => {
    measuredPlaces.onChange = null;
  };
}

/** Gives `report` what was measured before, if the setup still looks as it did. */
export async function seedMeasured(api: Api, report: RenderedReport): Promise<void> {
  try {
    const text = await api.keptGet(NAMESPACE, KEY);
    const kept = text === null ? null : parseMeasured(text);
    if (kept !== null) {
      measuredPlaces.seed(report, kept);
    }
  } catch {
    // What was kept is a convenience; without it the places are measured again.
  }
}
