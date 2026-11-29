# Guards on who can reach the server and hold the token

Part of [Security of the page's server](../security.md).

| Guard | What it stops | Test |
| --- | --- | --- |
| The server listens on 127.0.0.1 only, on a port the system picks, or on the port that `FLIGHTDECK_PORT` names. | Requests from other machines. | Every test in `tests/server.rs` connects to 127.0.0.1. |
| Every `/api/` path except `/api/session` needs the token, including `/api/deck` and the workspaces routes. A missing, wrong or malformed `Authorization` header gets 401 with a problem document that says nothing about the token. | Use of the API by anyone who does not hold the token. | `a_request_without_a_token_gets_401_with_a_problem_document`, `a_wrong_token_of_the_right_length_gets_401` and `a_malformed_authorization_header_gets_401` in `tests/server.rs`. An unknown `/api/` path also needs the token before it gets 404: `an_unknown_path_gets_404_and_an_unknown_api_path_needs_the_token_first`. Each run route refuses a missing or wrong token before it runs anything: `every_run_route_refuses_a_request_without_the_token_or_with_a_wrong_one_and_runs_nothing` in `tests/routes.rs`. |
| The launch code works once and expires 60 seconds after it is issued. A wrong code leaves the real one valid. The 60 seconds end when either the monotonic clock or the wall clock says they have passed, because on macOS the monotonic clock stops while the machine sleeps. | Reuse of a code from the opener page, and a guess that locks the page out. | `the_same_launch_code_a_second_time_is_refused`, `a_launch_code_older_than_60_seconds_is_refused`, `a_launch_code_is_refused_once_the_wall_clock_passes_60_seconds_while_the_monotonic_clock_stood_still` and `a_wrong_launch_code_is_refused_and_leaves_the_right_one_valid` in `tests/server.rs`. |
| The opener page has mode 0600 in a directory with mode 0700, holds the code only in its fragment, and is removed when flightdeck stops. | Another user reading the code. | `the_opener_page_is_private_to_the_user_and_holds_the_code_only_in_its_fragment` in `tests/server.rs`, and `ctrl_c_stops_open_with_exit_0_and_removes_the_opener_directory` in `tests/open.rs`. |
| The `Host` header must be exactly `127.0.0.1:<port>`. | DNS rebinding, where a hostile page's own name resolves to 127.0.0.1. | `a_host_other_than_the_servers_own_address_is_refused` in `tests/server.rs`. |
| A request whose `Sec-Fetch-Site` is anything other than `same-origin` or `none` is refused, except a `GET` navigation to a path outside `/api/`. | Requests that a hostile page sends, including one from another port on 127.0.0.1, which the browser marks `same-site`. | `a_cross_site_or_same_site_request_is_refused` and `a_cross_site_navigation_to_the_page_is_served_because_the_opener_page_starts_one` in `tests/server.rs`. |
| An `Origin` header must be `http://127.0.0.1:<port>`, and every `POST` must have one. | A hostile page's request in a browser that sends no `Sec-Fetch-Site`. | `a_foreign_origin_is_refused_on_any_method` and `a_post_without_an_origin_is_refused` in `tests/server.rs`. |
| Every `POST` must declare `Content-Type: application/json`. | A cross-site form, and any request that a browser sends without a CORS preflight. | `a_post_that_is_not_json_is_refused` in `tests/server.rs`. |
| The server answers only `GET` and `POST`, refuses `OPTIONS`, and never sends a CORS header. | Every CORS preflight, so no other origin may read a reply or send JSON. | `an_options_request_is_refused_without_cors_headers` and `every_reply_carries_the_security_headers_and_no_cors_header` in `tests/server.rs`. |
| No line that flightdeck prints and no reply holds the token or the launch code. | A secret in a terminal, a log or a refusal. | `open_prints_two_lines_and_no_secret_and_stops_on_sigterm_with_exit_0` in `tests/open.rs`. |

## Why a cross-site navigation to the page is allowed

The opener page is a file, and a browser marks a navigation from a file to
an `http` address as `cross-site`. Refusing that navigation would refuse the
first request of every session. The server therefore allows a cross-site
`GET` whose `Sec-Fetch-Mode` is `navigate` to a path outside `/api/`. Such a
request reaches only the embedded page, which holds no secret, and the
content security policy's `frame-ancestors 'none'` stops another site from
framing it. A navigation to an `/api/` path is refused.
