// The optional group "Test places" of the check list for the game (package
// 23): fixed places worth a look whatever the patch wrote, each with its
// console command, what to look for and the fine / not fine result, kept in
// the patch like any place's.

import { useMemo } from "react";
import { useSession } from "./Actions";
import { summaryOf, withCheck, withoutCheck } from "./game-check";
import { CheckRowView } from "./game-check-row";
import { TEST_PLACES, type TestGroup, testRow } from "./game-check-tests";
import { testPlaceTexts } from "./game-check-tests-texts";
import type { BookPatch } from "./generated/patch-book";
import { Disclosure } from "./ui/disclosure";

const GROUPS: TestGroup[] = ["harbour", "more"];

/** The test places as a folded group under the patch's own places. */
export function TestPlaces({
  patch,
  onChange,
}: {
  patch: BookPatch;
  onChange: (next: (each: BookPatch) => BookPatch) => void;
}) {
  const { lang } = useSession();
  const t = testPlaceTexts[lang];
  const rows = useMemo(() => TEST_PLACES.map((test) => ({ test, row: testRow(test) })), []);
  const summary = summaryOf(
    rows.map((each) => each.row),
    patch,
  );
  return (
    <Disclosure
      className="game-check-tests"
      title={<strong>{t.title}</strong>}
      aside={t.summary(summary.fine, summary.total, summary.notFine)}
      defaultOpen={summary.notFine > 0}
      hint={t.hint}
    >
      {GROUPS.map((group) => (
        <div key={group} className="game-check-test-group">
          <span className="aside">{t.group[group]}</span>
          <ul className="game-check-rows">
            {rows
              .filter((each) => each.test.group === group)
              .map(({ test, row }) => (
                <CheckRowView
                  key={row.key}
                  row={row}
                  patch={patch}
                  test={{ name: t.name[test.id] ?? row.label, look: t.look[test.id] ?? "" }}
                  onResult={(fine, note) =>
                    onChange((each) => withCheck(each, row, fine, note, Date.now()))
                  }
                  onAgain={() => onChange((each) => withoutCheck(each, row.key))}
                />
              ))}
          </ul>
        </div>
      ))}
    </Disclosure>
  );
}
