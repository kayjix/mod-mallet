// The game's own icon (ADR 0117): read once from the game's program on
// this machine and shown on the choices that keep the game's version; the
// drawn sign of the game where it cannot be read. Nothing of it ships with
// Mod Mallet.

import { useEffect, useState } from "react";
import { useSession } from "./Actions";
import type { Api } from "./api";
import { GameSignIcon } from "./ui/view-icons";

/** The icon asked for once per run, by the API it was asked from. */
const asked = new WeakMap<Api, Promise<string | null>>();

function iconOf(api: Api): Promise<string | null> {
  let found = asked.get(api);
  if (found === undefined) {
    found = api.gameIcon().catch(() => null);
    asked.set(api, found);
  }
  return found;
}

/** The game's icon, small, or its drawn sign. */
export function GameIcon() {
  const { api } = useSession();
  const [icon, setIcon] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void iconOf(api).then((found) => {
      if (live) {
        setIcon(found);
      }
    });
    return () => {
      live = false;
    };
  }, [api]);
  return icon === null ? (
    <GameSignIcon />
  ) : (
    <img className="view-sign game-icon" src={icon} alt="" aria-hidden="true" />
  );
}
