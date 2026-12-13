//! Finding a project by its skill list.

use std::path::PathBuf;

use super::*;
use crate::testutil::TempTree;

fn dirs_of(tree: &TempTree, options: &ScanOptions) -> Vec<String> {
    let report = scan(tree.path(), options).unwrap();
    report
        .skills_dirs
        .iter()
        .map(|d| {
            d.dir
                .strip_prefix(tree.path())
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn skill(tree: &TempTree, project: &str, name: &str) {
    tree.write(&format!("{project}/.agents/skills/{name}/SKILL.md"), "x");
}

fn listing(manifest: &str) -> ScanOptions {
    ScanOptions {
        manifest_path: Some(PathBuf::from(manifest)),
        ..ScanOptions::default()
    }
}

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";

#[test]
fn a_project_with_only_its_list_is_found_and_has_no_skills_folder_yet() {
    let tree = TempTree::new();
    tree.write(&format!("fresh/{LIST}"), "skills = []\n");
    let report = scan(tree.path(), &listing(LIST)).unwrap();
    assert_eq!(report.skills_dirs.len(), 1);
    let dir = &report.skills_dirs[0];
    assert_eq!(dir.project, tree.path().join("fresh"));
    assert_eq!(dir.dir, tree.path().join("fresh/.agents/skills"));
    assert!(!dir.present);
    // It holds no skill, and that is no problem.
    let set = all_targets(&report.skills_dirs);
    assert!(
        set.targets.is_empty() && set.issues.is_empty(),
        "{:?}",
        set.issues
    );
}

#[test]
fn a_list_in_the_project_root_is_found_by_its_file_name() {
    let tree = TempTree::new();
    tree.write("fresh/skillmirror.toml", "skills = []\n");
    let found = dirs_of(&tree, &listing("skillmirror.toml"));
    assert_eq!(found, ["fresh/.agents/skills"]);
}

#[test]
fn a_project_with_skills_and_a_list_is_found_once_and_has_its_folder() {
    let tree = TempTree::new();
    skill(&tree, "both", "coding");
    tree.write(&format!("both/{LIST}"), "skills = []\n");
    let report = scan(tree.path(), &listing(LIST)).unwrap();
    assert_eq!(report.skills_dirs.len(), 1);
    assert!(report.skills_dirs[0].present);
}

#[test]
fn a_folder_that_only_looks_like_the_start_of_the_path_is_no_project() {
    let tree = TempTree::new();
    tree.write("other/Project_Manag/Docs/notes.md", "x");
    tree.write("other/skillmirror.toml.bak", "x");
    assert_eq!(dirs_of(&tree, &listing(LIST)), Vec::<String>::new());
    assert_eq!(
        dirs_of(&tree, &listing("skillmirror.toml")),
        Vec::<String>::new()
    );
}

#[test]
fn without_the_option_a_list_is_not_looked_for() {
    let tree = TempTree::new();
    tree.write(&format!("fresh/{LIST}"), "skills = []\n");
    assert_eq!(
        dirs_of(&tree, &ScanOptions::default()),
        Vec::<String>::new()
    );
}

#[test]
fn a_list_in_an_excluded_folder_is_not_found() {
    let tree = TempTree::new();
    tree.write(&format!("Repos/clone/{LIST}"), "skills = []\n");
    let options = ScanOptions {
        exclude_dirs: vec!["Repos".to_string()],
        ..listing(LIST)
    };
    assert_eq!(dirs_of(&tree, &options), Vec::<String>::new());
}

#[test]
fn push_never_makes_a_skills_folder_in_a_project_that_has_none() {
    let tree = TempTree::new();
    tree.write(&format!("fresh/{LIST}"), "skills = []\n");
    skill(&tree, "old", "coding");
    let report = scan(tree.path(), &listing(LIST)).unwrap();
    let targets = push_targets(&report.skills_dirs, &["coding".to_string()]);
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].project, tree.path().join("old"));
}
