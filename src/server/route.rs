//! Where a request goes: the [`Route`] of its method and path.

use super::assets::{self, Asset};
use super::request::{API, Method};

/// The path prefix of a confirmed run, which the confirmation id follows.
const CONFIRMATIONS: &str = "/api/confirmations/";

/// The path prefix of a run, which its id and `/cancel` follow.
const RUNS: &str = "/api/runs/";

/// The path prefix of one workspace, which its name follows.
const WORKSPACE: &str = "/api/workspaces/";

/// The path prefix of one workflow graph, which its slug follows.
const WORKFLOW: &str = "/api/workflows/";

/// The path prefix of one project, which its name follows.
const PROJECT: &str = "/api/projects/";

/// Where a request goes.
#[derive(Debug)]
pub(super) enum Route<'a> {
    /// `POST /api/session`.
    Session,
    /// `GET /api/deck`.
    Deck,
    /// `GET /api/workspaces`.
    Workspaces,
    /// `GET /api/workspaces/<name>`, with the name as the page sent it.
    Workspace(&'a str),
    /// `GET /api/workflows`.
    Workflows,
    /// `GET /api/workflows/<slug>`, with the slug as the page sent it.
    Workflow(&'a str),
    /// `GET /api/journeys`; the query is read from the request head.
    Journeys,
    /// `GET /api/journeys/boards`; the query is read from the request head.
    JourneyBoards,
    /// `GET /api/journeys/record?path=<path>`; the query is read from the
    /// request head.
    JourneyRecord,
    /// `GET /api/journeys/run?evidence=<path>`; the query is read from the
    /// request head.
    JourneyRun,
    /// `GET /api/journeys/shot?evidence=<path>&file=<name>`; the query is
    /// read from the request head.
    JourneyShot,
    /// `GET /api/projects`.
    Projects,
    /// `GET /api/projects/<name>`, with the name as the page sent it.
    Project(&'a str),
    /// `POST /api/projects/actions`.
    ProjectActions,
    /// `POST /api/projects/previews`.
    ProjectPreviews,
    /// `GET /api/model`.
    Model,
    /// `GET /api/weight`.
    Weight,
    /// `POST /api/runs`.
    Runs,
    /// `POST /api/previews`.
    Previews,
    /// `POST /api/confirmations/<id>`, with the id as the page sent it.
    Confirmation(&'a str),
    /// `POST /api/runs/<id>/cancel`, with the id as the page sent it.
    Cancel(&'a str),
    /// `POST /api/choices`.
    Choices,
    /// A `GET` of an embedded asset.
    Asset(&'static Asset),
    /// Another path under `/api/`, which needs the token before it gets 404.
    ApiNotFound,
    /// Any other request.
    NotFound,
}

impl<'a> Route<'a> {
    /// Returns the route of a request with `method` and `path`.
    pub(super) fn of(method: Method, path: &'a str) -> Self {
        if method == Method::Post {
            if let Some(id) = path.strip_prefix(CONFIRMATIONS) {
                return Self::Confirmation(id);
            }
            if let Some(id) = path
                .strip_prefix(RUNS)
                .and_then(|rest| rest.strip_suffix("/cancel"))
            {
                return Self::Cancel(id);
            }
        }
        if method == Method::Get
            && let Some(name) = path.strip_prefix(WORKSPACE)
        {
            return Self::Workspace(name);
        }
        if method == Method::Get
            && let Some(slug) = path.strip_prefix(WORKFLOW)
        {
            return Self::Workflow(slug);
        }
        if method == Method::Get
            && let Some(name) = path.strip_prefix(PROJECT)
        {
            return Self::Project(name);
        }
        match (method, path) {
            (Method::Post, "/api/session") => Self::Session,
            (Method::Get, "/api/journeys") => Self::Journeys,
            (Method::Get, "/api/journeys/boards") => Self::JourneyBoards,
            (Method::Get, "/api/journeys/record") => Self::JourneyRecord,
            (Method::Get, "/api/journeys/run") => Self::JourneyRun,
            (Method::Get, "/api/journeys/shot") => Self::JourneyShot,
            (Method::Get, "/api/projects") => Self::Projects,
            (Method::Post, "/api/projects/actions") => Self::ProjectActions,
            (Method::Post, "/api/projects/previews") => Self::ProjectPreviews,
            (Method::Get, "/api/deck") => Self::Deck,
            (Method::Get, "/api/workspaces") => Self::Workspaces,
            (Method::Get, "/api/workflows") => Self::Workflows,
            (Method::Get, "/api/model") => Self::Model,
            (Method::Get, "/api/weight") => Self::Weight,
            (Method::Post, "/api/runs") => Self::Runs,
            (Method::Post, "/api/previews") => Self::Previews,
            (Method::Post, "/api/choices") => Self::Choices,
            _ if path.starts_with(API) => Self::ApiNotFound,
            (Method::Get, _) => assets::find(path).map_or(Self::NotFound, Self::Asset),
            _ => Self::NotFound,
        }
    }

    /// Returns true when the route needs the token: every `/api/` path
    /// except `/api/session`.
    pub(super) const fn needs_token(&self) -> bool {
        !matches!(self, Self::Session | Self::Asset(_) | Self::NotFound)
    }
}
