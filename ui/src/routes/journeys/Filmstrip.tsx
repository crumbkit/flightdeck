import { useQuery } from "@tanstack/react-query";
import { journeyShotQuery, type Shot } from "@/api/journeys";
import { useBoard } from "./address";
import { emptyWords, type Frame, markOf, type Titles, titleOf, unreadWords } from "./run";

/** The words of a thumbnail with no picture: an ellipsis while it loads. */
function thumbWords(loading: boolean): string {
  return loading ? "…" : "No screenshot";
}

/**
 * One screenshot, or a box of its shape that says why there is none. The
 * picture comes from the server, which reads it from the board or from the
 * run's folder on this Mac. A thumbnail's box says only "No screenshot".
 */
export function Picture({
  evidence,
  shot,
  alt,
  thumb,
  actual = false,
}: {
  evidence: string;
  shot: Shot | null;
  alt: string;
  thumb: boolean;
  actual?: boolean;
}) {
  const words = emptyWords(shot);
  const loads = shot !== null && words === null;
  const board = useBoard();
  const picture = useQuery({
    ...journeyShotQuery(board, evidence, shot?.file ?? ""),
    enabled: loads,
  });
  if (loads && picture.data !== undefined) {
    return (
      <img src={picture.data} alt={alt} className={actual ? "jr-shot jr-shot-actual" : "jr-shot"} />
    );
  }
  const sentence =
    words ?? (picture.isError && shot !== null ? unreadWords(shot) : "Loading the screenshot…");
  return (
    <div className="jr-shot jr-noshot" role="img" aria-label={sentence}>
      <span>{thumb ? thumbWords(words === null && !picture.isError) : sentence}</span>
    </div>
  );
}

/** The class of a verdict's mark. */
export function markClass(verdict: string): string {
  if (verdict === "pass") {
    return "jr-mk jr-mk-pass";
  }
  return verdict === "fail" ? "jr-mk jr-mk-fail" : "jr-mk";
}

/**
 * A run's frames in one row, each with its step's screenshot, mark and
 * title. With `onPick` each frame is a button and the chosen one is marked
 * current; without it the frames only show.
 */
export function Filmstrip({
  evidence,
  frames,
  titles,
  vars,
  chosen,
  onPick,
}: {
  evidence: string;
  frames: Frame[];
  titles: Titles;
  /** The values the run kept, which fill each title's `{name}`. */
  vars: Record<string, string>;
  chosen?: number;
  onPick?: (index: number) => void;
}) {
  return (
    <ol className="jr-film" aria-label="Filmstrip">
      {frames.map((frame, index) => {
        const title = titleOf(titles, frame.step.id, vars) ?? frame.step.id;
        const body = (
          <>
            <Picture
              evidence={evidence}
              shot={frame.shot}
              alt={`Step ${frame.number} screenshot`}
              thumb
            />
            <span className="jr-ftitle">
              <span className={markClass(frame.step.verdict)} aria-hidden="true">
                {markOf(frame.step.verdict)}
              </span>{" "}
              {frame.number}. {title}
            </span>
          </>
        );
        return (
          <li key={`${frame.step.id} ${frame.number}`}>
            {onPick === undefined ? (
              <div className="jr-frame">{body}</div>
            ) : (
              <button
                type="button"
                className="jr-frame transition-tint"
                aria-current={chosen === index ? "true" : undefined}
                onClick={() => onPick(index)}
              >
                {body}
              </button>
            )}
          </li>
        );
      })}
    </ol>
  );
}
