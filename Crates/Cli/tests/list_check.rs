#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use common::{json_of, skillmirror};
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";
const CONFIG: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\nprofiles:\n  websites:\n    groups: [web]\n";

fn world(list: &str) -> World {
    let world = World::standard();
    world
        .vault_file("web/seo/SKILL.md", "seo v1")
        .vault_file("other/extra-one/SKILL.md", "extra v1")
        .vault_config_with(&["coding", "tmux"], CONFIG)
        .commit_vault();
    world.project_file(&format!("fresh/{LIST}"), list);
    world
}

fn check(world: &World) -> assert_cmd::Command {
    let mut cmd = skillmirror(world);
    cmd.arg("check")
        .arg("--project")
        .arg(world.root().join("fresh"));
    cmd
}

fn install(world: &World) {
    skillmirror(world)
        .args(["install", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success();
}

#[test]
fn a_list_that_agrees_with_the_vault_and_the_project_is_complete_and_says_alhamdulillah() {
    let world = world("skills = [\"seo\"]\nprofiles = [\"websites\"]\n");
    install(&world);
    check(&world).assert().success().stdout(contains(
        "Alhamdulillah, the skill list is complete: 4 skills",
    ));
}

#[test]
fn a_skill_the_list_needs_and_the_project_lacks_is_missing() {
    let world = world("skills = [\"seo\"]\n");
    check(&world)
        .assert()
        .code(1)
        .stdout(contains("missing"))
        .stdout(contains("seo"))
        .stdout(contains("skillmirror install"))
        .stdout(contains("coding"));
}

#[test]
fn a_vault_skill_that_is_installed_and_not_in_the_list_is_extra_and_the_remove_command_is_printed()
{
    let world = world("skills = [\"seo\"]\n");
    install(&world);
    world.project_file("fresh/.agents/skills/extra-one/SKILL.md", "x");
    let project = world.root().join("fresh");
    check(&world)
        .assert()
        .code(1)
        .stdout(contains("extra"))
        .stdout(contains("extra-one"))
        .stdout(contains("1 problem in the skill list"))
        // The command always names the project: without it `remove` would take the skill out of every project.
        .stdout(contains(format!(
            "skillmirror remove extra-one --project {}",
            project.display()
        )));
}

#[test]
fn a_skill_the_vault_does_not_have_is_not_the_lists_business() {
    let world = world("skills = [\"seo\"]\n");
    install(&world);
    world.project_file("fresh/.agents/skills/old-one/SKILL.md", "old");
    world.project_file("fresh/.agents/skills/extra-one/SKILL.md", "x");
    // Only the vault's skill is named: the foreign one is neither reported nor put into the command.
    let out = check(&world).assert().code(1);
    let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(text.contains("extra-one"), "{text}");
    assert!(!text.contains("old-one"), "{text}");
    fs_err::remove_dir_all(world.root().join("fresh/.agents/skills/extra-one")).unwrap();
    check(&world).assert().success();
}

#[test]
fn json_carries_the_commands_that_fix_a_project() {
    let world = world("skills = [\"seo\"]\n");
    world.project_file("fresh/.agents/skills/extra-one/SKILL.md", "x");
    let mut cmd = check(&world);
    cmd.arg("--json");
    let doc = json_of(&mut cmd);
    let fix: Vec<&str> = doc["fix"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(fix.len(), 2, "{fix:?}");
    assert!(
        fix[0].starts_with("skillmirror install --project "),
        "{fix:?}"
    );
    assert!(
        fix[1].starts_with("skillmirror remove extra-one --project "),
        "{fix:?}"
    );
}

#[test]
fn names_the_vault_does_not_know_are_each_reported() {
    let world = world("skills = [\"nope\"]\ngroups = [\"nowhere\"]\nprofiles = [\"ghost\"]\n");
    check(&world)
        .assert()
        .code(1)
        .stdout(contains("unknown"))
        .stdout(contains("nope"))
        .stdout(contains("nowhere"))
        .stdout(contains("ghost"));
}

#[test]
fn a_local_skill_is_fine_when_the_project_has_it_and_reported_when_it_does_not() {
    let world = world("skills = [\"seo\"]\nlocal = [\"mine\"]\n");
    install(&world);
    check(&world)
        .assert()
        .code(1)
        .stdout(contains("local"))
        .stdout(contains("mine"));
    world.project_file("fresh/.agents/skills/mine/SKILL.md", "mine");
    check(&world).assert().success();
}

#[test]
fn a_project_without_a_list_is_a_hard_error_with_a_hint() {
    let world = world("skills = []\n");
    skillmirror(&world)
        .args(["check", "--project"])
        .arg(world.root().join("one"))
        .assert()
        .code(3)
        .stderr(contains("has no skill list"))
        .stderr(contains("hint"));
}

#[test]
fn a_list_that_cannot_be_read_is_a_hard_error_that_names_the_key() {
    let world = world("skils = [\"seo\"]\n");
    check(&world)
        .assert()
        .code(3)
        .stderr(contains("unknown key `skils`"))
        .stderr(contains("invalid skill list"));
}

#[test]
fn json_says_what_is_wrong_and_how_many_skills_the_list_needs() {
    let world = world("skills = [\"seo\", \"nope\"]\n");
    let json = json_of(check(&world).arg("--json"));
    assert_eq!(json["clean"], false);
    assert_eq!(json["wanted"], 3);
    let issues = json["issues"].as_array().unwrap();
    assert!(
        issues
            .iter()
            .any(|i| i["kind"] == "unknown" && i["name"] == "nope")
    );
    assert!(
        issues
            .iter()
            .any(|i| i["kind"] == "missing" && i["name"] == "seo")
    );
}

#[test]
fn check_writes_nothing() {
    let world = world("skills = [\"seo\"]\n");
    check(&world).assert().code(1);
    assert!(!world.exists("projects/fresh/.agents"));
}
