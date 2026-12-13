//! `install`: make the skills a project's list names.

use skillmirror_core::backup::RunKind;
use skillmirror_core::manifest::{self, ManifestError};
use skillmirror_core::ops::{self, Workspace};

use super::install::{link_after, run_of};
use crate::args::{Cli, InstallArgs, RefreshArgs};
use crate::commands::context::load_settings;
use crate::commands::pipeline::{Hooks, execute};
use crate::exit::Exit;
use crate::output;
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

/// `refresh`: the vault first, then `install`. The pull is the only thing it adds, so what the vault holds
/// is what the project gets; a vault that cannot be fast-forwarded stops the command before anything is installed.
pub(in crate::commands) fn refresh(cli: &Cli, args: &RefreshArgs) -> Result<Exit, CliError> {
    let settings = load_settings(cli)?;
    let vault = settings.vault()?.value.clone();
    if !args.flags.dry_run {
        let (before, after) = skillmirror_core::pull_vault(&vault).map_err(|why| {
            CliError::refused(
                format!("the vault at {} could not be pulled: {why}", vault.display()),
                "fix the vault with git (a remote, a clean fast-forward), or run `install` to use it as it is",
            )
        })?;
        if !args.flags.json {
            output::line(&if before == after {
                format!("Vault {}: already up to date", vault.display())
            } else {
                format!(
                    "Vault {}: {}..{}",
                    vault.display(),
                    &before[..7.min(before.len())],
                    &after[..7.min(after.len())]
                )
            });
        }
    }
    install(
        cli,
        &InstallArgs {
            project: args.project.clone(),
            flags: args.flags.clone(),
        },
    )
}
