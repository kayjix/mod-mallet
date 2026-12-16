// The menu behind an ellipsis (ADR 0121): where a head or a card keeps what
// is optional or said once and seldom, so that its line stays short. It
// opens with a click, Enter, Space or the Down key; the arrows, Home and
// End move through it, Enter picks, Escape closes it and gives the focus
// back, and a click outside closes it.

import { Ellipsis } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { useSession } from "../Actions";
import { Icon } from "./icon";
import { uiTexts } from "./ui-texts";

/** One entry of an overflow menu. */
export interface MenuItem {
  label: string;
  onClick: () => void;
  /** A sign before the label. */
  icon?: ReactNode;
  disabled?: boolean;
  /** Why it cannot be used now, in a tooltip. */
  why?: string;
}

/** The entries of an open menu that can be used. */
function entriesOf(root: HTMLElement | null): HTMLButtonElement[] {
  return Array.from(root?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? []).filter(
    (entry) => !entry.disabled,
  );
}

/** The menu of what is optional, behind an ellipsis button. */
export function OverflowMenu({
  items,
  label,
  align = "end",
}: {
  items: MenuItem[];
  /** The button's name; "More actions" where none is given. */
  label?: string;
  /** Which edge of the button the list lines up with. */
  align?: "start" | "end";
}) {
  const { lang } = useSession();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const said = label ?? uiTexts[lang].moreActions;
  const entries = () => entriesOf(root.current);
  useEffect(() => {
    if (!open) {
      return;
    }
    entriesOf(root.current)[0]?.focus();
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const keys = (event: KeyboardEvent) => {
    if (!open) {
      return;
    }
    if (event.key === "Escape") {
      // Closes the menu only, not the panel around it.
      event.stopPropagation();
      setOpen(false);
      button.current?.focus();
      return;
    }
    if (event.key === "Tab") {
      setOpen(false);
      return;
    }
    const all = entries();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const to =
      event.key === "ArrowDown"
        ? (at + 1) % all.length
        : event.key === "ArrowUp"
          ? (at - 1 + all.length) % all.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? all.length - 1
              : null;
    if (to !== null) {
      event.preventDefault();
      all[to]?.focus();
    }
  };
  if (items.length === 0) {
    return null;
  }
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: keys of the menu bubble up to here.
    <div className="overflow-menu" ref={root} onKeyDown={keys}>
      <button
        type="button"
        ref={button}
        className="small quiet icon-button"
        aria-label={said}
        title={said}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" && !open) {
            event.preventDefault();
            setOpen(true);
          }
        }}
      >
        <Icon of={Ellipsis} />
      </button>
      {open && (
        <div className="overflow-menu-list" role="menu" data-align={align}>
          {items.map((item) => (
            <button
              key={item.label}
              type="button"
              role="menuitem"
              className="small quiet"
              disabled={item.disabled}
              title={item.why}
              onClick={() => {
                setOpen(false);
                button.current?.focus();
                item.onClick();
              }}
            >
              {item.icon}
              {item.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
