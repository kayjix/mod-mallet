// "Versions of its mesh and textures" on the card of an object picked in a
// 3D view (package 6, E2): which mod places it, which version of its mesh and
// textures the game shows now and how that came to be (you, the load order,
// still open), with a link to the duel in Asset collisions where it is
// decided, the place file of where it stands and the other places it is used.
// Nothing is decided here; bringing back the game's version, moving and
// hiding are on the card itself, above this.

import { CircleHelp } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useSession } from "./Actions";
import { modLabel } from "./Catalogue";
import { useCatalogueTexts } from "./catalogue-texts";
import type { AreaObject } from "./generated/area-objects";
import type { AssetVersion, AssetVersions } from "./generated/asset-versions";
import { LoadingLine } from "./LoadingMallet";
import { placesToList } from "./model-places";
import { placesOfModel, useModelUses } from "./model-uses";
import { modelFile } from "./object-card";
import { cellAt, duelsAtModels, modelKey, type PlaceRef, placeId, placeName } from "./place-file";
import { versionDecision } from "./restore-card";
import { Badge } from "./ui/controls";
import { Disclosure } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { useModelPlaces } from "./use-model-places";
import { whatIsHereTexts } from "./what-is-here-texts";
import "./what-is-here.css";

/** Where an object stands, as the 3D view that shows it knows it. */
export type StandsIn = { world: string } | { cell: string };

/** The place of an object: its interior cell, or the cell outside it lies in. */
export function placeOfObject(object: AreaObject, at: StandsIn): PlaceRef {
  return "cell" in at
    ? { type: "interior", cell: at.cell }
    : {
        type: "exterior",
        world: at.world,
        x: cellAt(object.position[0]),
        y: cellAt(object.position[1]),
      };
}

/** The identity under which a choice of a version of one model is kept. */
export const modelChoiceId = (model: string): string => `model:${modelKey(model)}`;

/** The one line on an object's card that opens what is going on there. */
export function WhatIsHere({ object, at }: { object: AreaObject; at: StandsIn }) {
  const { lang } = useSession();
  const w = whatIsHereTexts[lang];
  return (
    <Disclosure
      className="what-is-here"
      title={
        <span className="what-is-here-title" title={w.hint}>
          <Icon of={CircleHelp} size={14} /> {w.versionsTitle}
        </span>
      }
    >
      <Body object={object} place={placeOfObject(object, at)} />
    </Disclosure>
  );
}

function Body({ object, place }: { object: AreaObject; place: PlaceRef }) {
  const { lang, loadOrder, mods, showDependency, openPlace } = useSession();
  const w = whatIsHereTexts[lang];
  const plugin = (loadOrder ?? []).find(
    (each) => each.name.toLowerCase() === object.plugin.toLowerCase(),
  );
  const provider = plugin?.provider ?? null;
  const modName =
    provider === null
      ? null
      : modLabel(provider, new Map([...mods.values()].map((info) => [info.mod.id, info.mod.name])));
  const placedBy = object.id.plugin.toLowerCase() !== object.plugin.toLowerCase();
  return (
    <div className="what-is-here-body">
      <p>
        {modName === null ? w.placedByPlugin(object.plugin) : w.placedBy(modName)}
        {modName !== null && <span className="aside"> ({object.plugin})</span>}{" "}
        {modName !== null && (
          <button
            type="button"
            className="small quiet"
            onClick={() => showDependency?.({ mod: modName })}
          >
            {w.showMod}
          </button>
        )}
      </p>
      {placedBy && <p className="aside">{w.firstPlacedBy(object.id.plugin)}</p>}
      {object.model === "" ? (
        <p className="aside">{w.noModel}</p>
      ) : (
        <>
          <p className="aside">
            {w.model}: <code>{modelFile(object.model)}</code>
          </p>
          <VersionsPanel model={object.model} />
        </>
      )}
      <span className="what-is-here-links">
        <button type="button" className="small" onClick={() => openPlace?.(place)}>
          {w.placeFile}: {placeName(place)}
        </button>
      </span>
      {object.model !== "" && <Elsewhere model={object.model} here={place} />}
    </div>
  );
}

/** The other places read so far where the model stands, each one click from its place file. */
function Elsewhere({ model, here }: { model: string; here: PlaceRef }) {
  const { lang, openPlace } = useSession();
  const w = whatIsHereTexts[lang];
  useModelUses();
  const remote = useModelPlaces([model]);
  const others = placesToList(remote ?? null, placesOfModel(model))
    .places.filter((each) => placeId(each.place) !== placeId(here))
    .slice(0, 6);
  return (
    <div className="what-is-here-elsewhere">
      <p className="aside">{others.length === 0 ? w.elsewhereNone : w.elsewhere}</p>
      <span className="what-is-here-links">
        {others.map(({ place, count }) => (
          <button
            key={placeId(place)}
            type="button"
            className="small quiet"
            onClick={() => openPlace?.(place)}
          >
            {placeName(place)} ({count})
          </button>
        ))}
      </span>
    </div>
  );
}

/** The name a version goes by, as the catalogue spells it. */
function versionName(
  version: AssetVersion,
  names: Map<string, string>,
  c: ReturnType<typeof useCatalogueTexts>,
): string {
  switch (version.source.type) {
    case "game":
      return c.game;
    case "mod":
      return modLabel(version.source.mod, names);
    case "archive":
      return version.source.name;
    default:
      return c.looseFiles;
  }
}

/**
 * Every version of the model's mesh and textures, the one the game shows
 * marked, who decided that, and the way to the duel where it is decided.
 * Nothing is picked here.
 */
function VersionsPanel({ model }: { model: string }) {
  const { api, lang, mods, scannedAt, report, decisions, openCompare } = useSession();
  const c = useCatalogueTexts();
  const w = whatIsHereTexts[lang];
  const id = modelChoiceId(model);
  const [versions, setVersions] = useState<AssetVersions | null | undefined>(undefined);
  const [chosen, setChosen] = useState<string | undefined>(undefined);
  const duels = useMemo(() => duelsAtModels(report?.duels ?? [], [model]), [report, model]);
  const names = useMemo(
    () => new Map([...mods.values()].map((info) => [info.mod.id, info.mod.name])),
    [mods],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new scan reads the versions again
  useEffect(() => {
    let live = true;
    setVersions(undefined);
    api.assetVersions([model]).then(
      (found) => live && setVersions(found),
      () => live && setVersions(null),
    );
    api.assetChoices().then(
      (all) => live && setChosen(all[id]),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [api, model, id, scannedAt]);
  if (versions === undefined) {
    return <LoadingLine text={w.versionsReading} />;
  }
  const all = versions?.versions ?? [];
  if (all.length === 0) {
    return <p className="aside">{w.versionsNone}</p>;
  }
  const inGame = (version: AssetVersion) =>
    version.files.length > 0 && version.shown.length === version.files.length;
  const winning = all.find(inGame);
  const decision = versionDecision(
    all.length,
    winning !== undefined && chosen === winning.id,
    duels.map(({ rendered }) => ({ decided: decisions[rendered.duel.id] !== undefined })),
    winning !== undefined,
  );
  const duel = duels.find(({ rendered }) => decisions[rendered.duel.id] === undefined) ?? duels[0];
  return (
    <div className="what-is-here-versions">
      <ul>
        {all.slice(0, 8).map((version) => {
          const meshes = version.files.filter((file) => file.startsWith("meshes/")).length;
          const textures = version.files.length - meshes;
          return (
            <li key={version.id} className="what-is-here-version" data-shown={inGame(version)}>
              <span className="what-is-here-version-name">{versionName(version, names, c)}</span>
              <span className="aside">{c.versionBrings(meshes, textures)}</span>
              {version.shown.length > 0 && (
                <Badge tone="ok">
                  {inGame(version)
                    ? c.versionInGame
                    : c.versionPartlyInGame(version.shown.length, version.files.length)}
                </Badge>
              )}
            </li>
          );
        })}
      </ul>
      <p className="what-is-here-decision" data-decision={decision}>
        <Badge
          tone={
            decision === "open" || decision === "unknown"
              ? "warning"
              : decision === "user"
                ? "ok"
                : "neutral"
          }
        >
          {w.decision[decision]}
        </Badge>
        {(duel !== undefined || all.length > 1) && (
          <button
            type="button"
            className="small quiet"
            onClick={() => openCompare(duel?.rendered.duel.id ?? null)}
          >
            {w.decideInAssets}
          </button>
        )}
      </p>
    </div>
  );
}
