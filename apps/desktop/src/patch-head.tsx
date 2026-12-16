// The head of the chosen patch (ADR 0121, package 7.9): its name, where it
// stands, and the one thing to do next on the right, with every other
// action behind the ellipsis. What it says it does, and whose it is, stay
// below as lines of text.

import {
  Copy,
  Eraser,
  FileArchive,
  Pencil,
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
import type { PatchTexts } from "./patch-texts";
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
  actions: PatchHeadActions;
  /** What goes below the head's lines: questions, what was written. */
  children?: ReactNode;
}) {
  const [renaming, setRenaming] = useState<string | null>(null);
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

  return (
    <header className="patch-card-head">
      <div className="patch-head-line">
        {renaming === null ? (
          <h2>{patch.name}</h2>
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
          {p.state[shown]}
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
      <p className="patch-does">{does === "" ? p.nothing : does}</p>
      {foreign && patch.author && (
        <p className="aside">
          {p.foreignNote(patch.author, patch.version ?? null)} <InfoTip text={p.authorUnproven} />
        </p>
      )}
      {patch.loadedFrom && <p className="aside">{p.loadedFrom(patch.loadedFrom)}</p>}
      {children}
    </header>
  );
}
