// What the three Compliance site pages share: a state's chip, a sentence
// with its paths and commits in the mono face, the link to a repository's
// page and the link to the CI run that made a report.
import type { RepositoryColumn } from "@crumbkit/flightdeck-headless/document";
import { namedRun } from "@crumbkit/flightdeck-headless/runs";
import type { Phrase } from "@crumbkit/flightdeck-headless/words";
import type { ReactNode } from "react";
import { placeHash } from "@/compliance-site/address";

/** A sentence, with its paths, commits and measures in the mono face, and a pattern's matched text as code. */
export function PhraseText({ phrase }: { readonly phrase: Phrase }) {
  return (
    <>
      {phrase.map((piece, at) => {
        if (typeof piece === "string") return piece;
        if ("code" in piece) {
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: a phrase's pieces never move, so their place is their key.
            <code key={at} className="cs-code">
              {piece.code}
            </code>
          );
        }
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: a phrase's pieces never move, so their place is their key.
          <span key={at} className="cs-mono">
            {piece.mono}
          </span>
        );
      })}
    </>
  );
}

/** Returns the class of a state's chip, by the word it shows: the state's colour, or a quiet grey for any other word. */
export function chipClass(word: string): string {
  switch (word) {
    case "failing":
      return "cs-chip cs-state cs-failing";
    case "stale":
      return "cs-chip cs-state cs-stale";
    case "current":
    case "matches":
      return "cs-chip cs-state cs-current";
    default:
      return "cs-chip cs-state cs-quiet";
  }
}

/**
 * Returns the class of a trial cell's chip (artboards 60 and 62): dashed, on
 * the card's colour, with its state's colour in its border and its word.
 * A trial cell whose column has no report takes the stale colour, as
 * artboard 62 draws it.
 */
function trialChipClass(word: string): string {
  return `${chipClass(word === "no report" ? "stale" : word)} cs-trial`;
}

/** A state's chip: its word, in its colour, or dashed for a cell of a rule in trial. */
export function StateChip({
  word,
  trial = false,
}: {
  readonly word: string;
  readonly trial?: boolean;
}) {
  return <span className={trial ? trialChipClass(word) : chipClass(word)}>{word}</span>;
}

/** The tag beside the name of a rule in trial. */
export function TrialTag() {
  return <span className="cs-tag-trial">trial</span>;
}

/** Returns the hash of a repository's page, with `rule` selected when given. */
export function repositoryHash(name: string, rule: string | null = null): string {
  const search = rule === null ? "" : `?rule=${encodeURIComponent(rule)}`;
  return placeHash({ page: "repository", name }, search);
}

/** A link to a repository's page, in the mono face, showing `label`, such as "this board", in place of its name when given. */
export function RepositoryLink({
  name,
  rule = null,
  label = name,
}: {
  readonly name: string;
  readonly rule?: string | null;
  readonly label?: string;
}) {
  return (
    <a className="cs-mono" href={repositoryHash(name, rule)}>
      {label}
    </a>
  );
}

/**
 * Returns the address of the GitHub Actions run a page names for a column:
 * the newest run when it uploaded no report, or the run that made the
 * report; null for a report from no CI run.
 */
export function runUrl(column: RepositoryColumn | undefined): string | null {
  return column === undefined ? null : (namedRun(column)?.url ?? null);
}

/**
 * A link that leaves the page, such as to a CI run. It opens in a new tab,
 * which a host that frames the page without popups refuses, so the page
 * itself never navigates away.
 */
export function OutLink({
  href,
  className,
  children,
}: {
  readonly href: string;
  readonly className?: string;
  readonly children: ReactNode;
}) {
  return (
    <a
      className={className === undefined ? "cs-ext" : `${className} cs-ext`}
      href={href}
      target="_blank"
      rel="noreferrer"
    >
      {children}
    </a>
  );
}

/** The run a page names for a column, as a link when it is a CI run. */
export function RunLink({
  column,
  label,
  className,
}: {
  readonly column: RepositoryColumn | undefined;
  readonly label: string;
  readonly className?: string;
}) {
  const href = runUrl(column);
  if (href === null) return <span className={className}>{label}</span>;
  return (
    <OutLink href={href} {...(className === undefined ? {} : { className })}>
      {label}
    </OutLink>
  );
}
