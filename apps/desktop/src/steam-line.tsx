// The Steam achievements line of the overview head and what the settings
// say about it (package 19, ADR 0123).

import { useEffect, useState } from "react";
import { useSession } from "./Actions";
import "./achievements.css";
import type { SteamAchievements } from "./generated/steam-achievements";
import { useSteamLineOn } from "./steam-achievements.ts";
import { useAchievementTexts } from "./use-achievement-texts";

/** What reading the numbers came to: still reading, nothing to show, or the numbers. */
export type SteamState = "off" | "loading" | "unavailable" | SteamAchievements;

/** Reads the numbers while the switch is on; nothing is read while it is off. */
export function useSteamAchievements(): SteamState {
  const { api, game } = useSession();
  const on = useSteamLineOn();
  const [read, setRead] = useState<{ game: string; value: SteamAchievements | "failed" } | null>(
    null,
  );
  useEffect(() => {
    if (!on) {
      return;
    }
    let outdated = false;
    api
      .steamAchievements()
      .then((value) => {
        if (!outdated) {
          setRead({ game, value });
        }
      })
      .catch(() => {
        if (!outdated) {
          setRead({ game, value: "failed" });
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, on, game]);
  if (!on) {
    return "off";
  }
  if (read === null || read.game !== game) {
    return "loading";
  }
  return read.value === "failed" || read.value.status !== "read" ? "unavailable" : read.value;
}

/** The one friendly line on the overview head; nothing while the switch is off or nothing could be read. */
export function SteamLine({ gameName }: { gameName: string }) {
  const state = useSteamAchievements();
  const text = useAchievementTexts();
  if (state === "off" || state === "loading" || state === "unavailable") {
    return null;
  }
  return (
    <p className="home-steam">
      {text.steamLine(gameName, state.earned, state.total, state.missing)}
    </p>
  );
}
