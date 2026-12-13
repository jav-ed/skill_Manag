//! `install`: make the skills a project's list names.

use skillmirror_core::backup::RunKind;
use skillmirror_core::manifest::{self, ManifestError};
use skillmirror_core::ops::{self, Workspace};

use super::install::{link_after, run_of};
use crate::args::{Cli, InstallArgs};
use crate::commands::context::load_settings;
use crate::commands::pipeline::{Hooks, execute};
use crate::exit::Exit;
use crate::report::CliError;

pub(in crate::commands) fn install(cli: &Cli, args: &InstallArgs) -> Result<Exit, CliError> {
    let workspace = Workspace::open(load_settings(cli)?)?;
    let project = match &args.project {
        Some(dir) => std::path::absolute(dir)?,
        None => std::env::current_dir()?,
    };
    ops::check_existing(&project)?;
    let rel = workspace.settings.manifest_path();
    let Some(list) = manifest::load(&project, &rel)? else {
        return Err(ManifestError::Missing {
            path: manifest::path_in(&project, &rel),
            project,
        }
        .into());
    };
    let skills = ops::wanted_skills(&workspace, &list)?;
    let plan = ops::plan_install(&workspace, &project, &skills);
    let hooks = Hooks {
        before_write: &|| Ok(()),
        after_write: &link_after(&workspace, &project),
        agents: None,
        setup: None,
        list: None,
    };
    execute(plan, &[], &run_of(RunKind::Install, &args.flags), &hooks).map(|done| done.exit)
}
