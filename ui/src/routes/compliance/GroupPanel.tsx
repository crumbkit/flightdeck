// The panel a joined row's cell opens beside the matrix (artboard 71): each
// member rule that reaches the repository, failing first, with its
// requirement in full, its state and its value, then the members that do
// not reach it. A member suite shows its title and the sentence the Failing
// or Stale list gives it, and another repository's suite is no member that
// fails to reach this one (artboard 77). Another cell replaces its content,
// and the matrix stays usable.
import {
  CELL_STATES_WORST_FIRST,
  type Cell,
  type ComplianceDocument,
} from "@crumbkit/flightdeck-headless/document";
import { memberDetail, notReaching } from "@crumbkit/flightdeck-headless/joined";
import type { MatrixRow } from "@crumbkit/flightdeck-headless/matrix";
import { suiteTitle } from "@crumbkit/flightdeck-headless/repository";
import { cellWord, requirementPhrase, shortName } from "@crumbkit/flightdeck-headless/words";
import { PhraseText, repositoryHash, StateChip } from "./parts.tsx";

/** The verb of a joined cell's summary, by its state and how many members decide it. */
function decides(state: Cell["state"], count: number): string {
  const one = count === 1;
  switch (state) {
    case "failing":
      return one ? "fails" : "fail";
    case "stale":
      return one ? "is stale" : "are stale";
    case "not_readable":
      return "cannot be read";
    default:
      return one ? "is current" : "are current";
  }
}

/** The line beside the panel's chip, such as "1 of 2 members that reach flare fails". */
function summaryLine(
  written: boolean,
  reaching: number,
  deciding: number,
  short: string,
  state: Cell["state"],
): string {
  if (written)
    return `${reaching} written ${reaching === 1 ? "rule reaches" : "rules reach"} ${short}`;
  if (deciding === reaching) {
    const who = reaching === 1 ? "The one member" : `All ${reaching} members`;
    return `${who} that reach ${short} ${decides(state, reaching)}`;
  }
  return `${deciding} of ${reaching} members that reach ${short} ${decides(state, deciding)}`;
}

/** A member's words in the panel: a suite's title, or a rule's requirement in full, or its path when it has none. */
function MemberName({
  member,
  repository,
}: {
  readonly member: MatrixRow["rows"][number];
  readonly repository: string;
}) {
  if (member.section === "suite") return <>{suiteTitle(member.id, repository)}</>;
  if (member.requirement === null) return <>{member.id}</>;
  return <PhraseText phrase={requirementPhrase(member.requirement)} />;
}

/** The panel of `row`'s cell in `repository`, the column at `index`. */
export function GroupPanel({
  document,
  row,
  index,
  repository,
  onClose,
}: {
  readonly document: ComplianceDocument;
  readonly row: MatrixRow;
  readonly index: number;
  readonly repository: string;
  readonly onClose: () => void;
}) {
  const joined = row.joined;
  const cell = joined?.cells[index];
  const matrixCell = row.cells[index];
  if (joined === null || cell === undefined || matrixCell === undefined) return null;
  const short = shortName(repository);
  const rank = (state: Cell["state"]) => CELL_STATES_WORST_FIRST.indexOf(state);
  const reaching = row.rows
    .filter((member) => cell.reaching.includes(member.id))
    .flatMap((member) => {
      const own = member.cells[index];
      return own === undefined ? [] : [{ member, own }];
    })
    .sort(
      (a, b) => rank(a.own.state) - rank(b.own.state) || a.member.id.localeCompare(b.member.id),
    );
  const away = notReaching(document, joined, index);
  const written = cell.state === "written";
  const summary = summaryLine(written, reaching.length, cell.deciding.length, short, cell.state);
  return (
    <section className="cs-card cs-panel" aria-label={`${joined.title} for ${repository}`}>
      <div className="cs-head cs-top-align">
        <div>
          <div className="cs-cap cs-mono">{repository}</div>
          <h2 className="cs-h2">{joined.title}</h2>
        </div>
        <button type="button" className="cs-btn cs-x" aria-label="Close" onClick={onClose}>
          ×
        </button>
      </div>
      <div className="cs-row">
        <StateChip word={matrixCell.word} />
        <span className="cs-cap">{summary}</span>
      </div>
      <div>
        {reaching.map(({ member, own }) => {
          const value = memberDetail(member, own);
          const owed = member.kind === "obligation";
          return (
            <div key={member.id} className="cs-mem">
              <div className="cs-row cs-between">
                <span className="cs-mono cs-small">{member.id}</span>
                <StateChip word={cellWord(own.state, own.code)} />
              </div>
              <p>
                {owed ? <span className="cs-owed">owed </span> : null}
                <MemberName member={member} repository={repository} />
              </p>
              {value === null ? null : (
                <span className={own.state === "failing" ? "cs-val cs-bad" : "cs-val"}>
                  {value}
                </span>
              )}
            </div>
          );
        })}
      </div>
      {away.length === 0 ? null : (
        <div className="cs-cap">
          {away.length === 1 ? "1 member does" : `${away.length} members do`} not reach {repository}
          :{" "}
          {away.map((id, at) => (
            <span key={id}>
              {at === 0 ? "" : ", "}
              <span className="cs-mono">{id.replace(/^\/rules\//, "")}</span>
            </span>
          ))}
          .
        </div>
      )}
      <div className="cs-row">
        <a className="cs-btn" href={repositoryHash(repository)}>
          Open {repository}'s page
        </a>
      </div>
    </section>
  );
}
