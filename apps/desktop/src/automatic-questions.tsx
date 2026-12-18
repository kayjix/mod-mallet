// The questions that start "Fix my Skyrim", as a list of cards: the mods
// that make the most trouble (remove, slim down or keep), the pairs with
// their pictures, the game's version, moving apart and paths rated okay.
// The list scrolls inside; the buttons stay in view.

import { ArrowLeftRight } from "lucide-react";
import { useMemo } from "react";
import { useSession } from "./Actions";
import { metres } from "./apart";
import { type Answer, type AutoQuestion, defaultAnswer } from "./automatic-questions";
import { useAutomaticQuestionTexts } from "./automatic-questions-texts";
import type { RenderedReport } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { PairPicture } from "./pair-picture";
import { PairMod } from "./pair-questions";
import { jointsNote, leanTitle } from "./paths-relay";
import { pathsRelayTexts } from "./paths-relay-texts";
import { TIER_TONE } from "./paths-unlaid";
import { pathsUnlaidTexts } from "./paths-unlaid-texts";
import { useStepModesTexts } from "./step-modes-texts";
import { troubleOf } from "./trouble";
import { GradeChip } from "./trouble-panel";
import { useTroubleTexts } from "./trouble-texts";
import { Chip, Segmented } from "./ui/kit";

/** The questions with a row of answers each; the run starts with what stands. */
export function AutomaticQuestions({
  report,
  questions,
  answers,
  onAnswer,
  onStart,
  onCancel,
}: {
  report: RenderedReport;
  questions: readonly AutoQuestion[];
  answers: Readonly<Record<string, Answer>>;
  onAnswer: (id: string, answer: Answer) => void;
  onStart: () => void;
  onCancel: () => void;
}) {
  const q = useAutomaticQuestionTexts();
  return (
    <section className="auto-questions" aria-label={q.title(questions.length)}>
      <header>
        <h3>
          {q.title(questions.length)} <InfoTip text={q.info} />
        </h3>
      </header>
      <ul className="auto-questions-list">
        {questions.map((question) => (
          <li key={question.id} className="auto-question" data-kind={question.kind}>
            <Question
              report={report}
              question={question}
              answer={answers[question.id] ?? defaultAnswer(question)}
              onAnswer={(answer) => onAnswer(question.id, answer)}
            />
          </li>
        ))}
      </ul>
      <div className="auto-questions-buttons">
        <button type="button" className="primary" title={q.startHint} onClick={onStart}>
          {q.start}
        </button>
        <button type="button" className="quiet" onClick={onCancel}>
          {q.notNow}
        </button>
      </div>
    </section>
  );
}

function Question({
  report,
  question,
  answer,
  onAnswer,
}: {
  report: RenderedReport;
  question: AutoQuestion;
  answer: Answer;
  onAnswer: (answer: Answer) => void;
}) {
  const q = useAutomaticQuestionTexts();
  const s = useStepModesTexts();
  const x = useTroubleTexts();
  const { lang } = useSession();
  const u = pathsUnlaidTexts[lang];
  const troubles = useMemo(
    () => new Map(troubleOf(report).map((each) => [each.mod.name.toLowerCase(), each])),
    [report],
  );
  switch (question.kind) {
    case "mod":
      return (
        <>
          <p>
            <strong>{q.modAsk(question.trouble.mod.name)}</strong>{" "}
            <GradeChip trouble={question.trouble} />
          </p>
          <p className="aside">{x.reason(question.trouble)}</p>
          <Segmented
            label={q.modAsk(question.trouble.mod.name)}
            value={answer}
            onChange={onAnswer}
            items={[
              { id: "remove", label: q.remove, hint: q.removeHint },
              { id: "slim", label: q.slim, hint: q.slimHint },
              { id: "keep", label: q.keep, hint: q.keepHint },
            ]}
          />
        </>
      );
    case "pair": {
      const [first, second] = question.group.mods;
      return (
        <div className="pair-card">
          <PairPicture report={report} group={question.group} />
          <div className="pair-card-mods">
            <PairMod name={first} trouble={troubles.get(first.toLowerCase())} />
            <ArrowLeftRight size={14} aria-hidden="true" />
            <PairMod name={second} trouble={troubles.get(second.toLowerCase())} />
          </div>
          <p className="aside">
            {s.pairArea(
              question.group.area.near,
              question.group.area.key === "inside",
              question.group.area.world,
            )}{" "}
            · {s.pairCounts(question.group.places.length, question.group.passages)} ·{" "}
            {q.hardPlaces(question.hard)}
          </p>
          <Segmented
            label={q.pairAsk(first, second)}
            value={answer}
            onChange={onAnswer}
            items={[
              { id: `prefer:${first}`, label: q.prefer(first), hint: s.preferHint(first, second) },
              {
                id: `prefer:${second}`,
                label: q.prefer(second),
                hint: s.preferHint(second, first),
              },
              { id: "both", label: q.both, hint: q.bothHint },
              { id: "later", label: q.later, hint: q.laterHint },
            ]}
          />
        </div>
      );
    }
    case "game-version": {
      const [first, second] = question.cluster.plugins;
      const text = q.gameAsk(first, second, question.restores.length);
      return (
        <>
          <p>{text}</p>
          <Segmented
            label={text}
            value={answer}
            onChange={onAnswer}
            items={[
              { id: "yes", label: q.gameYes, hint: q.gameYesHint },
              { id: "no", label: q.gameNo },
            ]}
          />
        </>
      );
    }
    case "apart": {
      const side = question.apart.proposals.groups;
      const text = q.apartAsk(
        side[0]?.plugin ?? "",
        side[1]?.plugin ?? "",
        metres(question.apart.best.distance),
      );
      return (
        <>
          <p>{text}</p>
          <Segmented
            label={text}
            value={answer}
            onChange={onAnswer}
            items={[
              { id: "yes", label: q.apartYes, hint: q.apartYesHint },
              { id: "no", label: q.apartNo },
            ]}
          />
        </>
      );
    }
    case "navmesh": {
      const proposal = question.proposal;
      const text = q.pathsAsk(proposal.place);
      return (
        <>
          <p>
            {text}{" "}
            {proposal.tier !== null && (
              <Chip
                tone={TIER_TONE[proposal.tier]}
                title={leanTitle(
                  u.tierHint[proposal.tier],
                  u.leansOnOld,
                  proposal.leansOnOld,
                  jointsNote(proposal.joints, pathsRelayTexts[lang].joints),
                )}
              >
                {u.tier[proposal.tier]}
              </Chip>
            )}
            {proposal.newMeshes > 0 && (
              <span className="aside"> · {u.newMeshes(proposal.newMeshes)}</span>
            )}
          </p>
          <Segmented
            label={text}
            value={answer}
            onChange={onAnswer}
            items={[
              { id: "yes", label: q.pathsYes, hint: q.pathsYesHint },
              { id: "no", label: q.pathsNo },
            ]}
          />
        </>
      );
    }
  }
}
