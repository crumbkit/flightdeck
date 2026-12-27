//! The commands that read the local mxv workspaces, a board's workflow
//! graphs and a board's projects, with their arguments.

use clap::{Args, Subcommand};

use crate::projects::{BoardMount, ProjectName};
use crate::workflows::Slug;
use crate::workspaces::WorkspaceName;

/// The commands that read the local mxv workspaces.
#[derive(Debug, Subcommand)]
pub(crate) enum WorkspacesCommand {
    /// List the local mxv workspaces with their units, routes and ports.
    List,
    /// Show one local mxv workspace with its checkouts and units.
    Show(WorkspacesShowArgs),
}

/// The arguments of `flightdeck workspaces show`.
#[derive(Debug, Args)]
pub(crate) struct WorkspacesShowArgs {
    /// The workspace's name, as `flightdeck workspaces list` prints it.
    #[arg(value_name = "NAME")]
    pub(crate) name: WorkspaceName,
}

/// The commands that read a board's workflow graphs.
#[derive(Debug, Subcommand)]
pub(crate) enum WorkflowsCommand {
    /// List the workflow graphs with their node counts and whether each is drawn.
    List,
    /// Show one workflow graph with its problems, live records and freshness.
    Show(WorkflowsShowArgs),
}

/// The arguments of `flightdeck workflows show`.
#[derive(Debug, Args)]
pub(crate) struct WorkflowsShowArgs {
    /// The graph's slug, as `flightdeck workflows list` prints it.
    #[arg(value_name = "SLUG")]
    pub(crate) slug: Slug,
}

/// The commands that read a board's projects.
#[derive(Debug, Subcommand)]
pub(crate) enum ProjectsCommand {
    /// List the projects by realm with what waits on you in each.
    List,
    /// Show one project with its repositories, task tree, questions and decisions.
    Show(ProjectsShowArgs),
}

/// The arguments of `flightdeck projects show`.
#[derive(Debug, Args)]
pub(crate) struct ProjectsShowArgs {
    /// The project's name, as `flightdeck projects list` prints it.
    #[arg(value_name = "NAME")]
    pub(crate) name: ProjectName,
    /// The mount of the nested board that holds the project, such as /team; the board itself when left out.
    #[arg(long, value_name = "MOUNT")]
    pub(crate) mount: Option<BoardMount>,
}
