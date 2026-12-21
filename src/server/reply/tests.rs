use std::io::Read as _;
use std::net::{TcpListener, TcpStream};

use crumbkit::Spelling;

use secrecy::SecretString;

use super::{Refusal, Reply, start};
use crate::server::secret::shows_part_of;

#[test]
fn every_refusal_has_its_own_stable_code_and_a_client_error_status() {
    let refusals: Vec<(String, u16)> = Refusal::ALL
        .iter()
        .map(|refusal| (Spelling::COLONS.spell(refusal.code()), refusal.status()))
        .collect();

    assert_eq!(
        refusals,
        [
            ("flightdeck::request::host".to_owned(), 403),
            ("flightdeck::request::cross_site".to_owned(), 403),
            ("flightdeck::request::origin".to_owned(), 403),
            ("flightdeck::request::method".to_owned(), 405),
            ("flightdeck::request::content_type".to_owned(), 415),
            ("flightdeck::request::too_large".to_owned(), 413),
            ("flightdeck::request::head_too_large".to_owned(), 431),
            ("flightdeck::request::malformed".to_owned(), 400),
            ("flightdeck::request::busy".to_owned(), 503),
            ("flightdeck::request::body".to_owned(), 400),
            ("flightdeck::request::timeout".to_owned(), 408),
            ("flightdeck::session::unauthorized".to_owned(), 401),
            ("flightdeck::session::code_refused".to_owned(), 401),
            ("flightdeck::request::not_found".to_owned(), 404),
        ]
    );
}

#[test]
fn a_streamed_reply_sends_its_head_without_a_length_and_then_each_line_as_it_is_sent() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut connection, _) = listener.accept().unwrap();

    let mut body = start(
        &mut connection,
        200,
        "application/x-ndjson",
        None,
        crate::server::WRITE_TIME,
    )
    .unwrap();
    body.send(b"{\"line\":1}\n").unwrap();
    body.send(b"{\"line\":2}\n").unwrap();
    drop(connection);
    let mut text = String::new();
    client.read_to_string(&mut text).unwrap();

    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    assert!(
        head.contains("\r\nContent-Type: application/x-ndjson"),
        "{head}"
    );
    assert!(head.ends_with("\r\nConnection: close"), "{head}");
    assert!(!head.contains("Content-Length"), "{head}");
    assert_eq!(body, "{\"line\":1}\n{\"line\":2}\n");
}

#[test]
fn the_token_replys_debug_shows_no_part_of_the_token() {
    let token = "a made-up token that the reply carries for this test only";
    let reply = Reply::Token(SecretString::from(token));

    let printed = format!("{reply:?}");

    assert!(!shows_part_of(&printed, token), "{printed}");
}
