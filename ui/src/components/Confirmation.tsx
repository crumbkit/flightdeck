import { type KeyboardEvent, type ReactNode, useEffect, useRef } from "react";
import type { Command } from "@/api/model";
import { Button } from "@/components/ui/button";
import { confirmLabel, countOf, effectsInWords, question } from "@/lib/confirm";
import { programOf } from "@/lib/form";
import { type Effect, effectOf, startsProgram } from "@/lib/rail";
import type { Run } from "@/lib/transcript";
import { EffectBadge } from "./EffectBadge";

type Props = {
  run: Run;
  command: Command;
  /** True when the composer has changed since the preview. */
  stale: boolean;
  onConfirm: () => void;
  onDecline: () => void;
};

/**
 * The end of a preview card: once the server has issued its confirmation
 * id, the question with the verb and the count, the effects in words, the
 * exact line that will run, and Cancel and the red confirm button. Cancel
 * takes focus, so Enter cancels, and ⌘↩ never confirms. A stale preview
 * disables its confirm button. After Cancel the card says that nothing
 * changed.
 */
export function Confirmation({ run, command, stale, onConfirm, onDecline }: Props) {
  const { ask, state } = run;
  if (ask === undefined || ask.answer === "confirmed") {
    return null;
  }
  if (ask.answer === "declined") {
    return <p className="text-muted-foreground mt-2 mb-0">Not confirmed, so nothing changed.</p>;
  }
  if (ask.confirmation === null) {
    return null;
  }
  // The server writes the line that the confirmation runs, with --yes before any --, or
  // null when a word cannot be one word, and the page's own line stands in.
  const line = ask.confirmedLine ?? run.line;
  if (startsProgram(command)) {
    // flightdeck runs no preview of such a command, so there is no count.
    const program = programOf(command, run.request);
    return (
      <Question
        title={`Start ${program}?`}
        label={`Start ${program}`}
        effect="starts a program"
        explanation={
          <>
            This command starts <code className="font-mono">{program}</code> on this computer.
            flightdeck cannot preview what that program changes.
          </>
        }
        line={line}
        stale={stale}
        onConfirm={onConfirm}
        onDecline={onDecline}
      />
    );
  }
  const count = state.kind === "ended" ? countOf(state.lines) : null;
  return (
    <Question
      title={question(command, count, line)}
      label={confirmLabel(command, count)}
      effect={effectOf(command)}
      explanation={effectsInWords(command)}
      line={line}
      stale={stale}
      onConfirm={onConfirm}
      onDecline={onDecline}
    />
  );
}

type QuestionProps = {
  title: string;
  label: string;
  effect: Effect;
  explanation: ReactNode;
  line: string;
  stale: boolean;
  onConfirm: () => void;
  onDecline: () => void;
};

function Question({
  title,
  label,
  effect,
  explanation,
  line,
  stale,
  onConfirm,
  onDecline,
}: QuestionProps) {
  const cancel = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    cancel.current?.focus();
  }, []);

  // A focused button presses itself on Enter whatever the modifiers, so the
  // confirm button drops ⌘↩ and Ctrl-↩ itself.
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
    }
  };

  return (
    <fieldset className="mt-3 mb-0 flex min-w-0 flex-col gap-2 rounded-md border px-3 py-2.5">
      <legend className="float-left p-0 font-semibold">{title}</legend>
      <p className="m-0 flex flex-wrap items-center gap-2">
        <EffectBadge effect={effect} />
        <span>{explanation}</span>
      </p>
      <code className="bg-code w-max max-w-full overflow-x-auto rounded px-1.5 py-0.5 font-mono text-xs">
        {line}
      </code>
      {stale && (
        <p className="text-destructive m-0 text-xs">
          Stale: the composer changed after this preview. Preview again to confirm.
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button ref={cancel} type="button" size="sm" variant="outline" onClick={onDecline}>
          Cancel
        </Button>
        <Button
          type="button"
          size="sm"
          className="bg-destructive text-card hover:bg-destructive/90"
          disabled={stale}
          onKeyDown={onKeyDown}
          onClick={onConfirm}
        >
          {label}
        </Button>
      </div>
    </fieldset>
  );
}
