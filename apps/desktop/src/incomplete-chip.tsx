// A quiet chip that says a result is incomplete: a count, and in its ⓘ
// what is missing and why. It stays out of the way and is never a banner.

import { useSession } from "./Actions";
import { incompleteTexts } from "./incomplete-texts";
import { InfoTip } from "./info-tip";
import "./incomplete-chip.css";

/** The chip: `text` is the short count, `info` the reason shown in the ⓘ. */
export function IncompleteChip({
  text,
  info,
  above = false,
}: {
  text: string;
  info: string;
  above?: boolean;
}) {
  return (
    <span className="incomplete-chip" data-testid="incomplete-chip">
      {text} <InfoTip text={info} above={above} />
    </span>
  );
}

/** What the paths of a move could not do: the chips for what was not found or not checked. */
export function MovePathsGaps({
  paths,
}: {
  paths: { movesNotFound?: number; standingLeftOut?: number };
}) {
  const { lang } = useSession();
  const say = incompleteTexts[lang];
  const notFound = paths.movesNotFound ?? 0;
  const leftOut = paths.standingLeftOut ?? 0;
  if (notFound <= 0 && leftOut <= 0) {
    return null;
  }
  return (
    <span className="incomplete-chips">
      {notFound > 0 && (
        <IncompleteChip text={say.movesNotFound(notFound)} info={say.movesNotFoundInfo} />
      )}
      {leftOut > 0 && (
        <IncompleteChip text={say.standingLeftOut(leftOut)} info={say.standingLeftOutInfo} />
      )}
    </span>
  );
}
