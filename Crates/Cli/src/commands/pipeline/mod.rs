//! The shared flow of every command that writes skills: show the plan, ask, apply, show the result.

mod hooks;
mod show;

use skillmirror_core::apply::{ApplyOptions, Outcome, apply};
use skillmirror_core::backup::RunKind;
use skillmirror_core::events::ignore_events;
use skillmirror_core::plan::Plan;
use skillmirror_core::scan::ScanIssue;

use super::backup;
use crate::exit::Exit;
use crate::output::{self, ListRow, Row, RunJson, Summary};
use crate::report::CliError;
use show::{Planned, Written, confirm_write, show_done, show_plan};

pub(in crate::commands) use hooks::{AgentsHook, Hooks, ListHook, SetupHook};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    DryRun,
    Check,
    Apply,
}

impl Mode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::DryRun => "dry-run",
            Self::Check => "check",
            Self::Apply => "apply",
        }
    }
}

/// How one run was asked to behave.
// The flags mirror independent command-line switches.
#[allow(clippy::struct_excessive_bools, clippy::struct_field_names)]
#[derive(Clone, Copy)]
pub(super) struct Run<'a> {
    pub(super) kind: RunKind,
    pub(super) dry_run: bool,
    pub(super) check: bool,
    pub(super) yes: bool,
    pub(super) json: bool,
    pub(super) all: bool,
    /// Said when the plan holds no target at all.
    pub(super) empty_message: &'a str,
}

impl Run<'_> {
    fn mode(&self) -> Mode {
        if self.check {
            Mode::Check
        } else if self.dry_run {
            Mode::DryRun
        } else {
            Mode::Apply
        }
    }
}

/// What a call of [`execute`] came to.
pub(super) struct Executed {
    pub(super) exit: Exit,
    /// Skill folders that were created or updated.
    pub(super) wrote: usize,
}

impl Executed {
    fn nothing(exit: Exit) -> Self {
        Self { exit, wrote: 0 }
    }
}

/// Plans are shown, confirmed and written here.
pub(super) fn execute(
    plan: Plan,
    issues: &[ScanIssue],
    run: &Run<'_>,
    hooks: &Hooks<'_>,
) -> Result<Executed, CliError> {
    let mode = run.mode();
    let rows: Vec<Row> = plan.entries.iter().map(Row::from_plan).collect();
    if rows.is_empty() {
        return finish_empty(run, mode).map(Executed::nothing);
    }
    let summary = Summary::of(&rows);
    // Nothing to write, whether the plan is clean or only holds failures: show it like a dry run, never ask,
    // and never run the hooks (`init` would create a directory for nothing).
    let planned = Planned {
        agents: hooks.agents.as_ref(),
        setup: hooks.setup.as_ref().map(|hook| &hook.planned),
        list: hooks.list.as_ref().map(|hook| &hook.edit.planned),
    };
    // A list that changes is a change of its own: `add` of a skill that is installed already still writes it.
    let list_changes = hooks
        .list
        .as_ref()
        .is_some_and(|hook| !hook.after_skills_only);
    if mode != Mode::Apply || (summary.changes() == 0 && !list_changes) {
        show_plan(run, mode, &rows, issues, planned)?;
        return Ok(Executed::nothing(exit_for_plan(mode, &summary)));
    }
    if !run.yes && !confirm_write(&rows, &summary, run.json, planned)? {
        output::line("Cancelled, nothing was written.");
        return Ok(Executed::nothing(Exit::Clean));
    }
    let (backups, backup_run) = backup::begin(run.kind)?;
    (hooks.before_write)()?;
    let options = ApplyOptions {
        backup: Some(&backup_run),
        ..ApplyOptions::default()
    };
    let slots = plan.entries.len();
    let done = apply(plan, options, &ignore_events)?;
    let wrote = done
        .applied
        .iter()
        .filter(|a| matches!(a.outcome, Outcome::Created | Outcome::Updated))
        .count();
    // Nothing installed means the project is taken back, so no file goes into it.
    let agents = hooks
        .agents
        .as_ref()
        .filter(|_| wrote > 0)
        .and_then(|hook| (hook.write)(&backup_run, slots).map(|row| (hook.source.as_str(), row)));
    // The list goes into the run after the AGENTS.md (its slot is the next one).
    let list = hooks
        .list
        .as_ref()
        .filter(|hook| !hook.after_skills_only || wrote > 0)
        .map(|hook| hook.edit.write(&backup_run, slots + 1));
    // The scaffold needs the skill that makes it, so it waits for the skills like the file does.
    let setup = hooks
        .setup
        .as_ref()
        .filter(|_| wrote > 0)
        .map(|hook| (hook.run)(&hook.planned));
    let finished = backup_run.finish(&backups);
    for left in done.applied.iter().filter_map(|a| a.leftover.as_ref()) {
        output::warn_line(&format!(
            "the update is done, but the old copy {} could not be removed ({}); remove it by hand",
            left.path.display(),
            left.reason
        ));
    }
    let rows: Vec<Row> = done.applied.iter().map(Row::from_applied).collect();
    let bridges = if wrote > 0 {
        (hooks.after_write)(wrote)
    } else {
        Vec::new()
    };
    let agents_row = agents.as_ref().map(|(source, row)| (*source, row));
    show_done(
        run,
        &rows,
        issues,
        backup::saved(&finished),
        &bridges,
        Written {
            agents: agents_row,
            setup: setup.as_ref(),
            list: list.as_ref(),
        },
    )?;
    backup::announce(&finished, run.json);
    let agents_failed = agents
        .as_ref()
        .is_some_and(|(_, row)| row.action == "failed");
    let setup_failed = setup.as_ref().is_some_and(|row| row.state == "failed");
    let list_failed = list.as_ref().is_some_and(ListRow::is_failed);
    let exit = if done.failed() > 0 || agents_failed || setup_failed || list_failed {
        Exit::Partial
    } else {
        Exit::Clean
    };
    Ok(Executed { exit, wrote })
}

fn finish_empty(run: &Run<'_>, mode: Mode) -> Result<Exit, CliError> {
    if run.json {
        output::line(&RunJson::new(run.kind.name(), mode.name(), &[], &[]).render()?);
    } else {
        output::line(run.empty_message);
    }
    Ok(Exit::Clean)
}

fn exit_for_plan(mode: Mode, summary: &Summary) -> Exit {
    if summary.failed > 0 {
        Exit::Partial
    } else if mode == Mode::Check && summary.changes() > 0 {
        Exit::Drift
    } else {
        Exit::Clean
    }
}
