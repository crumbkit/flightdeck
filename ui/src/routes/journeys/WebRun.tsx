import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { describeFailure, isSignedOut } from "@/api/failure";
import { journeyRunQuery, journeyShotQuery, journeysQuery } from "@/api/journeys";
import { addressOf, journeysHref, ShownBoard } from "./address";
import "./journeys.css";
import { Filmstrip, markClass, Picture } from "./Filmstrip";
import { findJourney } from "./model";
import { emptyWords, framesOf, goneWords, markOf, pngSize, summaryOf, titleOf } from "./run";
import { useTitles } from "./useTitles";

type Props = {
  /** The page's query, which names the board, the journey's record path and the path of the run's steps record in its evidence. */
  query: string;
  /** Called when the server refuses the page's token. */
  onSignedOut: () => void;
};

/** The words of a check's result. */
function checkMark(ok: boolean | null): { mark: string; word: string; className: string } {
  if (ok === true) {
    return { mark: "✓", word: "held", className: "jr-mk jr-mk-pass" };
  }
  if (ok === false) {
    return { mark: "✗", word: "failed", className: "jr-mk jr-mk-fail" };
  }
  return { mark: "?", word: "not judged", className: "jr-mk" };
}

/**
 * A web journey's run on a page of its own, laid out like the signed-off
 * mockup's second artboard: the journey's title and last run, a filmstrip
 * of its steps, then the chosen step's large screenshot beside its check
 * lines. Board keeps failed steps' screenshots only, so the others come
 * from the run's folder on this Mac, and the page says so; a frame with no
 * picture says why.
 */
export default function WebRun({ query, onSignedOut }: Props) {
  const address = addressOf(query);
  return (
    <ShownBoard value={address.board}>
      <RunPage
        board={address.board}
        journey={address.selected ?? ""}
        evidence={address.evidence ?? ""}
        onSignedOut={onSignedOut}
      />
    </ShownBoard>
  );
}

/** The run page of the run `evidence` of the journey `journey` on `board`. */
function RunPage({
  board,
  journey,
  evidence,
  onSignedOut,
}: {
  board: string | null;
  journey: string;
  evidence: string;
  onSignedOut: () => void;
}) {
  const run = useQuery(journeyRunQuery(board, evidence));
  const listed = useQuery(journeysQuery(board));
  const { titles, reading } = useTitles(journey);
  const [picked, setChosen] = useState<number | null>(null);
  const [actual, setActual] = useState(false);
  const refused = isSignedOut(run.error) || isSignedOut(listed.error);
  useEffect(() => {
    if (refused) {
      onSignedOut();
    }
  }, [refused, onSignedOut]);

  const found = listed.data === undefined ? null : findJourney(listed.data.apps, journey);
  const title = found?.node.title ?? journey;
  const facts = found?.node.journey ?? null;
  const outcome = facts?.last?.evidence === evidence ? facts.last.outcome : null;
  const frames = run.data === undefined ? [] : framesOf(run.data);
  // Like the signed-off mockup, the page opens on the first step that needs
  // a look: the first that did not pass, or else the first.
  const firstToLook = Math.max(
    0,
    frames.findIndex((each) => each.step.verdict !== "pass"),
  );
  const chosen = picked ?? firstToLook;
  const frame = frames[chosen] ?? frames[0];
  const stepTitle =
    frame === undefined || run.data === undefined
      ? null
      : titleOf(titles, frame.step.id, run.data.vars);
  const gone = frame === undefined ? null : goneWords(frame.step, stepTitle, reading);
  // The run records no address, window or browser of a screenshot, so the
  // page gives only its size, read from the picture's own header.
  const shot = frame?.shot ?? null;
  const shown = useQuery({
    ...journeyShotQuery(board, evidence, shot?.file ?? ""),
    enabled: shot !== null && emptyWords(shot) === null,
  });
  const shownSize = shown.data === undefined ? null : pngSize(shown.data);
  const fromMac = run.data?.steps.some((step) =>
    step.shots.some((shot) => shot.from === "this-mac"),
  );

  const picture = frame !== undefined && (
    <Picture
      key={`${frame.step.id} ${frame.number}`}
      evidence={evidence}
      shot={frame.shot}
      alt={`Step ${frame.number}, ${stepTitle ?? frame.step.id}, after the step`}
      thumb={false}
      actual={actual}
    />
  );

  return (
    <div className="jr jr-run">
      <div className="jr-run-hd">
        <a className="jr-cap" href={journeysHref({ board, selected: journey })}>
          ← Journeys
        </a>
        <h1>{title}</h1>
        <div className="jr-row">
          {facts !== null && <span className={`jr-eff jr-${facts.changes}`}>{facts.changes}</span>}
          {facts !== null && <span className="jr-chip">{facts.surface}</span>}
          {run.data !== undefined && (
            <span className="jr-cap jr-sum">
              Last run {summaryOf(run.data, outcome ?? "recorded")}
            </span>
          )}
        </div>
      </div>
      {run.isPending && (
        <p aria-busy="true" className="jr-cap">
          Reading the run's evidence…
        </p>
      )}
      {run.isError && !refused && (
        <div role="alert" className="jr-row">
          <span className="jr-bad">{describeFailure(run.error)}</span>
          <button
            type="button"
            className="jr-btn transition-tint"
            onClick={() => void run.refetch()}
          >
            Try again
          </button>
        </div>
      )}
      {run.data !== undefined && frames.length === 0 && (
        <p className="jr-note">No evidence was kept for this run.</p>
      )}
      {run.data !== undefined && frames.length > 0 && frame !== undefined && (
        <>
          {fromMac === true && run.data.folder !== null && (
            <p className="jr-note">
              Screenshots of passing steps come from this Mac's run folder{" "}
              <span className="jr-mono jr-path">{run.data.folder}</span>; Board keeps only failed
              steps' screenshots.
            </p>
          )}
          <Filmstrip
            evidence={evidence}
            frames={frames}
            titles={titles}
            vars={run.data.vars}
            chosen={chosen}
            onPick={setChosen}
          />
          <div className="jr-stage">
            <section className="jr-box jr-big-shot" aria-label={`Step ${frame.number}`}>
              <div className="jr-stage-hd">
                <span className="jr-lab">Step {frame.number} after the step</span>
                {shownSize !== null && (
                  <span className="jr-cap jr-mono">
                    {shownSize.width}×{shownSize.height}
                  </span>
                )}
                <fieldset className="jr-seg">
                  <legend className="sr-only">Picture size</legend>
                  <button type="button" aria-pressed={!actual} onClick={() => setActual(false)}>
                    Fit
                  </button>
                  <button type="button" aria-pressed={actual} onClick={() => setActual(true)}>
                    Actual size
                  </button>
                </fieldset>
              </div>
              <div className="jr-stage-title">
                <span className={markClass(frame.step.verdict)} aria-hidden="true">
                  {markOf(frame.step.verdict)}
                </span>{" "}
                {frame.number}. {stepTitle ?? frame.step.id}
                {frame.shot !== null && <span className="jr-cap jr-mono"> {frame.shot.file}</span>}
              </div>
              {actual ? (
                // At actual size the picture scrolls in its box, so the
                // keyboard must reach the box to scroll it (WCAG 2.1.1).
                <section
                  className="jr-shot-frame jr-shot-scroll"
                  aria-label={`Step ${frame.number} at actual size`}
                  // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrolling region takes focus so a keyboard can scroll it
                  tabIndex={0}
                >
                  {picture}
                </section>
              ) : (
                <div className="jr-shot-frame">{picture}</div>
              )}
            </section>
            <section className="jr-box" aria-label="Checks">
              <span className="jr-lab">Checks of step {frame.number}</span>
              <ul className="jr-checks">
                {frame.step.checks.map((check) => {
                  const result = checkMark(check.ok);
                  return (
                    <li key={check.line} className="jr-check">
                      <span className={result.className} aria-hidden="true">
                        {result.mark}
                      </span>
                      <span className="sr-only">{result.word}: </span>
                      <span className="jr-mono">{check.line}</span>
                    </li>
                  );
                })}
              </ul>
              {frame.step.reason !== null && <p className="jr-cap">{frame.step.reason}</p>}
              {frame.step.cause !== null && (
                <p className="jr-cap">The run puts the fault with the {frame.step.cause}.</p>
              )}
              {gone !== null && <p className="jr-cap">{gone}</p>}
            </section>
          </div>
        </>
      )}
    </div>
  );
}
