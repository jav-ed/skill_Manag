//! What git says about the skill folders of a project that has a list. The list means the skills are not
//! tracked: git must not hold their files (except the folders of `local` skills) and `.gitignore` must hide them.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

const SKILLS: &str = ".agents/skills";

/// Where a project is not yet in the state its list asks for.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct GitFindings {
    /// Skill folders whose files git tracks, with how many files.
    pub(super) tracked: Vec<(String, usize)>,
    /// Installed skill folders that `.gitignore` does not hide.
    pub(super) not_ignored: Vec<String>,
}

/// `None` when `project` is not in a git repository. `local` skills are left out: they belong in git.
pub(super) fn read(
    project: &Path,
    installed: &BTreeSet<String>,
    local: &[String],
) -> std::io::Result<Option<GitFindings>> {
    let Some(files) = tracked_files(project)? else {
        return Ok(None);
    };
    let mut per_skill: BTreeMap<String, usize> = BTreeMap::new();
    for file in files.split('\0').filter(|f| !f.is_empty()) {
        let skill = file
            .strip_prefix(SKILLS)
            .and_then(|rest| rest.strip_prefix('/'))
            .and_then(|rest| rest.split('/').next());
        if let Some(skill) = skill
            && !local.iter().any(|l| l == skill)
        {
            *per_skill.entry(skill.to_string()).or_default() += 1;
        }
    }
    let wanted_hidden: Vec<&String> = installed.iter().filter(|s| !local.contains(s)).collect();
    let ignored = ignored_among(project, &wanted_hidden)?;
    Ok(Some(GitFindings {
        tracked: per_skill.into_iter().collect(),
        not_ignored: wanted_hidden
            .into_iter()
            .filter(|s| !ignored.contains(s.as_str()))
            .cloned()
            .collect(),
    }))
}

/// The tracked files below `.agents/skills`, NUL separated; `None` outside a repository.
fn tracked_files(project: &Path) -> std::io::Result<Option<String>> {
    let out = crate::git::command()
        .env("GIT_LITERAL_PATHSPECS", "1")
        .arg("-C")
        .arg(project)
        .args(["ls-files", "-z", "--", SKILLS])
        .output()?;
    if out.status.success() {
        return Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned()));
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.contains("not a git repository") {
        return Ok(None);
    }
    Err(std::io::Error::other(format!(
        "git ls-files failed in {}: {}",
        project.display(),
        stderr.trim()
    )))
}

/// Which of the skill folders `.gitignore` hides, whether or not git tracks them.
fn ignored_among(project: &Path, names: &[&String]) -> std::io::Result<BTreeSet<String>> {
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    // `check-ignore` takes paths, not pathspecs, and refuses literal-pathspec mode.
    let mut child = crate::git::command()
        .arg("-C")
        .arg(project)
        .args(["check-ignore", "--no-index", "-z", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = Vec::new();
    for name in names {
        input.extend_from_slice(format!("{SKILLS}/{name}").as_bytes());
        input.push(0);
    }
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&input)?;
    }
    let out = child.wait_with_output()?;
    // 0: something is ignored, 1: nothing is; anything else is a failure.
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err(std::io::Error::other(format!(
            "git check-ignore failed in {}: {}",
            project.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter_map(|path| path.strip_prefix(SKILLS)?.strip_prefix('/'))
        .map(str::to_string)
        .collect())
}
