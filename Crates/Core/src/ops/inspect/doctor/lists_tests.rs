//! `doctor` and the skill lists: an unreadable list is an error, a list left at the old place is named.

use super::tests::{about, healthy, of, run, single};
use crate::ops::*;

const MOVED: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\n";

fn config_with(tree: &crate::testutil::TempTree, extra: &str) {
    let text = format!(
        "root: {}/projects\nmandatory: [coding]\n{extra}",
        tree.path().display()
    );
    tree.write("vault/config.yaml", &text);
}

#[test]
fn a_project_without_a_list_is_not_doctors_to_report() {
    let tree = healthy();

    let report = run(&tree);

    assert!(report.checks.contains(&"skill-lists"));
    assert!(
        of(&report, "skill-lists").is_empty(),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_list_that_does_not_parse_is_an_error_naming_the_file() {
    let tree = healthy();
    config_with(&tree, MOVED);
    tree.write(
        "projects/one/Project_Manag/Docs/Setup/skillmirror.toml",
        "skills = [\n",
    );

    let report = run(&tree);

    let finding = single(&report, "skill-lists");
    assert_eq!(finding.severity, Severity::Error);
    assert!(
        about(
            finding,
            &format!(
                "{}/projects/one/Project_Manag/Docs/Setup/skillmirror.toml",
                tree.path().display()
            )
        ),
        "{:?}",
        finding.subject
    );
}

#[test]
fn a_list_left_at_the_old_place_after_manifest_path_moved_is_a_warning() {
    let tree = healthy();
    config_with(&tree, MOVED);
    tree.write("projects/one/skillmirror.toml", "skills = []\n");

    let report = run(&tree);

    let finding = single(&report, "skill-lists");
    assert_eq!(finding.severity, Severity::Warning);
    assert!(
        finding.message.contains("never read"),
        "{}",
        finding.message
    );
    assert!(
        finding
            .hint
            .as_deref()
            .is_some_and(|h| h.ends_with("Project_Manag/Docs/Setup/skillmirror.toml")),
        "{:?}",
        finding.hint
    );
}

#[test]
fn a_list_at_the_default_place_is_fine_while_manifest_path_is_the_default() {
    let tree = healthy();
    tree.write("projects/one/skillmirror.toml", "skills = []\n");

    let report = run(&tree);

    assert!(
        of(&report, "skill-lists").is_empty(),
        "{:?}",
        report.findings
    );
}

#[test]
fn a_stage_file_left_by_a_killed_write_is_named() {
    let tree = healthy();
    tree.write("projects/one/skillmirror.toml", "skills = []\n");
    tree.write(
        "projects/one/.skillmirror.toml.stage-20261212-1-70852-0",
        "half",
    );

    let report = run(&tree);

    let finding = single(&report, "skill-lists");
    assert_eq!(finding.severity, Severity::Warning);
    assert!(
        finding.message.contains("interrupted write"),
        "{}",
        finding.message
    );
}
