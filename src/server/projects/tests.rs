use std::collections::BTreeSet;
use std::path::PathBuf;

use super::reported;

/// A checkout under a temporary directory, its link, and another checkout
/// no show reported.
fn checkouts() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let checkout = directory.path().join("board");
    std::fs::create_dir_all(checkout.join(".git")).unwrap();
    let link = directory.path().join("board-link");
    std::os::unix::fs::symlink(&checkout, &link).unwrap();
    let other = directory.path().join("other");
    std::fs::create_dir_all(other.join(".git")).unwrap();
    (directory, checkout, link, other)
}

#[test]
fn a_checkout_that_no_show_reported_is_refused() {
    let (_directory, checkout, _link, other) = checkouts();
    let shown: BTreeSet<PathBuf> = [checkout.canonicalize().unwrap()].into();

    assert_eq!(reported(&shown, other.to_str().unwrap()), None);
    assert_eq!(reported(&shown, "/no/such/checkout"), None);
    assert_eq!(reported(&BTreeSet::new(), checkout.to_str().unwrap()), None);
}

#[test]
fn a_checkout_that_a_show_reported_is_opened_at_its_real_path_even_through_a_link() {
    let (_directory, checkout, link, _other) = checkouts();
    let real = checkout.canonicalize().unwrap();
    let shown: BTreeSet<PathBuf> = [real.clone()].into();

    assert_eq!(
        reported(&shown, checkout.to_str().unwrap()),
        Some(real.clone())
    );
    assert_eq!(reported(&shown, link.to_str().unwrap()), Some(real));
}
