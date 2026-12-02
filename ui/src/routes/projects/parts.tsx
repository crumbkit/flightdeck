import { useMutation, useQueryClient } from "@tanstack/react-query";
import { cn } from "cn";
import { type ReactNode, useState } from "react";
import { describeFailure } from "@/api/failure";
import { type Action, type ActionReply, runAction, type Step } from "@/api/projects";
import { type Gap, gapOf, lineOf } from "./words";

/** A chip: a status, a phase or a count, in one of the mockup's tones. */
export function Chip({
  tone,
  children,
}: {
  tone?: "blue" | "amber" | "red" | "green" | "grey" | "soft" | undefined;
  children: ReactNode;
}) {
  return <span className={cn("pj-chip", tone !== undefined && `pj-chip-${tone}`)}>{children}</span>;
}

/** The small capitals label of a card. */
export function Lab({ children }: { children: ReactNode }) {
  return <div className="pj-lab">{children}</div>;
}

/** A top-level card. No card sits inside another. */
export function Card({
  label,
  children,
}: {
  /** The card's accessible name, such as `Repositories`. */
  label: string;
  children: ReactNode;
}) {
  return (
    <section aria-label={label} className="pj-card">
      {children}
    </section>
  );
}

/**
 * A segmented filter: one button per choice, the chosen one pressed.
 * Each choice has a key and the words it shows.
 */
export function Seg<T extends string>({
  label,
  choices,
  chosen,
  onChoose,
}: {
  label: string;
  choices: { key: T; words: string }[];
  chosen: T;
  onChoose: (key: T) => void;
}) {
  return (
    <fieldset aria-label={label} className="pj-seg m-0 p-0">
      {choices.map((choice) => (
        <button
          key={choice.key}
          type="button"
          aria-pressed={choice.key === chosen}
          onClick={() => onChoose(choice.key)}
        >
          {choice.words}
        </button>
      ))}
    </fieldset>
  );
}

/** Board's code of an approval the owner refused at the Touch ID prompt. */
const APPROVE_REFUSED = "board::settings::refused";

/**
 * Returns the outcome of a `changes approve` step that exited 0, read from
 * Board's `state`: the Touch ID request is still open (`asked`), the owner
 * refused it (`refused`), or the change is approved; or null for any other
 * step, or an approval with no state.
 */
function approval(
  step: Step,
): { state: "asked" | "refused" | "approved"; change: string; code: string } | null {
  if (!step.ok || step.argv[1] !== "changes" || step.argv[2] !== "approve") {
    return null;
  }
  const output = typeof step.output === "object" && step.output !== null ? step.output : {};
  const state = "state" in output ? output.state : null;
  if (state !== "asked" && state !== "refused" && state !== "approved") {
    return null;
  }
  const path = "path" in output && typeof output.path === "string" ? output.path : null;
  const code = "code" in output && typeof output.code === "string" ? output.code : APPROVE_REFUSED;
  return { state, change: path ?? step.argv[step.argv.length - 1] ?? "", code };
}

/** Returns whether a step's line reads as a failure: a failed step, or a refused approval. */
function failed(step: Step): boolean {
  return !step.ok || approval(step)?.state === "refused";
}

/** Returns what a step's result says: done, an approval's outcome, or Board's code and words. */
function stepWords(step: Step): string {
  const approved = approval(step);
  if (approved?.state === "asked") {
    return `Board is waiting for your Touch ID to approve ${approved.change}.`;
  }
  if (approved?.state === "refused") {
    return `The approval of ${approved.change} was refused (${approved.code}). The change is not approved.`;
  }
  if (approved?.state === "approved") {
    return `Approved ${approved.change}.`;
  }
  if (step.ok) {
    return `Ran ${step.argv.join(" ")}.`;
  }
  const code = step.code === null ? "" : ` with ${step.code}`;
  const message = step.message === null ? "" : `: ${step.message}`;
  return `${step.argv.join(" ")} failed${code}${message}. Nothing more ran.`;
}

/** The result of a button: a line per command that ran. */
export function Result({ reply }: { reply: ActionReply }) {
  return (
    <div role="status" className="flex flex-col gap-0.5">
      {reply.steps.map((step) => (
        <p
          key={step.argv.join(" ")}
          className={cn("pj-result", failed(step) && "pj-result-bad")}
          data-ok={!failed(step)}
        >
          {stepWords(step)}
        </p>
      ))}
    </div>
  );
}

/**
 * Runs `action` once and keeps its reply; after a command that succeeded
 * the project's queries ask Board again.
 */
export function useAct() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (action: Action) => runAction(action, new AbortController().signal),
    onSuccess: async (reply) => {
      if (reply.steps.some((step) => step.ok)) {
        await client.invalidateQueries({ queryKey: ["projects"] });
      }
    },
  });
}

type ActProps = {
  /** The Board command that the button runs. */
  action: Action;
  /** The button's words. */
  children: ReactNode;
  /** Whether the button asks first, showing the command, as Remove and Merge do. */
  confirm?: boolean;
  /** The primary fill in place of the outlined button. */
  primary?: boolean;
};

/**
 * A button that runs one Board command. Its title shows the command, and a
 * button that asks first shows it again with Run and Cancel. The result
 * says what ran, or Board's code when Board refused.
 */
export function Act({ action, children, confirm = false, primary = false }: ActProps) {
  const act = useAct();
  const [asking, setAsking] = useState(false);
  const line = lineOf(action);
  const run = () => {
    setAsking(false);
    act.mutate(action);
  };
  return (
    <span className="inline-flex flex-col items-end gap-1 text-left">
      <button
        type="button"
        className={primary ? "pj-btn" : "pj-ghost"}
        title={`argv: ${line}`}
        disabled={act.isPending}
        onClick={() => (confirm ? setAsking(true) : run())}
      >
        {act.isPending ? "Running…" : children}
      </button>
      {asking && (
        <fieldset aria-label="Confirm the command" className="pj-confirm m-0">
          <span>This runs:</span>
          <code>{line}</code>
          <span className="pj-row">
            <button type="button" className="pj-btn" onClick={run}>
              Run it
            </button>
            <button type="button" className="pj-ghost" onClick={() => setAsking(false)}>
              Cancel
            </button>
          </span>
        </fieldset>
      )}
      {act.data !== undefined && <Result reply={act.data} />}
      {act.error !== null && (
        <p role="status" className="pj-result pj-result-bad">
          {describeFailure(act.error)}
        </p>
      )}
    </span>
  );
}

/**
 * A section that Board returned as `{unavailable: code}`: one card that
 * names the section, its state, what fills it and the code. A failure on
 * this poll offers Try again, and the last good items, when the page has
 * them, follow as `last`.
 */
export function GapCard({
  title,
  what,
  code,
  onRetry,
  last,
}: {
  title: string;
  what: string;
  code: string;
  onRetry?: (() => void) | undefined;
  last?: ReactNode;
}) {
  const gap: Gap = gapOf(code, what);
  return (
    <Card label={title}>
      <div className="pj-gap">
        <div>
          <Lab>
            {title} · {gap.state}
          </Lab>
          <div className="pj-lede">
            {gap.fills}
            {last !== undefined && " The last good list is below."}
          </div>
        </div>
        <div className="pj-row">
          <span className="pj-code">{code}</span>
          {onRetry !== undefined && (
            <button type="button" className="pj-ghost" onClick={onRetry}>
              Try again
            </button>
          )}
        </div>
      </div>
      {last}
    </Card>
  );
}
