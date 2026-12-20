import { useState } from "react";
import { useSession } from "./Actions";
import { actionTexts } from "./action-texts";
import type { RenderedTool, RenderedToolbox } from "./generated/rendered-toolbox";
import { InfoTip } from "./info-tip";
import { useVortexRestart } from "./restart-vortex";
import { toolboxTexts } from "./toolbox-texts";
import "./toolbox.css";
import { Disclosure } from "./ui/disclosure";
import { LoadingScreen, Notice, PageHeader } from "./ui/kit";

interface ToolboxProps {
  toolbox: RenderedToolbox | null;
  /** Looks at the tools again, after something was done about them. */
  refresh: () => void;
}

/** The colour of a tool's dot: how urgent its state is. */
function toneOf({ tool }: RenderedTool): "ok" | "warning" | "error" | "muted" {
  if (tool.state === "ready") {
    return "ok";
  }
  if (tool.state === "stopped" || tool.need === "optional") {
    return "muted";
  }
  return tool.need === "required" ? "error" : "warning";
}

/**
 * What the setup needs besides its mods: Vortex and the link to it, the
 * script extender and its libraries, and the tools Mod Mallet uses. Each
 * with its state and the one thing to do about it.
 */
export function ToolboxView({ toolbox, refresh }: ToolboxProps) {
  const { t, api, lang, linkChanged } = useSession();
  const texts = toolboxTexts[lang];
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  // The extension was just put into Vortex's folder: Vortex loads it only
  // after a restart, so the restart button asks for attention until then.
  const [placed, setPlaced] = useState(false);
  const restartVortex = useVortexRestart(() => {
    refresh();
    linkChanged();
  });

  if (toolbox === null) {
    return <LoadingScreen title={t.scanning} />;
  }

  const attempt = async (work: () => Promise<string | null>) => {
    setBusy(true);
    setFailure(null);
    setNote(null);
    try {
      setNote(await work());
    } catch (error: unknown) {
      setFailure(actionTexts[lang].failed(String(error)));
    } finally {
      setBusy(false);
      refresh();
      linkChanged();
    }
  };

  const restart = () =>
    attempt(async () => {
      setPlaced(false);
      setNote(texts.restartingVortex);
      await restartVortex();
      return texts.restartedVortex;
    });

  const installLink = () =>
    attempt(async () => {
      const done = await api.installManagerLink(lang);
      setPlaced(true);
      return done;
    });

  // Asks Vortex, through the link, to list Mod Mallet among its tools or to
  // take it off the list. Only on the click.
  const setOwnTool = (add: boolean) =>
    attempt(async () => (await api.setVortexTool(add, lang)).message);

  const actionFor = (rendered: RenderedTool) => {
    const { tool } = rendered;
    if (tool.id === "vortex" && tool.state !== "missing") {
      return (
        <button
          type="button"
          className={placed ? "primary tool-wanted" : undefined}
          disabled={busy}
          title={texts.restartHint}
          onClick={restart}
        >
          {tool.state === "stopped" ? texts.startVortex : texts.restartVortex}
        </button>
      );
    }
    if (tool.id === "mod-mallet-tool") {
      const add = tool.state !== "ready";
      return (
        <button type="button" disabled={busy} onClick={() => setOwnTool(add)}>
          {add ? texts.addToVortex : texts.removeFromVortex}
        </button>
      );
    }
    if (tool.id === "mallet-link" && placed) {
      return (
        <button type="button" className="tool-placed" disabled title={texts.placedHint}>
          {texts.placed}
        </button>
      );
    }
    if (tool.id === "mallet-link" && tool.state !== "ready" && tool.state !== "stopped") {
      return (
        <button type="button" disabled={busy} onClick={installLink}>
          {tool.state === "missing" ? t.installLink : texts.updateLink}
        </button>
      );
    }
    if (tool.state !== "ready" && tool.page != null) {
      const page = tool.page;
      return (
        <button type="button" onClick={() => api.openPage(page)}>
          {texts.getIt}
        </button>
      );
    }
    return null;
  };

  // Tools the game or Mod Mallet needs first; the optional ones folded
  // below, each saying what it is for.
  const listed = toolbox.tools.filter((rendered) => rendered.tool.group === "mod-tool");
  const others = toolbox.tools.filter((rendered) => rendered.tool.group !== "mod-tool");
  const needed = others.filter((rendered) => rendered.tool.need !== "optional");
  const optional = others.filter((rendered) => rendered.tool.need === "optional");

  // One row for each tool, all of one height: the state as a dot, the name
  // over its path, the version, what it is for over its state, one button.
  const row = (rendered: RenderedTool) => (
    <li
      key={rendered.tool.id}
      className="tool"
      data-state={rendered.tool.state}
      data-need={rendered.tool.need}
    >
      <span
        className="tool-dot"
        data-tone={toneOf(rendered)}
        title={rendered.stateLabel}
        role="img"
        aria-label={rendered.stateLabel}
      />
      <div className="tool-name">
        <span className="tool-line">
          <strong title={rendered.name}>{rendered.name}</strong>
        </span>
        <span className="tool-line tool-path" title={rendered.tool.path ?? undefined}>
          {rendered.tool.path ?? ""}
        </span>
      </div>
      <span className="tool-version" title={rendered.tool.version ?? undefined}>
        {rendered.tool.version ?? "–"}
        {rendered.tool.runningVersion != null &&
          rendered.tool.runningVersion !== rendered.tool.version && (
            <span className="tool-running"> · {texts.running(rendered.tool.runningVersion)}</span>
          )}
      </span>
      <div className="tool-what">
        <span className="tool-line" title={rendered.purpose}>
          {rendered.purpose}
        </span>
        <span className="tool-line tool-state" title={rendered.reasonLabel ?? undefined}>
          {rendered.stateLabel}
          {rendered.providedLabel != null && (
            <span className="tool-provided"> · {rendered.providedLabel}</span>
          )}
          <span className="tool-need"> · {rendered.needLabel}</span>
        </span>
      </div>
      <div className="tool-action">{actionFor(rendered)}</div>
    </li>
  );

  const header = (
    <div className="tool-columns" aria-hidden="true">
      <span />
      <span>{texts.colTool}</span>
      <span>{texts.colVersion}</span>
      <span>{texts.colPurpose}</span>
      <span />
    </div>
  );

  return (
    <section className="toolbox">
      <PageHeader />
      {note !== null && (
        <Notice tone="ok" role="status">
          <p>{note}</p>
        </Notice>
      )}
      {failure !== null && (
        <Notice tone="warning" role="alert">
          <p>{failure}</p>
        </Notice>
      )}
      <div className="toolbox-lists">
        {header}
        <ul className="tool-list">{needed.map(row)}</ul>
        {listed.length > 0 && (
          <div className="tool-listed">
            <h3>
              {texts.listed} <InfoTip text={texts.listedHint} />
            </h3>
            <ul className="tool-list">{listed.map(row)}</ul>
          </div>
        )}
        {optional.length > 0 && (
          <Disclosure
            className="tool-optional"
            title={texts.optional(optional.length)}
            hint={texts.optionalHint}
          >
            <ul className="tool-list">{optional.map(row)}</ul>
          </Disclosure>
        )}
      </div>
    </section>
  );
}
