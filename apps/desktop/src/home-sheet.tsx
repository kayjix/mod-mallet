import { X } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";
import { usePromiseTexts } from "./overview-promise-texts";
import { IconButton } from "./ui/controls";
import "./home-sheet.css";

/**
 * A panel that opens over the overview on demand (a popover from the head's
 * menu, or the drawer with everything that is open) and goes away with
 * Escape, the close button or a click outside it. Keeps the overview itself
 * free of what is seldom needed.
 */
export function HomeSheet({
  title,
  wide = false,
  closeLabel,
  onClose,
  children,
}: {
  title: string;
  /** The drawer for long lists, wider than a popover. */
  wide?: boolean;
  /** What the close button says, where it does more or less than closing. */
  closeLabel?: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const p = usePromiseTexts();
  const root = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  // Focus the panel once when it opens, not again whenever the parent renders.
  useEffect(() => {
    root.current?.focus();
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        close.current();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);
  return (
    <>
      <div className="home-sheet-backdrop" aria-hidden="true" onMouseDown={onClose} />
      <div
        className="panel home-sheet"
        data-wide={wide}
        role="dialog"
        aria-label={title}
        tabIndex={-1}
        ref={root}
      >
        <div className="home-sheet-head">
          <h2>{title}</h2>
          <IconButton icon={X} label={closeLabel ?? p.close} onClick={onClose} />
        </div>
        <div className="home-sheet-body">{children}</div>
      </div>
    </>
  );
}
