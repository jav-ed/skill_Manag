//! The skill list that `add` and `init` write along with the skills: one section after the skills, and one
//! field of the `--json` document.

use serde::Serialize;

use super::style::{ERROR, HEADER, SUCCESS, WARNING};
use super::voice;

/// What is done to the list of a project, as planned and as it came out.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ListRow {
    /// The list file, relative to the project.
    pub(crate) path: String,
    /// The project, when a run touches several (`remove` from every project that has the skill).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) project: Option<String>,
    /// One line per name that goes in, such as `skill seo`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) added: Vec<String>,
    /// One line per name that goes out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) removed: Vec<String>,
    /// `planned`, `done` or `failed`.
    pub(crate) state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

impl ListRow {
    pub(crate) fn planned(path: String, added: Vec<String>, removed: Vec<String>) -> Self {
        Self {
            path,
            project: None,
            added,
            removed,
            state: "planned",
            error: None,
        }
    }

    pub(crate) fn done(&self) -> Self {
        Self {
            state: "done",
            ..self.clone()
        }
    }

    pub(crate) fn failed(&self, error: String) -> Self {
        Self {
            state: "failed",
            error: Some(error),
            ..self.clone()
        }
    }

    pub(crate) fn in_project(self, project: String) -> Self {
        Self {
            project: Some(project),
            ..self
        }
    }

    pub(crate) fn is_failed(&self) -> bool {
        self.state == "failed"
    }
}

pub(crate) fn render_list(row: &ListRow) -> String {
    let mut out = String::new();
    let place = row.project.as_ref().map_or_else(
        || row.path.clone(),
        |project| format!("{project}/{}", row.path),
    );
    putln!(out, "\n{HEADER}● Skill list{HEADER:#} {place}");
    for change in &row.added {
        putln!(out, "  {SUCCESS}+{SUCCESS:#} {change}");
    }
    for change in &row.removed {
        putln!(out, "  {WARNING}-{WARNING:#} {change}");
    }
    if let Some(error) = &row.error {
        putln!(out, "  {ERROR}✗ {error}{ERROR:#}");
    } else if row.state == "done" {
        putln!(out, "{}", voice::done("the skill list is up to date."));
    }
    out
}
