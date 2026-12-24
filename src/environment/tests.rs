use std::ffi::OsString;

use starmap::Env as _;

use super::Environment;
use crate::spawn::Person;

#[test]
fn the_struct_reads_exactly_the_variables_that_starmap_toml_declares() {
    starmap_test::check::<Environment>();
}

#[test]
fn an_empty_path_is_a_search_path_and_an_absent_one_is_none() {
    let empty = Environment::from_vars([(OsString::from("PATH"), OsString::new())]).unwrap();
    let absent = Environment::from_vars([]).unwrap();

    assert_eq!(empty.path(), Some(OsString::new().as_os_str()));
    assert_eq!(absent.path(), None);
}

#[test]
fn a_set_port_is_the_port_and_an_absent_one_is_none() {
    let set = Environment::from_vars([(OsString::from("FLIGHTDECK_PORT"), OsString::from("8123"))])
        .unwrap();
    let absent = Environment::from_vars([]).unwrap();

    assert_eq!(set.port(), Some(8123));
    assert_eq!(absent.port(), None);
}

#[test]
fn a_port_that_is_not_a_port_is_refused_and_the_refusal_names_the_variable() {
    for text in ["", "0", "65536", "http", "-1"] {
        let error =
            Environment::from_vars([(OsString::from("FLIGHTDECK_PORT"), OsString::from(text))])
                .unwrap_err();

        assert!(
            error.to_string().contains("FLIGHTDECK_PORT"),
            "{text}: {error}"
        );
    }
}

#[test]
fn the_lowest_and_highest_ports_are_ports() {
    for (text, port) in [("1", 1), ("65535", 65535)] {
        let environment =
            Environment::from_vars([(OsString::from("FLIGHTDECK_PORT"), OsString::from(text))])
                .unwrap();

        assert_eq!(environment.port(), Some(port));
    }
}

#[test]
fn a_set_mxv_is_its_program_and_an_absent_one_is_none() {
    let set = Environment::from_vars([(
        OsString::from("FLIGHTDECK_MXV"),
        OsString::from("/opt/mxv/bin/mxv"),
    )])
    .unwrap();
    let absent = Environment::from_vars([]).unwrap();

    assert_eq!(
        set.mxv(),
        Some(OsString::from("/opt/mxv/bin/mxv").as_os_str())
    );
    assert_eq!(absent.mxv(), None);
}

#[cfg(unix)]
#[test]
fn a_home_or_data_home_that_is_not_unicode_is_read_as_it_is_and_refuses_nothing() {
    use std::os::unix::ffi::OsStringExt as _;

    let home = OsString::from_vec(b"/home/caf\xe9".to_vec());
    let data = OsString::from_vec(b"/data/caf\xe9".to_vec());

    let environment = Environment::from_vars([
        (OsString::from("HOME"), home.clone()),
        (OsString::from("XDG_DATA_HOME"), data.clone()),
    ])
    .unwrap();

    assert_eq!(
        environment.home().map(std::path::Path::new),
        Some(std::path::Path::new(&home))
    );
    assert_eq!(
        environment.data_home().map(std::path::Path::new),
        Some(std::path::Path::new(&data))
    );
}

#[test]
fn the_person_is_user_then_username_and_none_when_neither_names_one() {
    let vars = |pairs: &[(&str, &str)]| {
        Environment::from_vars(
            pairs
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value))),
        )
        .unwrap()
        .person()
    };

    assert_eq!(
        vars(&[("USER", "ana"), ("USERNAME", "bo")]),
        Person::new("ana")
    );
    assert_eq!(vars(&[("USER", ""), ("USERNAME", "bo")]), Person::new("bo"));
    assert_eq!(vars(&[("USERNAME", "bo")]), Person::new("bo"));
    assert_eq!(vars(&[("USER", " ")]), None);
    assert_eq!(vars(&[]), None);
}
