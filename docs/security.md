# Security of the page's server

`flightdeck open <TOOL>` starts an HTTP server on 127.0.0.1 and hands its
token to one browser tab. The page runs the tool's commands through the
server. This page states what the server defends against, each guard it
has, the test that proves each guard, the shapes of the run routes, and the
limits it does not cover.

## Threat model

The server defends against two attackers:

- **A hostile page in the same browser.** A page from any other site, open
  in another tab, can send requests to 127.0.0.1 and can point a name it
  controls at 127.0.0.1 (DNS rebinding). It cannot read the opener page's
  file or the page's `sessionStorage`.
- **Another user on the same machine.** Another user can connect to any port
  on 127.0.0.1 and send any request. They cannot read files that only the
  person who ran flightdeck can read.

A process that runs as the same user is out of scope. It can already run the
tool directly, and it can read the opener page or the browser's storage.

## How the browser gets the token

1. flightdeck creates a new directory with mode 0700 under the system's
   temporary directory and writes the opener page into it with mode 0600.
2. The opener page sends the browser to `http://127.0.0.1:<port>/#code=<code>`.
   The launch code is in the URL's fragment, which a browser never sends to
   a server, so the code reaches no request line and no log. flightdeck
   opens the page's file path with the system's opener, so the code is in no
   process's arguments either.
3. The page sends the code once to `POST /api/session` and receives the
   token. A code works once, and only within 60 seconds after flightdeck
   starts.
4. Every other API request carries `Authorization: Bearer <token>`.

The launch code and the token are each 32 bytes from the operating system's
random source, written as 64 hex digits. flightdeck holds them in `secrecy`
types, compares a presented value with them in constant time, and prints
neither of them.

## Guards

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
| A request body over 64 KiB is refused, and a declared length over 64 KiB is refused from the head alone. The server reads a body only on a route that takes one, after the request has passed every check above, including the token. A refused request's body is never read, apart from at most 64 KiB that the server reads and drops for half a second after the reply, so that the client receives the reply before the connection closes. | A request that fills the server's memory, or that declares a huge body to make the server allocate or wait for it. | `a_body_over_the_size_limit_is_refused` and `a_huge_declared_length_with_a_wrong_host_is_refused_and_the_server_still_answers` in `tests/server.rs`. |
| A request's line and headers together may be at most 16 KiB, with at most 32 headers. A larger head gets 431. A request that is not HTTP/1.x, or that has `Transfer-Encoding` or a `Content-Length` that is not one decimal number, gets 400. | A request whose headers fill the server's memory, and a body whose length the server and the client would read differently. | `a_request_head_over_the_size_limit_or_with_too_many_headers_is_refused` in `tests/server.rs`. |
| Each connection has 10 seconds to send its head and body. A body that does not arrive whole in that time gets 408 with `flightdeck::request::timeout`. The server searches for the end of a head only in the bytes that each read adds, and parses the head once. Each connection is answered on its own thread, and every reply carries `Connection: close`, so a connection holds one request. | A client that sends slowly, or never sends the body it declares, holding up the requests of the page, and a head sent a byte at a time that makes the server parse it again on every read. | `a_refused_request_whose_body_never_arrives_does_not_block_the_next_request`, `a_session_request_whose_body_never_arrives_gets_408` and `every_reply_closes_its_connection` in `tests/server.rs`, and the parser tests in `src/server/http/tests.rs`. |
| A reply of known length, its head and body together, must be read by the client within 10 seconds in all. Each line of a stream must be read within 10 seconds of when its write starts. A write that passes its deadline ends the reply and closes the connection, which cancels a stream's run. | A client that stays connected but stops reading, and holds a connection, its thread and a run open. | `a_client_that_stays_connected_but_stops_reading_has_its_run_stopped_after_the_write_time` in `tests/routes.rs`, and the cut-off tests in `src/server/http/tests.rs`. |
| The server holds at most 16 connections at once. A connection over the limit gets 503 and is closed. When accepting fails because the process or the system is out of file descriptors, buffers or memory, or because a client aborted its connection, the server waits one poll interval and accepts again. | A client that opens connections until the process runs out of threads or memory, and a burst of connections that stops the server. | `a_connection_over_the_connection_limit_is_refused_and_the_others_are_still_answered` in `tests/server.rs`, and the accept error tests in `src/server/tests.rs`. |
| The runner runs at most 8 commands at once, half the server's 16 connections, and the code asserts that bound when it compiles. Each stream holds one connection, so at least 8 stay free for the page's other requests, including a cancel. A run over the cap gets 503 with `flightdeck::run::busy`. A cancel of a run that is not running gets 404 with `flightdeck::run::not_running`. | A page whose streams fill every connection, so that it can no longer cancel them. | `with_every_run_streaming_a_cancel_ends_one_with_exit_130_and_keeps_the_rows_that_arrived` and `a_run_over_the_runners_cap_is_refused_with_503_and_busy` in `tests/routes.rs`. |
| The run routes need the token, check the command and every value against the tool's model before anything runs, and refuse with 422 and a `flightdeck/failure/v1` document that names the path as a list of words and the argument at fault. A body that is not a run request gets 400. An option's value reaches the tool joined to its name, as `--limit=-1`, and every positional value follows `--`, so a value that starts with `-` is never read as a flag. The model refuses at load a tool whose `commands list` names a command path with a word that is empty or starts with `-`, so no run, preview, choices run or help run puts such a word on a command line, where the tool would read it as an option. | A request that runs a command the tool hides, passes an argument the tool does not declare, or smuggles a flag into a value. | `a_hidden_command_is_refused_with_422_and_the_path_as_words`, `an_unknown_argument_is_refused_with_its_name_for_the_page_to_mark`, `a_body_that_is_not_a_run_request_is_refused_with_400`, `a_value_that_starts_with_a_dash_reaches_the_tool_as_the_options_value` and `a_positional_value_that_starts_with_a_dash_reaches_the_tool_after_the_separator` in `tests/routes.rs`, and `a_tool_whose_commands_list_names_a_path_with_an_option_word_is_refused_at_load` in `tests/model.rs`. |
| A destructive command runs only with a confirmation id that a preview of the same command line issued. An id works once, for that command line alone. With `--read-only`, the server refuses a command that is not read-only at preview and with an id. | A page that runs a destructive command without showing its preview, or reuses one preview for another row. | `books_remove_without_a_confirmation_id_is_refused`, `a_preview_streams_its_dry_run_and_ends_with_the_confirmation_id`, `a_confirmation_id_for_books_remove_2_does_not_run_books_remove_3`, `a_confirmation_id_runs_its_command_once`, `read_only_refuses_books_remove_at_preview_and_with_an_id` and `a_preview_of_a_command_without_dry_run_is_one_started_line_with_the_id` in `tests/routes.rs`. |
| A command whose `commands list` effects declare `runs_program`, which crumbkit sets for a command that runs a program the caller names, runs only with a confirmation id that a preview of the same command line issued, as a destructive command does. The trigger is that declared effect alone, never the command's name or its open-world hint, so a read-only command that reaches a web service runs without one. A tool on a crumbkit that does not print `runs_program` has none of its commands treated this way. The model counts such a command as never read-only, so `--read-only` refuses it at preview and with an id, and the choices route, which refuses any source whose class is not read-only (`the_choices_route_refuses_a_source_that_is_not_read_only_and_runs_nothing`), never runs it as a link source. A non-destructive one has a preview that runs nothing, not even `--dry-run`, and issues the id at once; a destructive one keeps its dry-run preview. `--yes` goes on the argument vector before `--`. An id works once, for that command line alone. | A page that starts a program without the person confirming the exact line, or reuses the confirmation of one program for another. | `a_command_that_runs_a_program_runs_only_with_a_confirmation_id_for_the_same_vector`, `read_only_refuses_a_command_that_runs_a_program_at_preview_and_with_an_id`, `a_read_only_command_that_reaches_outside_the_tool_runs_without_a_confirmation` and `a_destructive_command_that_runs_a_program_still_previews_with_its_dry_run` in `tests/routes.rs`, and `only_the_runs_program_effect_makes_a_command_start_a_program_and_a_missing_one_reads_as_false` in `src/model/tests.rs`. |
| A request's `directory` must be an absolute path, hold no control character and name a directory that flightdeck can enter, or the request is refused with 422 and `flightdeck::run::directory` before anything starts. The field gives the reason and the refusal does not repeat the path, and a confirmation refused this way keeps its id. A confirmation id binds the directory as given as well as the command line, and a preview without a directory cannot be confirmed with one, or the reverse. The id binds the path text and does not resolve it, so anyone who can write to a directory along the path can change what the path names between the preview and the confirmation, by a symlink or by replacing a directory, and the confirmed run starts there. At launch, flightdeck makes a relative tool path and each `PATH` entry absolute against the directory it started in, and with a bare tool name it refuses to start with `flightdeck::tool::search_path` when a relative entry cannot be made absolute. | A run in a place that depends on where flightdeck started, a path the card could not show as it is, a preview in one directory that confirms a destructive command in another, and a program planted in the chosen directory that a relative `PATH` entry or an empty one would start. | `a_run_with_a_directory_reads_a_relative_path_from_that_directory`, `a_run_or_a_preview_in_a_directory_that_cannot_be_used_is_refused_with_422_and_runs_nothing`, `the_choices_route_refuses_a_directory_that_cannot_be_used_and_runs_nothing` `a_directory_that_exists_but_cannot_be_entered_is_refused_with_422_and_runs_nothing`, `a_confirmation_id_runs_only_in_the_directory_of_its_preview`, `a_bad_or_removed_directory_sent_to_a_confirmation_is_refused_with_422_and_keeps_the_id` and `a_preview_without_a_directory_cannot_be_confirmed_with_one_and_the_reverse` in `tests/routes.rs`, and `a_bare_tool_name_starts_only_the_tool_found_at_launch_and_never_one_planted_in_the_run_directory` and `a_bare_tool_name_is_refused_when_a_relative_path_entry_cannot_be_made_absolute` in `tests/open.rs`. |
| The workspaces routes, `GET /api/workspaces` and `GET /api/workspaces/<name>`, need the token and run only `mxv list --all`, `mxv status --workspace=<name>` and `mxv proxy status`, each with `--json --full --no-input`, which mxv declares read-only. The server percent-decodes the name, and refuses it with 422 and `flightdeck::workspaces::name` before mxv starts when it does not decode to UTF-8, is empty, is `.` or `..`, starts with `-`, or holds a control character or `/`. It reaches mxv inside the one word `--workspace=<name>`. One list query, and one show query of each name, runs at a time, and requests that arrive during one share its answer. A query runs at most 4 children at a time, keeps at most 8 MiB of each one's output, ends within 10 seconds in all, and is cancelled when the server begins to stop. The replies hold only the fields that flightdeck copies one by one, and never a checkout's path, a log file, sandbox text or a service variable that mxv prints in its structured fields. mxv's own sentences are copied as mxv wrote them: a failure's message, a workspace's or a checkout's problem, the manifest's error and a unit's reason. A failure that names mxv's program gives only its file name, never the directory that `FLIGHTDECK_MXV` names. Without a tool, every route of a tool answers 404. | A holder of the token who uses the routes to run anything other than mxv's read-only queries, to pass an option to mxv through a name, to hold the server with a slow mxv, or to read the paths and logs that mxv prints. | `a_workspace_name_that_flightdeck_refuses_gets_422_and_runs_no_mxv`, `an_mxv_that_will_not_start_gets_500_naming_flightdeck_mxv_and_no_directory`, `the_workspaces_routes_refuse_a_request_without_the_token`, `without_a_tool_the_deck_says_so_and_every_tool_route_answers_404` and `stopping_the_server_during_a_workspaces_query_ends_the_query_at_once` in `tests/routes.rs`, `requests_that_arrive_during_a_list_share_its_answer`, `a_name_of_dots_gets_422_and_runs_no_mxv`, `a_name_that_the_page_escaped_is_decoded_before_it_is_checked` and `a_slow_status_of_one_workspace_does_not_hold_up_another` in `src/server/workspaces/tests.rs`, `neither_document_holds_an_absolute_path_a_log_or_sandbox_text` in `src/workspaces/tests.rs`, and the tests in `src/spawn/mxv/tests.rs`. |
| The workflows routes, `GET /api/workflows` and `GET /api/workflows/<slug>`, need the token and run only `board query` with one of two fixed SQL statements and `board log`, each with `--json --no-input`, which read the board and write nothing. The slug must be lowercase words joined by hyphens, or the server refuses it with 422 and `flightdeck::workflows::slug` before Board starts. A record type reaches the SQL only as a `RecordType`, which admits only `^[a-z0-9-]+/[a-z0-9-]+/v[0-9]+$`, so no quote reaches it, and a binding's `under` path and conditions are applied in flightdeck. One workflows query runs at a time. A query runs at most 2 Board processes at a time, keeps at most 16 MiB of each one's output, ends within 10 seconds in all, and is cancelled when the server begins to stop. A binding places at most 500 records. `GET /api/deck` starts no Board and waits for no query: it says only whether the server reads a board with a Board program that flightdeck found, and the page's list query finds whether Board starts. | A holder of the token who uses the routes to run anything other than Board's read queries, to put text into the SQL through a slug or a graph, or to hold the server with a slow or large board. | `the_api_refuses_a_slug_that_is_not_lowercase_words_joined_by_hyphens`, `a_slug_with_no_graph_gets_404_and_a_refusing_board_gets_502_with_boards_code` and `the_deck_says_board_without_starting_it_and_the_list_says_when_board_cannot_start` and `the_deck_answers_at_once_while_a_slow_workflows_query_holds_the_turn` in `tests/routes.rs`, and `the_board_operation_refuses_a_record_type_holding_a_quote_before_any_process_starts`, `each_query_names_its_board_and_has_a_fixed_argument_vector` and `the_board_operation_cancels_a_query_that_passes_its_deadline` in `src/spawn/board/tests.rs`. |
| The projects routes, `GET /api/projects` and `GET /api/projects/<name>`, need the token and run only `board projects list` and `board projects show --path <path>`, each with `--json --no-input`, which read the board and write nothing. The name must be lowercase words joined by hyphens and a `board` mount `/` and such words joined by `/`, or the server refuses it with 422 and `flightdeck::projects::name` before Board starts. One projects read runs at a time, within 10 seconds, and is cancelled when the server begins to stop. `POST /api/projects/actions` needs the token and runs one Board command from a fixed set, `plans answer`, `changes approve`, `projects edit --remove-task`, `github merge`, `tasks claim`, `changes start`, `mount add` and `changes next`, or opens a checkout. A body that names any other action, an unknown field, a path that does not start with `/` or holds a control character, an option id that does not start with a letter or digit, or text with a NUL is refused with 422 and `flightdeck::projects::action` before Board starts. Free text is joined to its flag with `=`, so it never reads as a flag. One button runs at a time and ends within 120 seconds. Open the checkout opens only an absolute directory that holds `.git` and whose name does not end in `.app`, so it never starts an application. | A holder of the token who uses the routes to run any Board command outside the fixed set, to put a flag into a command through a path, an option or text, to start an application through the checkout opener, or to hold the server with a slow board. | `the_api_refuses_a_project_name_that_is_not_a_slug_before_board_runs`, `a_button_body_that_is_no_action_gets_422_and_starts_no_board` and `a_button_runs_its_board_command_and_an_approving_answer_asks_changes_approve` in `tests/routes.rs`, `an_action_with_a_path_that_could_read_as_a_flag_is_refused_before_board_runs` in `src/projects/tests.rs`, `a_write_joins_free_text_to_its_flag_so_text_that_starts_with_a_dash_stays_a_value` and `the_write_operation_cancels_a_write_that_passes_its_time` in `src/spawn/board/write/tests.rs`, and `opening_a_checkout_refuses_an_application_or_a_folder_without_git_before_any_process_starts` in `src/spawn/browser/tests.rs`. |
| `flightdeck plugin call` reads at most 1 MiB of one `board/call/v1` from standard input, answers only the capability `check`, and reads the board through `board query` alone, with the program that Board passes as `BOARD_BIN`. `flightdeck plugin install` writes only `board/plugins/flightdeck` under `XDG_DATA_HOME`, or under `.local/share` in `HOME`: it writes and reads back the files in a temporary directory beside it, renames the old plugin aside to `.flightdeck-old-<pid>`, and renames the new directory into place. A failed second rename puts the old plugin back. Between the two renames no plugin is in place, and a crash there leaves the old plugin whole under `.flightdeck-old-<pid>`. It enables nothing in any board. | A Board call that makes the plugin write, run another command, or read without bound, and an install that leaves a broken plugin or changes a board unasked. | `a_plugin_call_for_check_answers_a_call_result_with_the_problems`, `a_plugin_call_refuses_a_path_that_is_not_a_graph_and_names_a_degraded_one` and `plugin_install_leaves_the_old_plugin_directory_whole_when_the_new_one_cannot_be_written` in `src/plugin/tests.rs`, and `plugin_call_answers_one_request_on_standard_input_with_one_document` in `tests/plugin.rs`. |
| The choices route runs only the source of a link that the model inferred, only when that source is read-only, and only with the vector that the runner builds from the model: the source's path, `--all` when it takes it, and flightdeck's own flags. It takes one of the runner's 8 places, prints at most 4 MiB, and is stopped after 8 seconds. | A page, or a holder of the token, that uses the route to run a command that changes data, to pass values to a command, or to hold the runner's places. | `the_choices_route_refuses_a_source_that_is_not_read_only_and_runs_nothing`, `the_choices_route_refuses_a_source_that_the_model_did_not_infer`, `a_body_that_is_not_a_choices_request_is_refused_with_400`, `a_choices_request_over_the_runners_cap_is_refused_with_503_and_busy` and `a_source_that_outlasts_the_choices_time_is_stopped_and_answered_with_504` in `tests/routes.rs`. |
| `GET /api/weight` needs the token, takes no input, and runs only `-h` of the command paths that the tool's model holds: the tool's own page, each group page and each command page, each distinct page once, at most 400. The runner runs one measurement at a time and keeps the latest, and every request that arrives during a measurement shares its result, so requests cannot multiply help runs. A plain request gets the kept measurement, and measures again only when there is none or it has a problem. A partial measurement, with pages it did not run because its 30 seconds passed or the server began to stop, is served as it is, so a tool whose help always passes the limit is not measured again on every page load. `GET /api/weight?again=1`, which the page sends only when the person presses Measure again, measures a partial measurement again; a complete one is never measured again. A holder of the token can therefore start at most one measurement at a time, each bounded as below. Each help run starts with a cleared environment, the program's own added variables such as its absolute `PATH`, and `XDG_STATE_HOME` set to a new temporary directory that is removed when the measurement ends, so no help run reaches the person's usage log. At most 4 run at a time, each prints at most 64 KiB and is stopped after 2 seconds, and no run starts after 30 seconds or once the server begins to stop, which also cancels the runs in progress. | A page, or a holder of the token, that uses the route to run anything other than a help page, to fill the person's usage log with flightdeck's own runs, or to hold the server with a slow or endless tool. | `the_weight_route_needs_the_token_and_returns_the_bytes_of_each_help_page` in `tests/server.rs`, `measuring_shelfs_help_pages_leaves_the_persons_usage_figures_unchanged` in `tests/model.rs`, `two_weight_requests_at_once_share_one_measurement_and_a_later_one_reuses_it`, `a_partial_measurement_is_kept_for_a_plain_request_and_measured_again_when_asked` and `stopping_the_server_during_a_measurement_ends_it_within_the_shutdown_bound` in `tests/server.rs`, the tests in `src/runner/weight/tests.rs`, and the tests in `src/spawn/help/tests.rs`. |
| A stream writes `{"event":"alive"}` after each 15 seconds without output. When a write fails because the client has gone, the server drops the run, which stops the child's process group. | A run that goes on after the page has closed, including a silent one that never writes the line whose failure would show that the client left. | `a_silent_run_streams_alive_lines_until_its_output` and `a_client_that_disconnects_stops_its_run` in `tests/routes.rs`. |
| Every reply carries `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cross-Origin-Resource-Policy: same-origin`, `Cross-Origin-Opener-Policy: same-origin` and a content security policy that allows only the server's own scripts, styles, fonts, images and connections, and no frames, forms or base URL. | A cached token reply, a reply read as another type, a leaked address, an embedding of the page or its files, and injected scripts. | `every_reply_carries_the_security_headers_and_no_cors_header` in `tests/server.rs`. |
| No line that flightdeck prints and no reply holds the token or the launch code. | A secret in a terminal, a log or a refusal. | `open_prints_two_lines_and_no_secret_and_stops_on_sigterm_with_exit_0` in `tests/open.rs`. |
| The server stops after 30 minutes without an authenticated request, and on Ctrl-C or SIGTERM. The 30 minutes end by either clock, as the launch code's 60 seconds do. A token that arrives after the limit has passed, before the server has noticed, is refused, and the server stops at once. | A token that stays valid after the person has finished, including across a night of sleep. | `the_server_stops_by_itself_after_the_idle_limit`, `the_server_stops_after_the_idle_limit_by_the_wall_clock_while_the_monotonic_clock_stood_still`, `an_authenticated_request_restarts_the_idle_limit`, `a_refused_request_does_not_restart_the_idle_limit` and `a_token_that_arrives_after_the_idle_limit_is_refused_and_stops_the_server_before_its_next_poll` in `tests/server.rs`, and the signal tests in `tests/open.rs`. |
| When the server stops, it accepts no new connection and the runner refuses every new run. Each run then has five seconds to finish by itself, and the runner cancels the runs that are left. Each stream then has 10 seconds in all to write the lines it has left, its `ended` line last, before its connection closes, and flightdeck removes the opener directory before it exits. | A child that outlives flightdeck, and a stream that the page cannot tell apart from a cut-off one. | `stopping_the_server_cancels_a_run_that_outlasts_the_shutdown_grace_and_ends_its_stream` in `tests/routes.rs`, and `sigterm_during_a_streamed_run_lets_the_run_finish_and_its_stream_end_before_flightdeck_exits` in `tests/open.rs`. |

### Why a cross-site navigation to the page is allowed

The opener page is a file, and a browser marks a navigation from a file to
an `http` address as `cross-site`. Refusing that navigation would refuse the
first request of every session. The server therefore allows a cross-site
`GET` whose `Sec-Fetch-Mode` is `navigate` to a path outside `/api/`. Such a
request reaches only the embedded page, which holds no secret, and the
content security policy's `frame-ancestors 'none'` stops another site from
framing it. A navigation to an `/api/` path is refused.

## The run routes

| Route | Body | Reply |
| --- | --- | --- |
| `POST /api/runs` | `{"path": [...], "values": {...}, "directory": "<absolute path>"}`, where `directory` is optional | a stream, or a failure |
| `POST /api/previews` | the same | a stream, or a failure |
| `POST /api/confirmations/<id>` | the same, which must match the preview's command line and directory | a stream, or a failure |
| `POST /api/runs/<id>/cancel` | none | 204, or 404 with `flightdeck::run::not_running` for a run that has ended or an id that is no run |
| `POST /api/choices` | `{"source": [...], "target": [...], "argument": "<ID>", "directory": "<absolute path>"}`, where `directory` is optional | the choices as one JSON document, or a failure |

A failure is a `flightdeck/failure/v1` document, served as
`application/problem+json`, with this status:

| Status | Codes | Meaning |
| --- | --- | --- |
| 422 | `flightdeck::run::refused`, `needs_confirmation`, `read_only`, `confirmation`, `directory` | The request is wrong, and sending it again gets the same answer. |
| 503 | `flightdeck::run::busy`, `closed` | The runner is full or is shutting down. A busy request may be sent again once a run ends. |
| 500 | `flightdeck::run::spawn`, `random` | The tool would not start, or the system gave no random bytes for an id. |
| 404 | `flightdeck::run::not_running` | A cancel found no running run with the id. |
| 502 | `flightdeck::choices::no_listing` | A choices source ended without a listing. Its `outcome` field names how it ended, such as `tool_failure`, or `not_listing` for a result that is not one listing. |
| 504 | `flightdeck::choices::time_limit` | A choices source had not ended within 8 seconds, and the runner stopped it. |

A stream is a 200 reply of `application/x-ndjson`, one JSON object on each
line, tagged by `event`:

- `started`, with `run` (the id that the cancel route takes), `line` (the
  command line, POSIX-quoted, without the flags that flightdeck adds) and
  `started_at` (RFC 3339 in UTC). A preview adds `preview`, true when it
  runs the command with `--dry-run`, and `confirmation`.
- `line`, with `text`, for each line that the tool prints on standard
  output.
- `alive`, after each 15 seconds without output, which the page ignores.
- `ended`, with `outcome` (tagged by `kind`: `result`,
  `result_with_failures`, `tool_failure` with the tool's `failure`,
  `cancelled`, or `failed` with flightdeck's `failure` document), `exit`
  and `duration_ms`. `exit` is the code the child exited with, or 128 plus
  the signal that ended it, such as 130 for SIGINT, or `null` when
  flightdeck could not learn how the child ended. A preview adds
  `confirmation`, the id that its dry run issued when it ended with a
  result, or `null`.

The `ended` record is the terminal record of a stream that runs a command.
The reply has no length, so it ends when the server closes the connection,
and a stream that closes without an `ended` line was cut off.

A preview of a command without `--dry-run` runs nothing. Its stream is one
`started` line with `run: null`, `preview: false` and the confirmation id,
and has no `ended` line.

## The choices route

The page's IDs chooser lists the values that an argument can take, such as
the ids of `books show`, without a Run press. `POST /api/choices` runs a
command for it, so the route accepts much less than the run routes do.

- **The request selects a link and passes no value.** Its body names a
  source command, a target command, the target's argument and optionally
  the directory the source runs in, and the server refuses any other field
  with 400. The directory passes the same check as a run's. The runner looks for a link of
  the model whose source, target and argument equal the three, and refuses
  a request that names none with 422, `flightdeck::run::refused` and the
  reason `not_inferred`. The model infers a link only from a command whose
  rows have an `id` column to another command of the same resource that
  takes a positional argument whose value name is `ID`.
- **The source is read-only.** The runner refuses a source whose effects
  are not read-only, or that declares itself destructive or declares no
  effects, with the reason `not_read_only`, before it starts anything.
  Read-only mode changes nothing for this route, because it runs only
  read-only commands in either mode.
- **The runner builds the vector from the model.** The vector is the
  source's path as the model holds it, `--all` when the source takes it,
  then `--json`, `--full` when the source offers it and `--no-input` when
  the source takes it, and `--`. No word of it comes from
  the request, and the source runs with no value of its own, so it reads
  only what it reads when a person runs it bare in that directory.
- **The run is an ordinary run of the runner.** It passes the token, the
  `Host`, `Origin`, `Sec-Fetch-Site` and JSON content-type checks of every
  `POST`, takes one of the runner's 8 places, gets 503 with
  `flightdeck::run::busy` when they are full, and is stopped by a shutdown.
- **The reply is bounded.** The source may print at most 4 MiB in all,
  and a source that prints more ends with flightdeck's output limit, which
  the route answers with 502 and `flightdeck::choices::no_listing`. The
  route waits at most 8 seconds for the source to end, then stops it and
  answers 504. The reply holds at most 1,000 choices. A source with more
  rows gives its first 1,000 with `truncated: true`, and the page says so
  and still takes a typed value. Each choice is the row's `id` as text and
  the cells of the source's compact columns other than `id`, so the reply
  is never larger than the listing it came from.

The page asks for a link's choices when its chooser first shows in a
directory, because a listing can depend on the directory, and keeps the
choices it receives until it reloads.

## Known limits

- **Another user can hold the server's connections.** A local process
  that opens 16 connections and sends nothing holds every connection for up
  to 10 seconds, and opening more keeps the page from reaching the server
  for as long as it continues. It cannot read or change anything, and it
  stops nothing that the page has started. That process is the same user,
  who is out of scope, or another user who knows the port.
- **A refusal for a connection over the limit is written by the accept
  thread.** The accept thread writes the 503 reply, shuts the connection
  down for writing, and drops what the client has already sent without
  waiting for more. While a slow client takes the 503 reply, for at most
  the 10 seconds of a reply's write deadline, the server accepts no other
  connection.
- **A choices request holds its connection while the source runs.** The
  route answers once the source has ended, so its connection's thread
  waits up to 8 seconds, and a client that leaves meanwhile does not stop
  the source before then.
- **A directory can go away after its check.** The runner checks a request's
  directory and then starts the child. A directory removed between the two
  ends the request as a `flightdeck::run::spawn` failure, which uses up a
  confirmation id.
- **A directory check has no time limit.** The check asks the file system
  about the directory on the request's own thread. On a hung network mount it
  waits as long as the system does, and on the choices route that wait can
  pass the 8 seconds, which start only once the source has started.
- **A long stream does not restart the idle limit.** Only an authenticated
  request restarts it, so a run that streams for longer than 30 minutes
  while the page sends nothing else ends when the server stops.
- **A client that reads slowly can delay the stop by 10 seconds.** Once
  the runner's shutdown has returned, every stream has 10 seconds in all to
  write its last lines, so the stop takes at most the runner's shutdown
  plus 10 seconds.
- **A confirmation id's ten minutes count only the time the machine is
  awake.** The runner measures the id's lifetime by the monotonic clock,
  which on macOS stops while the machine sleeps. An id issued before a
  night of sleep still works for the rest of its ten awake minutes. It
  still works once, for its own command line, and only through the page's
  token, which the idle limit ends after 30 minutes by either clock.
- **The launch code stays in the browser's history.** The browser records
  the address with its fragment, so the code is in the history database.
  The page removes the fragment with `history.replaceState`
  before it exchanges the code. The code that remains in the history works
  once and for at most 60 seconds, so by the time anyone reads it from
  there it opens nothing.
- **With `--no-browser`, the person has 60 seconds to open the page.** The
  launch code's lifetime starts when flightdeck starts, so a person who
  opens the opener page later than that gets a refusal and runs
  `flightdeck open` again.
- **The system's opener may open the page in an editor.** flightdeck hands
  the opener page, an `.html` file, to `open` or `xdg-open`, which use the
  system's association for HTML files. Where that association names an
  editor, the page opens there and shows the launch code instead of using
  it. The file is private to the user, so this exposes nothing to anyone
  else.
