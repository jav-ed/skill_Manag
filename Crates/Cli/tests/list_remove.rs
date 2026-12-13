//! `remove` takes skills out of the project and their names out of the list.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use common::{json_of, skillmirror};
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";
const CONFIG: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\nprofiles:\n  websites:\n    groups: [web]\n";

/// A managed project `fresh` with the skills of its list installed.
fn world(list: &str) -> World {
    let world = World::standard();
    world
        .vault_file("web/seo/SKILL.md", "seo v1")
        .vault_file("other/extra-one/SKILL.md", "extra v1")
        .vault_config_with(&["coding", "tmux"], CONFIG)
        .commit_vault();
    world.project_file(&format!("fresh/{LIST}"), list);
    skillmirror(&world)
        .args(["install", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success();
    world
}

fn remove(world: &World, name: &str) -> assert_cmd::Command {
    let mut cmd = skillmirror(world);
    cmd.args(["remove", name, "--yes", "--project"])
        .arg(world.root().join("fresh"));
    cmd
}

fn list_text(world: &World) -> String {
    world.read(&format!("projects/fresh/{LIST}"))
}

#[test]
fn remove_takes_the_skill_and_its_name_and_says_alhamdulillah() {
    let world = world("# mine\nskills = [\"seo\", \"tmux\"]\n");
    remove(&world, "seo")
        .assert()
        .success()
        .stdout(contains("Skill list"))
        .stdout(contains("- skill seo"))
        .stdout(contains("Alhamdulillah, the skill list is up to date."));
    assert!(!world.exists("projects/fresh/.agents/skills/seo"));
    let text = list_text(&world);
    assert!(text.starts_with("# mine\n"), "{text}");
    assert!(text.contains("skills = [\"tmux\"]"), "{text}");
}

#[test]
fn a_skill_the_list_names_and_the_project_lacks_is_cleaned_out_of_the_list_only() {
    let world = world("skills = [\"seo\"]\n");
    std::fs::remove_dir_all(world.root().join("fresh/.agents/skills/seo")).unwrap();
    remove(&world, "seo")
        .assert()
        .success()
        .stdout(contains("- skill seo"));
    assert!(list_text(&world).contains("skills = []"));
}

#[test]
fn a_skill_that_is_neither_installed_nor_listed_is_a_hard_error() {
    let world = world("skills = [\"seo\"]\n");
    remove(&world, "nope")
        .assert()
        .code(3)
        .stderr(contains("is not an installed skill folder"));
    assert!(list_text(&world).contains("seo"));
}

#[test]
fn a_skill_that_a_group_still_asks_for_is_removed_and_the_command_says_install_brings_it_back() {
    let world = world("groups = [\"web\"]\n");
    remove(&world, "seo")
        .assert()
        .success()
        .stdout(contains("still asked for"))
        .stdout(contains("skillmirror install"));
    assert!(!world.exists("projects/fresh/.agents/skills/seo"));
    assert!(list_text(&world).contains("groups = [\"web\"]"));
}

#[test]
fn a_local_skill_is_taken_out_of_local() {
    let world = world("skills = [\"seo\"]\nlocal = [\"mine\"]\n");
    world.project_file("fresh/.agents/skills/mine/SKILL.md", "mine");
    remove(&world, "mine")
        .assert()
        .success()
        .stdout(contains("- local skill mine"));
    assert!(list_text(&world).contains("local = []"));
    assert!(!world.exists("projects/fresh/.agents/skills/mine"));
}

#[test]
fn a_dry_run_shows_both_and_writes_nothing() {
    let world = world("skills = [\"seo\"]\n");
    let before = list_text(&world);
    skillmirror(&world)
        .args(["remove", "seo", "--dry-run", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success()
        .stdout(contains("would remove from"))
        .stdout(contains("- skill seo"));
    assert_eq!(list_text(&world), before);
    assert!(world.exists("projects/fresh/.agents/skills/seo/SKILL.md"));
}

#[test]
fn undo_brings_back_the_folder_and_the_name_together() {
    let world = world("# keep\nskills = [\"seo\"]\n");
    remove(&world, "seo").assert().success();
    skillmirror(&world)
        .args(["undo", "--yes"])
        .assert()
        .success();
    assert_eq!(list_text(&world), "# keep\nskills = [\"seo\"]\n");
    assert!(world.exists("projects/fresh/.agents/skills/seo/SKILL.md"));
}

#[test]
fn a_project_without_a_list_is_removed_from_as_before_with_no_list_section() {
    let world = world("skills = []\n");
    skillmirror(&world)
        .args(["remove", "astro", "--yes", "--project"])
        .arg(world.root().join("one"))
        .assert()
        .success()
        .stdout(contains("Skill list").not());
    assert!(!world.exists("projects/one/.agents/skills/astro"));
}

#[test]
fn json_carries_the_lists() {
    let world = world("skills = [\"seo\"]\n");
    let json = json_of(remove(&world, "seo").arg("--json"));
    assert_eq!(json["lists"][0]["state"], "done");
    assert_eq!(json["lists"][0]["removed"][0], "skill seo");
}

#[test]
fn several_names_are_one_run_one_list_write_and_one_undo() {
    let world = world("skills = [\"seo\", \"extra-one\"]\n");
    skillmirror(&world)
        .args(["remove", "seo", "extra-one", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success()
        .stdout(contains("- skill seo"))
        .stdout(contains("- skill extra-one"));
    assert!(!world.exists("projects/fresh/.agents/skills/seo"));
    assert!(!world.exists("projects/fresh/.agents/skills/extra-one"));
    assert!(list_text(&world).contains("skills = []"));
    // One run: one undo brings back both folders and the list.
    skillmirror(&world)
        .args(["undo", "--yes"])
        .assert()
        .success();
    assert!(world.exists("projects/fresh/.agents/skills/seo"));
    assert!(world.exists("projects/fresh/.agents/skills/extra-one"));
    assert!(list_text(&world).contains("\"seo\", \"extra-one\""));
}

#[test]
fn one_name_that_is_not_installed_stops_the_whole_command_before_anything_is_removed() {
    let world = world("skills = [\"seo\", \"extra-one\"]\n");
    skillmirror(&world)
        .args(["remove", "seo", "nosuch", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .code(3)
        .stderr(contains("nosuch"));
    assert!(world.exists("projects/fresh/.agents/skills/seo"));
    assert!(list_text(&world).contains("\"seo\", \"extra-one\""));
}

#[test]
fn a_skill_nobody_asks_for_gets_no_warning() {
    let world = world("skills = [\"seo\", \"extra-one\"]\n");
    // extra-one is dropped from the list by hand first, so nothing names it any more
    world.project_file(&format!("fresh/{LIST}"), "skills = [\"seo\"]\n");
    remove(&world, "extra-one")
        .assert()
        .success()
        .stdout(contains("still asked for").not());
}
