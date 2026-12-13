//! The skill lists of the projects: each one must read, and one left at the default place after
//! `manifest_path` moved is named. A project with no list at all is `check`'s and `status`'s to report.

use std::path::Path;

use super::{Report, Severity};
use crate::Hint;
use crate::config::{DEFAULT_MANIFEST_PATH, Settings};
use crate::manifest;
use crate::scan::SkillsDir;

pub(super) fn check(report: &mut Report, settings: &Settings, dirs: &[SkillsDir]) {
    report.ran("skill-lists");
    let rel = settings.manifest_path();
    for dir in dirs {
        let file = manifest::path_in(&dir.project, &rel);
        stage_files(report, &file);
        match manifest::load(&dir.project, &rel) {
            Ok(Some(_)) => {}
            Ok(None) => left_behind(report, &dir.project, &rel),
            Err(error) => report.add(
                Severity::Error,
                "skill-lists",
                Some(file.display().to_string()),
                error.to_string(),
                error.hint(),
            ),
        }
    }
}

/// A list at the default place while `manifest_path` points elsewhere: the tool will never read it.
fn left_behind(report: &mut Report, project: &Path, rel: &Path) {
    if rel == Path::new(DEFAULT_MANIFEST_PATH) {
        return;
    }
    let old = project.join(DEFAULT_MANIFEST_PATH);
    if !old.is_file() {
        return;
    }
    report.add(
        Severity::Warning,
        "skill-lists",
        Some(old.display().to_string()),
        format!(
            "a skill list lies here, but manifest_path is {}: this file is never read",
            rel.display()
        ),
        Some(format!("move it to {}", project.join(rel).display())),
    );
}

/// A write builds the list beside its place, in `.<name>.stage-<run>-<slot>`; a run that was killed leaves
/// that file behind. A write still going shows the same name for a moment, so the message says both.
fn stage_files(report: &mut Report, file: &Path) {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return;
    };
    let prefix = format!(".{}.stage-", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            report.add(
                Severity::Warning,
                "skill-lists",
                Some(entry.path().display().to_string()),
                "left over from an interrupted write of the skill list (or a write that is still going)",
                Some("remove it by hand when no skillmirror runs".to_string()),
            );
        }
    }
}
