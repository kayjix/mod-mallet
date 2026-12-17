import { useCallback, useRef } from "react";

/**
 * Tells the 3D view how tall its bottom bar is, so what floats above the
 * bar (the paths legend, the routes legend, a tool's hint) starts above it
 * even when the bar wraps onto a second row in a narrow window.
 *
 * Returns a ref for the bar. The height is set as `--view-foot` on the
 * element the bar is positioned in.
 */
export function useViewFoot(): (bar: HTMLElement | null) => void {
  const watcher = useRef<ResizeObserver | null>(null);
  return useCallback((bar: HTMLElement | null) => {
    watcher.current?.disconnect();
    watcher.current = null;
    if (bar === null || typeof ResizeObserver === "undefined") {
      return;
    }
    const host = bar.offsetParent instanceof HTMLElement ? bar.offsetParent : bar.parentElement;
    if (host === null) {
      return;
    }
    const tell = () => host.style.setProperty("--view-foot", `${Math.ceil(bar.offsetHeight)}px`);
    tell();
    watcher.current = new ResizeObserver(tell);
    watcher.current.observe(bar);
  }, []);
}
