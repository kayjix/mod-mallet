import { BookOpen, Share2 } from "lucide-react";
import { useState } from "react";
import { useSession } from "./Actions";
import type { RenderedReport } from "./generated/rendered-report";
import { HomeSheet } from "./home-sheet";
import { usePromiseTexts } from "./overview-promise-texts";
import { ShareReport } from "./share-report";
import { useShareTexts } from "./share-texts";
import { SteamLine } from "./steam-line";
import { Icon } from "./ui/icon";
import { OverflowMenu } from "./ui/overflow-menu";

/** The head of the overview: the game's picture, its name and version, Mal's greeting, the menu of what is seldom needed. */
export function OverviewHead({
  name,
  picture,
  report,
  extender,
  greeting,
}: {
  name: string;
  picture: string | undefined;
  report: RenderedReport | null;
  /** The script extender's name in this game. */
  extender: string;
  greeting: string;
}) {
  const { t } = useSession();
  const p = usePromiseTexts();
  const s = useShareTexts();
  const [sheet, setSheet] = useState<"share" | "read" | null>(null);
  const close = () => setSheet(null);
  return (
    <section
      className="panel home-head"
      style={picture === undefined ? undefined : { backgroundImage: `url(${picture})` }}
    >
      <div className="home-head-text">
        <div className="home-head-top">
          <div className="home-head-name">
            <strong>{name}</strong>
            {report !== null && (
              <span>
                {report.game.version ?? t.versionUnknown}
                {report.game.extenderVersion != null &&
                  ` · ${extender} ${report.game.extenderVersion}`}
              </span>
            )}
          </div>
          {report !== null && (
            <OverflowMenu
              label={p.more}
              items={[
                {
                  label: s.share,
                  icon: <Icon of={Share2} />,
                  onClick: () => setSheet("share"),
                },
                {
                  label: t.whatWasRead,
                  icon: <Icon of={BookOpen} />,
                  onClick: () => setSheet("read"),
                },
              ]}
            />
          )}
        </div>
        <h2 className="home-greeting">{greeting}</h2>
        <SteamLine gameName={name} />
      </div>
      {sheet === "share" && (
        <HomeSheet title={s.title} onClose={close}>
          <ShareReport />
        </HomeSheet>
      )}
      {sheet === "read" && report !== null && (
        <HomeSheet title={p.readTitle} onClose={close}>
          <p className="meta">
            {t.scanStats({
              plugins: report.pluginsChecked,
              archives: report.archivesChecked,
              installers: report.installersChecked,
              meshes: report.meshesChecked,
            })}
          </p>
          <dl className="home-read">
            {report.locations.map(({ location, roleLabel, originLabel }) => (
              <div key={location.role}>
                <dt>{roleLabel}</dt>
                <dd>
                  <code>{location.path}</code>
                  <span className="origin">{location.found ? originLabel : t.notFound}</span>
                </dd>
              </div>
            ))}
          </dl>
        </HomeSheet>
      )}
    </section>
  );
}
