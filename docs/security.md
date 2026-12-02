# Security of the page's server

`flightdeck open <TOOL>` starts an HTTP server on 127.0.0.1 and hands its
token to one browser tab. The page runs the tool's commands through the
server. This page states the threat model and how the browser gets the
token, and its child docs under `docs/security/` state each guard, its
test, the run routes' shapes and the limits.

## Threat model

The server defends against two attackers:

- **A hostile page in the same browser.** A page from any other site, open
  in another tab, can send requests to 127.0.0.1 and can point a name it
  controls at 127.0.0.1 (DNS rebinding). It cannot read the opener page's
  file or the page's `sessionStorage`.
- **Another user on the same machine.** Another user can connect to any port
  on 127.0.0.1 and send any request. They cannot read files that only the
  person who ran flightdeck can read.

An agent session is in scope. It runs as the same user as flightdeck, and
the design's rule is that an agent can request a run and cannot approve
one. The server does not enforce that rule yet. The server cannot stop an
agent session from reading the tab's storage, so an agent session can take
the token and confirm a command as the page does.
[Known limits](security/known-limits.md) lists this.

Any other process that runs as the same user is out of scope. It can
already run the tool directly, and it can read the opener page or the
browser's storage.

An agent session can also run the tool directly from its own shell,
including a destructive command with `--yes`. A check in the server can
enforce the agent rule only for runs that go through the server. Nothing
in flightdeck stops an agent session from running the tool directly, and
the planned sandbox profile for agent sessions does not deny such a run.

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

## Child docs

- [Guards on who can reach the server and hold the token](security/guards-requests.md):
  the address, the token, the launch code, the opener page, the browser's
  headers, and why a cross-site navigation to the page is allowed.
- [Guards on size, time and shutdown](security/guards-limits.md): the
  limits on bodies, heads, connections and runs, the deadlines, the
  security headers, the idle stop and the shutdown.
- [Guards on what a run may start](security/guards-run.md): the checks on a
  command and its values, confirmations, programs that a command runs, the
  run's directory, and the project pages' buttons.
- [Guards on the read-only routes and the Board plugin](security/guards-read.md):
  the workspaces, workflows, projects, choices and weight routes, and
  `flightdeck plugin`.
- [The run routes](security/run-routes.md): each route's body and reply,
  the failure codes and the stream's events.
- [The choices route](security/choices-route.md): what the IDs chooser's
  route accepts and runs.
- [Known limits](security/known-limits.md): what the server does not
  cover.
