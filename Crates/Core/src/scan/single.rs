//! The scan of one named project: no walk over the root, so a machine whose root is not the one in the vault
//! config can still look at the project it stands in.

use std::path::Path;

use super::walk::{AGENTS_DIR, SKILLS_DIR, ScanReport, SkillsDir};

/// A report with the one project at `project`. It has a skills directory, or it is a fresh clone that only
/// has its skill list (`list_exists`), which `install` makes the skills for. Anything else is not a project.
pub fn project_report(project: &Path, list_exists: bool) -> Option<ScanReport> {
    let dir = project.join(AGENTS_DIR).join(SKILLS_DIR);
    let present = fs_err::symlink_metadata(&dir).is_ok();
    if !present && !list_exists {
        return None;
    }
    Some(ScanReport {
        skills_dirs: vec![SkillsDir {
            project: project.to_path_buf(),
            dir,
            present,
        }],
        issues: Vec::new(),
    })
}
