// The one button of package 2C: "Lay the paths of this place anew". It
// checks the region on the world as the decisions leave it, shows the tier
// of the result and what is reached or lost as one slim row, and keeps the
// result as a choice of the patch. Used on the page of paths and in the
// place file.

import { useEffect, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { unlaidFloors } from "./floors";
import type { PathBuild, PathBuildCheck } from "./generated/path-build-check";
import { pairsOf } from "./patch";
import { isRelayKept, mergedRelay, withPathBuild } from "./path-builds";
import { jointsNote, type RelayArea, relayBuild, tierTitle, worldOf } from "./paths-relay";
import { pathsRelayTexts } from "./paths-relay-texts";
import { pathsUnlaidTexts } from "./paths-unlaid-texts";
import { Chip, LoadingLine } from "./ui/kit";
import "./relay-paths.css";

const TONES = { good: "ok", okay: "info", experimental: "warning" } as const;

/** The button and the row of its result, for the region `area` of the page. */
export function RelayPaths({
  area,
  onCheck,
}: {
  area: RelayArea;
  /** The check, for the view to draw; null to draw the place again. */
  onCheck?: (check: PathBuildCheck | null) => void;
}) {
  const { api, lang, ignored, patchChoices, report } = useSession();
  const s = pathsRelayTexts[lang];
  const refusals = pathsUnlaidTexts[lang];
  const { decisions, setChoices } = useDecisions();
  const kept = relayBuild(area);
  const isKept = isRelayKept(decisions.choices, kept);
  const [check, setCheck] = useState<PathBuildCheck | null | "working" | "idle">("idle");

  const run = () => {
    setCheck("working");
    const world = report == null ? undefined : worldOf(pairsOf(report, ignored), patchChoices);
    api
      .pathBuild(relayBuild(area, world))
      .then((found) => {
        setCheck(found);
        onCheck?.(found);
      })
      .catch(() => setCheck(null));
  };
  // A kept result is drawn again when its row shows.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once per row shown
  useEffect(() => {
    if (isKept) {
      run();
    }
  }, []);
  const keep = (on: boolean) => {
    setChoices(
      withPathBuild(decisions.choices, on ? mergedRelay(decisions.choices, kept) : kept, on),
    );
    if (!on) {
      setCheck("idle");
      onCheck?.(null);
    }
  };

  if (check === "working") {
    return <LoadingLine text={s.checking} />;
  }
  const found = typeof check === "object" ? check : null;
  if (found?.refusal != null) {
    return (
      <div className="relay-row">
        <Chip tone="neutral">{refusals.refusal(found.refusal)}</Chip>
      </div>
    );
  }
  if (found === null && !isKept) {
    return (
      <div className="relay-row">
        <button type="button" className="small" title={s.hint} onClick={run}>
          {s.lay}
        </button>
      </div>
    );
  }
  return (
    <div className="relay-row">
      {isKept && <strong>{s.kept}</strong>}
      {found !== null && <Result check={found} />}
      {isKept ? (
        <button type="button" className="small quiet" onClick={() => keep(false)}>
          {s.undo}
        </button>
      ) : (
        <>
          <button type="button" className="small primary" onClick={() => keep(true)}>
            {s.keep}
          </button>
          <button
            type="button"
            className="small quiet"
            onClick={() => {
              setCheck("idle");
              onCheck?.(null);
            }}
          >
            {s.discard}
          </button>
        </>
      )}
    </div>
  );
}

/** What the new paths are worth and do: the tier, what is taken out and laid, what is reached and lost. */
function Result({ check }: { check: PathBuildCheck }) {
  const { lang } = useSession();
  const s = pathsRelayTexts[lang];
  const tier = check.quality?.tier ?? "experimental";
  // Floors the old paths lay on that the new ones leave bare: said, never left to be found.
  const bare =
    check.build.location.type === "interior"
      ? unlaidFloors(check.removedTriangles, check.addedTriangles)
      : [];
  return (
    <>
      <Chip
        tone={TONES[tier]}
        title={tierTitle(
          s.tierHint[tier],
          check.quality,
          s.leansOnOld,
          [jointsNote(check.joints, s.joints), s.steps(check.stepsAcross ?? 0)]
            .filter((note) => note !== "")
            .join(" "),
        )}
      >
        {s.tier[tier]}
      </Chip>
      <span>{s.result(check.takenOut, check.laid, check.laidSquareMetres)}</span>
      {check.reached.length > 0 && (
        <Chip tone="ok" title={s.reachedHint(check.reached.join(", "))}>
          {s.reached(check.reached.length)}
        </Chip>
      )}
      {check.lost.length > 0 && (
        <Chip tone="warning" title={s.lostHint(check.lost.join(", "))}>
          {s.lost(check.lost.length)}
        </Chip>
      )}
      {bare.length > 0 && (
        <Chip tone="warning" title={s.unlaidFloorsHint}>
          {s.unlaidFloors(bare.length)}
        </Chip>
      )}
      {(check.apart ?? 0) > 0 && (
        <Chip tone="warning" title={s.apartHint}>
          {s.apart(check.apart ?? 0)}
        </Chip>
      )}
      {(check.unkeptEdges ?? 0) > 0 && (
        <Chip tone="neutral" title={s.unkeptHint}>
          {s.unkept(check.unkeptEdges ?? 0)}
        </Chip>
      )}
    </>
  );
}

/** Whether `build` lays a place anew. */
export function isRelay(build: PathBuild): boolean {
  return build.relay != null;
}
