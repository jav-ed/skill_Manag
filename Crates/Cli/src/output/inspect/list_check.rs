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
        ListIssueKind::Extra => "in the vault and installed, but the list does not name it: remove it, or add it to the list".to_string(),
        ListIssueKind::LocalMissing => "listed as local, but this project does not have it: remove it from `local`, or add the skill".to_string(),
    }
}

/// The commands that make the project agree with its list: `install` for the missing skills, `remove` for the
/// extra ones. `remove` always names the project, because without `--project` it takes the skill out of every
/// project below the root. `project_arg` is the project as the user gave it to `check`, if they did.
pub(crate) fn fix_commands(
    check: &ListCheck,
    project_arg: Option<&std::path::Path>,
) -> Vec<String> {
    let names = |kind| -> Vec<&str> {
        check
            .issues
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| i.name.as_str())
            .collect()
    };
    let quote = |p: &std::path::Path| {
        let text = p.display().to_string();
        if text.contains(char::is_whitespace) {
            format!("'{text}'")
        } else {
            text
        }
    };
    let mut commands = Vec::new();
    if !names(ListIssueKind::Missing).is_empty() {
        commands.push(match project_arg {
            Some(p) => format!("skillmirror install --project {}", quote(p)),
            None => "skillmirror install".to_string(),
        });
    }
    let extra = names(ListIssueKind::Extra);
    if !extra.is_empty() {
        commands.push(format!(
            "skillmirror remove {} --project {}",
            extra.join(" "),
            quote(&check.project)
        ));
    }
    commands
}

pub(crate) fn render_list_check(
    check: &ListCheck,
    project_arg: Option<&std::path::Path>,
) -> String {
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
    let fixes = fix_commands(check, project_arg);
    if !fixes.is_empty() {
        putln!(
            out,
            "{MUTED}To make the project agree with its list:{MUTED:#}"
        );
        for command in &fixes {
            putln!(out, "  {command}");
        }
    }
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
    /// The commands that make the project agree with its list.
    fix: Vec<String>,
}

impl<'a> ListCheckJson<'a> {
    pub(crate) fn of(check: &'a ListCheck, project_arg: Option<&std::path::Path>) -> Self {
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
            fix: fix_commands(check, project_arg),
        }
    }

    pub(crate) fn render(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
