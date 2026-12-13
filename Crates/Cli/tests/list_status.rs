//! A project that has a skill list is found by it, even before it has any skill (a fresh clone), and `status`
//! says what is wrong with the list.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use common::{json_of, skillmirror};
use predicates::prelude::*;
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";
const CONFIG: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\n";

fn world(list: &str) -> World {
    let world = World::standard();
    world.vault_config_with(&["coding"], CONFIG).commit_vault();
    world.project_file(&format!("fresh/{LIST}"), list);
    world
}

fn fresh_status(world: &World) -> serde_json::Value {
    let mut cmd = skillmirror(world);
    cmd.args(["status", "--json"]);
    let document = json_of(&mut cmd);
    let projects = document["projects"].as_array().unwrap();
    projects
        .iter()
        .find(|p| p["project"].as_str().unwrap().ends_with("/fresh"))
        .unwrap_or_else(|| panic!("fresh is not listed: {document}"))
        .clone()
}

#[test]
fn a_fresh_clone_is_found_by_its_list_and_the_list_says_what_install_will_make() {
    let world = world("skills = []\n");
    let project = fresh_status(&world);
    assert_eq!(project["status"], "drift");
    // `push` never makes a skills folder, so the mandatory skills show up through the list: `install` makes them.
    assert_eq!(project["list_issues"][0]["kind"], "missing");
    assert_eq!(project["list_issues"][0]["name"], "coding");
}

#[test]
fn install_makes_the_skills_and_then_the_project_is_in_sync() {
    let world = world("skills = []\n");
    assert!(!world.root().join("fresh/.agents").exists());
    skillmirror(&world)
        .args(["install", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success();
    let project = fresh_status(&world);
    assert_eq!(project["status"], "in_sync", "{project}");
}

#[test]
fn push_and_sync_never_make_the_skills_folder_of_a_project_found_by_its_list() {
    let world = world("skills = []\n");
    skillmirror(&world)
        .args(["push", "--yes"])
        .assert()
        .success();
    skillmirror(&world)
        .args(["sync", "--yes"])
        .assert()
        .success();
    assert!(!world.root().join("fresh/.agents").exists());
}

#[test]
fn status_names_the_problems_of_the_list() {
    let world = world("skills = [\"nosuch\"]\n");
    skillmirror(&world)
        .args(["install", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .code(3);
    let project = fresh_status(&world);
    assert_eq!(project["status"], "drift");
    assert_eq!(project["list_issues"][0]["kind"], "unknown");
    skillmirror(&world)
        .arg("status")
        .assert()
        .code(1)
        .stdout(contains("nosuch"))
        .stdout(contains("skill list"));
}

#[test]
fn a_list_that_cannot_be_read_is_a_problem_of_the_project_and_names_the_key() {
    let world = world("skills = \"fuma\"\n");
    skillmirror(&world)
        .arg("status")
        .assert()
        .code(4)
        .stdout(contains("skill list"))
        .stdout(contains("skills"));
    let out = skillmirror(&world)
        .args(["status", "--json"])
        .output()
        .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let project = &document["projects"][0];
    assert_eq!(project["status"], "problem");
    assert!(
        project["list_error"]["message"]
            .as_str()
            .unwrap()
            .contains("skills")
    );
}

#[test]
fn a_project_without_a_list_and_without_skills_is_not_found() {
    let world = world("skills = []\n");
    world.project_file("other/readme.md", "x");
    let mut cmd = skillmirror(&world);
    cmd.args(["status", "--json"]);
    let document = json_of(&mut cmd);
    let projects = document["projects"].as_array().unwrap();
    assert!(
        !projects
            .iter()
            .any(|p| p["project"].as_str().unwrap().ends_with("/other"))
    );
}

#[test]
fn a_mandatory_skill_that_is_not_installed_is_told_once_not_again_as_a_list_problem() {
    let world = world("skills = [\"tmux\"]\n");
    // The project has a skills folder, so `push` sees it and reports the mandatory skill by itself.
    world.project_file(
        "fresh/.agents/skills/tmux/SKILL.md",
        "---\nname: tmux\n---\n",
    );
    let project = fresh_status(&world);
    assert_eq!(project["missing_mandatory"][0], "coding");
    let told_twice = project["list_issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["name"] == "coding");
    assert!(!told_twice, "coding is told twice: {project}");
    skillmirror(&world)
        .arg("status")
        .assert()
        .stdout(contains("mandatory, not installed"))
        .stdout(contains("skill list, missing").not());
}

#[test]
fn a_skill_of_the_list_that_is_not_installed_is_still_a_list_problem() {
    let world = world("skills = [\"tmux\"]\n");
    world.project_file(
        "fresh/.agents/skills/other/SKILL.md",
        "---\nname: other\n---\n",
    );
    let project = fresh_status(&world);
    let kinds: Vec<_> = project["list_issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["kind"].as_str().unwrap().to_string(),
                i["name"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert!(
        kinds.contains(&("missing".into(), "tmux".into())),
        "{kinds:?}"
    );
}
