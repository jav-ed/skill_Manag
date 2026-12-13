//! `new` and `adopt`: grow the vault. Only ever creates files, stages them, never commits.

use std::path::Path;

use skillmirror_core::manifest;
use skillmirror_core::ops::{self, Authored, Workspace};

use crate::args::{AdoptArgs, Cli, NewArgs};
use crate::commands::context::load_settings;
use crate::exit::Exit;
use crate::output::{self, AuthoredJson, render_authored};
use crate::report::CliError;

pub(in crate::commands) fn new(cli: &Cli, args: &NewArgs) -> Result<Exit, CliError> {
    let workspace = Workspace::open(load_settings(cli)?)?;
    let vault = &workspace.vault;
    let made = if args.dry_run {
        ops::new_skill_paths(vault, &args.name, &args.group)?
    } else {
        ops::new_skill(vault, &args.name, &args.group, args.description.as_deref())?
    };
    report(
        "new",
        &args.name,
        &made,
        args.dry_run,
        args.json,
        "from a template",
    )
}

pub(in crate::commands) fn adopt(cli: &Cli, args: &AdoptArgs) -> Result<Exit, CliError> {
    let workspace = Workspace::open(load_settings(cli)?)?;
    let project = std::path::absolute(&args.from)?;
    let plan = ops::plan_adopt(&workspace.vault, &project, &args.name, &args.group)?;
    let made = if args.dry_run {
        Authored {
            dir: plan.dest.clone(),
            files: plan.files.clone(),
            left_out: Vec::new(),
        }
    } else {
        ops::adopt(&workspace.vault, &plan)?
    };
    let exit = report(
        "adopt",
        &args.name,
        &made,
        args.dry_run,
        args.json,
        "copied from the project",
    )?;
    if !args.json {
        list_hint(&workspace, &project, &args.name)?;
    }
    Ok(exit)
}

/// `adopt` leaves the project alone, so a project that keeps a skill list does not name the skill yet: `check`
/// would call it `extra`. Say which step records it.
fn list_hint(workspace: &Workspace, project: &Path, name: &str) -> Result<(), CliError> {
    let rel = workspace.settings.manifest_path();
    let Some(list) = manifest::load(project, &rel)? else {
        return Ok(());
    };
    if list.skills.iter().any(|n| n == name) {
        return Ok(());
    }
    let step = if list.local.iter().any(|n| n == name) {
        format!(
            "move {name} from `local` to `skills` in {}",
            manifest::path_in(project, &rel).display()
        )
    } else {
        format!(
            "`skillmirror add {name} --project {}` records it",
            project.display()
        )
    };
    output::line(&format!(
        "The skill list of {} does not name {name} yet: {step}.",
        project.display()
    ));
    Ok(())
}

fn report(
    command: &'static str,
    name: &str,
    made: &Authored,
    dry_run: bool,
    json: bool,
    how: &str,
) -> Result<Exit, CliError> {
    if json {
        let document = AuthoredJson::new(
            command,
            dry_run,
            name,
            &made.dir,
            &made.files,
            &made.left_out,
        );
        output::line(&document.render()?);
    } else {
        output::print(&render_authored(
            how,
            name,
            &made.dir,
            &made.files,
            &made.left_out,
            dry_run,
        ));
    }
    // A file git did not take is a skill that is not whole yet.
    Ok(if made.left_out.is_empty() {
        Exit::Clean
    } else {
        Exit::Partial
    })
}
