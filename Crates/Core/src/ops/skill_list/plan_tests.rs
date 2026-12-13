//! A list edit is written only over the file it was worked out from: an edit made in between is never lost.

use std::path::Path;

use crate::backup::{Backups, RunKind};
use crate::manifest::ManifestError;
use crate::ops::{ListEdit, Selection};
use crate::testutil::TempTree;

const REL: &str = "skillmirror.toml";

fn named(names: &[&str]) -> Selection {
    Selection {
        skills: names.iter().map(|n| (*n).to_string()).collect(),
        ..Selection::default()
    }
}

fn write(tree: &TempTree, edit: &ListEdit) -> Result<(), ManifestError> {
    let backups = Backups::at(tree.path().join("backups"));
    let run = backups.begin(RunKind::Add).unwrap();
    edit.write(&run, 0).map(|_| ())
}

#[test]
fn an_edit_made_between_the_plan_and_the_write_stops_the_write_and_stays() {
    let tree = TempTree::new();
    tree.write("proj/skillmirror.toml", "skills = [\"astro\"]\n");
    let project = tree.path().join("proj");
    let edit = ListEdit::for_add(&project, Path::new(REL), &named(&["tmux"]))
        .unwrap()
        .unwrap();

    // The owner adds a name by hand while the question is open.
    let theirs = "skills = [\"astro\", \"seo\"]\n";
    tree.write("proj/skillmirror.toml", theirs);

    let error = write(&tree, &edit).unwrap_err();
    assert!(matches!(error, ManifestError::Changed { .. }), "{error}");
    assert_eq!(tree.read("proj/skillmirror.toml"), theirs);
}

#[test]
fn a_same_size_edit_is_seen_too_and_an_untouched_file_is_written() {
    let tree = TempTree::new();
    tree.write("proj/skillmirror.toml", "skills = [\"astro\"]\n");
    let project = tree.path().join("proj");
    let edit = ListEdit::for_add(&project, Path::new(REL), &named(&["tmux"]))
        .unwrap()
        .unwrap();
    tree.write("proj/skillmirror.toml", "skills = [\"astrp\"]\n");
    assert!(write(&tree, &edit).is_err());

    tree.write("proj/skillmirror.toml", "skills = [\"astro\"]\n");
    write(&tree, &edit).unwrap();
    assert!(tree.read("proj/skillmirror.toml").contains("tmux"));
}

#[test]
fn a_list_that_appears_before_the_first_write_is_not_overwritten() {
    let tree = TempTree::new();
    let project = tree.path().join("proj");
    std::fs::create_dir_all(&project).unwrap();
    let edit = ListEdit::for_init(&project, Path::new(REL), &named(&["tmux"])).unwrap();
    tree.write("proj/skillmirror.toml", "skills = [\"theirs\"]\n");

    assert!(matches!(
        write(&tree, &edit),
        Err(ManifestError::Changed { .. })
    ));
    assert_eq!(
        tree.read("proj/skillmirror.toml"),
        "skills = [\"theirs\"]\n"
    );
}

#[test]
fn a_remove_checks_the_file_as_well() {
    let tree = TempTree::new();
    tree.write("proj/skillmirror.toml", "skills = [\"astro\", \"tmux\"]\n");
    let project = tree.path().join("proj");
    let (edit, has_list) =
        ListEdit::for_remove(&project, Path::new(REL), &["tmux".to_string()]).unwrap();
    assert!(has_list);
    tree.write(
        "proj/skillmirror.toml",
        "skills = [\"astro\", \"tmux\", \"seo\"]\n",
    );

    assert!(write(&tree, &edit.unwrap()).is_err());
    assert!(tree.read("proj/skillmirror.toml").contains("seo"));
}
