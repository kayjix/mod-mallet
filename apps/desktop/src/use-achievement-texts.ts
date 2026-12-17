// The window's texts of the achievements in the language in use.

import { useSession } from "./Actions";
import { type AchievementUiTexts, achievementUiTexts } from "./achievement-texts";

/** The window's texts of the achievements in the language in use. */
export function useAchievementTexts(): AchievementUiTexts {
  return achievementUiTexts[useSession().lang];
}
