use serde_json::json;

use super::report_commit;

/// Returns the commit that a report naming `commit` gives the fetch.
fn read(commit: &str) -> Option<String> {
    let report = json!({"repository": {"commit": commit}}).to_string();
    report_commit(report.as_bytes()).map(|commit| commit.to_string())
}

#[test]
fn a_report_commit_of_40_or_64_lowercase_hex_digits_is_read() {
    let sha1 = "07dee52642e50bb3f69169d5cafff3e30de876b2";
    let sha256 = "07dee52642e50bb3f69169d5cafff3e30de876b207dee52642e50bb3f69169d5";

    assert_eq!(read(sha1).as_deref(), Some(sha1));
    assert_eq!(read(sha256).as_deref(), Some(sha256));
}

#[test]
fn a_report_commit_with_uppercase_digits_is_read_as_no_commit() {
    assert_eq!(read("07DEE52642E50BB3F69169D5CAFFF3E30DE876B2"), None);
}
