// What was measured of the places, kept on disk for as long as the setup
// looks the same, so that a restart or a scan that found nothing new does
// not measure again (ADR 0120).

import type { Api } from "./api";
import type { RenderedReport } from "./generated/rendered-report";
import type { StageSegment } from "./segments";
import { measuredPlaces } from "./take-suggestions-run";

const NAMESPACE = "measured";
const KEY = "survey";

/** Keeps every new measurement on disk. Returns what stops it. */
export function keepMeasured(api: Api): () => void {
  measuredPlaces.onChange = (places) => {
    api.keptPut(NAMESPACE, KEY, JSON.stringify([...places])).catch(() => {});
  };
  return () => {
    measuredPlaces.onChange = null;
  };
}

/** Gives `report` what was measured before, if the setup still looks as it did. */
export async function seedMeasured(api: Api, report: RenderedReport): Promise<void> {
  try {
    const text = await api.keptGet(NAMESPACE, KEY);
    if (text !== null) {
      measuredPlaces.seed(report, JSON.parse(text) as [string, StageSegment[]][]);
    }
  } catch {
    // What was kept is a convenience; without it the places are measured again.
  }
}
