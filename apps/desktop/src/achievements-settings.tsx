// The Achievements tab of the settings (package 19): the achievements
// earned with the day, the ones still locked as greyed hints, the mallet
// skins with a small preview, and the switch for the Steam line.

import { Lock, Trophy } from "lucide-react";
import { useSession } from "./Actions";
import { achievementText, skinNames } from "./achievement-texts";
import { ACHIEVEMENTS, useProgress } from "./achievements.ts";
import { InfoTip } from "./info-tip";
import { chooseSkin, isUnlocked, SKINS, type Skin, useChosenSkin, wornSkin } from "./skins.ts";
import { setSteamLine, useSteamLineOn } from "./steam-achievements.ts";
import { useSteamAchievements } from "./steam-line";
import { Icon } from "./ui/icon";
import { Segmented } from "./ui/kit";
import { useAchievementTexts } from "./use-achievement-texts";
import "./achievements.css";

/** A small drawing of a mallet in the colours of a skin. */
function SkinPreview({ skin }: { skin: Skin }) {
  const { head, headShade, handle, handleShade, band } = skin.colours;
  return (
    <svg className="skin-preview" viewBox="0 0 64 64" aria-hidden="true">
      <g transform="rotate(45 32 32)">
        <rect x="29" y="22" width="6" height="36" rx="3" fill={handle} />
        <rect x="32" y="22" width="3" height="36" rx="1.5" fill={handleShade} />
        <rect x="29" y="44" width="6" height="4" fill={band} />
        <rect x="14" y="6" width="36" height="20" rx="7" fill={head} />
        <rect x="18" y="9" width="28" height="5" rx="2.5" fill={headShade} />
      </g>
    </svg>
  );
}

/** The tab: achievements on the left, the skins and the Steam switch on the right. */
export function AchievementsTab() {
  const { lang, game, report } = useSession();
  const text = useAchievementTexts();
  const progress = useProgress();
  const chosen = useChosenSkin();
  const steamOn = useSteamLineOn();
  const steam = useSteamAchievements();
  const titles = achievementText[lang];
  const worn = wornSkin(chosen, progress.earned);
  const earnedCount = ACHIEVEMENTS.filter((one) => one.id in progress.earned).length;
  const ordered = [
    ...ACHIEVEMENTS.filter((one) => one.id in progress.earned).sort(
      (a, b) => (progress.earned[b.id] ?? 0) - (progress.earned[a.id] ?? 0),
    ),
    ...ACHIEVEMENTS.filter((one) => !(one.id in progress.earned)),
  ];
  const gameName = report?.game.name ?? game;

  return (
    <div className="achievements-tab">
      <section className="panel achievements-panel">
        <div className="panel-head">
          <h2>{text.count(earnedCount, ACHIEVEMENTS.length)}</h2>
        </div>
        <div className="panel-body">
          <ul className="achievements-list">
            {ordered.map((one) => {
              const at = progress.earned[one.id];
              const shown = titles[one.id];
              if (shown === undefined) {
                return null;
              }
              return (
                <li key={one.id} className="achievement" data-earned={at !== undefined}>
                  <span className="achievement-badge">
                    <Icon of={at === undefined ? Lock : Trophy} size={15} />
                  </span>
                  <span className="achievement-body">
                    <strong>{shown.title}</strong>
                    <span>{shown.line}</span>
                  </span>
                  <time dateTime={at === undefined ? undefined : new Date(at).toISOString()}>
                    {at === undefined
                      ? text.locked
                      : text.earnedOn(new Date(at).toLocaleDateString(lang))}
                  </time>
                </li>
              );
            })}
          </ul>
        </div>
      </section>

      <div className="achievements-side">
        <section className="panel">
          <div className="panel-head">
            <h2>
              {text.skinsTitle} <InfoTip text={text.skinsNote} />
            </h2>
          </div>
          <div className="panel-body">
            <div className="skin-grid">
              {SKINS.map((skin) => {
                const open = isUnlocked(skin, progress.earned);
                const name = skinNames[lang][skin.id] ?? skin.id;
                const by = skin.unlockedBy === null ? undefined : titles[skin.unlockedBy]?.title;
                const note =
                  skin.unlockedBy === null
                    ? text.skinFree
                    : open
                      ? text.skinUnlockedBy(by ?? "")
                      : text.skinLockedBy(by ?? "");
                return (
                  <button
                    key={skin.id}
                    type="button"
                    className="skin"
                    aria-pressed={worn.id === skin.id}
                    disabled={!open}
                    title={note}
                    aria-label={text.skinPick(name)}
                    onClick={() => chooseSkin(skin.id)}
                  >
                    <SkinPreview skin={skin} />
                    <span>{name}</span>
                    <small>
                      {open ? (skin.unlockedBy === null ? text.skinFree : "") : text.locked}
                    </small>
                  </button>
                );
              })}
            </div>
          </div>
        </section>

        <section className="panel">
          <div className="panel-body">
            <div className="steam-row">
              <span>
                {text.steamTitle} <InfoTip text={text.steamNote} />
              </span>
              <div>
                <Segmented
                  label={text.steamTitle}
                  items={[
                    { id: "off", label: text.steamOff },
                    { id: "on", label: text.steamOn },
                  ]}
                  value={steamOn ? "on" : "off"}
                  onChange={(next) => setSteamLine(next === "on")}
                />
              </div>
            </div>
            {steamOn && steam === "loading" && <p className="meta">{text.steamLoading}</p>}
            {steamOn && steam === "unavailable" && <p className="meta">{text.steamUnavailable}</p>}
            {steamOn && typeof steam === "object" && (
              <p className="meta">
                {text.steamLine(gameName, steam.earned, steam.total, steam.missing)}
              </p>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
