use crate::manifest::{Manifest, ManifestError};
use crate::ops::Selection;
use crate::ops::skill_list::edit::*;

fn list() -> Manifest {
    Manifest {
        skills: vec!["fuma".into()],
        groups: vec!["web".into()],
        local: vec!["mine".into()],
        ..Manifest::default()
    }
}

fn names(skills: &[&str], groups: &[&str], profiles: &[&str]) -> Selection {
    let own = |list: &[&str]| list.iter().map(|s| (*s).to_string()).collect();
    Selection {
        skills: own(skills),
        groups: own(groups),
        profiles: own(profiles),
    }
}

#[test]
fn add_appends_only_what_the_list_does_not_hold() {
    let (next, added) = add_to_list(
        &list(),
        &names(&["fuma", "search"], &["web", "web/seo"], &["docs"]),
    )
    .unwrap();
    assert_eq!(next.skills, ["fuma", "search"]);
    assert_eq!(next.groups, ["web", "web/seo"]);
    assert_eq!(next.profiles, ["docs"]);
    assert_eq!(added.skills, ["search"]);
    assert_eq!(added.groups, ["web/seo"]);
    assert_eq!(added.profiles, ["docs"]);
}

#[test]
fn adding_twice_changes_nothing_the_second_time() {
    let (once, _) = add_to_list(&list(), &names(&["search"], &[], &[])).unwrap();
    let (twice, added) = add_to_list(&once, &names(&["search"], &[], &[])).unwrap();
    assert_eq!(once, twice);
    assert!(added.is_empty());
}

#[test]
fn a_local_skill_cannot_be_added_from_the_vault() {
    let error = add_to_list(&list(), &names(&["mine"], &[], &[])).unwrap_err();
    assert!(matches!(error, ManifestError::IsLocal { .. }));
    assert!(error.to_string().contains("\"mine\" is a local skill"));
}

#[test]
fn remove_says_where_the_name_was() {
    let (next, how) = remove_from_list(&list(), "fuma");
    assert_eq!((next.skills.len(), how), (0, Removed::FromSkills));
    let (next, how) = remove_from_list(&list(), "mine");
    assert_eq!((next.local.len(), how), (0, Removed::FromLocal));
    let (next, how) = remove_from_list(&list(), "other");
    assert_eq!((next, how), (list(), Removed::NotListed));
}
