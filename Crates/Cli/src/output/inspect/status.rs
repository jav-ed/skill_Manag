//! Rows, the JSON document and the text of `status`.

use std::path::PathBuf;

use serde::Serialize;
use skillmirror_core::ops::{Differs, ProjectStatus, StatusReport};

use super::list_check::{explain, kind_name};
use crate::output::human::{pad, plural};
use crate::output::style::{ERROR, HEADER, MUTED, NAME, SUCCESS, WARNING};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DifferRow {
    skill: String,
    files_added: usize,
    files_changed: usize,
    files_removed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ProblemRow {
    skill: String,
    message: String,
    hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ListIssueRow {
    kind: &'static str,
    name: String,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ProjectRow {
    #[serde(serialize_with = "crate::output::lossy::path")]
    project: PathBuf,
    /// `in_sync`, `drift` (sync or push would change something) or `problem` (only comparisons failed).
    status: &'static str,
    up_to_date: Vec<String>,
    differs: Vec<DifferRow>,
    missing_mandatory: Vec<String>,
    /// Targets of the vault config whose link to `.agents/skills` is not made yet.
    missing_bridges: Vec<String>,
    not_in_vault: Vec<String>,
    failed: Vec<ProblemRow>,
    /// Things wrong with the project as a whole, such as a link in the way; `skill` names the target.
    project_problems: Vec<ProblemRow>,
    /// What `check` finds wrong with the project's skill list; empty when it has none or it is right.
    list_issues: Vec<ListIssueRow>,
    /// The skill list exists and cannot be read.
    list_error: Option<ProblemRow>,
}

impl ProjectRow {
    pub(crate) fn of(project: &ProjectStatus) -> Self {
        let status = if project.drifts() {
            "drift"
        } else if project.failed.is_empty()
            && project.project_problems.is_empty()
            && project.list_error.is_none()
        {
            "in_sync"
        } else {
            "problem"
        };
        Self {
            project: project.project.clone(),
            status,
            up_to_date: project.up_to_date.clone(),
            differs: project.differs.iter().map(differ_row).collect(),
            missing_mandatory: project.missing_mandatory.clone(),
            missing_bridges: project.missing_bridges.clone(),
            not_in_vault: project.not_in_vault.clone(),
            failed: problem_rows(&project.failed),
            project_problems: problem_rows(&project.project_problems),
            list_issues: project
                .list_issues
                .iter()
                .map(|i| ListIssueRow {
                    kind: kind_name(i.kind),
                    name: i.name.clone(),
                    message: explain(i),
                })
                .collect(),
            list_error: project
                .list_error
                .as_ref()
                .map(|p| problem_rows(std::slice::from_ref(p)).remove(0)),
        }
    }
}

fn problem_rows(problems: &[skillmirror_core::ops::Problem]) -> Vec<ProblemRow> {
    problems
        .iter()
        .map(|p| ProblemRow {
            skill: p.skill.clone(),
            message: p.message.clone(),
            hint: p.hint.clone(),
        })
        .collect()
}

fn differ_row(o: &Differs) -> DifferRow {
    DifferRow {
        skill: o.skill.clone(),
        files_added: o.added,
        files_changed: o.changed,
        files_removed: o.removed,
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize)]
pub(crate) struct StatusSummary {
    projects: usize,
    in_sync: usize,
    drift: usize,
    differing_skills: usize,
    missing_mandatory: usize,
    missing_bridges: usize,
    list_problems: usize,
    not_in_vault: usize,
    failed: usize,
}

impl StatusSummary {
    pub(crate) fn of(report: &StatusReport) -> Self {
        let sum = |count: fn(&ProjectStatus) -> usize| report.projects.iter().map(count).sum();
        Self {
            projects: report.projects.len(),
            in_sync: report
                .projects
                .iter()
                .filter(|p| {
                    !p.drifts()
                        && p.failed.is_empty()
                        && p.project_problems.is_empty()
                        && p.list_error.is_none()
                })
                .count(),
            drift: report.drifting(),
            differing_skills: sum(|p| p.differs.len()),
            missing_mandatory: sum(|p| p.missing_mandatory.len()),
            missing_bridges: sum(|p| p.missing_bridges.len()),
            list_problems: sum(|p| p.list_issues.len()),
            not_in_vault: sum(|p| p.not_in_vault.len()),
            failed: report.failed(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct StatusJson<'a> {
    projects: &'a [ProjectRow],
    summary: StatusSummary,
}

impl<'a> StatusJson<'a> {
    pub(crate) fn new(projects: &'a [ProjectRow], summary: StatusSummary) -> Self {
        Self { projects, summary }
    }

    pub(crate) fn render(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Projects that need a word are listed with their lines; the calm ones only with `show_all`.
pub(crate) fn render_status(report: &StatusReport, show_all: bool) -> String {
    let mut out = String::new();
    for project in &report.projects {
        let calm = !project.drifts()
            && project.failed.is_empty()
            && project.project_problems.is_empty()
            && project.list_error.is_none()
            && project.not_in_vault.is_empty();
        if calm && !show_all {
            continue;
        }
        putln!(out, "\n{HEADER}● {}{HEADER:#}", project.project.display());
        for o in &project.differs {
            putln!(
                out,
                "  {WARNING}~{WARNING:#} {NAME}{}{NAME:#} {MUTED}differs ({}){MUTED:#}",
                pad(&o.skill),
                file_counts(o)
            );
        }
        for skill in &project.missing_mandatory {
            putln!(
                out,
                "  {WARNING}+{WARNING:#} {NAME}{}{NAME:#} {MUTED}mandatory, not installed{MUTED:#}",
                pad(skill)
            );
        }
        for name in &project.missing_bridges {
            putln!(
                out,
                "  {WARNING}+{WARNING:#} {NAME}{}{NAME:#} {MUTED}bridge to .agents/skills not made (`skillmirror bridge`){MUTED:#}",
                pad(name)
            );
        }
        for problem in &project.project_problems {
            problem_lines(&mut out, &format!("bridge {}", problem.skill), problem);
        }
        for problem in &project.failed {
            problem_lines(&mut out, &problem.skill, problem);
        }
        if let Some(problem) = &project.list_error {
            problem_lines(&mut out, "skill list", problem);
        }
        for issue in &project.list_issues {
            putln!(
                out,
                "  {WARNING}~{WARNING:#} {NAME}{}{NAME:#} {MUTED}skill list, {}: {}{MUTED:#}",
                pad(&issue.name),
                kind_name(issue.kind),
                explain(issue)
            );
        }
        for skill in &project.not_in_vault {
            putln!(
                out,
                "  {MUTED}? {} not in the vault, sync leaves it alone{MUTED:#}",
                pad(skill)
            );
        }
        if show_all {
            for skill in &project.up_to_date {
                putln!(
                    out,
                    "  {SUCCESS}✓{SUCCESS:#} {NAME}{}{NAME:#} {MUTED}up to date{MUTED:#}",
                    pad(skill)
                );
            }
        }
    }
    let summary = StatusSummary::of(report);
    let style = if summary.drift > 0 || summary.failed > 0 {
        WARNING
    } else {
        SUCCESS
    };
    put!(
        out,
        "\n{style}{}: {}{style:#}\n",
        plural(summary.projects, "project"),
        summary_parts(&summary).join(", ")
    );
    out
}

/// The parts of the closing line: how many projects are in sync, how many differ and why, how many have a problem.
fn summary_parts(summary: &StatusSummary) -> Vec<String> {
    let mut parts = vec![format!("{} in sync", summary.in_sync)];
    if summary.drift > 0 {
        let mut why = vec![
            // "3 skill folders differ", "1 skill folder differs": the verb follows the count.
            format!(
                "{} {}",
                plural(summary.differing_skills, "skill folder"),
                if summary.differing_skills == 1 {
                    "differs"
                } else {
                    "differ"
                }
            ),
            format!("{} mandatory missing", summary.missing_mandatory),
        ];
        if summary.missing_bridges > 0 {
            why.push(format!(
                "{} missing",
                plural(summary.missing_bridges, "bridge")
            ));
        }
        if summary.list_problems > 0 {
            why.push(format!(
                "{} in the skill list",
                plural(summary.list_problems, "problem")
            ));
        }
        let why = why.join(", ");
        parts.push(format!("{} differ ({why})", summary.drift));
    }
    if summary.failed > 0 {
        parts.push(format!("{} with a problem", summary.failed));
    }
    parts
}

/// A problem as a red line with its hint under it.
fn problem_lines(out: &mut String, label: &str, problem: &skillmirror_core::ops::Problem) {
    putln!(
        out,
        "  {ERROR}✗{ERROR:#} {NAME}{}{NAME:#} {}",
        pad(label),
        problem.message
    );
    if let Some(hint) = &problem.hint {
        putln!(out, "      {MUTED}hint: {hint}{MUTED:#}");
    }
}

pub(in crate::output) fn file_counts(o: &Differs) -> String {
    let mut parts = Vec::new();
    for (count, what) in [
        (o.added, "added"),
        (o.changed, "changed"),
        (o.removed, "removed"),
    ] {
        if count > 0 {
            parts.push(format!("{} {what}", plural(count, "file")));
        }
    }
    if parts.is_empty() {
        "differs".to_string()
    } else {
        parts.join(", ")
    }
}
