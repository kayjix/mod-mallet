import { type ReactNode, useEffect, useState } from "react";
import { useSession } from "./Actions";
import { achievementUiTexts } from "./achievement-texts";
import { AchievementsTab } from "./achievements-settings";
import type { NamedPlaces } from "./api";
import { DebugTab } from "./debug-tab";
import { debugTexts } from "./debug-texts";
import type { RenderedPlaces } from "./generated/rendered-places";
import { applyTheme, initialTheme, type Lang, languages, type Theme } from "./i18n";
import { InfoTip } from "./info-tip";
import { KeySettings } from "./key-settings";
import { keyTexts } from "./key-texts";
import { MalSetting } from "./mal";
import { malTexts } from "./mal-texts";
import { Places } from "./Places";
import { MalPathsMemory, MalPathsSetting } from "./paths-mal";
import { pathsMalTexts } from "./paths-mal-texts";
import { CORES, useWorldCoresDefault } from "./paths-world-cores";
import { pathsWorldCoresTexts } from "./paths-world-cores-texts";
import { pathsWorldTexts } from "./paths-world-texts";
import { preferenceTexts } from "./preference-texts";
import { PreferencesSection } from "./preferences-settings";
import { graphicsCard } from "./render-stats";
import { settingsTexts } from "./settings-texts";
import { RECHECK_MODES, type RecheckMode } from "./setup-watch";
import { watchTextsOf } from "./setup-watch-texts";
import { Select } from "./ui/controls";
import { PageHeader, Segmented, Tabs } from "./ui/kit";

interface SettingsProps {
  places: RenderedPlaces | null;
  busy: boolean;
  onConfirmPlaces: (named: NamedPlaces, manager: string | null) => void;
  onLang: (lang: Lang) => void;
  recheck: RecheckMode;
  onRecheck: (mode: RecheckMode) => void;
}

type Tab = "general" | "places" | "keys" | "preferences" | "achievements" | "debug" | "about";

/** One setting: what it is on the left, the control on the right. */
function Row({ label, note, children }: { label: string; note?: string; children: ReactNode }) {
  return (
    <div className="row">
      <div className="row-label">
        <span>
          {label} {note !== undefined && <InfoTip text={note} />}
        </span>
      </div>
      <div className="row-control">{children}</div>
    </div>
  );
}

/**
 * The settings, in tabs: how the window looks and behaves, where Mod
 * Mallet reads, and what Mod Mallet is.
 */
export function SettingsView({
  places,
  busy,
  onConfirmPlaces,
  onLang,
  recheck,
  onRecheck,
}: SettingsProps) {
  const { t, api, lang } = useSession();
  const s = settingsTexts[lang];
  const watchText = watchTextsOf(lang);
  const [tab, setTab] = useState<Tab>("general");
  const [theme, setTheme] = useState<Theme>(initialTheme);
  const [worldCores, setWorldCores] = useWorldCoresDefault();
  const coresTexts = pathsWorldCoresTexts[lang];
  const worldTexts = pathsWorldTexts[lang];
  const [logFile, setLogFile] = useState<string | null>(null);
  // Asked once: a drawing context of its own tells which card draws.
  const [card] = useState(graphicsCard);

  useEffect(() => {
    api
      .logFile()
      .then(setLogFile)
      .catch(() => {});
  }, [api]);

  const changeTheme = (next: Theme) => {
    setTheme(next);
    applyTheme(next);
  };

  const tabs: { id: Tab; label: string }[] = [
    { id: "general", label: s.settingsTabGeneral },
    { id: "places", label: s.settingsTabPlaces },
    { id: "keys", label: keyTexts[lang].tab },
    { id: "preferences", label: preferenceTexts[lang].tab },
    { id: "achievements", label: achievementUiTexts[lang].tab },
    { id: "debug", label: debugTexts[lang].tab },
    { id: "about", label: s.settingsTabAbout },
  ];
  const themes: { id: Theme; label: string }[] = [
    { id: "system", label: s.themeSystem },
    { id: "light", label: s.themeLight },
    { id: "dark", label: s.themeDark },
  ];

  return (
    <div className="page-narrow settings-page">
      <PageHeader
        tabs={<Tabs label={t.viewSettings} items={tabs} value={tab} onChange={setTab} />}
      />
      <div className="settings-body">
        {tab === "general" && (
          <div className="stack">
            <section className="panel">
              <div className="panel-body">
                <Row label={s.settingsLanguage}>
                  <Select
                    aria-label={s.settingsLanguage}
                    value={lang}
                    onChange={(event) => onLang(event.target.value as Lang)}
                  >
                    {Object.entries(languages).map(([code, name]) => (
                      <option key={code} value={code}>
                        {name}
                      </option>
                    ))}
                  </Select>
                </Row>
                <Row label={s.settingsTheme}>
                  <Segmented
                    label={s.settingsTheme}
                    items={themes}
                    value={theme}
                    onChange={changeTheme}
                  />
                </Row>
                <Row label={watchText.setting} note={watchText.settingNote}>
                  <Segmented
                    label={watchText.setting}
                    items={RECHECK_MODES.map((id) => ({ id, label: watchText.modes[id] }))}
                    value={recheck}
                    onChange={onRecheck}
                  />
                </Row>
                <Row label={malTexts[lang].setting} note={malTexts[lang].settingNote}>
                  <MalSetting />
                </Row>
                <Row label={pathsMalTexts[lang].setting} note={pathsMalTexts[lang].settingNote}>
                  <MalPathsSetting />
                </Row>
                <Row label={pathsMalTexts[lang].forget} note={pathsMalTexts[lang].silentList}>
                  <MalPathsMemory />
                </Row>
                <Row label={coresTexts.label} note={coresTexts.note}>
                  <Segmented
                    label={coresTexts.label}
                    items={CORES.map((id) => ({
                      id,
                      label:
                        id === "few"
                          ? worldTexts.coresFew(2)
                          : id === "half"
                            ? worldTexts.coresHalf
                            : worldTexts.coresAll,
                    }))}
                    value={worldCores}
                    onChange={setWorldCores}
                  />
                </Row>
                <Row label={s.settingsLog} note={s.settingsLogNote}>
                  {logFile !== null && <code className="path">{logFile}</code>}
                  <button type="button" onClick={() => api.openFolder("logs")}>
                    {s.openLog}
                  </button>
                </Row>
              </div>
            </section>
          </div>
        )}

        {tab === "places" && places !== null && (
          <section className="panel">
            <div className="panel-head">
              <h2>{s.settingsPlaces}</h2>
            </div>
            <div className="panel-body">
              <Places places={places} t={t} busy={busy} onConfirm={onConfirmPlaces} />
            </div>
          </section>
        )}

        {tab === "keys" && <KeySettings />}

        {tab === "preferences" && <PreferencesSection />}

        {tab === "achievements" && <AchievementsTab />}
        {tab === "debug" && <DebugTab />}

        {tab === "about" && (
          <section className="panel">
            <div className="panel-body">
              <div className="about">
                <strong>Mod Mallet</strong>
                <span className="brand-tagline">{s.tagline}</span>
                <p>{s.aboutText}</p>
                <p className="about-version">
                  {s.aboutVersion(
                    __MALLET_VERSION__,
                    __MALLET_COMMIT__,
                    __MALLET_COMMIT_DATE__ === null
                      ? null
                      : new Date(__MALLET_COMMIT_DATE__).toLocaleDateString(lang),
                  )}
                </p>
                <p className="about-version">{s.aboutGraphics(card.renderer, card.software)}</p>
              </div>
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
