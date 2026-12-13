//! Status: how every project stands against the vault. Reads, never writes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::Hint;
use crate::manifest;
use crate::ops::{
    BridgeState, ListIssue, ListIssueKind, Scope, Workspace, check_list, installed, plan_bridges,
    plan_push, plan_sync,
};
use crate::plan::{ChangeKind, PlanError, PlanKind, SkillPlan};
use crate::scan::ScanReport;

/// A skill the project has, whose folder differs from the vault. The counts are files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outdated {
    pub skill: String,
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
}

/// A skill that could not be compared, with the reason and the hint that goes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub skill: String,
    pub message: String,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectStatus {
    pub project: PathBuf,
    pub up_to_date: Vec<String>,
    pub outdated: Vec<Outdated>,
    /// Mandatory skills the project does not have; `push` would install them.
    pub missing_mandatory: Vec<String>,
    /// Installed folders the vault has no skill for; `sync` leaves them alone.
    pub not_in_vault: Vec<String>,
    /// Targets from the vault config whose link to `.agents/skills` does not exist yet; `bridge` makes it.
    pub missing_bridges: Vec<String>,
    /// Skills that could not be compared.
    pub failed: Vec<Problem>,
    /// Things wrong with the project as a whole: a link the vault config asks for is in the way. The
    /// `skill` of a problem here is the name of the target, such as `claude`.
    pub project_problems: Vec<Problem>,
    /// What is wrong with the project's skill list, when it has one (the problems of `check`).
    pub list_issues: Vec<ListIssue>,
    /// The skill list exists and cannot be read or checked.
    pub list_error: Option<Problem>,
}

impl ProjectStatus {
    fn new(project: PathBuf) -> Self {
        Self {
            project,
            up_to_date: Vec::new(),
            outdated: Vec::new(),
            missing_mandatory: Vec::new(),
            not_in_vault: Vec::new(),
            missing_bridges: Vec::new(),
            failed: Vec::new(),
            project_problems: Vec::new(),
            list_issues: Vec::new(),
            list_error: None,
        }
    }

    fn limit_to(&mut self, scope: &Scope) {
        self.up_to_date.retain(|s| scope.keeps(s));
        self.outdated.retain(|o| scope.keeps(&o.skill));
        self.missing_mandatory.retain(|s| scope.keeps(s));
        self.not_in_vault.retain(|s| scope.keeps(s));
        self.failed.retain(|p| scope.keeps(&p.skill));
        self.missing_bridges.clear();
        self.project_problems.clear();
        self.list_issues.clear();
        self.list_error = None;
    }

    /// A mandatory skill that is not installed is already a line of its own (`mandatory, not installed`),
    /// so the same skill is not told a second time as `missing` from the skill list. `check` keeps both
    /// facts in its own report; `status` says each thing once.
    fn drop_list_issues_already_told(&mut self) {
        let told = &self.missing_mandatory;
        self.list_issues
            .retain(|i| !(i.kind == ListIssueKind::Missing && told.contains(&i.name)));
    }

    fn is_empty(&self) -> bool {
        self.up_to_date.is_empty()
            && self.outdated.is_empty()
            && self.missing_mandatory.is_empty()
            && self.not_in_vault.is_empty()
            && self.failed.is_empty()
    }

    /// Whether `sync`, `push` or `install` would change something here, or the skill list is not right. A skill
    /// the vault lacks is no drift: nothing the tool does could fix it.
    pub fn drifts(&self) -> bool {
        !self.outdated.is_empty()
            || !self.missing_mandatory.is_empty()
            || !self.missing_bridges.is_empty()
            || !self.list_issues.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct StatusReport {
    pub projects: Vec<ProjectStatus>,
}

impl StatusReport {
    pub fn drifting(&self) -> usize {
        self.projects.iter().filter(|p| p.drifts()).count()
    }

    pub fn failed(&self) -> usize {
        self.projects
            .iter()
            .map(|p| {
                p.failed.len() + p.project_problems.len() + usize::from(p.list_error.is_some())
            })
            .sum()
    }
}

/// Compares every project with the vault. A mandatory name the vault does not have is a hard error, as
/// it is for `push`.
pub fn status(workspace: &Workspace, report: &ScanReport) -> Result<StatusReport, PlanError> {
    let mut projects: Vec<ProjectStatus> = report
        .skills_dirs
        .iter()
        .map(|dir| ProjectStatus::new(dir.project.clone()))
        .collect();
    let position: HashMap<PathBuf, usize> = projects
        .iter()
        .enumerate()
        .map(|(i, p)| (p.project.clone(), i))
        .collect();

    for entry in plan_sync(workspace, report).entries {
        let Some(status) = at(&position, &mut projects, &entry.target.project) else {
            continue;
        };
        let skill = entry.target.skill;
        match entry.result {
            Ok(plan) if plan.kind == PlanKind::Unchanged => status.up_to_date.push(skill),
            Ok(plan) => status.outdated.push(outdated(skill, &plan)),
            Err(error) => status.failed.push(problem(skill, &error)),
        }
    }
    for entry in plan_push(workspace, report)?.entries {
        let Some(status) = at(&position, &mut projects, &entry.target.project) else {
            continue;
        };
        let skill = entry.target.skill;
        let known = |status: &ProjectStatus| {
            status.up_to_date.contains(&skill)
                || status.outdated.iter().any(|o| o.skill == skill)
                || status.failed.iter().any(|f| f.skill == skill)
        };
        match entry.result {
            Ok(plan) if plan.kind == PlanKind::Create => status.missing_mandatory.push(skill),
            // An installed mandatory skill was compared by the sync plan already.
            Err(error) if !known(status) => status.failed.push(problem(skill, &error)),
            Ok(_) | Err(_) => {}
        }
    }
    for row in installed(report, Some(&workspace.vault)).rows {
        if row.in_vault == Some(false)
            && let Some(status) = at(&position, &mut projects, &row.target.project)
        {
            status.not_in_vault.push(row.target.skill);
        }
    }
    let targets = &workspace.settings.config().targets;
    for bridge in plan_bridges(targets, &report.skills_dirs) {
        let Some(status) = at(&position, &mut projects, &bridge.project) else {
            continue;
        };
        if bridge.state == BridgeState::Missing {
            status.missing_bridges.push(bridge.name.clone());
        } else if let Some((message, hint)) = bridge.problem() {
            status.project_problems.push(Problem {
                skill: bridge.name.clone(),
                message,
                hint: Some(hint),
            });
        }
    }
    let rel = workspace.settings.manifest_path();
    for status in &mut projects {
        read_list(workspace, &rel, status);
        status.drop_list_issues_already_told();
    }
    for status in &mut projects {
        status.missing_bridges.sort();
        status.up_to_date.sort();
        status.outdated.sort_by(|a, b| a.skill.cmp(&b.skill));
        status.missing_mandatory.sort();
        status.not_in_vault.sort();
        status.failed.sort_by(|a, b| a.skill.cmp(&b.skill));
        status
            .project_problems
            .sort_by(|a, b| a.skill.cmp(&b.skill));
    }
    Ok(StatusReport { projects })
}

/// [`status`] limited to a scope. With named skills only those skills are listed, and only projects that
/// have one of them or lack it as a mandatory skill; the links of a project belong to the project, not to a
/// skill, so they are left out then.
pub fn status_scoped(
    workspace: &Workspace,
    report: &ScanReport,
    scope: &Scope,
) -> Result<StatusReport, crate::Error> {
    let mut out = status(workspace, &scope.narrow(report)?)?;
    if scope.skills.is_some() {
        for project in &mut out.projects {
            project.limit_to(scope);
        }
        out.projects.retain(|p| !p.is_empty());
    }
    Ok(out)
}

/// What `check` says about the project's skill list. A list that cannot be read is a problem of the project.
fn read_list(workspace: &Workspace, rel: &Path, status: &mut ProjectStatus) {
    let project = status.project.clone();
    let problem = |message: String, hint: Option<String>| Problem {
        skill: "skill list".to_string(),
        message,
        hint,
    };
    let list = match manifest::load(&project, rel) {
        Ok(Some(list)) => list,
        Ok(None) => return,
        Err(error) => {
            status.list_error = Some(problem(error.to_string(), error.hint()));
            return;
        }
    };
    match check_list(workspace, &project, &list, manifest::path_in(&project, rel)) {
        Ok(check) => status.list_issues = check.issues,
        Err(error) => status.list_error = Some(problem(error.to_string(), None)),
    }
}

fn at<'a>(
    position: &HashMap<PathBuf, usize>,
    projects: &'a mut [ProjectStatus],
    project: &Path,
) -> Option<&'a mut ProjectStatus> {
    position.get(project).and_then(|i| projects.get_mut(*i))
}

fn outdated(skill: String, plan: &SkillPlan) -> Outdated {
    let count =
        |wanted: fn(ChangeKind) -> bool| plan.changes.iter().filter(|c| wanted(c.kind)).count();
    // A folder that goes is counted by the files below it, not once more for itself.
    let removed = plan
        .removed
        .iter()
        .filter(|path| {
            !plan
                .removed
                .iter()
                .any(|other| other != *path && other.starts_with(path))
        })
        .count();
    Outdated {
        skill,
        added: count(|kind| kind == ChangeKind::Added),
        changed: count(|kind| kind != ChangeKind::Added),
        removed,
    }
}

fn problem(skill: String, error: &PlanError) -> Problem {
    Problem {
        skill,
        message: error.to_string(),
        hint: error.hint(),
    }
}
