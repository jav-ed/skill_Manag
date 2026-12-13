//! `add` and `init` write the names into a project's skill list, in the run that can be undone.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use common::{json_of, skillmirror};
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";
const CONFIG: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\nprofiles:\n  websites:\n    groups: [web]\n";

fn world() -> World {
    let world = World::standard();
    world
        .vault_file("web/seo/SKILL.md", "seo v1")
        .vault_config_with(&["coding", "tmux"], CONFIG)
        .commit_vault();
    world
}

fn managed(world: &World, list: &str) {
    world.project_file(&format!("fresh/{LIST}"), list);
}

fn add(world: &World, args: &[&str]) -> assert_cmd::Command {
    let mut cmd = skillmirror(world);
    cmd.arg("add")
        .args(args)
        .args(["--yes", "--project"])
        .arg(world.root().join("fresh"));
    cmd
}

fn list_text(world: &World) -> String {
    world.read(&format!("projects/fresh/{LIST}"))
}

#[test]
fn add_records_the_name_in_the_list_and_says_alhamdulillah() {
    let world = world();
    managed(&world, "# mine\nskills = [\"tmux\"]\n");
    add(&world, &["seo"])
        .assert()
        .success()
        .stdout(contains("Skill list"))
        .stdout(contains("+ skill seo"))
        .stdout(contains("Alhamdulillah, the skill list is up to date."));
    assert!(world.exists("projects/fresh/.agents/skills/seo/SKILL.md"));
    let text = list_text(&world);
    assert!(text.starts_with("# mine\n"), "{text}");
    assert!(text.contains("skills = [\"tmux\", \"seo\"]"), "{text}");
}

#[test]
fn add_records_groups_and_profiles_as_named() {
    let world = world();
    managed(&world, "skills = []\n");
    add(&world, &["--group", "web", "--profile", "websites"])
        .assert()
        .success();
    let text = list_text(&world);
    assert!(text.contains("groups = [\"web\"]"), "{text}");
    assert!(text.contains("profiles = [\"websites\"]"), "{text}");
}

#[test]
fn a_skill_that_is_installed_already_is_still_recorded() {
    let world = world();
    managed(&world, "skills = []\n");
    world.project_file("fresh/.agents/skills/seo/SKILL.md", "seo v1");
    add(&world, &["seo"])
        .assert()
        .success()
        .stdout(contains("+ skill seo"));
    assert!(list_text(&world).contains("skills = [\"seo\"]"));
}

#[test]
fn adding_a_name_the_list_holds_changes_nothing_and_shows_no_list_section() {
    let world = world();
    managed(&world, "skills = [\"seo\"]\n");
    add(&world, &["seo"]).assert().success();
    let before = list_text(&world);
    add(&world, &["seo"])
        .assert()
        .success()
        .stdout(predicates::str::contains("Skill list").not());
    assert_eq!(list_text(&world), before);
}

#[test]
fn a_local_skill_cannot_be_added_and_nothing_is_written() {
    let world = world();
    managed(&world, "local = [\"tmux\"]\n");
    add(&world, &["tmux"])
        .assert()
        .code(3)
        .stderr(contains("\"tmux\" is a local skill"))
        .stderr(contains("hint"));
    assert!(!world.exists("projects/fresh/.agents"));
}

#[test]
fn a_dry_run_shows_the_list_and_writes_nothing() {
    let world = world();
    managed(&world, "skills = []\n");
    let before = list_text(&world);
    skillmirror(&world)
        .args(["add", "seo", "--dry-run", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success()
        .stdout(contains("+ skill seo"));
    assert_eq!(list_text(&world), before);
    assert!(!world.exists("projects/fresh/.agents"));
}

#[test]
fn a_project_without_a_list_gets_no_list() {
    let world = world();
    skillmirror(&world)
        .args(["add", "seo", "--yes", "--project"])
        .arg(world.root().join("one"))
        .assert()
        .success()
        .stdout(predicates::str::contains("Skill list").not());
    assert!(!world.exists(&format!("projects/one/{LIST}")));
}

#[test]
fn undo_takes_back_the_skill_and_the_name_together() {
    let world = world();
    managed(&world, "# keep\nskills = []\n");
    add(&world, &["seo"]).assert().success();
    skillmirror(&world)
        .args(["undo", "--yes"])
        .assert()
        .success();
    assert_eq!(list_text(&world), "# keep\nskills = []\n");
    assert!(!world.exists("projects/fresh/.agents/skills/seo"));
}

#[test]
fn json_carries_the_list_row() {
    let world = world();
    managed(&world, "skills = []\n");
    let json = json_of(add(&world, &["seo"]).arg("--json"));
    assert_eq!(json["list"]["state"], "done");
    assert_eq!(json["list"]["added"][0], "skill seo");
    assert_eq!(json["list"]["path"], LIST);
}

fn init(world: &World, args: &[&str]) -> assert_cmd::Command {
    let mut cmd = skillmirror(world);
    cmd.arg("init")
        .arg(world.root().join("newproj"))
        .args(args)
        .args(["--yes", "--no-git", "--no-scaffold", "--no-agents-md"]);
    cmd
}

#[test]
fn init_writes_the_first_list_with_the_folders_and_says_alhamdulillah() {
    let world = world();
    init(&world, &["seo", "--profile", "websites"])
        .assert()
        .success()
        .stdout(contains("Skill list"))
        .stdout(contains("+ skill seo"))
        .stdout(contains("+ profile websites"))
        .stdout(contains("Alhamdulillah"));
    let text = world.read(&format!("projects/newproj/{LIST}"));
    assert!(text.contains("skills = [\"seo\"]"), "{text}");
    assert!(text.contains("profiles = [\"websites\"]"), "{text}");
}

#[test]
fn a_new_project_passes_the_check_right_away() {
    let world = world();
    init(&world, &["seo"]).assert().success();
    skillmirror(&world)
        .args(["check", "--project"])
        .arg(world.root().join("newproj"))
        .assert()
        .success()
        .stdout(contains("Alhamdulillah, the skill list is complete"));
}

#[test]
fn init_with_nothing_named_writes_an_empty_list() {
    let world = world();
    init(&world, &[])
        .assert()
        .success()
        .stdout(contains("an empty list"));
    let text = world.read(&format!("projects/newproj/{LIST}"));
    assert!(text.contains("skills = []"), "{text}");
}

#[test]
fn undoing_init_removes_the_list_with_the_skills() {
    let world = world();
    init(&world, &["seo"]).assert().success();
    skillmirror(&world)
        .args(["undo", "--yes"])
        .assert()
        .success();
    assert!(!world.exists(&format!("projects/newproj/{LIST}")));
    assert!(!world.exists("projects/newproj/.agents/skills/seo"));
}

#[test]
fn init_with_an_unknown_skill_makes_nothing() {
    let world = world();
    init(&world, &["nope"])
        .assert()
        .code(3)
        .stderr(contains("nope"));
    assert!(!world.exists("projects/newproj"));
}

#[test]
fn a_name_that_cannot_be_listed_stops_init_before_anything_is_made() {
    let world = world();
    init(&world, &["--group", "../up"]).assert().failure();
    assert!(!world.exists("projects/newproj"));
}

#[test]
fn a_folder_that_cannot_be_written_fails_the_list_alone_and_the_file_stays() {
    use std::os::unix::fs::PermissionsExt;
    let world = world();
    let before = "skills = [\"tmux\"]\n";
    managed(&world, before);
    let folder = world.root().join("fresh/Project_Manag/Docs/Setup");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();

    let output = add(&world, &["seo"]).output().unwrap();

    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    // The skill is installed (exit 4: partial), the list is untouched and says why it failed.
    assert_eq!(output.status.code(), Some(4), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Permission denied"), "{text}");
    assert!(world.exists("projects/fresh/.agents/skills/seo/SKILL.md"));
    assert_eq!(list_text(&world), before);
    let leftovers: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(leftovers, ["skillmirror.toml"], "no stage file stays");
}
