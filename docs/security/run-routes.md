# The run routes

Part of [Security of the page's server](../security.md).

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
  command line, without the flags that flightdeck adds, with each word
  quoted as crumbkit quotes it, so sh, bash, zsh and fish each read it as
  one word, or null when a word holds a backtick or a hidden character)
  and `started_at` (RFC 3339 in UTC). A preview adds `preview`, true when it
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
