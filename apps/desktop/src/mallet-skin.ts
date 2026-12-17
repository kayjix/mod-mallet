// The colours of the mallet, wherever it is drawn: the logo, Mal, the
// loading mallet, the thrown one and the mini-game. A skin sets custom
// properties on the document element (`--mallet-head`, `--mallet-head-shade`,
// `--mallet-handle`, `--mallet-handle-shade`, `--mallet-band`, plus the
// attribute `data-mallet-skin`); without a skin every drawing looks as it
// always did.

/** What each part of the mallet is when no skin is set. */
export const MALLET_DEFAULTS = {
  head: "#FF7A18",
  headShade: "#FFA62B",
  handle: "#2EC4B6",
  band: "transparent",
} as const;

/** A fill for SVG style: the skin's colour, else today's. */
export const MALLET_FILL = {
  head: `var(--mallet-head, ${MALLET_DEFAULTS.head})`,
  headShade: `var(--mallet-head-shade, ${MALLET_DEFAULTS.headShade})`,
  handle: `var(--mallet-handle, ${MALLET_DEFAULTS.handle})`,
  handleShade: `var(--mallet-handle-shade, var(--mallet-handle, ${MALLET_DEFAULTS.handle}))`,
  band: `var(--mallet-band, ${MALLET_DEFAULTS.band})`,
} as const;

/** The same colours as plain values, for a canvas, which cannot use `var()`. */
export interface MalletColours {
  head: string;
  headShade: string;
  handle: string;
  handleShade: string;
  band: string;
}

/** Reads the skin that is set now, with today's colours where nothing is. */
export function malletColours(): MalletColours {
  const style = typeof document === "undefined" ? null : getComputedStyle(document.documentElement);
  const read = (name: string, fallback: string): string => {
    const value = style?.getPropertyValue(name).trim() ?? "";
    return value === "" ? fallback : value;
  };
  const handle = read("--mallet-handle", MALLET_DEFAULTS.handle);
  return {
    head: read("--mallet-head", MALLET_DEFAULTS.head),
    headShade: read("--mallet-head-shade", MALLET_DEFAULTS.headShade),
    handle,
    handleShade: read("--mallet-handle-shade", handle),
    band: read("--mallet-band", MALLET_DEFAULTS.band),
  };
}
