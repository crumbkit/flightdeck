//! Where a request goes: the [`Route`] of its method and path.

use super::assets::{self, Asset};
use super::request::{API, Method};

/// The path prefix of a confirmed run, which the confirmation id follows.
const CONFIRMATIONS: &str = "/api/confirmations/";

/// The path prefix of a run, which its id and `/cancel` follow.
const RUNS: &str = "/api/runs/";

/// Where a request goes.
#[derive(Debug)]
pub(super) enum Route<'a> {
    /// `POST /api/session`.
    Session,
    /// `GET /api/model`.
    Model,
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
        match (method, path) {
            (Method::Post, "/api/session") => Self::Session,
            (Method::Get, "/api/model") => Self::Model,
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
