import { useEffect, useRef, useState } from "react";
import { codeOf, itemsOf, type ProjectShow, type Question } from "@/api/projects";
import { useNow } from "@/clock";
import { hrefOf } from "@/lib/place";
import { Crumbs } from "./Frame";
import { Act, Card, Chip, GapCard, Lab } from "./parts";
import { ago, approvesOf, dayOf, questionsHeadline, waited } from "./words";

const weekMs = 7 * 24 * 3_600_000;

/** One question's card: who asked and what it blocks, its options, the words field and Answer. */
function QuestionCard({
  question,
  board,
  name,
  selected,
  now,
}: {
  question: Question;
  board: string | null;
  name: string;
  selected: boolean;
  now: number;
}) {
  const [option, setOption] = useState<string | null>(null);
  const [words, setWords] = useState("");
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (selected) {
      card.current?.scrollIntoView?.({ block: "nearest" });
    }
  }, [selected]);
  const wait = waited(question.asked, now);
  const choice = question.options.find((each) => each.id === option) ?? null;
  const approves = choice === null ? null : approvesOf(choice);
  const session = question.session === null ? "" : ` by ${question.session}`;
  const field = `answer-${question.path}`;
  return (
    <div ref={card}>
      <Card label={question.question}>
        <div className="pj-cardhead">
          <div className="pj-row">
            <Lab>
              Asked {ago(question.asked, now)}
              {session}
            </Lab>
            {question.blocks !== null && (
              <>
                <span className="pj-cap">blocks</span>
                <a
                  className="pj-mono pj-small"
                  href={hrefOf({ view: "project", name, board, page: "changes", selected: null })}
                >
                  {question.blocks}
                </a>
              </>
            )}
          </div>
          <Chip tone={wait.long ? "amber" : "grey"}>{wait.words}</Chip>
        </div>
        <div className="pj-title">{question.question}</div>
        <fieldset className="m-0 flex flex-col gap-0.5 border-0 p-0">
          <legend className="sr-only">Options</legend>
          {question.options.map((each) => {
            const recommended = each.id === question.recommendation;
            return (
              <label key={each.id} className={recommended ? "pj-opt pj-opt-rec" : "pj-opt"}>
                <input
                  type="radio"
                  name={field}
                  value={each.id}
                  checked={option === each.id}
                  onChange={() => setOption(each.id)}
                />
                <div>
                  <div>
                    {each.id}. {each.text}
                  </div>
                  {recommended && question.why !== null && (
                    <div className="pj-cap">Recommended: {question.why}</div>
                  )}
                </div>
                {recommended ? <Chip tone="soft">recommended</Chip> : <span />}
              </label>
            );
          })}
        </fieldset>
        {question.options.length === 0 && (
          <div className="pj-cap">
            This question lists no options, so answer it with{" "}
            <span className="pj-mono">board plans answer --path {question.path}</span>.
          </div>
        )}
        <div className="pj-row">
          <input
            className="pj-field flex-1"
            aria-label="Your words, kept with the answer"
            placeholder="Your words, kept with the answer"
            value={words}
            onChange={(event) => setWords(event.target.value)}
          />
          {choice === null ? (
            <button type="button" className="pj-ghost" disabled>
              Choose an option first
            </button>
          ) : (
            <Act
              key={choice.id}
              primary
              action={{
                action: "answer",
                question: question.path,
                option: choice.id,
                words: words.trim() === "" ? null : words.trim(),
                approves,
              }}
            >
              Answer with {choice.id}
            </Act>
          )}
        </div>
        {approves !== null && (
          <div className="pj-cap">
            This option approves a change, so Board then asks you for Touch ID through{" "}
            <span className="pj-mono">changes.approve</span>. Flightdeck never approves for you.
          </div>
        )}
      </Card>
    </div>
  );
}

type Props = {
  shown: ProjectShow;
  board: string | null;
  selected: string | null;
  refetch: () => void;
};

/**
 * The Questions page (artboard 44): each question that waits on you, the
 * oldest first, with its options, the recommended one marked, a field for
 * your words and Answer; an option that approves a change then runs
 * `changes approve`, which asks for Touch ID. Below, the answers given
 * this week.
 */
export function Questions({ shown, board, selected, refetch }: Props) {
  const now = useNow(10_000, true);
  const [allAnswers, setAllAnswers] = useState(false);
  const questions = itemsOf(shown.questions);
  const answers = itemsOf(shown.answers);
  const name = shown.project.name;
  if (questions === null) {
    return (
      <>
        <div className="pj-head">
          <Crumbs shown={shown} board={board} section="Questions" />
          <h1>Board could not read the questions of {name}</h1>
        </div>
        <GapCard
          title="Questions"
          what="questions"
          code={codeOf(shown.questions) ?? ""}
          onRetry={refetch}
        />
      </>
    );
  }
  const oldest = [...questions].sort((a, b) => a.asked.localeCompare(b.asked));
  const thisWeek = (answers ?? []).filter((answer) => now - Date.parse(answer.answered) <= weekMs);
  const listed = allAnswers ? (answers ?? []) : thisWeek.slice(0, 2);
  return (
    <>
      <div className="pj-head">
        <Crumbs shown={shown} board={board} section="Questions" />
        <h1>{questionsHeadline(name, questions, itemsOf(shown.changes))}</h1>
      </div>
      {oldest.map((question) => (
        <QuestionCard
          key={question.path}
          question={question}
          board={board}
          name={name}
          selected={question.path === selected}
          now={now}
        />
      ))}
      {answers === null ? (
        <GapCard title="Answers" what="answers" code={codeOf(shown.answers) ?? ""} />
      ) : (
        <Card label="Answered this week">
          <div className="pj-cardhead">
            <Lab>
              {allAnswers
                ? `Answers · ${answers.length}`
                : `Answered this week · ${thisWeek.length}`}
            </Lab>
            {answers.length > listed.length || allAnswers ? (
              <button
                type="button"
                className="pj-cap pj-link"
                aria-expanded={allAnswers}
                onClick={() => setAllAnswers(!allAnswers)}
              >
                {allAnswers ? "This week's" : "All answers"}
              </button>
            ) : null}
          </div>
          {listed.length === 0 && <div className="pj-cap">No answer this week.</div>}
          {listed.map((answer) => (
            <div key={answer.path} className="pj-item">
              <div className="pj-clip">
                {answer.question}{" "}
                {answer.option !== null && (
                  <span className="pj-cap">
                    · you chose {answer.option}
                    {answer.text === null ? "" : `: ${answer.text}`}
                  </span>
                )}
              </div>
              <span className="pj-cap">{dayOf(answer.answered)}</span>
            </div>
          ))}
        </Card>
      )}
      <div className="pj-cap pj-foot">
        Questions come from the <span className="pj-mono">questions</span> section of{" "}
        <span className="pj-mono">projects.show</span>, which reads{" "}
        <span className="pj-mono">plans.open</span> for this project's folder; the oldest comes
        first.
      </div>
    </>
  );
}
