import { useState } from "react";
import type { JourneyRun, RunStep } from "@/api/journeys";
import { useCountUp } from "@/clock";
import { markClass } from "./Filmstrip";
import { folding, goneWords, markOf, ownSteps, type Reading, type Titles, titleOf } from "./run";

/** How long Play shows each step before the next, in milliseconds. */
export const playPace = 700;

/** One stream of a command, folded past 20 lines until the reader opens it. */
function Stream({ text, error }: { text: string; error: boolean }) {
  const [open, setOpen] = useState(false);
  const { head, rest } = folding(text);
  return (
    <>
      <span className={error ? "jr-err" : undefined}>
        {open || rest === 0 ? text.replace(/\n$/, "") : head}
      </span>
      {rest > 0 && (
        <>
          {"\n"}
          <button type="button" className="jr-fold" onClick={() => setOpen(!open)}>
            {open ? "Fold the output" : `Show ${rest} more ${rest === 1 ? "line" : "lines"}`}
          </button>
        </>
      )}
    </>
  );
}

/** One step: its mark, number, title and exit status, then each command with its output. */
function Step({
  step,
  number,
  titles,
  reading,
  vars,
}: {
  step: RunStep;
  number: number;
  titles: Titles;
  reading: Reading;
  vars: Record<string, string>;
}) {
  const title = titleOf(titles, step.id, vars);
  const gone = goneWords(step, title, reading);
  const exits = step.commands
    .map((command) => (command.status === null ? "no exit" : `exit ${command.status}`))
    .join(", ");
  return (
    <li className="jr-tstep">
      <div className="jr-tline">
        <span className={markClass(step.verdict)} aria-hidden="true">
          {markOf(step.verdict)}
        </span>
        <span className="sr-only">{step.verdict}: </span>
        <span className="jr-ttitle">
          {number}. {title ?? step.id}
        </span>
        {exits !== "" && <span className="jr-exit">{exits}</span>}
      </div>
      {gone !== null && <span className="jr-cap">{gone}</span>}
      {step.reason !== null && <span className="jr-cap">{step.reason}</span>}
      {step.commands.map((command) => (
        // Output scrolls sideways rather than wrapping, so the keyboard must
        // reach it to scroll it (WCAG 2.1.1).
        // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrolling region takes focus so a keyboard can scroll it
        <pre key={command.command} className="jr-term" tabIndex={0}>
          {`$ ${command.command}`}
          {command.stdout.text !== null && (
            <>
              {"\n"}
              <Stream text={command.stdout.text} error={false} />
            </>
          )}
          {command.stderr.text !== null && (
            <>
              {"\n"}
              <Stream text={command.stderr.text} error />
            </>
          )}
          {(command.stdout.missing || command.stderr.missing) && (
            <span className="jr-cap">{"\n"}Output not in the board.</span>
          )}
          {command.truncated && (
            <span className="jr-cap">{"\n"}The runner cut this output at its limit.</span>
          )}
        </pre>
      ))}
    </li>
  );
}

/** Returns whether the reader asked for reduced motion. */
function reducedMotion(): boolean {
  return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
}

/**
 * A command-line run's steps, each with its commands and their output.
 * With `playing`, the steps appear one at a time at a fixed pace, or all at
 * once when the reader asked for reduced motion.
 */
export function Transcript({
  run,
  titles,
  reading,
  playing,
}: {
  run: JourneyRun;
  titles: Titles;
  /** Whether the records that name the steps are read. */
  reading: Reading;
  playing: boolean;
}) {
  const steps = ownSteps(run);
  const shown = useCountUp(steps.length, playPace, playing && !reducedMotion());
  if (steps.length === 0) {
    return <p className="jr-cap">No evidence was kept for this run.</p>;
  }
  return (
    <ol className="jr-transcript" aria-label="Transcript">
      {steps.slice(0, shown).map((step, index) => (
        <Step
          key={step.id}
          step={step}
          number={index + 1}
          titles={titles}
          reading={reading}
          vars={run.vars}
        />
      ))}
    </ol>
  );
}
