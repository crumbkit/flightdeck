//! The commands that read the local mxv workspaces, a board's workflow
//! graphs and a board's projects, with their arguments.

use clap::{Args, Subcommand};
use crumbkit::Page;

use crate::projects::{BoardMount, ProjectName};
use crate::screen::{LIMIT_HELP, LIMIT_LONG_HELP, PAGE, PROJECTS_LIMIT_LONG_HELP};
use crate::workflows::Slug;
use crate::workspaces::WorkspaceName;

/// The commands that read the local mxv workspaces.
#[derive(Debug, Subcommand)]
pub(crate) enum WorkspacesCommand {
    /// List the local mxv workspaces with their units, routes and ports.
    List(ListArgs),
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
    List(ListArgs),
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
    #[command(mut_arg("limit", |limit| limit.long_help(PROJECTS_LIMIT_LONG_HELP)))]
    List(ListArgs),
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

/// The arguments of `workspaces list`, `workflows list` and `projects list`.
/// crumbkit's help of `--limit` names its cap of 20 rows, and these lists
/// cut their text to fewer, so each replaces it.
#[derive(Debug, Args)]
#[command(mut_arg("limit", |limit| limit.help(LIMIT_HELP).long_help(LIMIT_LONG_HELP)))]
pub(crate) struct ListArgs {
    /// How many rows print. JSON holds up to 1,000 by default, and text
    /// without `--limit` or `--all` prints the rows that fit one screen.
    #[command(flatten)]
    pub(crate) page: Page<PAGE>,
}
