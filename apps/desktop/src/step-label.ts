// How long a move's step is said to be.

import type { Lang } from "./i18n";
import { CM_PER_UNIT } from "./moves.ts";

/** A step's length for people, rounded to ten centimetres; German writes the comma. */
export function stepLabel(units: number, lang: Lang = "en"): string {
  const cm = Math.round((units * CM_PER_UNIT) / 10) * 10;
  if (cm < 100) {
    return `${cm} cm`;
  }
  const metres = String(cm / 100);
  return `${lang === "de" ? metres.replace(".", ",") : metres} m`;
}
