import { ArrowDown, ArrowUp, Check, Swords, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import { tallyOf } from "./action-outcomes";
import { errorText } from "./action-run";
import { actionTexts } from "./action-texts";
import { AssetPlaces } from "./asset-places";
import { useAssetsTexts } from "./assets-texts";
import { DuelSameness, OtherFileStage } from "./CompareOtherFile";
import { isPictured, kindOf, sameOnBothSides, sideVersionIndex } from "./compare-files";
import { useCompareFilesTexts } from "./compare-files-texts";
import {
  chosenFiles,
  duelNames,
  OTHERS,
  rankedSide,
  rankKey,
  resolveDuel,
  sideActions,
  sideName,
  useFindings,
  usePick,
} from "./Duels";
import { LoadingLine } from "./LoadingMallet";
import { type FileVerdict, fileVerdict, isTechnicalFile } from "./technical-files.ts";
import { useTechnicalFilesTexts } from "./technical-files-texts";
import { TechnicalDuelNotice, TechnicalGroup } from "./technical-parts";
import { IconButton } from "./ui/controls";
import { Disclosure, DisclosureMark } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { Notice } from "./ui/notice";

import "./assets.css";
import type { FileComparison } from "./generated/file-comparison";
import type { FilePreview } from "./generated/file-preview";
import type {
  DuelFile,
  RenderedDuel,
  RenderedFinding,
  RenderedReport,
} from "./generated/rendered-report";
import type { Texts } from "./i18n";
import { InfoTip } from "./info-tip";
import { MeshThumb } from "./mesh-thumb";
import { fileDuels } from "./Overview";
import { PreferenceMark } from "./preferences-ui";
import { RestartVortexButton } from "./restart-vortex";
import { PageHeader, SearchField, Tabs, ToggleChip, Toolbar, UndoButton } from "./ui/kit";
import { Stage, type StageItem } from "./Viewer3D";

type Topic = DuelFile["topic"];

/** Previews already asked for, by file; one scan's worth. */
type PreviewCache = Map<string, Promise<FilePreview | null>>;

/** Comparisons of other files already asked for, by duel; one scan's worth. */
type ComparisonCache = Map<string, Promise<FileComparison[] | null>>;

/**
 * The assets page (ADR 0048): where two mods bring their own textures,
 * meshes or faces for the same thing. Three columns: the duels on the
 * left, grouped by what they are about, or the ranking; the thing they
 * disagree about in the middle, seen through one camera; and every file of
 * the duel on the right, by the name of the object. Duels about placed
 * objects belong to the collisions and are not listed.
 */
export function CompareView({ report, start }: { report: RenderedReport; start: string | null }) {
  const { t, decisions } = useSession();
  const a = useAssetsTexts();
  const byId = useFindings(report.findings);
  const duels = useMemo(() => fileDuels(report), [report]);
  const [duelId, setDuelId] = useState<string | null>(
    start ??
      duels.find((rendered) => decisions[rendered.duel.id] === undefined)?.duel.id ??
      duels[0]?.duel.id ??
      null,
  );
  useEffect(() => {
    if (start !== null) {
      setDuelId(start);
    }
  }, [start]);
  const [tab, setTab] = useState<"duels" | "ranking">("duels");
  const cache = useRef<{ at: number; previews: PreviewCache; comparisons: ComparisonCache }>({
    at: report.scannedAt,
    previews: new Map(),
    comparisons: new Map(),
  });
  if (cache.current.at !== report.scannedAt) {
    cache.current = { at: report.scannedAt, previews: new Map(), comparisons: new Map() };
  }
  // A duel opened from elsewhere is shown even if it is about placed
  // objects, until the collisions take those over completely.
  const rendered = report.duels.find((candidate) => candidate.duel.id === duelId) ?? null;

  return (
    <>
      <PageHeader
        tabs={
          <Tabs
            label={a.tabsLabel}
            items={[
              { id: "duels", label: t.compareDuels },
              { id: "ranking", label: t.compareRanking },
            ]}
            value={tab}
            onChange={setTab}
          />
        }
        status={tab === "ranking" ? <InfoTip text={t.rankingHint} /> : undefined}
      />
      <div className="compare">
        <aside className="compare-left">
          {tab === "duels" ? (
            <DuelPicker duels={duels} selected={duelId} onSelect={setDuelId} />
          ) : (
            <RankingPanel duels={duels} byId={byId} />
          )}
          <ObjectsElsewhere report={report} />
        </aside>
        {rendered === null ? (
          <p className="aside compare-empty">{duels.length === 0 ? a.none : t.compareNone}</p>
        ) : (
          <DuelWorkspace
            key={rendered.duel.id}
            rendered={rendered}
            byId={byId}
            previews={cache.current.previews}
            comparisons={cache.current.comparisons}
          />
        )}
      </div>
    </>
  );
}

// ---- left: the duels ----------------------------------------------------------

/** The groups of the duel list, in this order: what a duel is about first. */
const GROUPS: Topic[] = ["faces", "textures", "meshes", "files"];

/** The group a duel is listed in: the first of its topics that is about files. */
function groupOf(rendered: RenderedDuel): Topic {
  return (
    rendered.duel.topics.find(({ topic }) => GROUPS.includes(topic))?.topic ??
    rendered.duel.files?.[0]?.topic ??
    "textures"
  );
}

function DuelPicker({
  duels,
  selected,
  onSelect,
}: {
  duels: RenderedDuel[];
  selected: string | null;
  onSelect: (id: string) => void;
}) {
  const { t, decisions, mods, ranking, decided: snapshot } = useSession();
  const a = useAssetsTexts();
  const [search, setSearch] = useState("");
  const [showDecided, setShowDecided] = useState(false);
  const [folded, setFolded] = useState<Set<Topic>>(new Set());
  const decidedCount = duels.filter((rendered) => decisions[rendered.duel.id] !== undefined).length;
  // Where nothing is open, the decided duels are listed rather than nothing.
  const allDecided = duels.length > 0 && decidedCount === duels.length;
  const showingDecided = showDecided || allDecided;
  // The patches the picks are in, as the patch page names them (ADR 0081).
  const patchNames = [
    ...new Set(
      duels.flatMap((rendered) => {
        const from = snapshot.patchesOf(`duel:${rendered.duel.id}`);
        const last = from[from.length - 1];
        return last === undefined ? [] : [last.name];
      }),
    ),
  ];
  const wanted = search.trim().toLowerCase();
  const shown = duels.filter((rendered) => {
    const { duel } = rendered;
    if (!showingDecided && decisions[duel.id] !== undefined && duel.id !== selected) {
      return false;
    }
    if (wanted === "") {
      return true;
    }
    const [first, second] = duelNames(duel, mods);
    return (
      first.toLowerCase().includes(wanted) ||
      second.toLowerCase().includes(wanted) ||
      (duel.files ?? []).some((file) => file.object?.toLowerCase().includes(wanted))
    );
  });
  const selectedGroup = duels.find((rendered) => rendered.duel.id === selected);
  const groups = GROUPS.map((group) => ({
    group,
    members: shown.filter((rendered) => groupOf(rendered) === group),
    open: duels.filter(
      (rendered) => groupOf(rendered) === group && decisions[rendered.duel.id] === undefined,
    ).length,
  })).filter(({ members }) => members.length > 0);
  const toggle = (group: Topic) => {
    const next = new Set(folded);
    if (next.has(group)) {
      next.delete(group);
    } else {
      next.add(group);
    }
    setFolded(next);
  };

  return (
    <>
      <p className="compare-summary">
        <strong>{duels.length - decidedCount}</strong> {t.compareOpenLabel} ·{" "}
        <strong>{decidedCount}</strong> {t.compareDecidedLabel}
        {decidedCount > 0 && patchNames.length > 0 && !allDecided && (
          <> {a.decidedIn(patchNames)}</>
        )}
      </p>
      {allDecided && <p className="aside">{a.allDecided(duels.length, patchNames)}</p>}
      <Toolbar stacked className="compare-filters">
        <SearchField value={search} onChange={setSearch} placeholder={t.compareSearch} wide />
        <ToggleChip
          on={showingDecided}
          disabled={allDecided}
          onChange={setShowDecided}
          label={t.compareShowDecided}
        />
      </Toolbar>
      <ul className="compare-duels">
        {groups.map(({ group, members, open }) => {
          // A search, or the duel looked at, keeps its group open.
          const isOpen =
            wanted !== "" ||
            (selectedGroup !== undefined && groupOf(selectedGroup) === group) ||
            !folded.has(group);
          return (
            <li key={group} className="assets-group">
              <button
                type="button"
                className="assets-group-head"
                aria-expanded={isOpen}
                onClick={() => toggle(group)}
              >
                <DisclosureMark open={isOpen} />
                <strong>{t.topicName[group]}</strong>
                <span className="aside">{a.groupOpen(open)}</span>
              </button>
              {isOpen && (
                <ul className="compare-duels">
                  {members.map((rendered) => (
                    <DuelEntry
                      key={rendered.duel.id}
                      rendered={rendered}
                      selected={rendered.duel.id === selected}
                      decided={decisions[rendered.duel.id]}
                      ranked={rankedSide(rendered.duel, ranking)}
                      names={duelNames(rendered.duel, mods)}
                      onSelect={onSelect}
                    />
                  ))}
                </ul>
              )}
            </li>
          );
        })}
        {shown.length === 0 && <li className="aside">{t.nothingHere}</li>}
      </ul>
    </>
  );
}

/** One duel in the list: the two mods, the winner marked, what they compete for. */
function DuelEntry({
  rendered,
  selected,
  decided,
  ranked,
  names,
  onSelect,
}: {
  rendered: RenderedDuel;
  selected: boolean;
  decided: number | undefined;
  ranked: 0 | 1 | null;
  names: readonly [string, string];
  onSelect: (id: string) => void;
}) {
  const { t } = useSession();
  const { duel } = rendered;
  return (
    <li>
      <button
        type="button"
        className="compare-duel"
        aria-current={selected ? "true" : undefined}
        data-decided={decided !== undefined}
        onClick={() => onSelect(duel.id)}
      >
        <span className="compare-duel-names">
          {([0, 1] as const).map((index) => (
            <span
              key={index}
              data-winner={decided === index}
              data-ranked={decided === undefined && ranked === index}
            >
              {names[index]}
            </span>
          ))}
        </span>
        <span className="compare-duel-topics">
          {rendered.topicLabels.join(" · ")}
          {(duel.files?.length ?? 0) > 0 && ` · ${t.compareFiles(duel.files?.length ?? 0)}`}
        </span>
      </button>
    </li>
  );
}

/**
 * The duels about placed objects are the collisions' to decide: one line
 * says how many there are and leads there.
 */
function ObjectsElsewhere({ report }: { report: RenderedReport }) {
  const { spots, decideSpot } = useSession();
  const a = useAssetsTexts();
  const files = new Set(fileDuels(report).map((rendered) => rendered.duel.id));
  const objects = report.duels.filter((rendered) => !files.has(rendered.duel.id));
  if (objects.length === 0) {
    return null;
  }
  const spot = objects
    .flatMap((rendered) => rendered.duel.findings)
    .flatMap((id) => spots.get(id) ?? [])[0];
  return (
    <p className="aside assets-elsewhere">
      {a.objectsElsewhere(objects.length)}{" "}
      {spot !== undefined && (
        <button type="button" className="small quiet" onClick={() => decideSpot(spot)}>
          {a.toCollisions}
        </button>
      )}
    </p>
  );
}

// ---- middle and right: one duel -----------------------------------------------

/** How many other files a duel is about, and how many of them its report lists. */
function otherFilesOf(rendered: RenderedDuel) {
  const count = rendered.duel.topics.find(({ topic }) => topic === "files")?.count ?? 0;
  const shown = (rendered.duel.files ?? []).filter((file) => !isPictured(file.path)).length;
  return { count, shown };
}

/**
 * The other files a duel's findings quote as examples, for reports from
 * before every file was listed.
 */
function examplesOf(rendered: RenderedDuel, byId: Map<string, RenderedFinding>): DuelFile[] {
  const paths = new Set(
    rendered.duel.findings.flatMap((id) => {
      const examples = byId.get(id)?.finding.args.examples;
      return typeof examples === "string" && examples !== "" ? examples.split(", ") : [];
    }),
  );
  return [...paths]
    .filter((path) => !isPictured(path))
    .map((path) => ({ path, topic: "files", object: null, objectKind: null }));
}

/** The files of a duel; for older reports, the files its findings name. */
function filesOf(rendered: RenderedDuel, byId: Map<string, RenderedFinding>): DuelFile[] {
  const own = rendered.duel.files ?? [];
  const { count, shown } = otherFilesOf(rendered);
  if (count > 0 && shown === 0) {
    return [...own, ...examplesOf(rendered, byId)];
  }
  if (own.length > 0) {
    return own;
  }
  const topic = rendered.duel.topics[0]?.topic ?? "textures";
  const paths = new Set(
    rendered.duel.findings.flatMap((id) =>
      (byId.get(id)?.finding.previews ?? []).map((path) => path.replace(/^data\//, "")),
    ),
  );
  return [...paths].map((path) => ({ path, topic, object: null, objectKind: null }));
}

function isMesh(path: string): boolean {
  return path.toLowerCase().endsWith(".nif");
}

/**
 * Whether a texture is one of the technical maps beside a colour map:
 * normals, gloss, glow, environment, skin, parallax. Comparing them by eye
 * says little.
 */
function isTechnical(path: string): boolean {
  return /_(n|msn|s|g|e|em|m|p|sk|b|bl|rm).dds$/i.test(path);
}

function isTexture(path: string): boolean {
  return path.toLowerCase().endsWith(".dds");
}

function preview(
  cache: PreviewCache,
  api: { filePreview: (path: string) => Promise<FilePreview | null> },
  path: string,
) {
  let found = cache.get(path);
  if (found === undefined) {
    found = api.filePreview(path).catch(() => null);
    cache.set(path, found);
  }
  return found;
}

function DuelWorkspace({
  rendered,
  byId,
  previews,
  comparisons,
}: {
  rendered: RenderedDuel;
  byId: Map<string, RenderedFinding>;
  previews: PreviewCache;
  comparisons: ComparisonCache;
}) {
  const { t, api, mods, spots, decideSpot } = useSession();
  const c = useCompareFilesTexts();
  const { duel } = rendered;
  const names = duelNames(duel, mods);
  // Where the two mods' objects collide: shown in 3D on the collisions' page.
  const placed = duel.findings
    .flatMap((id) => spots.get(id) ?? [])
    .filter((spot) => (spot.parts ?? []).length > 0);
  const every = useMemo(() => filesOf(rendered, byId), [rendered, byId]);
  const [technical, setTechnical] = useState(false);
  const technicalCount = every.filter((file) => isTechnical(file.path)).length;
  const shownFiles = technical ? every : every.filter((file) => !isTechnical(file.path));
  // Technical files (menu texts, settings, scripts, DLLs) are folded away.
  const files = shownFiles.filter((file) => !isTechnicalFile(file.path));
  const technicalFiles = shownFiles.filter((file) => isTechnicalFile(file.path));
  // Meshes first: they show the most.
  const [path, setPath] = useState<string | null>(
    files.find((file) => isMesh(file.path))?.path ?? files[0]?.path ?? every[0]?.path ?? null,
  );
  const [found, setFound] = useState<FilePreview | null | undefined>(undefined);
  // The files that are not pictures, read and compared at once for the
  // whole duel: whether they are the same decides whether there is
  // anything to decide.
  const others = useMemo(() => every.filter((file) => !isPictured(file.path)), [every]);
  const [compared, setCompared] = useState<FileComparison[] | null | undefined>(undefined);
  useEffect(() => {
    if (others.length === 0) {
      return;
    }
    let outdated = false;
    let asked = comparisons.get(duel.id);
    if (asked === undefined) {
      const folders = duel.sides.flatMap((side) => (side.mod == null ? [] : [side.mod.id]));
      asked = api
        .compareFiles(
          others.map((file) => file.path),
          folders,
        )
        .catch(() => null);
      comparisons.set(duel.id, asked);
    }
    asked.then((result) => {
      if (!outdated) {
        setCompared(result);
      }
    });
    return () => {
      outdated = true;
    };
  }, [api, comparisons, duel, others]);
  const comparisonOf = (file: string): FileComparison | null | undefined =>
    compared == null ? compared : (compared.find((comparison) => comparison.path === file) ?? null);
  useEffect(() => {
    if (path === null || !isPictured(path)) {
      return;
    }
    let outdated = false;
    setFound(undefined);
    preview(previews, api, path).then((result) => {
      if (!outdated) {
        setFound(result);
      }
    });
    return () => {
      outdated = true;
    };
  }, [api, path, previews]);

  const [nameA, nameB] = names;
  const original = t.duelOriginal;
  const items = useMemo<StageItem[]>(() => {
    if (path === null || found == null) {
      return [];
    }
    const label = (side: 0 | 1, own: boolean) => {
      const name = side === 0 ? nameA : nameB;
      return own ? name : `${name} – ${original}`;
    };
    return ([0, 1] as const).flatMap((side): StageItem[] => {
      // Each side's own version, or what it leaves in place: the game's
      // own; the same pick as the comparison of other files.
      const picked = sideVersionIndex(duel, found.versions, side);
      if (picked === null) {
        return [];
      }
      const { index, own } = picked;
      if (isMesh(path)) {
        return [{ kind: "mesh", label: label(side, own), path, version: index }];
      }
      if (isTexture(path)) {
        return [
          {
            kind: "texture",
            label: label(side, own),
            path,
            image: found.versions[index]?.image ?? null,
          },
        ];
      }
      return [];
    });
  }, [path, found, duel, nameA, nameB, original]);
  const selected = every.find((file) => file.path === path);
  const { count: otherCount, shown: otherShown } = otherFilesOf(rendered);

  return (
    <>
      <section className="compare-middle">
        <header className="compare-stage-head">
          <span className="compare-side-name" title={names[0]}>
            {names[0]}
          </span>
          <span className="compare-versus" aria-hidden="true">
            <Icon of={Swords} />
          </span>
          <span className="compare-side-name" title={names[1]}>
            {names[1]}
          </span>
        </header>
        {selected !== undefined && (
          <p className="compare-object">
            <strong>{selected.object ?? fileName(selected.path)}</strong>
            {selected.objectKind != null && (
              <span className="tag">{kindName(t, selected.objectKind)}</span>
            )}
            {isPictured(selected.path) && (
              <span className="tag">{t.topicName[selected.topic]}</span>
            )}
          </p>
        )}
        {path !== null && !isPictured(path) ? (
          <OtherFileStage
            duel={duel}
            names={names}
            path={path}
            comparison={comparisonOf(path)}
            verdict={
              selected !== undefined && isTechnicalFile(path)
                ? fileVerdict(duel, selected, comparisonOf(path))
                : null
            }
          />
        ) : path === null && placed[0] !== undefined ? (
          <div className="compare-stage-empty compare-spots">
            <p>{t.compareSpots(placed.length)}</p>
            <button
              type="button"
              className="primary"
              onClick={() => placed[0] !== undefined && decideSpot(placed[0])}
            >
              {t.compareToSpots}
            </button>
          </div>
        ) : path === null ? (
          <p className="aside compare-stage-empty">{t.duelNoPictures}</p>
        ) : found === undefined ? (
          <LoadingLine className="compare-stage-empty" text={t.previewLoading} />
        ) : items.length === 0 ? (
          <p className="aside compare-stage-empty">{t.compareCannotShow}</p>
        ) : (
          <Stage items={items} />
        )}
        {path !== null && isTexture(path) && items.length > 0 && (
          <div className="compare-flat">
            {items.map((item) =>
              item.kind === "texture" && item.image !== null ? (
                <figure key={item.label}>
                  <img className="compare-flat-image" src={item.image} alt={item.label} />
                  <figcaption>{item.label}</figcaption>
                </figure>
              ) : null,
            )}
          </div>
        )}
        {compared != null && others.length === every.length && (
          <DuelSameness duel={duel} comparisons={compared} total={otherCount} />
        )}
        <TechnicalDuelNotice rendered={rendered} byId={byId} files={every} comparisons={compared} />
        {path !== null && /\.nif$/i.test(path) && <AssetPlaces models={[path]} />}
        <DuelDecision rendered={rendered} byId={byId} />
      </section>
      <aside className="compare-right">
        <h3>
          {t.compareObjects} <span className="count">{files.length + technicalFiles.length}</span>
        </h3>
        {files.length + technicalFiles.length === 0 && <p className="aside">{t.duelNoPictures}</p>}
        {technicalCount > 0 && (
          <ToggleChip
            on={technical}
            onChange={setTechnical}
            label={t.compareTechnical(technicalCount)}
          />
        )}
        <ul className="compare-files">
          {files.map((file) => {
            const comparison = isPictured(file.path) ? null : comparisonOf(file.path);
            return (
              <FileRow
                key={file.path}
                file={file}
                selected={file.path === path}
                previews={previews}
                same={comparison == null ? null : sameOnBothSides(duel, comparison)}
                onSelect={() => setPath(file.path)}
              />
            );
          })}
        </ul>
        {technicalFiles.length > 0 && (
          <TechnicalGroup count={technicalFiles.length}>
            <ul className="compare-files">
              {technicalFiles.map((file) => {
                const comparison = comparisonOf(file.path);
                return (
                  <FileRow
                    key={file.path}
                    file={file}
                    selected={file.path === path}
                    previews={previews}
                    same={comparison == null ? null : sameOnBothSides(duel, comparison)}
                    verdict={comparison === undefined ? null : fileVerdict(duel, file, comparison)}
                    onSelect={() => setPath(file.path)}
                  />
                );
              })}
            </ul>
          </TechnicalGroup>
        )}
        {otherShown === 0 && otherCount > 0 ? (
          <p className="aside">{c.rescanForFiles}</p>
        ) : (
          otherShown < otherCount && <p className="aside">{c.moreFiles(otherCount - otherShown)}</p>
        )}
      </aside>
    </>
  );
}

function fileName(path: string): string {
  return path.split("/").pop() ?? path;
}

function kindName(t: Texts, kind: string): string {
  return t.objectKinds[kind] ?? kind;
}

/** One file of the duel: a small picture once it scrolls into view, the object's name, its kind. */
function FileRow({
  file,
  selected,
  previews,
  same,
  verdict = null,
  onSelect,
}: {
  file: DuelFile;
  selected: boolean;
  previews: PreviewCache;
  /** For files that are not pictures: whether both mods bring the same bytes, if known. */
  same: boolean | null;
  /** For a technical file: how it is decided, once known. */
  verdict?: FileVerdict | null;
  onSelect: () => void;
}) {
  const { t, api } = useSession();
  const c = useCompareFilesTexts();
  const other = isPictured(file.path) ? null : c.kinds[kindOf(file.path)];
  const technicalWords = useTechnicalFilesTexts();
  const verdictMark = verdict === null ? null : technicalWords.mark(verdict);
  const row = useRef<HTMLLIElement>(null);
  const [image, setImage] = useState<string | null>(null);
  useEffect(() => {
    const element = row.current;
    if (element === null || !isTexture(file.path)) {
      return;
    }
    let outdated = false;
    const watcher = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        watcher.disconnect();
        preview(previews, api, file.path).then((found) => {
          const last = found?.versions[found.versions.length - 1];
          if (!outdated) {
            setImage(last?.image ?? null);
          }
        });
      }
    });
    watcher.observe(element);
    return () => {
      outdated = true;
      watcher.disconnect();
    };
  }, [api, file.path, previews]);

  return (
    <li ref={row}>
      <button
        type="button"
        className="compare-file"
        aria-current={selected ? "true" : undefined}
        onClick={onSelect}
      >
        {other === null && isMesh(file.path) ? (
          <MeshThumb className="compare-thumb" path={file.path} />
        ) : (
          <span className="compare-thumb" data-kind={other !== null ? "other" : "texture"}>
            {image !== null ? (
              <img className="compare-thumb-image" src={image} alt="" />
            ) : other !== null ? (
              other.short
            ) : (
              "2D"
            )}
          </span>
        )}
        <span className="compare-file-text">
          <strong className="compare-file-name">{file.object ?? fileName(file.path)}</strong>
          <span className="aside">
            {[
              file.objectKind == null ? null : kindName(t, file.objectKind),
              other === null ? t.topicName[file.topic] : other.name,
            ]
              .filter((part) => part !== null)
              .join(" · ")}
            {same !== null && (
              <span className="compare-file-mark" data-same={same}>
                {same ? c.sameShort : c.differsShort}
              </span>
            )}
            {verdictMark !== null && same !== true && (
              <span className="compare-file-mark" data-verdict={verdict?.kind}>
                {verdictMark}
              </span>
            )}
          </span>
          <code>{file.path}</code>
        </span>
      </button>
    </li>
  );
}

/** The decision under the stage: who wins, and why Mod Mallet or the ranking would pick a side. */
export function DuelDecision({
  rendered,
  byId,
}: {
  rendered: RenderedDuel;
  byId: Map<string, RenderedFinding>;
}) {
  const { t, lang, decisions, decide, showPatch, mods, ranking } = useSession();
  const { duel } = rendered;
  const { busy, applied, error, pick } = usePick(rendered, byId);
  const names = duelNames(duel, mods);
  const decided = decisions[duel.id];
  const suggested = duel.suggestion?.side;
  const ranked = rankedSide(duel, ranking);
  // The rules and overrides a pick hands the mod manager stay there when
  // the pair is decided again; the user is told so, and where to undo them.
  const [rulesLeft, setRulesLeft] = useState<string[]>([]);
  const decideAgain = () => {
    setRulesLeft([
      ...new Set(
        duel.resolutions
          .filter((resolution) => resolution.side === decided)
          .flatMap(({ action }) =>
            action.type === "load-after"
              ? [t.duelRuleStays(action.plugin, action.after)]
              : action.type === "file-overrides"
                ? (action.leave_out ?? []).map((mod) => t.duelOverridesStay(mod.name))
                : [],
          ),
      ),
    ]);
    decide(duel.id, null);
  };
  // What each pick changes in the game, before it is made (ADR 0115).
  const picksDo = ([0, 1] as const).map((index) => ({
    index,
    steps: duel.resolutions.flatMap((resolution, at) =>
      resolution.side === index && rendered.resolutionSteps?.[at]
        ? [rendered.resolutionSteps[at]]
        : [],
    ),
    none: rendered.noStep?.[index] ?? null,
  }));

  return (
    <div className="compare-decision">
      <div className="compare-picks">
        {([0, 1] as const).map((index) => (
          <button
            type="button"
            key={index}
            className={
              decided === index || (decided === undefined && suggested === index)
                ? "primary"
                : undefined
            }
            disabled={busy}
            onClick={() => pick(index)}
          >
            {decided === index && <Icon of={Check} />} {t.duelPick(names[index])}
          </button>
        ))}
      </div>
      <p className="aside compare-why">
        {ranked !== null && <span className="ranked-mark">{t.rankedFor(names[ranked])}</span>}{" "}
        <PreferenceMark duel={duel.id} named />{" "}
        <InfoTip text={`${rendered.suggestion} (${rendered.topicLabels.join(" · ")})`} above />
      </p>
      {picksDo.some(({ steps, none }) => steps.length > 0 || none !== null) && (
        <Disclosure className="duel-picks-do" title={t.duelWhatPicksDo}>
          {picksDo.map(({ index, steps, none }) =>
            steps.length === 0 && none === null ? null : (
              <div key={index} className="duel-pick-does">
                <p className="aside">
                  <strong>{t.duelIfWins(names[index])}</strong> {none}
                </p>
                {steps.length > 0 && (
                  <ul className="aside">
                    {[...new Set(steps)].map((step) => (
                      <li key={step}>{step}</li>
                    ))}
                  </ul>
                )}
              </div>
            ),
          )}
        </Disclosure>
      )}
      {decided !== undefined && <UndoButton label={t.duelUndo} onClick={decideAgain} />}
      {decided === undefined &&
        rulesLeft.map((rule) => (
          <p key={rule} className="aside" role="status">
            {rule}
          </p>
        ))}
      {applied !== null &&
        (applied.messages.length > 0 || applied.hidden > 0 || applied.restart) && (
          <Notice tone="ok" role="status" className="duel-applied">
            {applied.messages.map((message) => (
              <p key={message}>{message}</p>
            ))}
            {applied.hidden > 0 && (
              <button type="button" className="small quiet" onClick={showPatch}>
                {t.choiceToPatch}
              </button>
            )}
            {applied.restart && <RestartVortexButton />}
          </Notice>
        )}
      <ActionFailure error={error} lang={lang} />
    </div>
  );
}

// ---- the ranking ----------------------------------------------------------------

/**
 * The mods in the order the user likes them: higher wins. A marker stands
 * for every mod not placed, so that one mod can be put below everything
 * else without placing all others. Decides the open duels in one go.
 */
function RankingPanel({
  duels,
  byId,
}: {
  duels: RenderedDuel[];
  byId: Map<string, RenderedFinding>;
}) {
  const session = useSession();
  const { t, mods, ranking, setRanking, decisions, decide, setPatchChoices } = session;
  const [search, setSearch] = useState("");
  const [confirming, setConfirming] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [result, setResult] = useState<string | null>(null);
  // What Mod Organizer leaves to the user, one step each (ADR 0064).
  const [steps, setSteps] = useState<string[]>([]);
  // Whether Vortex runs an older link, which a restart replaces (ADR 0115).
  const [restart, setRestart] = useState(false);

  // Every mod in a duel, with how many duels it is in.
  const everyMod = useMemo(() => {
    const found = new Map<string, { name: string; duels: number }>();
    for (const { duel } of duels) {
      for (const side of duel.sides) {
        const key = rankKey(side);
        const known = found.get(key);
        found.set(key, { name: sideName(side, mods), duels: (known?.duels ?? 0) + 1 });
      }
    }
    return found;
  }, [duels, mods]);
  const list = ranking.includes(OTHERS) ? ranking : [...ranking, OTHERS];
  const placed = new Set(list);
  const wanted = search.trim().toLowerCase();
  const unplaced = [...everyMod.entries()]
    .filter(([key, mod]) => !placed.has(key) && mod.name.toLowerCase().includes(wanted))
    .sort((a, b) => b[1].duels - a[1].duels || a[1].name.localeCompare(b[1].name));

  const move = (index: number, by: -1 | 1) => {
    const next = [...list];
    const other = index + by;
    if (other < 0 || other >= next.length) {
      return;
    }
    const [a, b] = [next[index], next[other]];
    if (a === undefined || b === undefined) {
      return;
    }
    next[index] = b;
    next[other] = a;
    setRanking(next);
  };
  const remove = (key: string) => setRanking(list.filter((candidate) => candidate !== key));
  const prefer = (key: string) => {
    const at = list.indexOf(OTHERS);
    setRanking([...list.slice(0, at), key, ...list.slice(at)]);
  };
  const defer = (key: string) => setRanking([...list, key]);

  const deciding = duels.filter(
    ({ duel }) => decisions[duel.id] === undefined && rankedSide(duel, list) !== null,
  );
  // How many of them the mod manager is asked to change something for.
  const handed = deciding.filter(({ duel }) => {
    const side = rankedSide(duel, list);
    return side !== null && sideActions(duel, side).actions.length > 0;
  }).length;
  const apply = async () => {
    setConfirming(false);
    setResult(null);
    setSteps([]);
    setRestart(false);
    let choices = session.patchChoices;
    let hidden = 0;
    try {
      // Files chosen in Assets stay as chosen; read once for every pair.
      const chosen = await chosenFiles(session.api);
      // Vortex deploys once, after the last pair, not after each.
      let toDeploy = false;
      let kept = 0;
      let failed = 0;
      let decidedNow = 0;
      const byHand: string[] = [];
      let stopped: string | null = null;
      setProgress({ done: 0, total: deciding.length });
      for (const [index, rendered] of deciding.entries()) {
        const { duel } = rendered;
        const side = rankedSide(duel, list);
        if (side === null) {
          continue;
        }
        const applied = await resolveDuel(session, duel, byId, side, choices, {
          steps: rendered.resolutionSteps,
          deploy: false,
          chosen,
        });
        failed += applied.failed;
        byHand.push(...applied.byHand);
        toDeploy ||= applied.toDeploy;
        kept += sideActions(duel, side, chosen).kept;
        if (applied.restart) {
          setRestart(true);
        }
        if (applied.unreachable) {
          // Without the mod manager nothing more can happen; what was
          // decided so far stays decided.
          stopped = applied.messages[applied.messages.length - 1] ?? null;
          break;
        }
        choices = applied.choices;
        hidden += applied.hidden;
        decide(duel.id, side);
        decidedNow += 1;
        setProgress({ done: index + 1, total: deciding.length });
      }
      let deployed: string | null = null;
      if (toDeploy) {
        try {
          const outcome = await session.api.runAction({ type: "deploy" }, session.lang);
          deployed = outcome.message;
          if (tallyOf(outcome.outcome.status) === "failed") {
            failed += 1;
          }
        } catch (error: unknown) {
          deployed = String(error);
          failed += 1;
        }
      }
      if (hidden > 0) {
        setPatchChoices(choices);
      }
      setSteps([...new Set(byHand)]);
      setProgress(null);
      setResult(
        [
          t.rankingDone(decidedNow, hidden, failed),
          kept > 0 ? t.duelKeptChosen(kept) : null,
          deployed,
          stopped,
        ]
          .filter((part) => part !== null)
          .join(" "),
      );
    } catch (error: unknown) {
      // What was decided before the failure stays decided; its hidden
      // findings are kept, and the user is told where it stopped.
      if (hidden > 0) {
        setPatchChoices(choices);
      }
      setResult(actionTexts[session.lang].failed(errorText(error)));
    } finally {
      setProgress(null);
    }
  };

  return (
    <div className="ranking">
      <ol className="ranking-list">
        {list.map((key, index) =>
          key === OTHERS ? (
            <li key={key} className="ranking-row ranking-others">
              <span>{t.rankingOthers(unplaced.length)}</span>
              <span className="ranking-buttons">
                <IconButton icon={ArrowUp} label={t.rankingUp} onClick={() => move(index, -1)} />
                <IconButton icon={ArrowDown} label={t.rankingDown} onClick={() => move(index, 1)} />
              </span>
            </li>
          ) : (
            <li key={key} className="ranking-row">
              <span className="ranking-name">{everyMod.get(key)?.name ?? key}</span>
              <span className="ranking-buttons">
                <IconButton icon={ArrowUp} label={t.rankingUp} onClick={() => move(index, -1)} />
                <IconButton icon={ArrowDown} label={t.rankingDown} onClick={() => move(index, 1)} />
                <IconButton icon={X} label={t.rankingRemove} onClick={() => remove(key)} />
              </span>
            </li>
          ),
        )}
      </ol>
      <div className="ranking-apply">
        {progress !== null ? (
          <p className="ranking-apply-text" role="status">
            {t.rankingRunning(progress.done, progress.total)}
          </p>
        ) : confirming ? (
          <>
            <p className="ranking-apply-text">{t.rankingConfirm(deciding.length, handed)}</p>
            <button type="button" className="primary" onClick={apply}>
              {t.rankingApply(deciding.length)}
            </button>
            <button type="button" className="quiet" onClick={() => setConfirming(false)}>
              {t.cancel}
            </button>
          </>
        ) : (
          <button
            type="button"
            className="primary"
            disabled={deciding.length === 0}
            onClick={() => setConfirming(true)}
          >
            {deciding.length === 0 ? t.rankingNothing : t.rankingApply(deciding.length)}
          </button>
        )}
        {result !== null && (
          <p className="ranking-apply-text" role="status">
            {result}
          </p>
        )}
        {restart && <RestartVortexButton />}
        {steps.length > 0 && (
          <ul className="ranking-steps">
            {steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ul>
        )}
      </div>
      <h4>{t.rankingUnplaced}</h4>
      <SearchField value={search} onChange={setSearch} placeholder={t.compareSearch} wide />
      <ul className="ranking-unplaced">
        {unplaced.map(([key, mod]) => (
          <li key={key} className="ranking-row">
            <span className="ranking-name">
              {mod.name} <span className="aside">· {t.rankingDuels(mod.duels)}</span>
            </span>
            <span className="ranking-buttons">
              <button type="button" className="small quiet" onClick={() => prefer(key)}>
                {t.rankingPrefer}
              </button>
              <button type="button" className="small quiet" onClick={() => defer(key)}>
                {t.rankingDefer}
              </button>
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
