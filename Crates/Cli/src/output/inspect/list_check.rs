//! The text and the JSON document of `check`.

use serde::Serialize;
use skillmirror_core::ops::{ListCheck, ListIssue, ListIssueKind};

use crate::output::human::plural;
use crate::output::style::{ERROR, MUTED, NAME};
use crate::output::voice;

pub(super) fn kind_name(kind: ListIssueKind) -> &'static str {
    match kind {
        ListIssueKind::Unknown => "unknown",
        ListIssueKind::Missing => "missing",
        ListIssueKind::Extra => "extra",
        ListIssueKind::LocalMissing => "local",
        ListIssueKind::GitTracks => "git-tracks",
        ListIssueKind::NotIgnored => "not-ignored",
    }
}

/// What the line says about the name, in the words a person acts on.
pub(super) fn explain(issue: &ListIssue) -> String {
    match issue.kind {
        ListIssueKind::Unknown | ListIssueKind::GitTracks | ListIssueKind::NotIgnored => issue.message.clone().unwrap_or_else(|| {
            format!("{} {:?} is not in the vault", issue.origin, issue.name)
        }),
        ListIssueKind::Missing => "the list needs it and it is not installed (`skillmirror install` makes it)".to_string(),
        ListIssueKind::Extra => "installed, but not in the list and not local: add it to the list, or remove the skill".to_string(),
        ListIssueKind::LocalMissing => "listed as local, but this project does not have it: remove it from `local`, or add the skill".to_string(),
    }
}

pub(crate) fn render_list_check(check: &ListCheck) -> String {
    let mut out = String::new();
    putln!(out, "{NAME}● {}{NAME:#}", check.project.display());
    putln!(out, "  {MUTED}list: {}{MUTED:#}", check.list.display());
    if check.is_clean() {
        putln!(
            out,
            "{}",
            voice::done(&format!(
                "the skill list is complete: {}, all in the vault and installed, and nothing installed is missing from it.",
                plural(check.wanted, "skill")
            ))
        );
        return out;
    }
    out.push('\n');
    for issue in &check.issues {
        putln!(
            out,
            "  {ERROR}✗ {:<11}{ERROR:#} {:<24} {}",
            kind_name(issue.kind),
            issue.name,
            explain(issue)
        );
    }
    putln!(
        out,
        "\n{} in the skill list.",
        plural(check.issues.len(), "problem")
    );
    out
}

#[derive(Debug, Serialize)]
struct IssueRow<'a> {
    kind: &'static str,
    name: &'a str,
    origin: &'static str,
    message: String,
}

#[derive(Serialize)]
pub(crate) struct ListCheckJson<'a> {
    project: &'a std::path::Path,
    list: &'a std::path::Path,
    wanted: usize,
    clean: bool,
    issues: Vec<IssueRow<'a>>,
}

impl<'a> ListCheckJson<'a> {
    pub(crate) fn of(check: &'a ListCheck) -> Self {
        Self {
            project: &check.project,
            list: &check.list,
            wanted: check.wanted,
            clean: check.is_clean(),
            issues: check
                .issues
                .iter()
                .map(|i| IssueRow {
                    kind: kind_name(i.kind),
                    name: &i.name,
                    origin: i.origin,
                    message: explain(i),
                })
                .collect(),
        }
    }

    pub(crate) fn render(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
