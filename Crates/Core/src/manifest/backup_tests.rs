//! The list file inside a backup run: what the run changed can be undone, and a failed backup leaves the file.

use std::path::Path;

use super::*;
use crate::backup::{Backups, Filter, RunKind, Undone, undo};
use crate::events::ignore_events;
use crate::testutil::TempTree;

const REL: &str = "Project_Manag/Docs/Setup/skillmirror.toml";

fn rel() -> &'static Path {
    Path::new(REL)
}

fn list(skills: &[&str]) -> Manifest {
    Manifest {
        skills: skills.iter().map(|s| (*s).to_string()).collect(),
        ..Manifest::default()
    }
}

fn store(tree: &TempTree) -> Backups {
    Backups::at(tree.path().join("backups"))
}

#[test]
fn undoing_a_created_list_removes_it_and_a_second_undo_makes_it_again() {
    let tree = TempTree::new();
    let project = tree.path().join("proj");
    let backups = store(&tree);
    let run = backups.begin(RunKind::Init).unwrap();
    assert_eq!(
        save_in_run(&project, rel(), &list(&["fuma"]), &run, 0).unwrap(),
        Saved::Created
    );
    run.finish(&backups);
    assert!(project.join(REL).is_file());

    let report = undo(&backups, None, &Filter::default(), false, &ignore_events).unwrap();
    assert!(matches!(report.entries[0].result, Ok(Undone::Removed)));
    assert!(!project.join(REL).exists());

    undo(&backups, None, &Filter::default(), false, &ignore_events).unwrap();
    assert_eq!(load(&project, rel()).unwrap(), Some(list(&["fuma"])));
}

#[test]
fn undoing_an_update_brings_back_the_old_text_comments_included() {
    let tree = TempTree::new();
    let project = tree.path().join("proj");
    let old = "# mine\nskills = [\"fuma\"]\n";
    std::fs::create_dir_all(project.join("Project_Manag/Docs/Setup")).unwrap();
    std::fs::write(project.join(REL), old).unwrap();
    let backups = store(&tree);
    let run = backups.begin(RunKind::Add).unwrap();
    assert_eq!(
        save_in_run(&project, rel(), &list(&["fuma", "search"]), &run, 3).unwrap(),
        Saved::Updated
    );
    run.finish(&backups);
    assert!(
        std::fs::read_to_string(project.join(REL))
            .unwrap()
            .contains("search")
    );

    let report = undo(&backups, None, &Filter::default(), false, &ignore_events).unwrap();
    assert!(matches!(report.entries[0].result, Ok(Undone::Restored)));
    assert_eq!(std::fs::read_to_string(project.join(REL)).unwrap(), old);
    no_stage_files(&project.join("Project_Manag/Docs/Setup"));
}

#[test]
fn a_list_that_already_says_it_writes_and_stores_nothing() {
    let tree = TempTree::new();
    let project = tree.path().join("proj");
    save(&project, rel(), &list(&["fuma"])).unwrap();
    let backups = store(&tree);
    let run = backups.begin(RunKind::Add).unwrap();
    assert_eq!(
        save_in_run(&project, rel(), &list(&["fuma"]), &run, 0).unwrap(),
        Saved::Unchanged
    );
    assert_eq!(run.finish(&backups).stored, 0);
}

#[test]
fn a_backup_that_cannot_be_made_leaves_the_old_file_untouched() {
    let tree = TempTree::new();
    let project = tree.path().join("proj");
    let old = "skills = [\"fuma\"]\n";
    std::fs::create_dir_all(project.join("Project_Manag/Docs/Setup")).unwrap();
    std::fs::write(project.join(REL), old).unwrap();
    // A plain file where the store's folder must be makes every backup fail.
    let blocked = tree.path().join("backups");
    std::fs::write(&blocked, "in the way").unwrap();
    let backups = Backups::at(blocked);
    let run = backups.begin(RunKind::Add).unwrap();
    assert!(save_in_run(&project, rel(), &list(&["fuma", "search"]), &run, 0).is_err());
    assert_eq!(std::fs::read_to_string(project.join(REL)).unwrap(), old);
    no_stage_files(&project.join("Project_Manag/Docs/Setup"));
}

fn no_stage_files(dir: &Path) {
    let leftovers: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".stage-") || name.contains(".trash-"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}
