// A small tooltip that follows the pointer over a 3D view, for what is
// named only while it is pointed at (the names switch off or on places
// only). Drawn by hand into one element so that moving the pointer does
// not render the view again.

import "./pointer-tip.css";
import { type RefObject, useCallback, useRef } from "react";

/** The tip's element to render, and the calls that show it. */
export function usePointerTip() {
  const ref = useRef<HTMLDivElement>(null);
  const text = useRef<string | null>(null);
  const set = useCallback((next: string | null) => {
    const element = ref.current;
    const value = next === null || next === "" ? null : next;
    if (element === null || value === text.current) {
      return;
    }
    text.current = value;
    element.textContent = value ?? "";
    element.hidden = value === null;
  }, []);
  const move = useCallback(
    (clientX: number, clientY: number, frame: RefObject<HTMLElement | null>) => {
      const element = ref.current;
      const box = frame.current?.getBoundingClientRect();
      if (element === null || box === undefined) {
        return;
      }
      element.style.left = `${clientX - box.left + 14}px`;
      element.style.top = `${clientY - box.top + 16}px`;
    },
    [],
  );
  const hide = useCallback(() => set(null), [set]);
  return {
    ref,
    set,
    move,
    hide,
    node: <div className="pointer-tip" ref={ref} hidden role="tooltip" />,
  };
}
