//! The `flightdeck` binary, which runs the program that the library holds.

use std::process::ExitCode;

fn main() -> ExitCode {
    // A shell's completion request ends the run here, before any other work.
    // flightdeck parses against `Cli::command()`, so completion offers what
    // parsing accepts.
    if let Some(code) =
        crumbkit::complete(<crumbkit_flightdeck::Cli as clap::CommandFactory>::command)
    {
        return code;
    }
    // The guard writes this run's line to the usage log when `main`
    // returns, after the output is flushed (crumbkit's KIT-8 and
    // KIT-USE-1). The log starts before flightdeck reads the command line,
    // so a command line that parsing refuses still leaves its line.
    // `start_under` starts no signal thread of its own, because `flightdeck
    // open` takes SIGINT and SIGTERM itself while it serves: the first one
    // stops the server, `open` returns, and the guard writes the line. A
    // second one ends flightdeck at once, and so does either signal before
    // `open` serves or during any other command, so those runs leave no
    // line.
    let _log = crumbkit_usage::start_under(|_write_interrupted| {});
    #[expect(
        clippy::disallowed_methods,
        reason = "BASE-6: main reads the environment once, and flightdeck reads the variables that starmap.toml declares from this snapshot"
    )]
    let vars: Vec<_> = std::env::vars_os().collect();
    crumbkit_flightdeck::run_from(std::env::args_os(), &vars)
}
