# flightdeck

flightdeck starts a local web page for any command-line tool built on
[crumbkit](https://github.com/crumbkit/crumbkit). The page lists the tool's
commands, draws a form for each one, runs the command as a child process
and renders its JSON result.

flightdeck reads only the JSON documents that every crumbkit tool prints
about itself: `commands list`, `schemas list`, `schemas show`, the failure
document and the listing envelope. It links none of the tool's code.

## Usage

`flightdeck open <TOOL>` loads the tool's model, listens on `127.0.0.1` on
a port the system picks (or `FLIGHTDECK_PORT` when set), prints two lines
to standard error and opens the browser:

```text
http://127.0.0.1:52710 · shelf 0.12.0 · 11 commands
Opening the browser. Press Ctrl-C to stop flightdeck.
```

- `--no-browser` prints the opener page path instead of launching a browser.
- `--read-only` allows only the tool's read-only commands.
- The server stops on Ctrl-C, on `SIGTERM`, and after 30 minutes without a
  request from the page. On stop, it lets in-flight runs finish within five
  seconds and cancels the rest.
- The browser signs in with a one-time launch code in the opener page's URL
  fragment and exchanges it for a bearer token. See
  [docs/security.md](docs/security.md) for the threat model and guards.

## What the page shows

- **Commands & composer**: commands grouped by goal, quick jump with `⌘K`,
  a structured form synced with an inline command bar, inferred links from
  `id` columns to `<ID>` arguments, and `--dry-run` preview + explicit
  confirmation for destructive commands.
- **Usage**: when the target tool writes a crumbkit `usage.jsonl` log in
  `$XDG_STATE_HOME/<tool>/usage.jsonl` (default
  `~/.local/state/<tool>/usage.jsonl`), flightdeck reads it directly to
  show per-command figures, failures, sessions, transitions and flag usage
  over the last 7 days (excluding runs made by `flightdeck` itself).
- **Environment**: when the target tool exposes `self environment list`,
  flightdeck lists each declared variable (with withheld values masked).

## The `flightdeck` command's usage log

Each run of `flightdeck` appends one line (at most 1 KiB) to
`$XDG_STATE_HOME/flightdeck/usage.jsonl` (default
`~/.local/state/flightdeck/usage.jsonl`). It records the command path,
flag names, exit code, failure code, duration, bytes printed, program
name, version, trace ids and keyed hashes of the session and argument list
— never argument values, file paths, URLs or error text.

Set `FLIGHTDECK_USAGE_LOG=off` to disable logging.

## Install

flightdeck needs Rust 1.99 or later:

```sh
cargo install --locked --git https://github.com/crumbkit/flightdeck crumbkit-flightdeck
```

Or from a local checkout:

```sh
cargo install --locked --path .
```

## Development

Install `shelf` and `reading` under `target/test-tools/bin` once before
running the full test suite:

```sh
scripts/install-test-tools.sh
cargo test
```

The embedded page lives in [ui/](ui/) and its built output is committed in
`ui/dist` so `cargo install` never needs Node. See
[docs/contributing.md](docs/contributing.md) for UI checks, rebuilding
`ui/dist`, and running the Playwright smoke suite.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this project by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
