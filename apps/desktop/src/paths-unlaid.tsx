// The places on the page of paths where a mod placed things without paths
// (`navmeshes.objects-without-paths`, ADR 0118): a card each, with what
// lies there and why it matters, and an experimental repair that builds
// paths there on the user's click, checked and drawn before it is kept.

import { useEffect, useId, useRef, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import type { PathBuildCheck } from "./generated/path-build-check";
import type { RenderedReport, UnlaidPaths } from "./generated/rendered-report";
import { isBuilt, withPathBuild } from "./path-builds";
import { readablePlace } from "./paths-between";
import type { PathsBetweenTexts } from "./paths-between-texts";
import { CardHead, CardLine, consoleOf, ShowAll } from "./paths-card";
import type { PathsOverlay } from "./paths-layer";
import { jointsNote, leanTitle } from "./paths-relay";
import { pathsRelayTexts } from "./paths-relay-texts";
import { pathsUnlaidTexts, type Tier } from "./paths-unlaid-texts";
import { Chip, LoadingLine, Notice, type Tone } from "./ui/kit";

/** The tone of a quality tier's chip. */
export const TIER_TONE: Record<Tier, Tone> = {
  good: "ok",
  okay: "neutral",
  experimental: "warning",
};

/** The prefix of such a place's key among the page's open cards. */
const UNLAID = "unlaid:";

/** The key of a place without paths among the page's open cards; never a mesh's. */
export function unlaidKey(place: UnlaidPaths): string {
  return `${UNLAID}${place.place}|${place.plugin}`.toLowerCase();
}

/** The build of a place, as its choice keeps it. */
export function buildOf(place: UnlaidPaths) {
  return { location: place.location, plugin: place.plugin, objects: place.objects };
}

/**
 * What the view draws for a place without paths: before a check, the
 * paths that run through the mod's things in red; after it, what the
 * build takes out in red and lays in green.
 */
export function unlaidOverlay(place: UnlaidPaths, check: PathBuildCheck | null): PathsOverlay {
  if (check !== null && check.refusal == null) {
    return { removed: check.removedTriangles, added: check.addedTriangles };
  }
  return { removed: place.triangles, added: [] };
}

/** The middle of what the place concerns, to look at. */
export function unlaidMiddle(place: UnlaidPaths): [number, number, number] | null {
  const corners = place.triangles.flat();
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce(
    (total, corner) => [total[0] + corner[0], total[1] + corner[1], total[2] + corner[2]],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}

/** One place without paths in the list, as a card that opens like the others. */
export function UnlaidCard({
  report,
  place,
  open,
  onToggle,
  onCheck,
  t,
}: {
  report: RenderedReport;
  place: UnlaidPaths;
  open: boolean;
  onToggle: () => void;
  /** What the build's check found, for the view to draw; null to draw the place again. */
  onCheck: (key: string, check: PathBuildCheck | null) => void;
  t: PathsBetweenTexts;
}) {
  const { lang } = useSession();
  const s = pathsUnlaidTexts[lang];
  const readable = readablePlace(report, place);
  const bodyId = useId();
  const card = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (open) {
      card.current?.scrollIntoView({ block: "nearest" });
    }
  }, [open]);
  const unmeasured = place.unmeasured ?? 0;
  const unlaidItems = [
    { key: "objects", text: s.itemObjects(place.objects.length) },
    ...(place.blockedSquareMetres > 0
      ? [{ key: "blocked", text: s.itemBlocked(place.blockedSquareMetres) }]
      : []),
    ...(place.groundSquareMetres > 0
      ? [{ key: "ground", text: s.itemGround(place.groundSquareMetres) }]
      : []),
    ...(unmeasured > 0 ? [{ key: "unmeasured", text: s.itemUnmeasured(unmeasured) }] : []),
  ];
  return (
    <li ref={card} className="paths-card" data-open={open || undefined}>
      <button
        type="button"
        className="paths-row"
        aria-expanded={open}
        aria-controls={open ? bodyId : undefined}
        onClick={onToggle}
      >
        <span className="paths-row-place">
          {readable.near ? t.near(readable.name) : readable.name}
          {readable.aside !== null && <span className="paths-row-aside"> · {readable.aside}</span>}
        </span>
        <span className="paths-row-who">{s.who(place.plugin)}</span>
        <span className="paths-row-chips">
          <Chip tone="warning">{s.area(place.blockedSquareMetres + place.groundSquareMetres)}</Chip>
          {unmeasured > 0 && (
            <Chip tone="neutral" title={s.itemUnmeasured(unmeasured)}>
              {s.unmeasured}
            </Chip>
          )}
        </span>
        <span className="paths-row-chevron" aria-hidden="true" />
      </button>
      {open && (
        <div className="paths-card-body" id={bodyId}>
          <div className="paths-info">
            <CardHead command={consoleOf(place.location)} t={t} />
            <CardLine
              kind="problem"
              text={s.whatShort(place.plugin, place.objects.length)}
              more={`${s.what(
                place.plugin,
                place.objects.length,
                place.blockedSquareMetres,
                place.groundSquareMetres,
              )}${unmeasured > 0 ? ` ${s.itemUnmeasured(unmeasured)}` : ""} ${s.why}`}
            />
            <CardLine
              kind="suggestion"
              text={s.nextShort(place.plugin)}
              more={[s.nextPatch(place.plugin), s.nextNothing].join(" ")}
            />
            <BuildPaths place={place} onCheck={onCheck} />
            <ShowAll title={t.allProblems(unlaidItems.length)} lines={unlaidItems} />
          </div>
        </div>
      )}
    </li>
  );
}

/** The experimental repair of one place: build, look, keep or discard. */
function BuildPaths({
  place,
  onCheck,
}: {
  place: UnlaidPaths;
  onCheck: (key: string, check: PathBuildCheck | null) => void;
}) {
  const { api, lang } = useSession();
  const s = pathsUnlaidTexts[lang];
  const { decisions, setChoices } = useDecisions();
  const build = buildOf(place);
  const kept = isBuilt(decisions.choices, build);
  const key = unlaidKey(place);
  const [check, setCheck] = useState<PathBuildCheck | null | "working" | "idle">("idle");
  const run = () => {
    setCheck("working");
    api
      .pathBuild(build)
      .then((found) => {
        setCheck(found);
        onCheck(key, found);
      })
      .catch(() => setCheck(null));
  };
  // A kept build is drawn again when its card opens.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once per card opened
  useEffect(() => {
    if (kept) {
      run();
    }
  }, []);
  const keep = (on: boolean) => {
    setChoices(withPathBuild(decisions.choices, build, on));
    if (!on) {
      setCheck("idle");
      onCheck(key, null);
    }
  };

  if (check === "working") {
    return <LoadingLine text={s.checking} />;
  }
  const found = typeof check === "object" ? check : null;
  if (kept) {
    return (
      <Notice tone="ok">
        <p>{s.kept}</p>
        {found !== null && found.refusal == null && <BuildResult check={found} />}
        <div className="paths-decide">
          <button type="button" className="small quiet" onClick={() => keep(false)}>
            {s.undo}
          </button>
        </div>
      </Notice>
    );
  }
  if (found === null) {
    return (
      <div className="paths-decide">
        <button type="button" title={s.buildHint} onClick={run}>
          {s.build}
        </button>
      </div>
    );
  }
  if (found.refusal != null) {
    return (
      <Notice tone="info">
        <p>{s.refusal(found.refusal)}</p>
      </Notice>
    );
  }
  return (
    <>
      <Notice tone={found.lost.length > 0 ? "warning" : "info"}>
        <BuildResult check={found} />
        {(found.quality == null || found.quality.tier === "experimental") && (
          <p className="aside">{s.experimental}</p>
        )}
      </Notice>
      <div className="paths-decide">
        <button type="button" className="primary" onClick={() => keep(true)}>
          {s.keep}
        </button>
        <button
          type="button"
          className="quiet"
          onClick={() => {
            setCheck("idle");
            onCheck(key, null);
          }}
        >
          {s.discard}
        </button>
      </div>
    </>
  );
}

/** What a build does, in a few sentences. */
function BuildResult({ check }: { check: PathBuildCheck }) {
  const { lang } = useSession();
  const s = pathsUnlaidTexts[lang];
  const relay = pathsRelayTexts[lang];
  const unkept = check.unkeptEdges ?? 0;
  return (
    <>
      <p>
        {check.quality != null && (
          <Chip
            tone={TIER_TONE[check.quality.tier]}
            title={leanTitle(
              s.tierHint[check.quality.tier],
              s.leansOnOld,
              check.quality.leansOnOld,
              jointsNote(check.joints, pathsRelayTexts[lang].joints),
            )}
          >
            {s.tier[check.quality.tier]}
          </Chip>
        )}{" "}
        {s.built(
          check.takenOut,
          check.laid,
          check.laidSquareMetres,
          check.joined,
          check.newMeshes ?? 0,
        )}
        {unkept > 0 && (
          <>
            {" "}
            <Chip tone="neutral" title={relay.unkeptHint}>
              {relay.unkept(unkept)}
            </Chip>
          </>
        )}
      </p>
      {check.reached.length > 0 && <p>{s.reached(check.reached.join(", "))}</p>}
      {check.lost.length > 0 && (
        <p>
          <strong>{s.lost(check.lost.join(", "))}</strong> {s.lostWarning}
        </p>
      )}
    </>
  );
}
