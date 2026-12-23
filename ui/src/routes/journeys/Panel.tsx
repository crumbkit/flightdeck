import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { describeFailure } from "@/api/failure";
import { journeyRecordQuery, journeyRunQuery, type Last } from "@/api/journeys";
import { runHref, useBoard } from "./address";
import { Filmstrip } from "./Filmstrip";
import { type Found, parseRecord, type RecordStep, type Status, statusOf } from "./model";
import {
  barOf,
  barWords,
  framesOf,
  type Marker,
  markerWords,
  paramsOf,
  positionsOf,
  runNumber,
  summaryOf,
} from "./run";
import { Transcript } from "./Transcript";
import { useTitles } from "./useTitles";

/**
 * The classes of a journey's `changes` with the colours of a command's
 * effect. A value that a later plugin adds is a plain chip.
 */
const effects: Record<string, string> = {
  reads: "jr-eff jr-reads",
  writes: "jr-eff jr-writes",
  destroys: "jr-eff jr-destroys",
};

/** The party at fault, as the last run's sentence names it. */
const faults = {
  product: "the product",
  journey: "the journey",
  environment: "the environment",
} as const;

/** Returns an RFC 3339 time as `2026-12-22 03:04 UTC`, or the text as it came. */
function when(time: string | null): string {
  if (time === null) {
    return "not recorded";
  }
  const parsed = /^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})/.exec(time);
  return parsed === null ? time : `${parsed[1]} ${parsed[2]} UTC`;
}

/**
 * Returns where the run stopped: ` at step 2`, by the step's position in
 * the run as the filmstrip and transcript number it, or else ` at “See the
 * letter”` by the journey's title of the step, or else its id.
 */
function placeOf(id: string, steps: RecordStep[], positions: Map<string, number>): string {
  const position = positions.get(id);
  if (position !== undefined) {
    return ` at step ${position}`;
  }
  const step = steps.find((each) => each.kind === "step" && each.id === id);
  return step?.kind === "step" ? ` at “${step.title}”` : ` at ${id}`;
}

/**
 * Returns the last run's sentence, such as `Failed at step 4; the product
 * was at fault`, or the outcome's word when this page does not know it.
 */
function headingOf(
  status: Status,
  steps: RecordStep[],
  positions: Map<string, number>,
  outcome: string,
): string {
  const at = status.step === null ? "" : placeOf(status.step, steps, positions);
  switch (status.kind) {
    case "failed":
      return `Failed${at}${status.fault === null ? "" : `; ${faults[status.fault]} was at fault`}`;
    case "blocked":
      return `Blocked${at}`;
    case "skipped":
      return "Skipped";
    case "unknown":
      return `The last run's outcome is ${outcome}`;
    default:
      return "Passed";
  }
}

/** A step's first command, or its first line of prose, or nothing. */
function StepBody({ step }: { step: Extract<RecordStep, { kind: "step" }> }) {
  if (step.command !== null) {
    return <code>$ {step.command}</code>;
  }
  return step.action === null ? null : <span className="jr-act">{step.action}</span>;
}

/** The last run's box: its result, why it did not pass, and where the run record is. */
function LastRun({
  found,
  status,
  steps,
  positions,
}: {
  found: Found;
  status: Status;
  steps: RecordStep[];
  positions: Map<string, number>;
}) {
  const last = found.node.journey?.last ?? null;
  if (last === null) {
    return (
      <div className="jr-runbox">
        <div className="jr-big">
          <span className="jr-dot jr-st-never" aria-hidden="true" />
          Never run
        </div>
        <div className="jr-cap">
          No run of <code>/suites/journeys-{found.app.app}</code> has a result for this journey yet.
        </div>
      </div>
    );
  }
  const heading = headingOf(status, steps, positions, last.outcome);
  return (
    <div className={status.kind === "failed" ? "jr-runbox jr-runbox-failed" : "jr-runbox"}>
      <div className="jr-big">
        <span className={`jr-dot jr-st-${status.kind}`} aria-hidden="true" />
        {heading}
      </div>
      {status.message !== null && status.message !== "" && <div>{status.message}</div>}
      <dl className="jr-kv">
        <dt>Run</dt>
        <dd className="jr-mono">{last.run}</dd>
        <dt>When</dt>
        <dd>{when(last.finished)}</dd>
        {last.evidence !== null && (
          <>
            <dt>Evidence</dt>
            <dd className="jr-mono">{last.evidence}</dd>
          </>
        )}
      </dl>
    </div>
  );
}

/**
 * The Steps bar: one marker for each step of the last run, green when it
 * passed, red when it failed and dashed when it did not run, with a line
 * that counts them.
 */
function StepsBar({ markers }: { markers: Marker[] }) {
  const line = barWords(markers);
  return (
    <div className="jr-sb">
      <div className="jr-sb-hd">
        <span className="jr-lab">Steps</span>
        <span className="jr-cap">{line}</span>
      </div>
      <ol className="jr-sb-bar" aria-label={`Steps, ${line}`}>
        {markers.map((marker) => (
          <li
            key={marker.number}
            className={`jr-sb-${marker.kind}`}
            title={`${marker.number}. ${marker.title}: ${markerWords[marker.kind]}`}
          >
            <span className="jr-sb-seg" aria-hidden="true" />
            <span className="jr-sb-num" aria-hidden="true">
              {marker.number}
            </span>
            <span className="sr-only">
              Step {marker.number}, {marker.title}: {markerWords[marker.kind]}
            </span>
          </li>
        ))}
      </ol>
    </div>
  );
}

/**
 * The last run's evidence: its summary line, the Steps bar, then a command-line run's
 * transcript with a Transcript/Play switch, or a web run's filmstrip with a
 * link to the run's own page. It reads the evidence only when the panel
 * shows the journey.
 */
function RunEvidence({
  path,
  surface,
  last,
  unrun,
}: {
  path: string;
  surface: string;
  last: Last;
  /** The titles of the journey's steps that the run never reached. */
  unrun: string[];
}) {
  const evidence = last.evidence ?? "";
  const board = useBoard();
  const run = useQuery(journeyRunQuery(board, evidence));
  const { titles, reading } = useTitles(path);
  const [playing, setPlaying] = useState(false);
  const web = surface === "web";
  return (
    <div className="jr-runev">
      <div className="jr-lastrun">
        {run.data !== undefined && (
          <span className="jr-cap">{summaryOf(run.data, last.outcome)}</span>
        )}
        {!web && run.data !== undefined && (
          <fieldset className="jr-seg">
            <legend className="sr-only">Show the run as</legend>
            <button type="button" aria-pressed={!playing} onClick={() => setPlaying(false)}>
              Transcript
            </button>
            <button type="button" aria-pressed={playing} onClick={() => setPlaying(true)}>
              Play
            </button>
          </fieldset>
        )}
      </div>
      {run.data !== undefined && <StepsBar markers={barOf(run.data, titles, unrun)} />}
      {run.isPending && <p className="jr-cap">Reading the run's evidence…</p>}
      {run.isError && <p className="jr-cap">{describeFailure(run.error)}</p>}
      {run.data !== undefined && !web && (
        <Transcript
          key={playing ? "play" : "all"}
          run={run.data}
          titles={titles}
          reading={reading}
          playing={playing}
        />
      )}
      {run.data !== undefined && web && (
        <>
          <Filmstrip
            evidence={evidence}
            frames={framesOf(run.data)}
            titles={titles}
            vars={run.data.vars}
          />
          <a className="jr-btn jr-open transition-tint" href={runHref(board, path, evidence)}>
            Open the run
          </a>
        </>
      )}
    </div>
  );
}

/** Where a step stands in the last run: the step that failed, a step the run never reached, or neither. */
type Mark = (id: string) => "bad" | "unrun" | "";

/** Where the panel's steps stand in the last run: their positions, and the values of the `use:` lines above them. */
type Place = { positions: Map<string, number>; params: Record<string, string> };

/**
 * The steps of a record, with each shared steps record it uses listed
 * inside it. Each step is numbered by its position in the last run, as the
 * filmstrip and transcript number it; a step the run did not take once has
 * no number.
 */
function Steps({ steps, mark, place }: { steps: RecordStep[]; mark: Mark; place: Place }) {
  return (
    <ol className="jr-steps">
      {steps.map((step) =>
        step.kind === "use" ? (
          <li key={`use ${step.path} ${step.params}`} className="jr-use">
            <Shared path={step.path} params={step.params} mark={mark} place={place} />
          </li>
        ) : (
          <li key={`${step.number} ${step.id}`} className={mark(step.id)}>
            <span className="jr-n">{numberOf(step, place)}</span>
            <span>
              <span className="jr-t">{step.title}</span>
              <StepBody step={step} />
            </span>
          </li>
        ),
      )}
    </ol>
  );
}

/** A shared steps record that a journey uses, read from Board, with its own steps. */
function Shared({
  path,
  params,
  mark,
  place,
}: {
  path: string;
  params: string;
  mark: Mark;
  place: Place;
}) {
  const record = useQuery(journeyRecordQuery(useBoard(), path));
  const parsed = record.data === undefined ? null : parseRecord(record.data);
  return (
    <div className="jr-shared-steps">
      <div className="jr-cap">
        Shared steps <span className="jr-mono">{path}</span>
        {params !== "" && <span className="jr-mono"> {params}</span>}
      </div>
      {parsed !== null && parsed.fields.title !== undefined && (
        <div className="jr-t">{parsed.fields.title}</div>
      )}
      {record.isError && <div className="jr-cap">{describeFailure(record.error)}</div>}
      {parsed !== null && (
        <Steps
          steps={parsed.steps}
          mark={mark}
          place={{ ...place, params: { ...place.params, ...paramsOf(params) } }}
        />
      )}
    </div>
  );
}

/**
 * The side panel of the selected journey: its title, what it changes, its
 * surface, entry, actor and record, its last run, and its steps, with the
 * step that failed marked. It shows no recording of a run.
 */
export function Panel({ found }: { found: Found }) {
  const path = found.node.path ?? "";
  const board = useBoard();
  const record = useQuery(journeyRecordQuery(board, path));
  const parsed = record.data === undefined ? null : parseRecord(record.data);
  const journey = found.node.journey;
  const evidence = journey?.last?.evidence ?? null;
  const run = useQuery({ ...journeyRunQuery(board, evidence ?? ""), enabled: evidence !== null });
  const positions = run.data === undefined ? new Map<string, number>() : positionsOf(run.data);
  const status = statusOf(journey?.last ?? null);
  const steps = parsed?.steps ?? [];
  const ids = flatIds(steps);
  const failedAt = status.step === null ? -1 : ids.indexOf(status.step);
  // A journey that only reads goes on after a failed step, so only a
  // journey that writes leaves the later steps unrun.
  const stops = journey?.changes !== "reads";
  const mark: Mark = (id) => {
    if (status.step === null || (status.kind !== "failed" && status.kind !== "blocked")) {
      return "";
    }
    if (id === status.step) {
      return "bad";
    }
    return stops && failedAt !== -1 && ids.indexOf(id) > failedAt ? "unrun" : "";
  };
  return (
    <>
      <div className="jr-hd">
        <h2>{found.node.title ?? found.node.name}</h2>
        <div className="jr-row">
          {journey !== null && (
            <span className={effects[journey.changes] ?? "jr-chip"}>{journey.changes}</span>
          )}
          {journey !== null && <span className="jr-chip">{journey.surface}</span>}
          <span className="jr-chip jr-mono">{found.entry}</span>
        </div>
        <dl className="jr-kv">
          {parsed?.fields.actor !== undefined && (
            <>
              <dt>Actor</dt>
              <dd>{parsed.fields.actor}</dd>
            </>
          )}
          <dt>Record</dt>
          <dd className="jr-mono jr-small">{path}</dd>
        </dl>
      </div>
      <section>
        <div className="jr-lab">Last run</div>
        <LastRun found={found} status={status} steps={steps} positions={positions} />
        {journey !== null && journey.last !== null && journey.last.evidence !== null && (
          <RunEvidence
            path={path}
            surface={journey.surface}
            last={journey.last}
            unrun={steps.flatMap((step) =>
              step.kind === "step" && mark(step.id) === "unrun" ? [step.title] : [],
            )}
          />
        )}
      </section>
      <section>
        <div className="jr-lab">Steps</div>
        {record.isPending && <p className="jr-cap">Reading the journey…</p>}
        {record.isError && <p className="jr-cap">{describeFailure(record.error)}</p>}
        {parsed !== null && <Steps steps={steps} mark={mark} place={{ positions, params: {} }} />}
      </section>
    </>
  );
}

/** Returns the ids of a record's own steps, in order; a shared record's steps are not read here. */
function flatIds(steps: RecordStep[]): string[] {
  return steps.flatMap((step) => (step.kind === "step" ? [step.id] : []));
}

/** Returns a step's position in the last run as `2.`, or nothing when the run did not take it once. */
function numberOf(step: Extract<RecordStep, { kind: "step" }>, place: Place): string {
  const number = runNumber(place.positions, step, place.params);
  return number === null ? "" : `${number}.`;
}
