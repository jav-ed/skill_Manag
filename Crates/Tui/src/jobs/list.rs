//! The skill list of a project in the jobs of add, init and remove: worked out with the plan, written into the
//! same backup run as the skills, and reported on the results page. A project without a list is left as it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use skillmirror_core::backup::Run;
use skillmirror_core::ops::{ListEdit, RemoveReport, Selection};

use crate::results::{Kind, Results};
use crate::screens::Pending;
use crate::session::describe;

/// What add or init puts into the list of its project: the skills ticked. A new project does not list the
/// mandatory skills, they come on their own. Nothing for another kind of run, and nothing for an add into a
/// project that has no list or holds the names already.
pub(crate) fn plan(
    rel: &Path,
    mandatory: &[String],
    pending: &Pending,
) -> Result<Vec<ListEdit>, String> {
    let Some(install) = &pending.install else {
        return Ok(Vec::new());
    };
    let names: BTreeSet<&String> = pending
        .targets
        .iter()
        .map(|t| &t.skill)
        .filter(|name| pending.kind != Kind::Init || !mandatory.contains(name))
        .collect();
    let selection = Selection {
        skills: names.into_iter().cloned().collect(),
        ..Selection::default()
    };
    match pending.kind {
        Kind::Init => ListEdit::for_init(&install.project, rel, &selection)
            .map(|edit| vec![edit])
            .map_err(|e| describe(&e)),
        Kind::Add => ListEdit::for_add(&install.project, rel, &selection)
            .map(|edit| edit.into_iter().collect())
            .map_err(|e| describe(&e)),
        _ => Ok(Vec::new()),
    }
}

/// The names a remove took out of the projects, taken out of their lists as well. A project whose folder could
/// not be removed keeps the name.
pub(crate) fn after_remove(rel: &Path, report: &RemoveReport) -> (Vec<ListEdit>, Vec<String>) {
    let mut by_project: BTreeMap<&PathBuf, Vec<String>> = BTreeMap::new();
    for removed in report.removed.iter().filter(|r| r.result.is_ok()) {
        by_project
            .entry(&removed.target.project)
            .or_default()
            .push(removed.target.skill.clone());
    }
    let mut edits = Vec::new();
    let mut warnings = Vec::new();
    for (project, names) in by_project {
        match ListEdit::for_remove(project, rel, &names) {
            Ok((Some(edit), _)) => edits.push(edit),
            Ok((None, _)) => {}
            Err(e) => warnings.push(format!(
                "Skill list of {}: {}",
                project.display(),
                describe(&e)
            )),
        }
    }
    (edits, warnings)
}

/// Writes the edits into `run`, one slot each from `first`, and says how it went.
pub(crate) fn write(edits: &[ListEdit], run: &Run, first: usize, results: &mut Results) {
    for (i, edit) in edits.iter().enumerate() {
        let place = edit.project().join(edit.rel()).display().to_string();
        match edit.write(run, first + i) {
            Ok(_) => results
                .notes
                .push(format!("Skill list {place}: {}", changes(edit))),
            Err(e) => results.warnings.push(format!(
                "The skill list {place} could not be written: {}",
                describe(&e).replace('\n', "; ")
            )),
        }
    }
}

/// `+ skill seo, - skill astro`, the way the confirmation and the results say it.
pub(crate) fn changes(edit: &ListEdit) -> String {
    if edit.added.is_empty() && edit.removed.is_empty() {
        return "an empty list, the mandatory skills come on their own".to_string();
    }
    let added = edit.added.iter().map(|a| format!("+ {a}"));
    let removed = edit.removed.iter().map(|r| format!("- {r}"));
    added.chain(removed).collect::<Vec<_>>().join(", ")
}
