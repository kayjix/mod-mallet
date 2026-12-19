// "Mallet your world" made up for the browser preview: a run that goes
// through its phases in a few seconds and finds seven places, one of each
// kind and a few more, with the triangles to draw. Nothing here reads a
// setup.

import type { WorldCheck, WorldChoice } from "../generated/world-check";
import type {
  PathLocation,
  WorldEstimate,
  WorldPlace,
  WorldProgress,
  WorldResults,
  WorldRunRequest,
} from "../generated/world-module";
import { placeKeyOf, placeNameOf } from "../world-choice";

type Corner = [number, number, number];
type Triangle = [Corner, Corner, Corner];

const CELL = 4096;
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** The places the sample finds: what became of them and what they hold. */
const FOUND: {
  location: PathLocation;
  group: WorldPlace["group"];
  buried: number;
  dissolved: number;
  carried?: number;
  inside?: number;
  notJudged?: number;
  protected?: number;
  graftRefusal?: WorldPlace["graftRefusal"];
  grafts?: string[];
  displaced?: boolean;
  /** Where the thorough style lays paths anew over ground whose only paths lie buried. */
  relay?: boolean;
}[] = [
  {
    location: { type: "exterior", world: "Tamriel", x: 5, y: 1 },
    group: "repairable",
    buried: 14,
    dissolved: 14,
    grafts: ["Riften Outskirts.esp"],
    displaced: true,
  },
  {
    location: { type: "exterior", world: "Tamriel", x: 7, y: 1 },
    group: "repairable",
    buried: 9,
    dissolved: 9,
    relay: true,
  },
  {
    location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
    group: "repairable",
    buried: 4,
    dissolved: 4,
    grafts: ["Patch Hub.esp", "Old Town Extra.esp"],
    displaced: true,
  },
  {
    // Paths not far under ground people walk on: left alone, laid anew by the thorough style.
    location: { type: "exterior", world: "Tamriel", x: 8, y: 1 },
    group: "intentional",
    buried: 12,
    dissolved: 0,
    protected: 12,
    relay: true,
  },
  {
    location: { type: "interior", cell: "OldTownInn" },
    group: "intentional",
    buried: 5,
    dissolved: 0,
    carried: 5,
  },
  {
    location: { type: "exterior", world: "Tamriel", x: 6, y: 3 },
    group: "intentional",
    buried: 6,
    dissolved: 0,
    carried: 6,
    protected: 6,
  },
  {
    location: { type: "exterior", world: "Tamriel", x: 7, y: 2 },
    group: "not-judged",
    buried: 0,
    dissolved: 0,
    notJudged: 7,
  },
  {
    location: { type: "exterior", world: "Tamriel", x: 5, y: 2 },
    group: "unrepairable",
    buried: 3,
    dissolved: 0,
    inside: 2,
    protected: 1,
    graftRefusal: { type: "override-changes-paths" },
  },
];

/** The fingerprint of a place in the sample; the same as long as nobody changes it. */
const fingerprintOf = (location: PathLocation) => `sample-${placeKeyOf(location)}`;

function middleOf(location: PathLocation): [number, number] {
  return location.type === "exterior"
    ? [(location.x + 0.5) * CELL, (location.y + 0.5) * CELL]
    : [27_000, 5_400];
}

/** Two triangles of a square of `size` around a point. */
function squareAt(x: number, y: number, z: number, size: number): Triangle[] {
  return [
    [
      [x - size, y - size, z],
      [x + size, y - size, z],
      [x + size, y + size, z],
    ],
    [
      [x - size, y - size, z],
      [x + size, y + size, z],
      [x - size, y + size, z],
    ],
  ];
}

/** What one place of the sample offers, with triangles to draw around its middle. */
export function sampleWorldCheck(location: PathLocation): WorldCheck | null {
  const found = FOUND.find((each) => placeKeyOf(each.location) === placeKeyOf(location));
  if (found === undefined) {
    return null;
  }
  const [x, y] = middleOf(location);
  const steps: WorldChoice["steps"] = [];
  if (found.dissolved > 0) {
    steps.push({ type: "dissolve" });
  }
  // Where the thorough style lays paths anew over the bare ground of the cut.
  const box: [number, number, number, number] = [x - 1200, y - 1200, x + 1200, y + 1200];
  const laying = sampleStyle === "thorough" && found.relay === true;
  const navmesh = `skyrim.esm:${(placeKeyOf(location).length * 977).toString(16).padStart(6, "0")}`;
  if (laying) {
    steps.push({ type: "relay", within: box });
  }
  const grafts = (found.grafts ?? []).map((loser, index) => {
    steps.push({ type: "graft", navmesh, loser });
    return {
      navmesh,
      class: "preventive" as const,
      fix: {
        type: "graft" as const,
        loser,
        doors: [],
        leftOut: 0,
        neighbours: 0,
        restored: 2,
        triangles: 4,
      },
      removed: squareAt(x + 900 + index * 1400, y - 600, 0, 500),
      added: [
        ...squareAt(x - 1000 + index * 1200, y + 400, 0, 450),
        ...squareAt(x - 1000 + index * 1200, y + 1100, 0, 450),
      ],
    };
  });
  return {
    location,
    fingerprint: fingerprintOf(location),
    provenance: {
      location,
      placed: [],
      meshes: [],
      stacks: [],
      case: found.displaced === true ? "between-mods" : "neither",
    },
    buried: [
      {
        navmesh,
        triangles: 120,
        buried: found.buried,
        carried: found.carried ?? 0,
        protected: found.protected ?? 0,
        needed: 0,
        dissolved: found.dissolved,
        cut:
          found.dissolved > 0
            ? squareAt(x, y, -300, 480).slice(0, Math.min(2, found.dissolved))
            : [],
      },
    ],
    grafts,
    ...(laying ? { relay: sampleRelay(location, x, y) } : {}),
    choice: steps.length === 0 ? null : { location, fingerprint: fingerprintOf(location), steps },
  };
}

/**
 * What lies buried in the cells beside a place of the sample: the cell to
 * its south has a few triangles deep under the land, where the place itself
 * has something to cut out.
 */
export function sampleWorldAround(location: PathLocation): WorldCheck[] {
  const found = FOUND.find((each) => placeKeyOf(each.location) === placeKeyOf(location));
  if (found === undefined || found.dissolved === 0 || location.type !== "exterior") {
    return [];
  }
  const beside: PathLocation = { ...location, y: location.y - 1 };
  const [x, y] = middleOf(beside);
  return [
    {
      location: beside,
      fingerprint: fingerprintOf(beside),
      provenance: { location: beside, placed: [], meshes: [], stacks: [], case: "neither" },
      buried: [
        {
          navmesh: "skyrim.esm:0f0974",
          triangles: 120,
          buried: 6,
          carried: 0,
          protected: 0,
          needed: 0,
          dissolved: 6,
          cut: [
            ...squareAt(x, y + 1500, -4000, 300),
            ...squareAt(x + 700, y + 1500, -4000, 300),
            ...squareAt(x + 1400, y + 1500, -4000, 300),
          ],
        },
      ],
      grafts: [],
      choice: {
        location: beside,
        fingerprint: fingerprintOf(beside),
        steps: [{ type: "dissolve" }],
      },
    },
  ];
}

function placeOf(found: (typeof FOUND)[number]): WorldPlace {
  return {
    location: found.location,
    key: placeKeyOf(found.location),
    name: placeNameOf(found.location),
    group: found.relay === true && sampleStyle === "thorough" ? "repairable" : found.group,
    buried: found.buried,
    dissolved: found.dissolved,
    inside: found.inside ?? 0,
    notJudged: found.notJudged ?? 0,
    protected: found.protected ?? 0,
    graftRefusal: found.graftRefusal ?? null,
    grafted: found.grafts?.length ?? 0,
    displaced: found.displaced === true,
    relay: found.relay === true && sampleStyle === "thorough",
    fingerprint: fingerprintOf(found.location),
  };
}

let current: WorldResults = {
  progress: { phase: "idle", paused: false, done: 0, total: 0, found: 0 },
  places: [],
  failed: 0,
  skipped: 0,
  changed: 0,
};
let paused = false;
let stopped = false;
/** The style of the run the sample last made, which the checks follow. */
let sampleStyle: WorldRunRequest["style"] = "minimal";
let running = false;
const listeners = new Set<(progress: WorldProgress) => void>();

function publish(change: Partial<WorldProgress>) {
  current = { ...current, progress: { ...current.progress, ...change } };
  for (const listener of listeners) {
    listener(current.progress);
  }
}

/** Calls `listener` as the made-up run moves on. */
export function onSampleWorldProgress(listener: (progress: WorldProgress) => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** What a run of the sample costs: a few seconds, scaled by the scope. */
export function sampleWorldEstimate(request: WorldRunRequest): WorldEstimate {
  const cells = request.scope.type === "whole" ? 5647 : request.scope.type === "area" ? 25 : 400;
  const threads = request.cores === "few" ? 2 : request.cores === "all" ? 24 : 12;
  return {
    cells,
    threads,
    seconds: Math.ceil((cells * 0.05) / Math.max(1, threads / 4)) + 6,
    known: request.scope.type !== "touched",
  };
}

/** The results so far. */
export function sampleWorldResults(): WorldResults {
  return { ...current, progress: { ...current.progress, paused } };
}

/** Starts the made-up run; it ends by itself after a few seconds. */
export async function sampleWorldStart(request: WorldRunRequest): Promise<void> {
  if (running) {
    throw new Error("a run is going on");
  }
  sampleStyle = request.style;
  running = true;
  stopped = false;
  paused = false;
  current = {
    progress: { phase: "reading", paused: false, done: 0, total: 0, found: 0 },
    places: [],
    failed: 0,
    skipped: 0,
    changed: 0,
  };
  publish({});
  void (async () => {
    const wait = async () => {
      while (paused && !stopped) {
        await sleep(100);
      }
      return !stopped;
    };
    await sleep(700);
    const cells = sampleWorldEstimate(request).cells;
    publish({ phase: "looking", total: Math.min(cells, 120) });
    for (let done = 0; done <= Math.min(cells, 120); done += 8) {
      if (!(await wait())) {
        break;
      }
      publish({ done });
      await sleep(90);
    }
    const places: WorldPlace[] = [];
    if (!stopped) {
      publish({ phase: "checking", done: 0, total: FOUND.length });
      for (const [index, found] of FOUND.entries()) {
        if (!(await wait())) {
          break;
        }
        places.push(placeOf(found));
        current = { ...current, places: [...places] };
        publish({ done: index + 1 });
        await sleep(280);
      }
    }
    current = {
      ...current,
      places,
      coverage: {
        cells: cells,
        cellsWithPaths: 5647,
        triangles: cells * 400,
        buried: 180,
        floating: 7,
        inside: 4,
        slits: 3,
        protected: 21,
        gameOwn: 63,
        islands: 38,
        unread: 22,
        whole: request.scope.type === "whole",
      },
    };
    publish({
      phase: stopped ? "stopped" : "finished",
      found: places.filter((place) => place.group === "repairable").length,
      paused: false,
    });
    running = false;
  })();
}

/** Makes the made-up run wait. */
export function sampleWorldPause(): void {
  paused = true;
}

/** Lets it go on. */
export function sampleWorldResume(): void {
  paused = false;
}

/** Stops it; what it found stays. */
export function sampleWorldCancel(): void {
  stopped = true;
  paused = false;
}

/** What laying the bare ground of the cut anew would do at a place of the sample. */
function sampleRelay(
  location: PathLocation,
  x: number,
  y: number,
): NonNullable<WorldCheck["relay"]> {
  const build = {
    location,
    objects: [],
    plugin: "",
    relay: { within: [x - 1200, y - 1200, x + 1200, y + 1200] as [number, number, number, number] },
  };
  return {
    build,
    check: {
      build,
      takenOut: 2,
      laid: 14,
      laidSquareMetres: 220,
      joined: 3,
      navmeshes: [],
      reached: [],
      lost: [],
      removedTriangles: squareAt(x + 300, y + 300, 0, 300).slice(0, 1),
      addedTriangles: [
        ...squareAt(x - 300, y - 200, 40, 380),
        ...squareAt(x + 600, y - 500, 30, 300),
      ],
    },
    tier: "good",
    offerFirst: true,
  };
}
