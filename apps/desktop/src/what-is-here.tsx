// "What is going on here?" on the card of an object picked in a 3D view
// (package 6): which mod places it, which version of its mesh and textures
// the game shows and the others the catalogue knows (picking one hands the
// same file overrides to the mod manager as the catalogue does), the mods
// competing for its mesh, the place file of where it stands and the other
// places it is used. Bringing back the game's version, moving and hiding are
// on the card itself; this only points to them.

import { CircleHelp } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { ActionResult, useAction, useSession } from "./Actions";
import { modLabel } from "./Catalogue";
import { DuelDecision } from "./Compare";
import { refreshAfterChoice } from "./catalogue-refresh";
import { useCatalogueTexts } from "./catalogue-texts";
import { duelNames, useFindings } from "./Duels";
import type { AreaObject } from "./generated/area-objects";
import type { AssetVersion, AssetVersions } from "./generated/asset-versions";
import type { Action } from "./generated/rendered-report";
import { LoadingLine } from "./LoadingMallet";
import { placesToList } from "./model-places";
import { placesOfModel, useModelUses } from "./model-uses";
import { modelFile } from "./object-card";
import { cellAt, duelsAtModels, modelKey, type PlaceRef, placeId, placeName } from "./place-file";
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
          <Icon of={CircleHelp} size={14} /> {w.title}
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
      {object.game != null && <p className="aside">{`${w.gameChanged} ${w.gameChangedHint}`}</p>}
      {object.model === "" ? (
        <p className="aside">{w.noModel}</p>
      ) : (
        <>
          <p className="aside">
            {w.model}: <code>{modelFile(object.model)}</code>
          </p>
          <VersionsPanel model={object.model} />
          <DuelsPanel model={object.model} />
        </>
      )}
      <span className="what-is-here-links">
        <button type="button" className="small" onClick={() => openPlace?.(place)}>
          {w.placeFile}: {placeName(place)}
        </button>
      </span>
      {object.model !== "" && <Elsewhere model={object.model} here={place} />}
      <p className="aside">{w.below}</p>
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

/** The duels over files of the mods that include this model's mesh. */
function DuelsPanel({ model }: { model: string }) {
  const { lang, report, mods, decisions, openCompare } = useSession();
  const w = whatIsHereTexts[lang];
  const duels = useMemo(() => duelsAtModels(report?.duels ?? [], [model]), [report, model]);
  const byId = useFindings(report?.findings ?? []);
  if (duels.length === 0) {
    return null;
  }
  return (
    <div className="what-is-here-duels">
      <h4>{w.duels}</h4>
      {duels.map(({ rendered }) => {
        const names = duelNames(rendered.duel, mods);
        const side = decisions[rendered.duel.id];
        return (
          <div key={rendered.duel.id} className="what-is-here-duel">
            <p>
              <strong>
                {names[0]} / {names[1]}
              </strong>{" "}
              <Badge tone={side === undefined ? "warning" : "ok"}>
                {side === undefined ? w.duelOpen : w.duelWins(names[side] ?? "")}
              </Badge>{" "}
              <button
                type="button"
                className="small quiet"
                onClick={() => openCompare(rendered.duel.id)}
              >
                {w.compare}
              </button>
            </p>
            <DuelDecision rendered={rendered} byId={byId} />
          </div>
        );
      })}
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
 * marked, and the others to pick as the catalogue offers them (its action,
 * its remembered choice, its way back).
 */
function VersionsPanel({ model }: { model: string }) {
  const { api, lang, mods, scannedAt } = useSession();
  const c = useCatalogueTexts();
  const w = whatIsHereTexts[lang];
  const action = useAction();
  const id = modelChoiceId(model);
  const [versions, setVersions] = useState<AssetVersions | null | undefined>(undefined);
  const [chosen, setChosen] = useState<string | undefined>(undefined);
  const [pending, setPending] = useState<
    { version: string | null; files: string[] | undefined } | undefined
  >(undefined);
  const [refreshFor, setRefreshFor] = useState<{ version: string | null } | null>(null);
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
  // What the mod manager did is remembered once it did it, with the files it covered.
  useEffect(() => {
    if (pending === undefined || action.busy || action.outcome === null) {
      return;
    }
    if (action.outcome.outcome.status === "applied") {
      api.setAssetChoice(id, pending.version, pending.files).then(
        (all) => setChosen(all[id]),
        () => undefined,
      );
      setRefreshFor({ version: pending.version });
    }
    setPending(undefined);
  }, [action.busy, action.outcome, pending, api, id]);
  // Vortex deploys after it answers: read again until the game shows the choice.
  useEffect(() => {
    if (refreshFor === null) {
      return;
    }
    let live = true;
    void refreshAfterChoice(
      () => api.assetVersions([model]),
      setVersions,
      (found) =>
        refreshFor.version !== null &&
        (found?.versions ?? []).some(
          (version) =>
            version.id === refreshFor.version && version.shown.length === version.files.length,
        ),
      () => live,
      (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
    );
    return () => {
      live = false;
    };
  }, [api, model, refreshFor]);
  const choose = (version: string | null, choice: Action) => {
    setPending({
      version,
      files: choice.type === "file-overrides" ? choice.files : undefined,
    });
    void action.run(choice);
  };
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
  return (
    <div className="what-is-here-versions">
      <h4>{w.versionsTitle}</h4>
      {all.length === 1 && <p className="aside">{w.versionsOne}</p>}
      {all.length > 1 && <p className="aside">{w.alternatives(all.length - 1)}</p>}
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
              {chosen === version.id && <Badge>{c.versionChosen}</Badge>}
              {version.choice && !inGame(version) && (
                <button
                  type="button"
                  className="small"
                  disabled={action.busy}
                  title={w.takeHint}
                  onClick={() => version.choice && choose(version.id, version.choice)}
                >
                  {w.take}
                </button>
              )}
            </li>
          );
        })}
      </ul>
      {winning !== undefined && (
        <p className="aside" title={w.thisOneWins}>
          {w.thisOneWins}: {versionName(winning, names, c)} ·{" "}
          {w.texturesOf(winning.files.filter((file) => !file.startsWith("meshes/")).length)}
        </p>
      )}
      {chosen !== undefined && versions?.reset && (
        <button
          type="button"
          className="small quiet"
          disabled={action.busy}
          title={c.resetHint}
          onClick={() => versions.reset && choose(null, versions.reset)}
        >
          {w.reset}
        </button>
      )}
      <ActionResult state={action} />
    </div>
  );
}
