// The mark a page puts where a place was not fine in the game (package 23):
// a small warning sign whose tooltip says on which day and what the user
// wrote. Beside the "fine" mark that the same pages already show.

import { TriangleAlert } from "lucide-react";
import { useSession } from "./Actions";
import type { NotFineMark } from "./game-check-tests";
import { testPlaceTexts } from "./game-check-tests-texts";
import { dayOf } from "./game-check-texts";
import { Icon } from "./ui/icon";

/** The sign, with a tooltip. `className` is the page's own class for such a mark. */
export function NotFineSign({
  mark,
  className = "work-checked",
}: {
  mark: NotFineMark;
  className?: string;
}) {
  const { lang } = useSession();
  return (
    <span
      className={`${className} not-fine`}
      title={testPlaceTexts[lang].markTitle(dayOf(mark.at, lang), mark.note)}
    >
      <Icon of={TriangleAlert} />
    </span>
  );
}
