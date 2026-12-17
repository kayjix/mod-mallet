/**
 * What the object highlight and its name become while the pointer is on a
 * place pin: a pin is what is pointed at, so the name of an object behind it
 * is dropped, and the highlight is redrawn only if one was set.
 */
export function objectOverOnPin(current: string | null): {
  key: null;
  name: null;
  redraw: boolean;
} {
  return { key: null, name: null, redraw: current !== null };
}
