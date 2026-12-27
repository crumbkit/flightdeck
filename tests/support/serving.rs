//! A page's server for the server and route tests, run in-process on a port
//! the system picks. It loads one tool's model, or none, gives the server a
//! runner of the tool, the workspaces of the fake mxv and the workflow
//! graphs of the fake board, writes the opener
//! page, and reads the launch code back from it.
//! The server's clock is injected, so no test waits for the idle limit.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crumbkit_clock::Clock;
use crumbkit_flightdeck::model;
use crumbkit_flightdeck::moment::Moment;
use crumbkit_flightdeck::opener::Opener;
use crumbkit_flightdeck::runner::{self, Mode, Runner};
use crumbkit_flightdeck::server::{Ended, Listener, Server, Session, Settings};
use crumbkit_flightdeck::spawn::{BoardAt, Person};
use crumbkit_flightdeck::spawn::{Program, TIME_LIMIT};
use crumbkit_flightdeck::workflows::Board;
use crumbkit_flightdeck::workspaces::Mxv;
use tempfile::TempDir;

use crate::http::{Call, Reply, exchange, launch_code};

/// A clock that moves only when a test moves it. Its monotonic time and
/// its wall-clock time move apart when the test moves only the wall clock,
/// as on a machine that sleeps. The runner and the server read the same
/// clock.
#[derive(Debug)]
pub(crate) struct FakeClock {
    start: Instant,
    start_wall: SystemTime,
    millis: AtomicU64,
    wall_millis: AtomicU64,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            start: crumbkit_clock::now(),
            start_wall: crumbkit_clock::wall(),
            millis: AtomicU64::new(0),
            wall_millis: AtomicU64::new(0),
        }
    }

    /// Moves both clocks forward by `by`.
    pub(crate) fn advance(&self, by: Duration) {
        let millis = u64::try_from(by.as_millis()).unwrap();
        self.millis.fetch_add(millis, Ordering::SeqCst);
        self.wall_millis.fetch_add(millis, Ordering::SeqCst);
    }

    /// Moves only the wall clock forward by `by`, as a machine's sleep
    /// does on a system whose monotonic clock stops while it sleeps.
    pub(crate) fn sleep(&self, by: Duration) {
        let millis = u64::try_from(by.as_millis()).unwrap();
        self.wall_millis.fetch_add(millis, Ordering::SeqCst);
    }
}

/// Returns the milliseconds that `clock` holds as a duration.
fn millis(clock: &AtomicU64) -> Duration {
    Duration::from_millis(clock.load(Ordering::SeqCst))
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.start + millis(&self.millis)
    }

    fn wall(&self) -> SystemTime {
        self.start_wall + millis(&self.wall_millis)
    }
}

/// Returns the path of one of crumbkit's example tools that
/// `scripts/install-test-tools.sh` builds, and fails the test when the
/// script has not run.
pub(crate) fn test_tool(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-tools/bin")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.is_file(),
        "{} is missing; run scripts/install-test-tools.sh to install shelf and reading",
        path.display()
    );
    path
}

/// Returns the path of the fake mxv of the workspaces tests.
pub(crate) fn fake_mxv() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mxv/mxv")
}

/// Returns the path of the fake board of the workflows tests.
pub(crate) fn fake_board() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/board/fake/board")
}

/// Returns the path of the fake tool `unruly` of the runner's tests.
#[cfg(unix)]
pub(crate) fn unruly() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/runner/unruly")
}

/// What a test serves: the tool, the program that runs it, the runner's
/// mode and settings, and the server's settings.
pub(crate) struct Setup {
    tool: Option<PathBuf>,
    mxv: Vec<(String, OsString)>,
    mxv_program: Option<PathBuf>,
    board: Vec<(String, OsString)>,
    board_program: Option<PathBuf>,
    program: Option<PathBuf>,
    env: Vec<(String, OsString)>,
    mode: Mode,
    runner: runner::Settings,
    server: Settings,
}

impl Setup {
    /// Serves the tool at `tool` with every command, the runner's default
    /// settings with short graces after each signal, and a server that
    /// polls every 5 milliseconds.
    pub(crate) fn of(tool: PathBuf) -> Self {
        Self {
            tool: Some(tool),
            mxv: Vec::new(),
            mxv_program: None,
            board: Vec::new(),
            board_program: None,
            program: None,
            env: Vec::new(),
            mode: Mode::Full,
            runner: runner::Settings::new().escalation(runner::Escalation::new(
                Duration::from_millis(200),
                Duration::from_millis(200),
            )),
            server: Settings::new().poll(Duration::from_millis(5)),
        }
    }

    /// Serves shelf.
    pub(crate) fn shelf() -> Self {
        Self::of(test_tool("shelf"))
    }

    /// Serves no tool, as `flightdeck open` without a tool does.
    pub(crate) fn without_tool() -> Self {
        let mut setup = Self::shelf();
        setup.tool = None;
        setup
    }

    /// Gives the fake mxv the variable `name` with `value`.
    pub(crate) fn mxv_env(mut self, name: &str, value: impl Into<OsString>) -> Self {
        self.mxv.push((name.to_owned(), value.into()));
        self
    }

    /// Asks the mxv at `path` for the workspaces in place of the fake mxv.
    pub(crate) fn mxv_program(mut self, path: PathBuf) -> Self {
        self.mxv_program = Some(path);
        self
    }

    /// Gives the fake board the variable `name` with `value`.
    pub(crate) fn board_env(mut self, name: &str, value: impl Into<OsString>) -> Self {
        self.board.push((name.to_owned(), value.into()));
        self
    }

    /// Asks the Board at `path` for the workflow graphs in place of the
    /// fake board.
    pub(crate) fn board_program(mut self, path: PathBuf) -> Self {
        self.board_program = Some(path);
        self
    }

    /// Serves only the tool's read-only commands, as `--read-only` does.
    pub(crate) fn read_only(mut self) -> Self {
        self.mode = Mode::ReadOnly;
        self
    }

    /// Runs `program` in place of the tool whose model the server serves.
    pub(crate) fn program(mut self, program: PathBuf) -> Self {
        self.program = Some(program);
        self
    }

    /// Gives the tool the variable `name` with `value`.
    pub(crate) fn env(mut self, name: &str, value: impl Into<OsString>) -> Self {
        self.env.push((name.to_owned(), value.into()));
        self
    }

    /// Gives the runner `settings`.
    pub(crate) fn runner(mut self, settings: runner::Settings) -> Self {
        self.runner = settings;
        self
    }

    /// Gives the server `settings`.
    pub(crate) fn server(mut self, settings: Settings) -> Self {
        self.server = settings;
        self
    }

    /// Returns `path` as a program with XDG directories under `dirs` and the
    /// variables of the setup.
    fn program_at(&self, path: &Path, dirs: &TempDir) -> Program {
        let mut program = Program::new(path);
        for (name, directory) in [
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_STATE_HOME", "state"),
            ("XDG_CACHE_HOME", "cache"),
        ] {
            program = program.env(name, dirs.path().join(directory));
        }
        for (name, value) in &self.env {
            program = program.env(name, value);
        }
        program
    }
}

/// A server that runs on a thread of the test, and what the test knows
/// about it.
pub(crate) struct Running<'a> {
    pub(crate) port: u16,
    pub(crate) code: String,
    pub(crate) page: PathBuf,
    pub(crate) clock: &'a FakeClock,
    stop: &'a AtomicBool,
}

impl Running<'_> {
    /// Stops the server, as Ctrl-C does, while the test goes on.
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Exchanges the launch code and returns the token.
    pub(crate) fn token(&self) -> String {
        exchange(self.port, &self.code)
    }

    /// Sends `GET /api/model` with `token`.
    pub(crate) fn model(&self, token: &str) -> Reply {
        Call::get(self.port, "/api/model")
            .bearer(token)
            .send(self.port)
    }
}

/// What the harness does once the test's requests are done.
pub(crate) enum Then {
    /// Stop the server, as Ctrl-C does.
    Stop,
    /// Wait for the server to stop by itself.
    Wait,
}

/// Starts a server for `setup`, runs `test` against it, and returns how
/// the server ended. The tool's children start with SIGINT at its default,
/// as under `flightdeck open`.
pub(crate) fn serving(setup: Setup, test: impl FnOnce(&Running<'_>) -> Then) -> Ended {
    crate::signals::interrupt_reaches_children();
    let dirs = tempfile::tempdir().unwrap();
    let clock = Arc::new(FakeClock::new());
    let listener = Listener::bind(None).unwrap();
    let port = listener.port();
    let session = Session::new(Moment::read(&*clock)).unwrap();
    let opener = Opener::write(&listener.origin(), session.launch_code().unwrap()).unwrap();
    let code = launch_code(&std::fs::read_to_string(opener.page()).unwrap());
    let server = match &setup.tool {
        Some(tool) => {
            let loaded = setup.program_at(tool, &dirs);
            let tool = model::load(&loaded, TIME_LIMIT).unwrap();
            let program = match &setup.program {
                Some(path) => setup.program_at(path, &dirs),
                None => loaded,
            };
            let runner =
                Runner::new(tool, program, setup.mode, clock.clone(), setup.runner).unwrap();
            Server::new(listener, session, runner, setup.server, None).unwrap()
        }
        None => Server::without_tool(listener, session, setup.server).unwrap(),
    };
    let mut mxv = Program::new(setup.mxv_program.clone().unwrap_or_else(fake_mxv));
    for (name, value) in &setup.mxv {
        mxv = mxv.env(name, value);
    }
    let mut board = Program::new(setup.board_program.clone().unwrap_or_else(fake_board));
    for (name, value) in &setup.board {
        board = board.env(name, value);
    }
    // The journey routes read the run folders that the fixtures hold.
    let runs = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data/journeys");
    let server = server
        .workspaces(Mxv::new(mxv))
        .journey_runs(Some(runs))
        // The board's claims name the person ana, as a USER of ana does.
        .workflows(
            Board::new(board, BoardAt::Personal).person(Person::new("ana")),
            setup.mode,
        );
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| server.run(&*clock, &stop));
        let running = Running {
            port,
            code,
            page: opener.page().to_path_buf(),
            clock: &clock,
            stop: &stop,
        };
        // A failed assertion in `test` unwinds through the guard, which
        // stops the server, so the scope can join its thread.
        let guard = StopOnDrop(&stop);
        match test(&running) {
            Then::Stop => drop(guard),
            Then::Wait => {
                std::mem::forget(guard);
                // A server that does not stop by itself fails the test
                // instead of hanging it. The stop flag lets the scope join
                // the server's thread after the panic.
                if !finished_within(&handle, STOP_LIMIT) {
                    stop.store(true, Ordering::SeqCst);
                    panic!("the server did not stop by itself within {STOP_LIMIT:?}");
                }
            }
        }
        handle.join().unwrap().unwrap()
    })
}

/// How long a test that waits for the server to stop by itself waits.
const STOP_LIMIT: Duration = Duration::from_secs(5);

/// Waits up to `limit` for the thread of `handle` to finish, and returns
/// whether it has.
fn finished_within<T>(handle: &std::thread::ScopedJoinHandle<'_, T>, limit: Duration) -> bool {
    let deadline = crumbkit_clock::now() + limit;
    while !handle.is_finished() {
        if crumbkit_clock::now() >= deadline {
            return false;
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "a scoped thread offers no join with a timeout"
        )]
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// Sets the stop flag when it is dropped.
struct StopOnDrop<'a>(&'a AtomicBool);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}
