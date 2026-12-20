// Taking a person's own names out of a text before it is shared (package
// "debug"): the user's name in a path, the folders of a drive, the names
// of mods, plugins and archives. Pure, so it is tested on its own.

/** Extensions of files that carry a mod's name, and what they are called instead. */
const PLUGIN_EXTENSIONS = ["esp", "esm", "esl"];
const ARCHIVE_EXTENSIONS = ["zip", "7z", "rar", "bsa", "ba2"];

/**
 * The file names Mod Mallet and the game's own tools write: their name says
 * nothing about the user. A fixed list, never a guess from the extension,
 * because a mod's own file (`SomeMod_Config.ini`) ends the same way.
 */
const OWN_FILE_NAMES: RegExp[] = [
  /^mod-mallet(\.previous)?\.log$/,
  /^extension\.log$/,
  /^settings\.json$/,
  /^state\.json$/,
  /^status\.json$/,
  /^fingerprints\.json$/,
  /^cache(-[a-z0-9]+)?\.sqlite(-wal|-shm)?$/,
  /^plugins\.txt$/,
  /^loadorder\.txt$/,
  /^skse64\.log$/,
];

/** Extensions of files a mod, a tool or the user may have named. */
const FILE_EXTENSIONS =
  "ini|txt|json|log|dll|exe|toml|xml|yaml|yml|cfg|sqlite|pex|psc|nif|dds|hkx|swf|wav|xwm|fuz|lip|seq|strings|bat|cmd|lnk";

/** Whether `name` is one of the files Mod Mallet itself writes. */
function isOwnFileName(name: string): boolean {
  const lower = name.toLowerCase();
  return OWN_FILE_NAMES.some((own) => own.test(lower));
}

/** What a path's last part becomes. */
function lastPart(part: string): string {
  const dot = part.lastIndexOf(".");
  if (dot <= 0) {
    return part.includes("<") ? part : "<name>";
  }
  const extension = part.slice(dot + 1).toLowerCase();
  if (PLUGIN_EXTENSIONS.includes(extension)) {
    return `<plugin>.${extension}`;
  }
  if (ARCHIVE_EXTENSIONS.includes(extension)) {
    return `<archive>.${extension}`;
  }
  if (isOwnFileName(part) || part.includes("<")) {
    return part;
  }
  return `<file>.${extension}`;
}

/**
 * A Windows path, with its drive. It runs through folders (which may
 * hold spaces) to a file name with an extension, or else to the end of the
 * line or to a character that cannot be part of a name in a sentence.
 */
const WINDOWS_PATH =
  /[A-Za-z]:[\\/]+(?:[^\\/:*?"|\r\n]+[\\/]+)*(?:[^\\/:*?"|\r\n]+?\.[A-Za-z0-9]{1,5}(?![^\s,;)\]}'"])|[^\\/:*?"|\r\n,;)\]}']*)/g;

/** The user's folder in a path, whichever way it is written. */
const USER_FOLDER = /((?:[Uu]sers|home)[\\/]+)(?!<user>)[^\\/\s"'<>:*?|]+/g;

/** A quoted name that says nothing about a person: a word of a code, an id. */
const HARMLESS_QUOTED = /^[a-z0-9]+(?:[-_][a-z0-9]+)*$/;

/** Words whose value in `key=value` is a name of the user's. */
const NAMED_KEYS = "mod|mods|plugin|plugins|name|file|archive|folder|dir|cell|world|author";

/** A path with the user's name, the folders and the file's name taken out. */
function shortenPath(path: string): string {
  const drive = path.slice(0, 2).toUpperCase();
  const parts = path
    .slice(2)
    .split(/[\\/]+/)
    .filter((part) => part !== "");
  const [first, second, ...rest] = parts;
  if (first?.toLowerCase() === "users" && second !== undefined) {
    const user = `${drive}\\Users\\<user>`;
    const last = rest.at(-1);
    return last === undefined ? `${user}\\` : `${user}\\…\\${lastPart(last)}`;
  }
  const last = parts.at(-1);
  if (last === undefined) {
    return `${drive}\\`;
  }
  return parts.length === 1 ? `${drive}\\${lastPart(last)}` : `${drive}\\…\\${lastPart(last)}`;
}

/**
 * `text` without what names a person or their mods: the user's name in
 * `C:\Users\<name>\` becomes `<user>`, the folders of any path are cut to
 * a drive and the last part, plugins and archives are `<plugin>` and
 * `<archive>`, any other file is `<file>` with its extension (only the
 * file names Mod Mallet writes itself stay), names in quotes and after `mod=`, `plugin=` and the like
 * become `<name>`. Words of Mod Mallet's own codes (`install-archive`)
 * stay, so that a log can still be read.
 */
export function redact(text: string): string {
  return (
    text
      .replace(WINDOWS_PATH, shortenPath)
      // The user's name in a folder that is not on a drive (a Linux or macOS home).
      .replace(USER_FOLDER, "$1<user>")
      // Names in quotes, except the keys of JSON and the words of codes.
      .replace(/"([^"\r\n]*)"(\s*:)?|'([^'\r\n]*)'/g, (all, double, colon, single) => {
        const inner: string = double ?? single;
        if (
          colon !== undefined ||
          inner === "" ||
          inner.includes("<") ||
          HARMLESS_QUOTED.test(inner)
        ) {
          return all;
        }
        const quote = double === undefined ? "'" : '"';
        return `${quote}<name>${quote}`;
      })
      .replace(new RegExp(`\\b(${NAMED_KEYS})=(?!<)([^\\s,;]+)`, "gi"), (_all, key: string) => {
        return `${key}=<${key.toLowerCase()}>`;
      })
      // Other files named in a sentence, except the ones Mod Mallet writes.
      .replace(new RegExp(`[^\\s"'<>\\\\/]+\\.(?:${FILE_EXTENSIONS})\\b`, "gi"), (all: string) => {
        if (isOwnFileName(all)) {
          return all;
        }
        return `<file>.${all.slice(all.lastIndexOf(".") + 1).toLowerCase()}`;
      })
      // Plugins and archives named in a sentence.
      .replace(/[^\s"'<>\\/]+\.(esp|esm|esl)\b/gi, (_all, extension: string) => {
        return `<plugin>.${extension.toLowerCase()}`;
      })
      .replace(/[^\s"'<>\\/]+\.(zip|7z|rar|bsa|ba2)\b/gi, (_all, extension: string) => {
        return `<archive>.${extension.toLowerCase()}`;
      })
  );
}

/** What the diagnostics package is made of. */
export interface PackageFacts {
  appVersion: string;
  os: string;
  game: string | null;
  gameVersion: string | null;
  extensionInstalled: string | null;
  extensionRunning: string | null;
  mods: number | null;
  plugins: number | null;
  findings: number | null;
  cacheBytes: number | null;
  cacheAgeSecs: number | null;
  problems: { source: string; level: string; time: string; text: string }[];
  appLog: string[];
  extensionLog: string[] | null;
}

/** How many lines of each log the package carries. */
export const PACKAGE_LOG_LINES = 100;

const unknown = "unknown";

/**
 * The text a person sends to whoever helps them: versions, system, counts,
 * the last problems and the ends of the logs. It is always English, for the
 * helper's sake, and every name is taken out of it by [`redact`].
 */
export function diagnosticsPackage(facts: PackageFacts): string {
  const lines = [
    "# Mod Mallet diagnostics",
    "",
    `Mod Mallet: ${facts.appVersion}`,
    `System: ${facts.os}`,
    `Game: ${facts.game ?? unknown}${facts.gameVersion === null ? "" : ` ${facts.gameVersion}`}`,
    `Vortex extension: installed ${facts.extensionInstalled ?? "no"}, running ${facts.extensionRunning ?? "no"}`,
    `Counts: ${facts.mods ?? unknown} mods, ${facts.plugins ?? unknown} plugins, ${facts.findings ?? unknown} findings`,
    `Cache: ${facts.cacheBytes === null ? "none" : `${facts.cacheBytes} bytes`}${facts.cacheAgeSecs === null ? "" : `, written ${facts.cacheAgeSecs} s ago`}`,
    "",
    `## Last problems (${facts.problems.length})`,
    ...(facts.problems.length === 0
      ? ["none"]
      : facts.problems.map((p) => `${p.time} ${p.source} ${p.level} ${p.text}`)),
    "",
    "## App log",
    ...facts.appLog.slice(-PACKAGE_LOG_LINES),
  ];
  if (facts.extensionLog !== null) {
    lines.push("", "## Vortex extension log", ...facts.extensionLog.slice(-PACKAGE_LOG_LINES));
  }
  return redact(lines.join("\n"));
}
