//! The Board program that every board query and button write runs, the
//! board it reads, and the person a claim names.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crumbkit_process::Cancel;

use super::{BOARD, WorkflowsError};
use crate::spawn::{self, BoardAt, BoardLimits, BoardQuery, Finished, Person, Program, SpawnError};

/// The Board program that the queries run and the board they read, or no
/// program when `board` cannot be looked up the same way from every
/// directory, with the person a claim names as the task's owner.
#[derive(Clone, Debug)]
pub struct Board {
    program: Option<Program>,
    at: BoardAt,
    limits: BoardLimits,
    person: Option<Person>,
}

impl Board {
    /// Returns the queries of `program` on the board `at`, with the
    /// default limits.
    #[must_use]
    pub const fn new(program: Program, at: BoardAt) -> Self {
        Self {
            program: Some(program),
            at,
            limits: BoardLimits::new(),
            person: None,
        }
    }

    /// Returns the Board that `configured`, the value of
    /// `FLIGHTDECK_BOARD_PROGRAM`, names, or `board` when it is unset, on
    /// the board in the directory that `board`, the value of
    /// `FLIGHTDECK_BOARD`, names, or the personal board when it is unset,
    /// for a flightdeck that started in `launch` with the search path
    /// `search`.
    #[must_use]
    pub fn at_launch(
        configured: Option<&OsStr>,
        board: Option<&OsStr>,
        launch: Option<&Path>,
        search: Option<&OsStr>,
    ) -> Self {
        let name = configured.unwrap_or_else(|| OsStr::new(BOARD));
        let at = board.map_or(BoardAt::Personal, |directory| {
            let directory = PathBuf::from(directory);
            BoardAt::Directory(match launch {
                Some(launch) if directory.is_relative() => launch.join(directory),
                _ => directory,
            })
        });
        Self {
            program: Program::at_launch(name, launch, search),
            at,
            limits: BoardLimits::new(),
            person: None,
        }
    }

    /// Returns the same program and limits on the board `at`.
    #[must_use]
    pub(crate) fn on(&self, at: BoardAt) -> Self {
        Self {
            program: self.program.clone(),
            at,
            limits: self.limits,
            person: self.person.clone(),
        }
    }

    /// Returns the board that the queries read.
    pub(crate) const fn at(&self) -> &BoardAt {
        &self.at
    }

    /// Returns whether flightdeck found a Board program to run. It starts
    /// nothing, so a program that will not start still counts as found.
    #[must_use]
    pub const fn found(&self) -> bool {
        self.program.is_some()
    }

    /// Returns the same Board whose claims name `person` as the task's
    /// owner, or refuse to run when it is `None`.
    #[must_use]
    pub fn person(mut self, person: Option<Person>) -> Self {
        self.person = person;
        self
    }

    /// Returns the person a claim names, or `None`.
    pub(crate) const fn claimant(&self) -> Option<&Person> {
        self.person.as_ref()
    }

    /// Returns the queries with `limits` in place of the default ones.
    #[must_use]
    pub const fn limits(mut self, limits: BoardLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Returns the file name of the program, for a failure that names it,
    /// so a reply never holds a directory of the person's machine.
    pub(crate) fn shown(&self) -> String {
        self.program.as_ref().map_or_else(
            || BOARD.to_owned(),
            |program| {
                let name = program.name();
                Path::new(name)
                    .file_name()
                    .unwrap_or(name)
                    .to_string_lossy()
                    .into_owned()
            },
        )
    }

    /// Returns the budget of a call that starts now.
    pub(crate) fn budget(&self) -> spawn::BoardBudget {
        self.limits.start()
    }

    /// Runs `write` within [`spawn::WRITE_TIME_LIMIT`] until `stop`, or
    /// returns `None` when Board cannot be looked up.
    pub(crate) fn write(
        &self,
        write: &spawn::BoardWrite,
        stop: &Cancel,
    ) -> Option<Result<Finished, SpawnError>> {
        let program = self.program.as_ref()?;
        Some(spawn::run_board_write(
            program,
            &self.at,
            write,
            spawn::WRITE_TIME_LIMIT,
            stop,
        ))
    }

    /// Runs `queries` within `budget` and returns each one's result in
    /// order, or the error of a Board that cannot be looked up.
    pub(crate) fn run(
        &self,
        queries: &[BoardQuery],
        budget: spawn::BoardBudget,
        stop: &Cancel,
    ) -> Result<Vec<Result<Finished, SpawnError>>, WorkflowsError> {
        let program = self
            .program
            .as_ref()
            .ok_or_else(|| WorkflowsError::BoardMissing {
                program: self.shown(),
            })?;
        Ok(spawn::run_board(program, &self.at, queries, budget, stop))
    }
}
