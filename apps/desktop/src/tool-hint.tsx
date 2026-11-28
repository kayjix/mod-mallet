// The line under a finding that names the tool which helps with it; the
// words are chosen in `tool-hint-text.ts`.

import { useSession } from "./Actions";
import { toolHint } from "./tool-hint-text";

/** The hint as a line of the finding's body, if there is one. */
export function ToolHint({ kind }: { kind: string }) {
  const { toolbox, lang } = useSession();
  const hint = toolHint(kind, toolbox, lang);
  return hint === null ? null : <p className="tool-hint">{hint}</p>;
}
