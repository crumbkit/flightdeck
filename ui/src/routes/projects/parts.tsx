import { useMutation, useQueryClient } from "@tanstack/react-query";
import { cn } from "cn";
import { type ReactNode, useState } from "react";
import { describeFailure } from "@/api/failure";
import {
  type Action,
  type ActionReply,
  confirmationOf,
  runAction,
  type Step,
} from "@/api/projects";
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

/** Flightdeck's code of an approval whose state it does not know, or that has none. */
const APPROVE_STATE = "flightdeck::projects::approve_state";

/** What a `changes approve` step's output says. */
type Approval = {
  /** Board's `state`: `asked`, `refused`, `approved`, another word, or null when it printed none. */
  state: string | null;
  /** The change, from the output's `path` or the step's last word. */
  change: string;
  /** The pending effect that the owner answers, from the output's `effect`, or null. */
  effect: string | null;
  /** The step's code, or Board's code of a refusal. */
  code: string;
};

/** Returns the string field `key` of `output`, or null. */
function field(output: object, key: string): string | null {
  const value: unknown = Reflect.get(output, key);
  return typeof value === "string" ? value : null;
}

/** Returns what a `changes approve` step's output says, or null for any other step. */
function approval(step: Step): Approval | null {
  if (step.argv[1] !== "changes" || step.argv[2] !== "approve") {
    return null;
  }
  if (typeof step.output !== "object" || step.output === null) {
    return step.ok ? { state: null, change: step.argv.at(-1) ?? "", effect: null, code: "" } : null;
  }
  const output = step.output;
  if (!step.ok && step.code !== APPROVE_REFUSED && step.code !== APPROVE_STATE) {
    return null;
  }
  return {
    state: field(output, "state"),
    change: field(output, "path") ?? step.argv.at(-1) ?? "",
    effect: field(output, "effect"),
    code: step.code ?? field(output, "code") ?? APPROVE_REFUSED,
  };
}

/**
 * Returns whether a step's line reads as a failure: a failed step, a
 * refused approval, or an approval in a state flightdeck does not know.
 */
function failed(step: Step): boolean {
  const approved = approval(step);
  if (approved !== null) {
    return approved.state !== "asked" && approved.state !== "approved";
  }
  return !step.ok;
}

/** Returns the line of an approval: what Board did with it and what the owner does next. */
function approvalWords(approved: Approval): string {
  switch (approved.state) {
    case "asked":
      return approved.effect === null
        ? `Board has asked for your approval of ${approved.change}; answer its pending effect with board answer, which asks for Touch ID.`
        : `Board has asked for your approval of ${approved.change}; answer it with board answer ${approved.effect} approve, which asks for Touch ID.`;
    case "refused":
      return `The approval of ${approved.change} was refused (${approved.code}). The change is not approved.`;
    case "approved":
      return `Approved ${approved.change}.`;
    case null:
      return "Board answered changes approve with no state; the change may not be approved.";
    default:
      return `Board answered changes approve with state ${approved.state}, which flightdeck does not know; the change may not be approved.`;
  }
}

/** Returns what a step's result says: done, an approval's outcome, or Board's code and words. */
function stepWords(step: Step): string {
  const approved = approval(step);
  if (approved !== null) {
    return approvalWords(approved);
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
 * Runs an action once, with its confirmation id when it has one, and keeps
 * its reply; after a command that succeeded
 * the project's queries ask Board again.
 */
export function useAct() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ([action, confirmation]: [Action, string]) =>
      runAction(action, new AbortController().signal, confirmation),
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
 * button that asks first shows it again with Run and Cancel. Merge and
 * Remove from project ask the server for a preview first, and Run sends
 * the confirmation id it issued, without which the server runs neither.
 * The result says what ran, or Board's code when Board refused.
 */
export function Act({ action, children, confirm = false, primary = false }: ActProps) {
  const act = useAct();
  // false while not asking; the confirmation id, or "" for an action the
  // server runs without one, while asking.
  const [asking, setAsking] = useState<string | false>(false);
  const preview = useMutation({
    mutationFn: () => confirmationOf(action, new AbortController().signal),
    onSuccess: setAsking,
  });
  const line = lineOf(action);
  const run = () => {
    setAsking(false);
    act.mutate([action, asking || ""]);
  };
  const ask = () => preview.mutate();
  const failure = act.error ?? preview.error;
  return (
    <span className="inline-flex flex-col items-end gap-1 text-left">
      <button
        type="button"
        className={primary ? "pj-btn" : "pj-ghost"}
        title={`argv: ${line}`}
        disabled={act.isPending || preview.isPending}
        onClick={confirm ? ask : run}
      >
        {act.isPending ? "Running…" : children}
      </button>
      {asking !== false && (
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
      {failure !== null && (
        <p role="status" className="pj-result pj-result-bad">
          {describeFailure(failure)}
        </p>
      )}
    </span>
  );
}

/**
 * A section that Board returned as `{unavailable: code}`: one card that
 * names the section, its state, what fills it and the code. A failure on
 * this poll offers Try again, and the last good items, when the page has
 * them, follow as `last`, with how long ago they were read as `lastAgo`,
 * such as `3 min ago`.
 */
export function GapCard({
  title,
  what,
  code,
  onRetry,
  last,
  lastAgo,
}: {
  title: string;
  what: string;
  code: string;
  onRetry?: (() => void) | undefined;
  last?: ReactNode;
  lastAgo?: string | undefined;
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
            {last !== undefined &&
              (lastAgo === undefined
                ? " The last good list is below."
                : ` The last good list, from ${lastAgo}, is below.`)}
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
