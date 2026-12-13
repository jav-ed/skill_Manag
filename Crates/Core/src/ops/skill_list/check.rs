//! Whether a project's skill list and its installed skills agree. Read-only.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::git_state::{self, GitFindings};
use crate::manifest::Manifest;
use crate::ops::{Workspace, resolve_list};

/// What is wrong with one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListIssueKind {
    /// Named in the list (or in the vault's mandatory list) and the vault has no such skill, group or profile.
    Unknown,
    /// The project needs it and it is not installed: `install` makes it.
    Missing,
    /// The vault has it, it is installed, and the project neither needs nor lists it as local: add it to the
    /// list, or remove the skill. A skill the vault does not have is the project's own business and never
    /// reported.
    Extra,
    /// Listed as local and not installed in this project.
    LocalMissing,
    /// Git still tracks the files of skill folders, though the list means the skills are not tracked.
    GitTracks,
    /// Installed skill folders that `.gitignore` does not hide, so git shows them as new files.
    NotIgnored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListIssue {
    pub kind: ListIssueKind,
    pub name: String,
    /// Where the name comes from: `skill`, `group`, `profile`, `mandatory`, `local`, `installed` or `git`.
    pub origin: &'static str,
    /// What the vault or git said: for an unknown name, and for what git tracks or does not hide.
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListCheck {
    pub project: PathBuf,
    /// The list file that was read.
    pub list: PathBuf,
    /// How many skills the project needs from the vault.
    pub wanted: usize,
    pub issues: Vec<ListIssue>,
}

impl ListCheck {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Compares the list with the vault and with the folders in `<project>/.agents/skills`.
pub fn check_list(
    workspace: &Workspace,
    project: &Path,
    manifest: &Manifest,
    list: PathBuf,
) -> std::io::Result<ListCheck> {
    let resolved = resolve_list(workspace, manifest);
    let wanted = resolved.skills;
    let mut issues: Vec<ListIssue> = resolved
        .unknown
        .into_iter()
        .map(|u| ListIssue {
            kind: ListIssueKind::Unknown,
            name: u.name,
            origin: u.origin,
            message: Some(u.error.to_string()),
        })
        .collect();
    let installed = installed_names(project)?;
    for name in wanted.difference(&installed) {
        issues.push(ListIssue {
            kind: ListIssueKind::Missing,
            name: name.clone(),
            origin: "skill",
            message: None,
        });
    }
    let in_vault = |name: &String| workspace.vault.skills.contains_key(name);
    for name in installed.difference(&wanted) {
        if !manifest.local.contains(name) && in_vault(name) {
            issues.push(ListIssue {
                kind: ListIssueKind::Extra,
                name: name.clone(),
                origin: "installed",
                message: None,
            });
        }
    }
    for name in manifest.local.iter().filter(|n| !installed.contains(*n)) {
        issues.push(ListIssue {
            kind: ListIssueKind::LocalMissing,
            name: name.clone(),
            origin: "local",
            message: None,
        });
    }
    // Skills the vault does not have are left alone, like the local ones: git may track them as it likes.
    let own: Vec<String> = manifest
        .local
        .iter()
        .cloned()
        .chain(installed.iter().filter(|n| !in_vault(n)).cloned())
        .collect();
    if let Some(found) = git_state::read(project, &installed, &own)? {
        issues.extend(git_issues(&found));
    }
    issues.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
    Ok(ListCheck {
        project: project.to_path_buf(),
        list,
        wanted: wanted.len(),
        issues,
    })
}

/// The skill folders of the project. A project without `.agents/skills` has none.
fn installed_names(project: &Path) -> std::io::Result<BTreeSet<String>> {
    let dir = project.join(".agents").join("skills");
    let entries = match fs_err::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(e),
    };
    let mut names = BTreeSet::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(name) = entry.file_name().to_str()
        {
            names.insert(name.to_string());
        }
    }
    Ok(names)
}

/// The git findings as at most two issues: one for what git tracks, one for what it does not hide.
fn git_issues(found: &GitFindings) -> Vec<ListIssue> {
    let mut issues = Vec::new();
    if !found.tracked.is_empty() {
        let files: usize = found.tracked.iter().map(|(_, n)| n).sum();
        let names: Vec<&str> = found.tracked.iter().map(|(s, _)| s.as_str()).collect();
        issues.push(ListIssue {
            kind: ListIssueKind::GitTracks,
            name: SKILLS.to_string(),
            origin: "git",
            message: Some(format!(
                "git tracks {files} files of {} skill folders ({}): the list means they are not tracked, so run `git rm -r --cached .agents/skills`",
                names.len(),
                few(&names)
            )),
        });
    }
    if !found.not_ignored.is_empty() {
        let names: Vec<&str> = found.not_ignored.iter().map(String::as_str).collect();
        issues.push(ListIssue {
            kind: ListIssueKind::NotIgnored,
            name: SKILLS.to_string(),
            origin: "git",
            message: Some(format!(
                "`.gitignore` does not hide {} skill folders ({}): add `.agents/skills/*`, and `!.agents/skills/<name>/` for each local skill",
                names.len(),
                few(&names)
            )),
        });
    }
    issues
}

const SKILLS: &str = ".agents/skills";

/// The first few names, then how many more.
fn few(names: &[&str]) -> String {
    const SHOWN: usize = 4;
    let shown = names
        .iter()
        .take(SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    match names.len().saturating_sub(SHOWN) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}
