# Guards on the read-only routes

Part of [Security of the page's server](../security.md).

| Guard | What it stops | Test |
| --- | --- | --- |
| The choices route runs only the source of a link that the model inferred, only when that source is read-only, and only with the vector that the runner builds from the model: the source's path, `--all` when it takes it, and flightdeck's own flags. It takes one of the runner's 8 places, prints at most 4 MiB, and is stopped after 8 seconds. | A page, or a holder of the token, that uses the route to run a command that changes data, to pass values to a command, or to hold the runner's places. | `the_choices_route_refuses_a_source_that_is_not_read_only_and_runs_nothing`, `the_choices_route_refuses_a_source_that_the_model_did_not_infer`, `a_body_that_is_not_a_choices_request_is_refused_with_400`, `a_choices_request_over_the_runners_cap_is_refused_with_503_and_busy` and `a_source_that_outlasts_the_choices_time_is_stopped_and_answered_with_504` in `tests/server/routes.rs`. |
