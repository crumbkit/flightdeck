//! The cut that fits the text of `workspaces list`, `workflows list` and
//! `projects list` on one screen, as starmap diff cuts its own.
//!
//! crumbkit caps the text of a listing at 20 rows, but these lists print a
//! summary line, two for workspaces when the routes are unavailable, above
//! the header, so 20 rows and the count line would pass one screen of 22
//! rows. Each list cuts its text to [`TEXT_ROWS`] itself, rows that hold a
//! problem first.

use crumbkit::{Listing, Page, Row};

/// The default of each list's `--limit`, so that `--json` holds every row
/// of any board or machine, and says with `total` and `truncated` when a
/// larger list leaves rows out.
pub(crate) const PAGE: usize = 1000;

/// The most rows that the text of a list prints when the caller typed
/// neither `--limit` nor `--all`, so the summary, the header, the rows and
/// the count line fit one screen of 22 rows.
pub(crate) const TEXT_ROWS: usize = 18;

/// The help of each list's `--limit`, which replaces crumbkit's, because
/// crumbkit's names its own cap of 20 rows.
pub(crate) const LIMIT_HELP: &str =
    "Print at most this many rows; without it, text prints the rows that fit one screen";

/// The `--help` of the `--limit` of `workspaces list` and `workflows
/// list`, which says how many rows fit and which come first.
pub(crate) const LIMIT_LONG_HELP: &str = "Print at most this many rows, in the list's order. Without it, text prints 18 rows, those that hold a problem first, and JSON up to 1000; a typed --limit 1000 counts as no flag";

/// The `--help` of the `--limit` of `projects list`, whose rows hold no
/// problem to put first.
pub(crate) const PROJECTS_LIMIT_LONG_HELP: &str = "Print at most this many rows, in the list's order. Without it, text prints the first 18 rows, and JSON up to 1000; a typed --limit 1000 counts as no flag";

/// Returns the listing of `rows` that a list prints. `--json`, and text
/// with a typed `--limit` or `--all`, take the page that the flags ask for
/// in the order of `rows`. Text with neither flag puts the rows for which
/// `problem` is true first, each group in its own order, and shows the
/// first [`TEXT_ROWS`] of them out of every row, so its count line counts
/// them all. No row type of these lists declares `Row::PROBLEM`, so the
/// cut leaves the exit as it was. `Page` does not
/// tell a typed `--limit 1000` from its default, so that limit counts as
/// no flag.
pub(crate) fn shown<R: Row>(
    rows: Vec<R>,
    page: &Page<PAGE>,
    json: bool,
    problem: impl Fn(&R) -> bool,
) -> Listing<R> {
    if json || page.limit() != Some(PAGE) || rows.len() <= TEXT_ROWS {
        return page.first_of(rows);
    }
    let mut rows = rows;
    // The sort is stable, so each group keeps its order.
    rows.sort_by_key(|row| !problem(row));
    Listing::from_all(rows, Some(TEXT_ROWS))
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use crumbkit::{Page, Row};
    use schemars::JsonSchema;
    use serde::Serialize;

    use super::{PAGE, TEXT_ROWS, shown};

    /// One numbered row, which holds a problem when `failed` is true.
    #[derive(Debug, Serialize, JsonSchema)]
    struct Numbered {
        number: usize,
        failed: bool,
    }

    impl Row for Numbered {
        const COLUMNS: &'static [&'static str] = &["number"];
    }

    /// A command that flattens the lists' page.
    #[derive(Parser)]
    struct Listed {
        #[command(flatten)]
        page: Page<PAGE>,
    }

    /// Returns the page of the command line `args`.
    fn page(args: &[&str]) -> Page<PAGE> {
        Listed::parse_from(std::iter::once("list").chain(args.iter().copied())).page
    }

    /// Returns 25 rows numbered from 1, of which `failed` hold a problem.
    fn rows(failed: &[usize]) -> Vec<Numbered> {
        (1..=25)
            .map(|number| Numbered {
                number,
                failed: failed.contains(&number),
            })
            .collect()
    }

    /// Returns the numbers of the rows that `listing` holds.
    fn numbers(listing: &crumbkit::Listing<Numbered>) -> Vec<usize> {
        listing.rows().iter().map(|row| row.number).collect()
    }

    #[test]
    fn text_without_flags_shows_the_problem_rows_first_out_of_every_row() {
        let listing = shown(rows(&[20, 25]), &page(&[]), false, |row| row.failed);

        assert_eq!(numbers(&listing)[..3], [20, 25, 1]);
        assert_eq!(listing.rows().len(), TEXT_ROWS);
        assert_eq!(listing.total().exact(), Some(25));
    }

    #[test]
    fn json_limit_and_all_keep_the_order_of_the_rows() {
        let json = shown(rows(&[25]), &page(&[]), true, |row| row.failed);
        let limited = shown(rows(&[25]), &page(&["--limit", "3"]), false, |row| {
            row.failed
        });
        let all = shown(rows(&[25]), &page(&["--all"]), false, |row| row.failed);

        assert_eq!(numbers(&json), (1..=25).collect::<Vec<_>>());
        assert_eq!(numbers(&limited), [1, 2, 3]);
        assert_eq!(numbers(&all), (1..=25).collect::<Vec<_>>());
    }

    #[test]
    fn a_typed_limit_of_1000_counts_as_no_flag() {
        let listing = shown(rows(&[]), &page(&["--limit", "1000"]), false, |row| {
            row.failed
        });

        assert_eq!(listing.rows().len(), TEXT_ROWS);
        assert_eq!(listing.total().exact(), Some(25));
    }

    #[test]
    fn the_long_help_of_limit_names_the_rows_that_text_prints() {
        assert!(super::LIMIT_LONG_HELP.contains(&format!("prints {TEXT_ROWS} rows")));
        assert!(super::LIMIT_LONG_HELP.contains(&format!("--limit {PAGE}")));
        assert!(super::PROJECTS_LIMIT_LONG_HELP.contains(&format!("first {TEXT_ROWS} rows")));
        assert!(super::PROJECTS_LIMIT_LONG_HELP.contains(&format!("--limit {PAGE}")));
    }

    #[test]
    fn a_list_that_fits_keeps_its_order_and_every_row() {
        let few: Vec<Numbered> = rows(&[5]).into_iter().take(TEXT_ROWS).collect();

        let listing = shown(few, &page(&[]), false, |row| row.failed);

        assert_eq!(numbers(&listing), (1..=TEXT_ROWS).collect::<Vec<_>>());
    }
}
