use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::TempDir;

use super::{Exit, open_checkout, open_with};
use crate::spawn::SpawnError;

/// Writes a shell script named `opener` that runs `body`, and returns its
/// directory and path.
fn fake_opener(body: &str) -> (TempDir, PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("opener");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    (directory, path)
}

#[test]
fn the_opener_gets_the_page_path_as_its_one_argument() {
    let (directory, opener) = fake_opener(r#"printf '%s\n' "$#" "$@" > "$0.args""#);
    let page = Path::new("/tmp/a page with spaces/open.html");

    let exit = open_with(opener.as_os_str(), page, Duration::from_secs(10)).unwrap();

    assert_eq!(exit, Exit::Code(0));
    let args = std::fs::read_to_string(directory.path().join("opener.args")).unwrap();
    assert_eq!(args, "1\n/tmp/a page with spaces/open.html\n");
}

#[test]
fn an_opener_that_never_exits_is_stopped_at_the_time_limit() {
    let (_directory, opener) = fake_opener("exec sleep 30");

    let exit = open_with(
        opener.as_os_str(),
        Path::new("/tmp/open.html"),
        Duration::from_millis(100),
    )
    .unwrap();

    assert_eq!(exit, Exit::TimedOut);
}

#[test]
fn opening_a_checkout_refuses_an_application_or_a_folder_without_git_before_any_process_starts() {
    let directory = tempfile::tempdir().unwrap();
    let bundle = directory.path().join("Tool.app");
    std::fs::create_dir_all(bundle.join(".git")).unwrap();
    let plain = directory.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();

    for refused in [
        bundle.as_path(),
        plain.as_path(),
        Path::new("relative/checkout"),
    ] {
        let error = open_checkout(refused).unwrap_err();

        assert!(
            matches!(&error, SpawnError::Start(error) if error.kind() == std::io::ErrorKind::InvalidInput),
            "{}: {error:?}",
            refused.display()
        );
    }
}

#[test]
fn opening_a_checkout_refuses_a_package_or_a_link_to_one_before_any_process_starts() {
    let directory = tempfile::tempdir().unwrap();
    let mut refused = Vec::new();
    for package in [
        "Pane.prefPane",
        "Setup.pkg",
        "Flow.workflow",
        "Inner.bundle",
    ] {
        let path = directory.path().join(package);
        std::fs::create_dir_all(path.join(".git")).unwrap();
        refused.push(path);
    }
    let inside = directory.path().join("Tool.app/Contents/checkout");
    std::fs::create_dir_all(inside.join(".git")).unwrap();
    refused.push(inside);
    let link = directory.path().join("innocent");
    std::os::unix::fs::symlink(directory.path().join("Pane.prefPane"), &link).unwrap();
    refused.push(link);

    for path in &refused {
        let error = open_checkout(path).unwrap_err();

        assert!(
            matches!(&error, SpawnError::Start(error) if error.kind() == std::io::ErrorKind::InvalidInput),
            "{}: {error:?}",
            path.display()
        );
    }
}

#[test]
fn a_checkout_is_a_git_directory_whose_real_path_holds_no_package() {
    let directory = tempfile::tempdir().unwrap();
    let checkout = directory.path().join("work/board");
    std::fs::create_dir_all(checkout.join(".git")).unwrap();
    let link = directory.path().join("board-link");
    std::os::unix::fs::symlink(&checkout, &link).unwrap();

    for admitted in [&checkout, &link] {
        let real = super::checkout_path(admitted).unwrap();

        assert_eq!(
            real,
            checkout.canonicalize().unwrap(),
            "{}",
            admitted.display()
        );
    }
}
