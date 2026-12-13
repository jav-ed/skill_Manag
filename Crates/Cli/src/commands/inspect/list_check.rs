//! `check`: whether a project's skill list can be read and agrees with the vault and the installed skills.

use skillmirror_core::manifest::{self, ManifestError};
use skillmirror_core::ops::{self, Workspace};

use crate::args::{CheckArgs, Cli};
use crate::commands::context::load_settings;
use crate::exit::Exit;
use crate::output::{self, ListCheckJson};
use crate::report::CliError;

pub(in crate::commands) fn run(cli: &Cli, args: &CheckArgs) -> Result<Exit, CliError> {
    let workspace = Workspace::open(load_settings(cli)?)?;
    let project = match &args.project {
        Some(dir) => std::path::absolute(dir)?,
        None => std::env::current_dir()?,
    };
    ops::check_existing(&project)?;
    let rel = workspace.settings.manifest_path();
    let path = manifest::path_in(&project, &rel);
    let Some(list) = manifest::load(&project, &rel)? else {
        return Err(ManifestError::Missing { project, path }.into());
    };
    let check = ops::check_list(&workspace, &project, &list, path)?;
    if args.json {
        output::line(&ListCheckJson::of(&check, args.project.as_deref()).render()?);
    } else {
        output::print(&output::render_list_check(&check, args.project.as_deref()));
    }
    Ok(if check.is_clean() {
        Exit::Clean
    } else {
        Exit::Drift
    })
}
