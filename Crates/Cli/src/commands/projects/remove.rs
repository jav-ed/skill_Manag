//! `remove` (also `remove`): remove one skill folder from one project or from every project that has it, and
//! its name from the skill list of each project that has one, in the same backup run.

use std::path::PathBuf;

use skillmirror_core::backup::RunKind;
use skillmirror_core::config::Settings;
use skillmirror_core::events::ignore_events;
use skillmirror_core::ops::{self, ProjectRemoval, RemoveError};
use skillmirror_core::scan::Target;

use crate::args::{Cli, RemoveArgs};
use crate::commands::backup;
use crate::commands::context::{load_settings, scan_root, warn_unreadable};
use crate::commands::list_edit::ListEdit;
use crate::exit::Exit;
use crate::output::{self, ListRow, RemoveJson, render_list};
use crate::output::{RemoveRow, RemoveStatus};
use crate::report::CliError;

/// What a run removes: skill folders, and names from lists of projects whose folder is not there (a skill that
/// the list names and the project does not have is still cleaned out of the list).
struct Found {
    targets: Vec<Target>,
    list_only: Vec<PathBuf>,
}

pub(in crate::commands) fn run(cli: &Cli, args: &RemoveArgs) -> Result<Exit, CliError> {
    let settings = load_settings(cli)?;
    let rel = settings.manifest_path();
    let found = find_targets(&settings, args)?;
    if found.targets.is_empty() && found.list_only.is_empty() {
        let message = format!("{} not found in any project.", args.name);
        if args.json {
            output::line(&RemoveJson::new(args.dry_run, &[]).render()?);
        } else {
            output::line(&message);
        }
        return Ok(Exit::Clean);
    }
    let (edits, unnamed) = list_edits(&rel, &found, &args.name)?;
    let planned: Vec<ListRow> = edits.iter().map(|(_, e)| e.planned.clone()).collect();
    if !args.dry_run && !args.yes && !confirm(&found.targets, &edits, args)? {
        output::line("Cancelled, nothing was removed.");
        return Ok(Exit::Clean);
    }
    let (backups, backup_run) = backup::begin(RunKind::Remove)?;
    let slots = found.targets.len();
    let report = ops::remove(
        found.targets,
        args.dry_run,
        Some(&backup_run),
        &ignore_events,
    );
    // A list loses the name only where the folder is gone, or was never there.
    let lists: Vec<ListRow> = if args.dry_run {
        planned
    } else {
        edits
            .iter()
            .filter(|(project, _)| {
                !report
                    .removed
                    .iter()
                    .any(|d| &d.target.project == project && d.result.is_err())
            })
            .enumerate()
            .map(|(i, (_, edit))| edit.write(&backup_run, slots + i))
            .collect()
    };
    let finished = backup_run.finish(&backups);
    let failed = report.failed() + lists.iter().filter(|l| l.is_failed()).count();
    let rows: Vec<RemoveRow> = report
        .removed
        .iter()
        .map(|d| to_row(d, args.dry_run))
        .collect();
    if args.json {
        let document = RemoveJson::new(args.dry_run, &rows).with_lists(&lists);
        output::line(&document.with_backup(backup::saved(&finished)).render()?);
    } else {
        output::print(&output::render_remove(&rows, args.dry_run));
        for row in &lists {
            output::print(&render_list(row));
        }
        for project in &unnamed {
            output::line(&format!(
                "  {} is not named in the skill list of {}: a group, a profile or the mandatory skills may still ask for it (`skillmirror check` tells).",
                args.name,
                project.display()
            ));
        }
    }
    backup::announce(&finished, args.json);
    Ok(if failed > 0 {
        Exit::Partial
    } else {
        Exit::Clean
    })
}

/// The list edits of the projects a run touches, each with its project.
type Edits = Vec<(PathBuf, ListEdit)>;

/// The list edits of every project the run touches, and the projects that have a list that does not name the
/// skill.
fn list_edits(
    rel: &std::path::Path,
    found: &Found,
    name: &str,
) -> Result<(Edits, Vec<PathBuf>), CliError> {
    let mut projects: Vec<PathBuf> = found.targets.iter().map(|t| t.project.clone()).collect();
    projects.extend(found.list_only.iter().cloned());
    let (mut edits, mut unnamed) = (Vec::new(), Vec::new());
    for project in projects {
        match ListEdit::for_remove(rel, &project, name)? {
            (Some(edit), _) => edits.push((project, edit)),
            (None, true) => unnamed.push(project),
            (None, false) => {}
        }
    }
    Ok((edits, unnamed))
}

fn find_targets(settings: &Settings, args: &RemoveArgs) -> Result<Found, CliError> {
    if let Some(project) = &args.project {
        let project = std::path::absolute(project)?;
        return match ops::target_in_project(&project, &args.name) {
            Ok(target) => Ok(Found {
                targets: vec![target],
                list_only: Vec::new(),
            }),
            // Not installed here, but the list may still name it: then only the list is cleaned.
            Err(RemoveError::NotInstalled { path }) => {
                match ListEdit::for_remove(&settings.manifest_path(), &project, &args.name)? {
                    (Some(_), _) => Ok(Found {
                        targets: Vec::new(),
                        list_only: vec![project],
                    }),
                    (None, _) => Err(RemoveError::NotInstalled { path }.into()),
                }
            }
            Err(other) => Err(other.into()),
        };
    }
    let report = scan_root(settings, args.json)?;
    let set = ops::targets_named(&report, &args.name)?;
    warn_unreadable(&report.issues);
    warn_unreadable(&set.issues);
    Ok(Found {
        targets: set.targets,
        list_only: Vec::new(),
    })
}

fn confirm(
    targets: &[Target],
    edits: &[(PathBuf, ListEdit)],
    args: &RemoveArgs,
) -> Result<bool, CliError> {
    if !output::can_prompt() {
        return Err(CliError::usage(
            "refusing to remove without confirmation",
            "pass --yes to remove, or --dry-run to preview",
        ));
    }
    for (_, edit) in edits {
        output::print(&render_list(&edit.planned));
    }
    let lists = if edits.is_empty() {
        String::new()
    } else {
        format!(" and from {} skill list(s)", edits.len())
    };
    let question = format!(
        "Remove {} from {} project(s){lists}?",
        args.name,
        targets.len().max(edits.len())
    );
    Ok(output::confirm(&question)?)
}

fn to_row(removed: &ProjectRemoval, dry_run: bool) -> RemoveRow {
    let status = match &removed.result {
        Ok(()) if dry_run => RemoveStatus::WouldRemove,
        Ok(()) => RemoveStatus::Removed,
        Err(e) => RemoveStatus::Failed {
            message: e.to_string(),
        },
    };
    RemoveRow {
        project: removed.target.project.clone(),
        skill: removed.target.skill.clone(),
        status,
    }
}
