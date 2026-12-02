use super::Commit;

const SHA1: &str = "07dee52642e50bb3f69169d5cafff3e30de876b2";
const SHA256: &str = "07dee52642e50bb3f69169d5cafff3e30de876b207dee52642e50bb3f69169d5";

#[test]
fn a_sha1_id_of_40_lowercase_hex_digits_is_a_commit() {
    assert_eq!(
        Commit::new(SHA1).map(Commit::into_string).as_deref(),
        Some(SHA1)
    );
}

#[test]
fn a_sha256_id_of_64_lowercase_hex_digits_is_a_commit() {
    assert_eq!(
        Commit::new(SHA256).map(Commit::into_string).as_deref(),
        Some(SHA256)
    );
}

#[test]
fn an_id_one_digit_short_of_or_past_40_is_no_commit() {
    assert_eq!(Commit::new(&SHA1[..39]), None);
    assert_eq!(Commit::new(&format!("{SHA1}0")), None);
}

#[test]
fn an_id_one_digit_short_of_or_past_64_is_no_commit() {
    assert_eq!(Commit::new(&SHA256[..63]), None);
    assert_eq!(Commit::new(&format!("{SHA256}0")), None);
}

#[test]
fn an_id_with_a_digit_that_is_not_lowercase_hex_is_no_commit() {
    let not_hex = format!("{}g", &SHA1[..39]);
    let upper = SHA256.to_ascii_uppercase();

    assert_eq!(Commit::new(&not_hex), None);
    assert_eq!(Commit::new(&upper), None);
    assert_eq!(Commit::new("HEAD"), None);
}
