//! What a run shows: the plan, the question, and the result.

use skillmirror_core::scan::ScanIssue;

use super::hooks::AgentsHook;
use super::{Mode, Run};
use crate::output::{
    self, AgentRow, BridgeRow, ListRow, Row, RunJson, SetupRow, Summary, Tense, render_list,
    render_setup,
};
use crate::report::CliError;

/// What travels with the skills and is shown with the plan.
#[derive(Clone, Copy, Default)]
pub(super) struct Planned<'a> {
    pub(super) agents: Option<&'a AgentsHook<'a>>,
    pub(super) setup: Option<&'a SetupRow>,
    pub(super) list: Option<&'a ListRow>,
}

/// What travelled with the skills and is shown with the result.
#[derive(Clone, Copy, Default)]
pub(super) struct Written<'a> {
    pub(super) agents: Option<(&'a str, &'a AgentRow)>,
    pub(super) setup: Option<&'a SetupRow>,
    pub(super) list: Option<&'a ListRow>,
}

pub(super) fn show_plan(
    run: &Run<'_>,
    mode: Mode,
    rows: &[Row],
    issues: &[ScanIssue],
    planned: Planned<'_>,
) -> Result<(), CliError> {
    if run.json {
        let document = RunJson::new(run.kind.name(), mode.name(), rows, issues)
            .with_agents(planned.agents.map(|a| &a.planned))
            .with_setup(planned.setup)
            .with_list(planned.list);
        output::line(&document.render()?);
        return Ok(());
    }
    output::print(&output::render_rows(rows, Tense::Plan, run.all));
    print_extras(planned);
    let note = if mode == Mode::DryRun { "dry run" } else { "" };
    output::print(&output::render_summary(
        &Summary::of(rows),
        Tense::Plan,
        note,
    ));
    Ok(())
}

pub(super) fn show_done(
    run: &Run<'_>,
    rows: &[Row],
    issues: &[ScanIssue],
    backup: Option<&str>,
    bridges: &[BridgeRow],
    written: Written<'_>,
) -> Result<(), CliError> {
    if run.json {
        let document = RunJson::new(run.kind.name(), Mode::Apply.name(), rows, issues);
        output::line(
            &document
                .with_backup(backup)
                .with_bridges(bridges)
                .with_agents(written.agents.map(|(_, row)| row))
                .with_setup(written.setup)
                .with_list(written.list)
                .render()?,
        );
        return Ok(());
    }
    output::print(&output::render_rows(rows, Tense::Done, run.all));
    if let Some((source, row)) = written.agents {
        output::print(&output::render_agents_line(row, source));
    }
    if let Some(row) = written.setup {
        output::print(&render_setup(row));
    }
    if let Some(row) = written.list {
        output::print(&render_list(row));
    }
    output::print(&output::render_summary(&Summary::of(rows), Tense::Done, ""));
    output::print(&output::render_bridge_notes(bridges));
    Ok(())
}

fn print_extras(planned: Planned<'_>) {
    if let Some(hook) = planned.agents {
        output::print(&output::render_agents_line(&hook.planned, &hook.source));
    }
    if let Some(row) = planned.setup {
        output::print(&render_setup(row));
    }
    if let Some(row) = planned.list {
        output::print(&render_list(row));
    }
}

/// Shows what will be written and asks. Without a terminal the answer must come from `--yes`.
pub(super) fn confirm_write(
    rows: &[Row],
    summary: &Summary,
    json: bool,
    planned: Planned<'_>,
) -> Result<bool, CliError> {
    // The rows and the question would land on stdout in front of the document that `--json` promises.
    if json {
        return Err(CliError::usage(
            "--json cannot ask for confirmation",
            "pass --yes to apply, or --dry-run to preview",
        ));
    }
    if !output::can_prompt() {
        return Err(CliError::usage(
            "refusing to write without confirmation",
            "pass --yes to apply, or --dry-run to preview",
        ));
    }
    output::print(&output::render_rows(rows, Tense::Plan, false));
    print_extras(planned);
    let mut extras = Vec::new();
    if planned.agents.is_some() {
        extras.push("AGENTS.md");
    }
    if planned.list.is_some() {
        extras.push("the skill list");
    }
    if planned.setup.is_some() {
        extras.push("the project setup");
    }
    let and_file = if extras.is_empty() {
        String::new()
    } else {
        format!(" and {}", extras.join(" and "))
    };
    let question = format!(
        "Write {} skill folder(s){and_file} in {} project(s)?",
        summary.changes(),
        summary.projects
    );
    Ok(output::confirm(&question)?)
}
