//! `config manifest-path` sets where every project keeps its skill list, `config show` says where it is, and
//! `doctor` names a list that the new place leaves behind.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use common::{json_of, skillmirror};
use predicates::prelude::*;
use predicates::str::contains;
use skillmirror_testkit::World;

const NEW: &str = "Project_Manag/Docs/Setup/skillmirror.toml";

fn config_text(world: &World) -> String {
    std::fs::read_to_string(world.vault().join("config.yaml")).unwrap()
}

#[test]
fn show_names_the_default_and_then_the_set_path() {
    let world = World::standard();
    world.vault_config(&["coding"]).commit_vault();
    skillmirror(&world)
        .args(["config", "show"])
        .assert()
        .success()
        .stdout(contains("manifest_path").and(contains("skillmirror.toml  (default)")));

    skillmirror(&world)
        .args(["config", "manifest-path", NEW])
        .assert()
        .success()
        .stdout(contains("Set manifest_path"))
        .stderr(contains("not moved"));
    assert!(config_text(&world).contains(&format!("manifest_path: \"{NEW}\"")));

    let mut show = skillmirror(&world);
    show.args(["config", "show", "--json"]);
    let document = json_of(&mut show);
    assert_eq!(document["manifest_path"], NEW);
    assert_eq!(document["manifest_path_is_default"], false);
}

#[test]
fn a_dry_run_changes_nothing_and_the_same_value_says_so() {
    let world = World::standard();
    world.vault_config(&["coding"]).commit_vault();
    let before = config_text(&world);
    skillmirror(&world)
        .args(["config", "manifest-path", NEW, "--dry-run"])
        .assert()
        .success()
        .stdout(contains("Would set manifest_path"));
    assert_eq!(config_text(&world), before);

    skillmirror(&world)
        .args(["config", "manifest-path", NEW])
        .assert()
        .success();
    skillmirror(&world)
        .args(["config", "manifest-path", NEW])
        .assert()
        .success()
        .stdout(contains("already"));
}

#[test]
fn a_path_that_cannot_work_is_a_usage_error_and_nothing_is_written() {
    let world = World::standard();
    world.vault_config(&["coding"]).commit_vault();
    let before = config_text(&world);
    for bad in [
        "../up.toml",
        "/abs/list.toml",
        "list.json",
        ".agents/list.toml",
    ] {
        skillmirror(&world)
            .args(["config", "manifest-path", bad])
            .assert()
            .code(2)
            .stderr(contains("manifest_path"));
        // A dry run checks the path as well.
        skillmirror(&world)
            .args(["config", "manifest-path", bad, "--dry-run"])
            .assert()
            .code(2);
    }
    assert_eq!(config_text(&world), before);
}

#[test]
fn doctor_names_the_list_the_new_place_leaves_behind_and_the_moved_one_is_clean() {
    let world = World::standard();
    world.vault_config(&["coding"]).commit_vault();
    world.project_file("one/skillmirror.toml", "skills = []\n");
    skillmirror(&world)
        .args(["config", "manifest-path", NEW])
        .assert()
        .success();

    let output = skillmirror(&world).arg("doctor").output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("never read"), "{text}");

    std::fs::rename(world.root().join("one/skillmirror.toml"), {
        let target = world.root().join("one").join(NEW);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        target
    })
    .unwrap();
    let output = skillmirror(&world).arg("doctor").output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains("never read"), "{text}");
}
