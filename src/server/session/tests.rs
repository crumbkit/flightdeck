use std::time::{Instant, SystemTime};

use super::{LaunchCode, Session};
use crate::clock::Moment;
use crate::server::secret::{known, shows_part_of};

#[test]
fn a_sessions_debug_shows_no_part_of_its_token_or_its_launch_code() {
    let token = "a made-up token that a session holds for this test only";
    let code = "a made-up launch code that a session holds for this test only";
    let now = Moment::new(Instant::now(), SystemTime::now());
    let session = Session {
        token: known(token),
        code: Some(LaunchCode {
            secret: known(code),
            issued: now,
        }),
        last_authenticated: now,
        closed: false,
    };

    let printed = format!("{session:?}");

    assert!(!shows_part_of(&printed, token), "{printed}");
    assert!(!shows_part_of(&printed, code), "{printed}");
}
