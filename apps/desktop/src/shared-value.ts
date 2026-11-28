// One value of a tool, the same wherever it is shown (ADR 0104): the
// magic wand's level, the move mode's step and turn, the paths overlay's
// opacity. The bar
// above a 3D view, the ring of tools, the move panel and the hint over the
// view all read and change the same value, so that none of them shows an
// old one. Pure, so that a test can run it; `use-shared.ts` hands it to
// React.

/** A value kept while the window is open, with everything that shows it told of each change. */
export class SharedValue<T> {
  private value: T;
  private readonly listeners = new Set<() => void>();

  constructor(initial: T) {
    this.value = initial;
  }

  /** The value now. */
  get = (): T => this.value;

  /** Sets the value, or changes it from what it is now; tells everyone only of a real change. */
  set = (next: T | ((now: T) => T)): void => {
    const value = typeof next === "function" ? (next as (now: T) => T)(this.value) : next;
    if (Object.is(value, this.value)) {
      return;
    }
    this.value = value;
    for (const listener of [...this.listeners]) {
      listener();
    }
  };

  /** Listens to changes; gives back how to stop. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };
}
