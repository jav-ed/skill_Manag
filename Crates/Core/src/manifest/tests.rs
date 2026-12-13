use std::path::Path;

use super::*;
use crate::testutil::TempTree;

const REL: &str = "Project_Manag/Docs/Setup/skillmirror.toml";

fn rel() -> &'static Path {
    Path::new(REL)
}

fn sample() -> Manifest {
    Manifest {
        profiles: vec!["docs-site".into()],
        groups: vec!["web/seo".into()],
        skills: vec!["fuma".into(), "web-comp-tools".into()],
        local: vec!["tanstack-cli".into()],
    }
}

#[test]
fn a_missing_file_is_no_list_not_an_error() {
    let tree = TempTree::new();
    assert_eq!(load(tree.path(), rel()).unwrap(), None);
}

#[test]
fn a_new_file_is_created_with_its_folders_and_reads_back() {
    let tree = TempTree::new();
    assert_eq!(save(tree.path(), rel(), &sample()).unwrap(), Saved::Created);
    assert_eq!(load(tree.path(), rel()).unwrap(), Some(sample()));
    let text = tree.read(REL);
    assert!(text.starts_with("# Skills this project needs."));
    assert!(text.contains("skills = [\"fuma\", \"web-comp-tools\"]"));
}

#[test]
fn saving_the_same_list_again_changes_nothing() {
    let tree = TempTree::new();
    save(tree.path(), rel(), &sample()).unwrap();
    let before = tree.read(REL);
    assert_eq!(
        save(tree.path(), rel(), &sample()).unwrap(),
        Saved::Unchanged
    );
    assert_eq!(tree.read(REL), before);
}

#[test]
fn an_edit_keeps_the_comments_and_the_order_of_a_file_written_by_hand() {
    let tree = TempTree::new();
    tree.write(
        REL,
        "# mine: what we need\nskills = [\"fuma\"] # the docs framework\n\n# keep\nprofiles = []\n",
    );
    let mut manifest = load(tree.path(), rel()).unwrap().unwrap();
    manifest.skills.push("search".into());
    manifest.local.push("only-here".into());
    assert_eq!(save(tree.path(), rel(), &manifest).unwrap(), Saved::Updated);
    let text = tree.read(REL);
    assert!(text.starts_with("# mine: what we need\n"));
    assert!(text.contains("skills = [\"fuma\", \"search\"] # the docs framework"));
    assert!(text.contains("# keep\nprofiles = []"));
    assert!(text.contains("local = [\"only-here\"]"));
    assert_eq!(load(tree.path(), rel()).unwrap(), Some(manifest));
}

#[test]
fn an_unknown_key_is_a_hard_error_that_names_it() {
    let tree = TempTree::new();
    tree.write(REL, "skils = [\"fuma\"]\n");
    let error = load(tree.path(), rel()).unwrap_err().to_string();
    assert!(error.contains("unknown key `skils`"), "{error}");
}

#[test]
fn a_wrong_type_is_a_hard_error_that_names_the_key() {
    let tree = TempTree::new();
    tree.write(REL, "skills = \"fuma\"\n");
    let error = load(tree.path(), rel()).unwrap_err().to_string();
    assert!(error.contains("`skills` must be a list"), "{error}");
    tree.write(REL, "skills = [1]\n");
    assert!(load(tree.path(), rel()).is_err());
}

#[test]
fn bad_names_repeats_and_a_skill_that_is_both_fetched_and_local_are_refused() {
    let tree = TempTree::new();
    for (text, wanted) in [
        ("skills = [\"a/b\"]\n", "not a plain name"),
        ("skills = [\".hidden\"]\n", "not a plain name"),
        ("skills = [\"x\", \"x\"]\n", "twice"),
        ("groups = [\"../up\"]\n", "not a vault folder path"),
        ("skills = [\"x\"]\nlocal = [\"x\"]\n", "not both"),
    ] {
        tree.write(REL, text);
        let error = load(tree.path(), rel()).unwrap_err().to_string();
        assert!(error.contains(wanted), "{text}: {error}");
    }
}

#[test]
fn text_that_is_not_toml_is_a_hard_error() {
    let tree = TempTree::new();
    tree.write(REL, "skills = [\n");
    assert!(
        load(tree.path(), rel())
            .unwrap_err()
            .to_string()
            .contains("not valid TOML")
    );
}

#[test]
fn a_link_in_the_path_is_refused_for_reading_and_writing_and_nothing_is_written() {
    let tree = TempTree::new();
    let outside = TempTree::new();
    std::fs::create_dir_all(tree.path().join("Project_Manag")).unwrap();
    std::os::unix::fs::symlink(outside.path(), tree.path().join("Project_Manag/Docs")).unwrap();
    assert!(matches!(
        load(tree.path(), rel()),
        Err(ManifestError::Link { .. })
    ));
    assert!(matches!(
        save(tree.path(), rel(), &sample()),
        Err(ManifestError::Link { .. })
    ));
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn a_folder_where_the_file_belongs_is_refused() {
    let tree = TempTree::new();
    std::fs::create_dir_all(tree.path().join(REL)).unwrap();
    assert!(matches!(
        load(tree.path(), rel()),
        Err(ManifestError::NotAFile { .. })
    ));
}

#[test]
fn an_invalid_manifest_is_not_written() {
    let tree = TempTree::new();
    let mut manifest = sample();
    manifest.skills.push("tanstack-cli".into());
    assert!(save(tree.path(), rel(), &manifest).is_err());
    assert!(!tree.path().join(REL).exists());
}

#[test]
fn the_mode_of_an_existing_file_stays() {
    use std::os::unix::fs::PermissionsExt;
    let tree = TempTree::new();
    let path = tree.write(REL, "skills = []\n");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let mut manifest = Manifest::default();
    manifest.skills.push("fuma".into());
    save(tree.path(), rel(), &manifest).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}
