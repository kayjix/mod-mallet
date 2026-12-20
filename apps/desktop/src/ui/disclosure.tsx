// What opens and closes (ADR 0121): the one mark for "this opens", the
// one-line disclosure. Pages use these instead of a raw
// `<details>` with a hand-made ▾/▸.

import { ChevronDown, ChevronRight } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Icon } from "./icon";

/** A chevron that points right when closed and down when open. */
export function DisclosureMark({ open }: { open: boolean }) {
  return <Icon of={open ? ChevronDown : ChevronRight} className="disclosure-mark" size={14} />;
}

/**
 * One line that opens to more. Its state is its own unless `open` and
 * `onToggle` are given, where the page keeps it (for what is remembered).
 */
export function Disclosure({
  title,
  aside,
  hint,
  children,
  defaultOpen = false,
  open,
  onToggle,
  className,
}: {
  /** The line shown while it is closed. */
  title: ReactNode;
  /** What the part holds, in a tooltip. */
  hint?: string;
  /** A short word at the end of the line, such as a count. */
  aside?: ReactNode;
  children: ReactNode;
  defaultOpen?: boolean;
  open?: boolean;
  onToggle?: (open: boolean) => void;
  className?: string;
}) {
  const [own, setOwn] = useState(defaultOpen);
  const shown = open ?? own;
  return (
    <div className={className === undefined ? "disclosure" : `disclosure ${className}`}>
      <button
        type="button"
        className="disclosure-head"
        title={hint}
        aria-expanded={shown}
        onClick={() => {
          setOwn(!shown);
          onToggle?.(!shown);
        }}
      >
        <DisclosureMark open={shown} />
        <span className="disclosure-title">{title}</span>
        {aside !== undefined && <span className="disclosure-aside">{aside}</span>}
      </button>
      {shown && <div className="disclosure-body">{children}</div>}
    </div>
  );
}
