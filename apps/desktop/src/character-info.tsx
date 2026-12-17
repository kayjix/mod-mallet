// What a placed character is, on the object card (package 16): who it is
// and what it does, read from the base character and its first package.
// Nothing for other objects.

import { useSession } from "./Actions";
import { characterOf } from "./carry-things.ts";
import type { AreaObject, AreaObjects } from "./generated/area-objects";
import { CardLine } from "./object-card";
import { PersonIcon } from "./ui/view-icons";

const texts = {
  en: {
    who: "Character",
    doing: "Does",
    unnamed: "Nameless",
    carried: "Goes along when what it stands on is moved",
    start: "Starts here",
  },
  de: {
    who: "Figur",
    doing: "Tut",
    unnamed: "Namenlos",
    carried: "Geht mit, wenn verschoben wird, worauf sie steht",
    start: "Beginnt hier",
  },
} as const;

/** The card's lines for a placed character: who, what it does, where it starts. */
export function CharacterInfo({
  object,
  area,
}: {
  object: AreaObject;
  /** The area the card's view shows. */
  area: AreaObjects | null | undefined;
}) {
  const { lang } = useSession();
  const t = texts[lang];
  const character = characterOf(object.id, area ?? null);
  if (character === null) {
    return null;
  }
  const name = character.who ?? character.base ?? t.unnamed;
  return (
    <div className="action-place-info">
      <CardLine
        icon={<PersonIcon />}
        more={
          <>
            {character.base && <p>{character.base}</p>}
            <p>{t.start}</p>
            <p>{t.carried}</p>
          </>
        }
      >
        <strong>{name}</strong>
      </CardLine>
      {character.doing && (
        <CardLine icon={<span aria-hidden="true">·</span>}>
          {t.doing}: {character.doing}
        </CardLine>
      )}
    </div>
  );
}
