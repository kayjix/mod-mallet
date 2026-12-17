// The collisions step's texts in the window's language; the words themselves
// are in `collision-step-words.ts`.

import { useSession } from "./Actions";
import { type CollisionStepTexts, collisionStepTexts } from "./collision-step-words";

export type { CollisionStepTexts, TakeLeft } from "./collision-step-words";
export { collisionStepTexts } from "./collision-step-words";

/** The collisions step's texts in the window's language. */
export function useCollisionStepTexts(): CollisionStepTexts {
  return collisionStepTexts[useSession().lang];
}
