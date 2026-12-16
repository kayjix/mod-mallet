// The hooks that give the window's language to the texts of the overview's
// home, "Next up" and the wizard. The texts themselves are plain tables so
// that a script can read them.

import { useSession } from "./Actions";
import { type NextUpTexts, nextUpTexts } from "./next-up-texts";
import { type OverviewHomeTexts, overviewHomeTexts } from "./overview-home-texts";
import { type WizardTexts, wizardTexts } from "./wizard-texts";

/** The texts of "Next up" in the window's language. */
export function useNextUpTexts(): NextUpTexts {
  return nextUpTexts[useSession().lang];
}

/** The texts of the overview's home in the window's language. */
export function useOverviewHomeTexts(): OverviewHomeTexts {
  return overviewHomeTexts[useSession().lang];
}

/** The wizard's texts in the window's language. */
export function useWizardTexts(): WizardTexts {
  return wizardTexts[useSession().lang];
}
