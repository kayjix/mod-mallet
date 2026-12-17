import { BookOpen, Copy, FolderOpen, PlugZap, RefreshCw, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import { diagnosticsPackage } from "./debug-redact";
import { debugTexts } from "./debug-texts";
import type { Diagnostics } from "./debug-types";
import { InfoTip } from "./info-tip";
import { IconButton } from "./ui/controls";
import { Icon } from "./ui/icon";
import { Notice, Segmented } from "./ui/kit";
import { OverflowMenu } from "./ui/overflow-menu";
import "./debug.css";

type Which = "app" | "extension";

/** What the last button said, as a one-line notice. */
interface Result {
  tone: "info" | "ok" | "warning" | "danger";
  text: string;
}

/**
 * The debug tab of the settings: the ends of the logs, the last problems,
 * the versions, and the few tools for when something went wrong, among
 * them a text to share that has every name taken out.
 */
export function DebugTab() {
  const { api, lang, game, mods, loadOrder } = useSession();
  const d = debugTexts[lang];
  const [data, setData] = useState<Diagnostics | null>(null);
  const [which, setWhich] = useState<Which>("app");
  const [result, setResult] = useState<Result | null>(null);
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const log = useRef<HTMLPreElement>(null);

  const read = useCallback(() => {
    api
      .diagnostics()
      .then(setData)
      .catch(() => setResult({ tone: "danger", text: debugTexts[lang].failed }));
  }, [api, lang]);
  useEffect(read, [read]);

  // The newest lines are at the end: show them.
  // biome-ignore lint/correctness/useExhaustiveDependencies: scrolls when the shown log changes
  useEffect(() => {
    const box = log.current;
    if (box !== null) {
      box.scrollTop = box.scrollHeight;
    }
  }, [data, which]);

  const hasExtensionLog = data?.extensionLog != null;
  const lines = which === "extension" ? (data?.extensionLog ?? []) : (data?.appLog ?? []);

  const copyPackage = async () => {
    if (data === null) {
      return;
    }
    const report = await api.lastReport(lang).catch(() => null);
    const text = diagnosticsPackage({
      appVersion: data.appVersion,
      os: data.os,
      game: report?.game.name ?? (game === "" ? null : game),
      gameVersion: report?.game.version ?? null,
      extensionInstalled: data.extensionInstalled,
      extensionRunning: data.extensionRunning,
      mods: report?.mods.length ?? (mods.size === 0 ? null : mods.size),
      plugins: report?.pluginsChecked ?? loadOrder?.length ?? null,
      findings: report?.findings.length ?? null,
      cacheBytes: data.cacheBytes,
      cacheAgeSecs: data.cacheAgeSecs,
      problems: data.problems,
      appLog: data.appLog,
      extensionLog: data.extensionLog,
    });
    try {
      await navigator.clipboard.writeText(text);
      setResult({ tone: "ok", text: d.copied });
    } catch {
      setResult({ tone: "warning", text: d.copyFailed });
    }
  };

  const testLink = async () => {
    setBusy(true);
    try {
      const link = await api.testLink();
      if (!link.installed) {
        setResult({ tone: "warning", text: d.linkMissing });
      } else if (!link.running) {
        setResult({ tone: "warning", text: d.linkSilent });
      } else if (link.restartNeeded) {
        setResult({ tone: "warning", text: d.linkOlder });
      } else {
        setResult({ tone: "ok", text: d.linkWorks });
      }
    } catch {
      setResult({ tone: "danger", text: d.failed });
    }
    setBusy(false);
    read();
  };

  const reread = async () => {
    setBusy(true);
    setResult({ tone: "info", text: d.rereading });
    try {
      const items = await api.rereadCatalogue(lang);
      setResult(
        items === null
          ? { tone: "warning", text: d.rereadNothing }
          : { tone: "ok", text: d.rereadDone(items) },
      );
    } catch {
      setResult({ tone: "danger", text: d.failed });
    }
    setBusy(false);
    read();
  };

  const clear = async () => {
    setAsking(false);
    setBusy(true);
    try {
      const freed = await api.clearCache();
      setResult({ tone: "ok", text: d.cleared(d.size(freed)) });
    } catch {
      setResult({ tone: "danger", text: d.failed });
    }
    setBusy(false);
    read();
  };

  const versionRows: [string, string][] = [
    [d.app, data?.appVersion ?? d.none],
    [d.extensionInstalled, data?.extensionInstalled ?? d.notInstalled],
    [d.extensionRunning, data?.extensionRunning ?? d.notRunning],
    [
      d.cache,
      data?.cacheBytes == null
        ? d.emptyCache
        : `${d.size(data.cacheBytes)}${data.cacheAgeSecs == null ? "" : `, ${d.age(data.cacheAgeSecs)}`}`,
    ],
  ];

  return (
    <div className="debug-page">
      <section className="debug-logs panel">
        <div className="debug-logs-head">
          <Segmented
            label={d.tab}
            items={[
              { id: "app" as const, label: d.logOfApp },
              ...(hasExtensionLog ? [{ id: "extension" as const, label: d.logOfExtension }] : []),
            ]}
            value={which === "extension" && !hasExtensionLog ? "app" : which}
            onChange={setWhich}
          />
          <span className="debug-logs-tools">
            <IconButton icon={RefreshCw} label={d.refresh} onClick={read} />
            <IconButton
              icon={FolderOpen}
              label={d.openFolder}
              onClick={() =>
                void (which === "extension" ? api.openLinkFolder() : api.openFolder("logs"))
              }
            />
          </span>
        </div>
        <pre className="debug-log" ref={log}>
          {lines.length === 0 ? d.emptyLog : lines.join("\n")}
        </pre>
        <div className="debug-problems">
          <h2>
            {d.problems(data?.problems.length ?? 0)} <InfoTip text={d.problemsTip} />
          </h2>
          {data !== null && data.problems.length === 0 ? (
            <p className="debug-none">{d.noProblems}</p>
          ) : (
            <ul>
              {[...(data?.problems ?? [])].reverse().map((problem) => (
                <li
                  key={`${problem.time}${problem.source}${problem.text}`}
                  data-level={problem.level}
                >
                  <time>{problem.time.replace("T", " ").replace(/\.\d+Z$|Z$/, "")}</time>
                  <span>{problem.text}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>

      <aside className="debug-side">
        <section className="panel">
          <dl className="debug-versions">
            {versionRows.map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        </section>
        <div className="debug-buttons">
          <button
            type="button"
            className="primary"
            disabled={data === null}
            onClick={copyPackage}
            title={d.copyPackageTip}
          >
            <Icon of={Copy} /> {d.copyPackage}
          </button>
          <span className="debug-buttons-row">
            <button type="button" disabled={busy} onClick={testLink}>
              <Icon of={PlugZap} /> {d.testLink}
            </button>
            <OverflowMenu
              label={d.more}
              items={[
                {
                  label: d.reread,
                  icon: <Icon of={BookOpen} />,
                  disabled: busy,
                  onClick: () => void reread(),
                },
                {
                  label: d.clearCache,
                  icon: <Icon of={Trash2} />,
                  disabled: busy,
                  onClick: () => setAsking(true),
                },
              ]}
            />
          </span>
        </div>
        {asking && (
          <div className="debug-confirm" role="alertdialog">
            <p>{d.clearAsk}</p>
            <span className="debug-confirm-buttons">
              <button type="button" className="primary" onClick={() => void clear()}>
                {d.clearYes}
              </button>
              <button type="button" onClick={() => setAsking(false)}>
                {d.cancel}
              </button>
            </span>
          </div>
        )}
        {result !== null && !asking && (
          <Notice tone={result.tone} role="status">
            {result.text}
          </Notice>
        )}
      </aside>
    </div>
  );
}
