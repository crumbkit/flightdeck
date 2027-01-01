use std::io;
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use super::{Body, HEAD_LIMIT, HEADER_LIMIT, Request, ends_head, parse_head};
use crate::server::reply::Refusal;
use crate::server::request::Method;
use crate::server::secret::shows_part_of;

/// A made-up secret, which reads as words so that no secret scan takes it
/// for a real one.
const MADE_UP: &str = "a made-up secret that a request carries for this test only";

#[test]
fn the_end_of_a_head_is_found_when_its_empty_line_arrives_across_two_reads() {
    let first = b"GET / HTTP/1.1\r\nHost: x\r\n\r";
    let mut buffer = first.to_vec();
    assert!(!ends_head(&buffer, 0));

    buffer.extend_from_slice(b"\n");

    assert!(ends_head(&buffer, first.len()));
}

#[test]
fn the_end_of_a_head_is_found_after_bare_line_feeds() {
    assert!(ends_head(b"GET / HTTP/1.1\nHost: x\n\n", 0));
}

#[test]
fn a_head_parses_into_its_method_path_without_the_query_and_body_length() {
    let bytes =
        b"POST /api/runs?x=1 HTTP/1.1\r\nHost: x\r\nContent-Length: 12\r\n\r\n{\"path\":[]}";

    let (head, end) = parse_head(bytes).unwrap();

    assert_eq!(head.method(), Method::Post);
    assert_eq!(head.path(), "/api/runs");
    assert_eq!(head.body_length(), Some(12));
    assert_eq!(bytes.get(end..), Some(&b"{\"path\":[]}"[..]));
}

#[test]
fn a_head_with_transfer_encoding_or_a_length_that_is_not_one_number_is_malformed() {
    for headers in [
        "Transfer-Encoding: chunked\r\n",
        "Content-Length: 1\r\nContent-Length: 1\r\n",
        "Content-Length: +1\r\n",
        "Content-Length: \r\n",
    ] {
        let bytes = format!("POST / HTTP/1.1\r\nHost: x\r\n{headers}\r\n");

        let refused = parse_head(bytes.as_bytes()).map(|_| ());

        assert_eq!(refused, Err(Refusal::Malformed), "{headers:?}");
    }
}

#[test]
fn a_header_value_that_is_not_utf_8_is_malformed() {
    let refused = parse_head(b"GET / HTTP/1.1\r\nHost: \xff\r\n\r\n").map(|_| ());

    assert_eq!(refused, Err(Refusal::Malformed));
}

#[test]
fn a_length_too_large_for_a_number_reads_as_the_largest_length() {
    let bytes = format!("POST / HTTP/1.1\r\nContent-Length: {}0\r\n\r\n", u64::MAX);

    let (head, _) = parse_head(bytes.as_bytes()).unwrap();

    assert_eq!(head.body_length(), Some(u64::MAX));
}

#[test]
fn a_head_with_too_many_headers_or_over_the_size_limit_is_too_large() {
    let many: String = (0..=HEADER_LIMIT)
        .map(|n| format!("X-{n}: y\r\n"))
        .collect();
    let long = format!("X: {}\r\n", "y".repeat(HEAD_LIMIT));

    for headers in [many, long] {
        let bytes = format!("GET / HTTP/1.1\r\n{headers}\r\n");

        let refused = parse_head(bytes.as_bytes()).map(|_| ());

        assert_eq!(refused, Err(Refusal::HeadTooLarge));
    }
}

#[test]
fn a_stream_that_is_cut_off_at_a_deadline_that_has_passed_writes_nothing_more() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut connection, _) = listener.accept().unwrap();
    let mut body = Body::lines(&mut connection, Duration::from_secs(10));
    body.send(b"{}\n").unwrap();

    body.cut_off(std::time::Instant::now());

    let refused = body.send(b"{}\n").unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn a_cut_off_later_than_a_replys_own_deadline_leaves_the_earlier_one() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut connection, _) = listener.accept().unwrap();
    let mut body = Body::whole(&mut connection, Duration::ZERO);

    body.cut_off(std::time::Instant::now() + Duration::from_secs(60));

    let refused = body.send(b"{}").unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn a_heads_debug_shows_no_part_of_the_token_in_its_authorization_header() {
    let bytes =
        format!("GET /api/model HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {MADE_UP}\r\n\r\n");
    let (head, _) = parse_head(bytes.as_bytes()).unwrap();

    let printed = format!("{head:?}");

    assert!(!shows_part_of(&printed, MADE_UP), "{printed}");
}

#[test]
fn a_requests_debug_shows_no_part_of_a_launch_code_in_the_body_that_came_with_its_head() {
    let body = format!(r#"{{"code":"{MADE_UP}"}}"#);
    let bytes = format!(
        "POST /api/session HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let (head, end) = parse_head(bytes.as_bytes()).unwrap();
    let request = Request {
        head,
        early_body: bytes.as_bytes().get(end..).unwrap().to_vec().into(),
        deadline: std::time::Instant::now(),
    };

    let printed = format!("{request:?}");

    assert!(!shows_part_of(&printed, MADE_UP), "{printed}");
}
