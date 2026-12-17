// The status card on top of the patch page (ADR 0121, package 14): which
// patch it is, whether it is in the game, four big numbers of what it does,
// and the one thing to do next, with every other action behind the ellipsis.
// What it says it does, and whose it is, sit in a tooltip.

import {
  Copy,
  Eraser,
  FileArchive,
  FolderOpen,
  Pencil,
  Plus,
  Power,
  PowerOff,
  TextCursorInput,
  Trash2,
  UserCheck,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import type { BookPatch } from "./generated/patch-book";
import { InfoTip } from "./info-tip";
import type { PatchState } from "./patch-names";
import { usePatchPageTexts } from "./patch-page-texts";
import type { PatchTexts } from "./patch-texts";
import { Select } from "./ui/controls";
import { Icon } from "./ui/icon";
import { Chip, type Tone } from "./ui/kit";
import { type MenuItem, OverflowMenu } from "./ui/overflow-menu";

/** The tone of the chip that says where a patch stands. */
const STATE_TONE: Record<PatchState | "off-here", Tone> = {
  "in-game": "ok",
  "switched-off": "warning",
  "not-installed": "warning",
  "off-here": "neutral",
};

/** What the head's buttons do; the page decides, the head only asks. */
export interface PatchHeadActions {
  onInstall: () => void;
  onSwitch: (off: boolean) => void;
  onEdit: () => void;
  onDuplicate: () => void;
  onMakeOwn: () => void;
  onWriteOnly: () => void;
  onRename: (name: string) => void;
  onForget: () => void;
  onRemove: () => void;
  onNew: () => void;
  onLoad: () => void;
}

/** The four numbers of what a patch does. */
export interface PatchStats {
  hidden: number;
  moved: number;
  paths: number;
  files: number;
}

/** One patch in the selector. */
export interface PatchOption {
  id: string;
  label: string;
}

export function PatchHead({
  patch,
  p,
  state,
  modName,
  active,
  foreign,
  does,
  doesSomething,
  busy,
  count,
  stats,
  options,
  onChoose,
  actions,
  children,
}: {
  patch: BookPatch;
  p: PatchTexts;
  state: PatchState;
  /** The name of the mod the mod manager holds it as, when it does. */
  modName: string | null;
  active: boolean;
  foreign: boolean;
  /** What the patch does, in a sentence; empty where it does nothing. */
  does: string;
  doesSomething: boolean;
  busy: boolean;
  /** How many decisions it holds. */
  count: number;
  stats: PatchStats;
  /** Every patch, to switch between them. */
  options: PatchOption[];
  onChoose: (id: string) => void;
  actions: PatchHeadActions;
  /** What goes below the head's lines: questions, what was written. */
  children?: ReactNode;
}) {
  const [renaming, setRenaming] = useState<string | null>(null);
  const page = usePatchPageTexts();
  const off = patch.off === true;
  const shown = off ? "off-here" : state;
  const name = modName ?? patch.name;
  const why = off
    ? active
      ? p.stateOffEditing
      : p.stateOffHere
    : state === "in-game"
      ? p.stateInGame(name)
      : state === "switched-off"
        ? p.stateSwitchedOff(name)
        : p.stateNotInstalled;
  const items: MenuItem[] = [
    { label: p.newPatch, why: p.newPatchHint, icon: <Icon of={Plus} />, onClick: actions.onNew },
    { label: p.load, why: p.loadHint, icon: <Icon of={FolderOpen} />, onClick: actions.onLoad },
    ...(!active && !foreign
      ? [{ label: p.edit, why: p.editHint, icon: <Icon of={Pencil} />, onClick: actions.onEdit }]
      : []),
    ...(!off
      ? [
          {
            label: p.switchOff,
            why: p.switchOffHint,
            icon: <Icon of={PowerOff} />,
            disabled: busy,
            onClick: () => actions.onSwitch(true),
          },
        ]
      : []),
    {
      label: p.duplicate,
      why: p.duplicateHint,
      icon: <Icon of={Copy} />,
      onClick: actions.onDuplicate,
    },
    ...(foreign
      ? [
          {
            label: p.makeOwn,
            why: p.makeOwnHint,
            icon: <Icon of={UserCheck} />,
            onClick: actions.onMakeOwn,
          },
        ]
      : []),
    {
      label: p.write,
      why: p.writeHint,
      icon: <Icon of={FileArchive} />,
      disabled: !doesSomething,
      onClick: actions.onWriteOnly,
    },
    ...(!foreign
      ? [
          {
            label: p.rename,
            icon: <Icon of={TextCursorInput} />,
            onClick: () => setRenaming(patch.name),
          },
          {
            label: p.forget,
            why: p.forgetHint,
            icon: <Icon of={Eraser} />,
            disabled: count === 0,
            onClick: actions.onForget,
          },
        ]
      : []),
    { label: p.remove, icon: <Icon of={Trash2} />, onClick: actions.onRemove },
  ];

  const chip =
    shown === "in-game"
      ? page.chipInGame
      : shown === "not-installed"
        ? page.chipNotYet
        : page.chipOff;
  const numbers: [string, number][] = [
    [page.statHidden, stats.hidden],
    [page.statMoved, stats.moved],
    [page.statPaths, stats.paths],
    [page.statFiles, stats.files],
  ];
  const aboutIt = [
    does === "" ? p.nothing : does,
    ...(foreign && patch.author
      ? [p.foreignNote(patch.author, patch.version ?? null), p.authorUnproven]
      : []),
    ...(patch.loadedFrom ? [p.loadedFrom(patch.loadedFrom)] : []),
  ].join("\n");

  return (
    <header className="patch-status">
      <div className="patch-status-line">
        {renaming === null ? (
          <Select
            className="patch-picker"
            aria-label={page.pickPatch}
            value={patch.id}
            onChange={(event) => onChoose(event.target.value)}
          >
            {options.map((option) => (
              <option key={option.id} value={option.id}>
                {option.label}
              </option>
            ))}
          </Select>
        ) : (
          <form
            className="patch-rename"
            onSubmit={(event) => {
              event.preventDefault();
              actions.onRename(renaming);
              setRenaming(null);
            }}
          >
            <input
              // biome-ignore lint/a11y/noAutofocus: the field is opened by the user's click
              autoFocus
              value={renaming}
              onChange={(event) => setRenaming(event.target.value)}
              aria-label={p.rename}
            />
            <button type="submit" className="small primary">
              {p.save}
            </button>
            <button type="button" className="small" onClick={() => setRenaming(null)}>
              {p.cancel}
            </button>
          </form>
        )}
        <Chip tone={STATE_TONE[shown]} title={why}>
          {chip}
        </Chip>
        {active && (
          <Chip tone="info" title={p.editingBanner}>
            {p.active}
          </Chip>
        )}
        <span className="spacer" />
        <span className="patch-head-actions">
          {off ? (
            <button
              type="button"
              className="primary"
              title={p.switchOnHint}
              disabled={busy}
              onClick={() => actions.onSwitch(false)}
            >
              <Icon of={Power} /> {p.switchOn}
            </button>
          ) : (
            <button
              type="button"
              className="primary"
              title={p.installHint}
              disabled={!doesSomething || busy}
              onClick={actions.onInstall}
            >
              {state === "not-installed" ? p.install : p.update}
            </button>
          )}
          <OverflowMenu items={items} />
        </span>
      </div>
      <div className="patch-stats">
        {numbers.map(([label, value]) => (
          <div key={label} className="patch-stat" data-zero={value === 0 ? "" : undefined}>
            <strong>{value}</strong>
            <span>{label}</span>
          </div>
        ))}
        <InfoTip text={aboutIt} />
      </div>
      {children}
    </header>
  );
}
