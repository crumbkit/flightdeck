# The choices route

Part of [Security of the page's server](../security.md).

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
