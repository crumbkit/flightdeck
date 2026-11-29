# Known limits

Part of [Security of the page's server](../security.md).

- **Another user or an agent session can hold the server's connections.** A local process
  that opens 16 connections and sends nothing holds every connection for up
  to 10 seconds, and opening more keeps the page from reaching the server
  for as long as it continues. It cannot read or change anything, and it
  stops nothing that the page has started. That process can be another
  user who knows the port, or an agent session, which runs as the same user
  and is in scope.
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
  it. The file is private to the user, so another user cannot read the code,
  but an agent session can read it from the file or from the editor.
- **An agent session can approve what the person has not.** An agent
  session runs as the same user as flightdeck, so it can read the token
  from the tab's `sessionStorage` (`ui/src/storage.ts`) with no race,
  through the browser's profile directory, where the browser writes
  session-restore data, or through the browser's automation interface. With
  the token it can do anything the page can, including confirming a
  destructive command or a command that runs a program. The opener page
  holds only the launch code, which works once and only within 60 seconds,
  so it yields the token only if the agent exchanges the code before the
  browser, and the person's page then gets a refusal. The design's rule is
  that an agent can request and cannot approve, and the server does not
  enforce it yet. The planned sandbox profile for agent sessions denies the
  opener directory and does not deny the browser's storage, so the
  `sessionStorage` path stays open once that profile exists, and no profile
  exists yet.
