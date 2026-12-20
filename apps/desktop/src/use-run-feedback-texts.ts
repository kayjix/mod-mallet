import { useSession } from "./Actions";
import { type RunFeedbackTexts, runFeedbackTexts } from "./run-feedback-texts";

/** The run's feedback texts in the window's language. */
export function useRunFeedbackTexts(): RunFeedbackTexts {
  return runFeedbackTexts[useSession().lang];
}
