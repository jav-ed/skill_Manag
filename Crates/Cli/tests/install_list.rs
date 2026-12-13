#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use common::{claude_link, skillmirror};
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";
const PROFILES: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\nprofiles:\n  websites:\n    groups: [web]\n";

/// A vault with the standard skills, a profile and the list path of this vault; a fresh clone `fresh/` that
/// holds only its list.
fn world(list: &str) -> World {
    let world = World::standard();
    world
        .vault_file("web/seo/SKILL.md", "seo v1")
        .vault_config_with(&["coding", "tmux"], PROFILES)
        .commit_vault();
    world.project_file(&format!("fresh/{LIST}"), list);
    world
}

fn install(world: &World) -> assert_cmd::Command {
    let mut cmd = skillmirror(world);
    cmd.args(["install", "--yes", "--project"])
        .arg(world.root().join("fresh"));
    cmd
}

fn skill_exists(world: &World, name: &str) -> bool {
    world.exists(&format!("projects/fresh/.agents/skills/{name}/SKILL.md"))
}

#[test]
fn a_fresh_clone_gets_the_mandatory_skills_and_the_listed_ones() {
    let world = world("skills = [\"seo\"]\nprofiles = [\"websites\"]\n");
    install(&world).assert().success();
    for name in ["coding", "tmux", "seo", "astro"] {
        assert!(skill_exists(&world, name), "{name}");
    }
    assert_eq!(
        world.read("projects/fresh/.agents/skills/coding/SKILL.md"),
        "coding v2"
    );
    assert_eq!(
        world.read("projects/fresh/.agents/skills/astro/ref.md"),
        "ref"
    );
}

#[test]
fn install_takes_the_latest_vault_version_and_a_second_run_changes_nothing() {
    let world = world("skills = [\"seo\"]\n");
    install(&world).assert().success();
    world
        .vault_file("web/seo/SKILL.md", "seo v2")
        .commit_vault();
    install(&world).assert().success();
    assert_eq!(
        world.read("projects/fresh/.agents/skills/seo/SKILL.md"),
        "seo v2"
    );
    install(&world)
        .assert()
        .success()
        .stdout(contains("3 up to date"));
}

#[test]
fn a_local_skill_is_never_fetched_replaced_or_removed() {
    let world = world("skills = [\"seo\"]\nlocal = [\"coding\"]\n");
    world.project_file(
        "fresh/.agents/skills/coding/SKILL.md",
        "mine, not the vault's",
    );
    install(&world).assert().success();
    assert_eq!(
        world.read("projects/fresh/.agents/skills/coding/SKILL.md"),
        "mine, not the vault's"
    );
    assert!(skill_exists(&world, "seo"));
}

#[test]
fn skills_that_are_not_listed_are_left_alone() {
    let world = world("skills = [\"seo\"]\n");
    world.project_file("fresh/.agents/skills/old-one/SKILL.md", "old");
    install(&world).assert().success();
    assert_eq!(
        world.read("projects/fresh/.agents/skills/old-one/SKILL.md"),
        "old"
    );
}

#[test]
fn a_project_without_a_list_is_a_hard_error_with_a_hint() {
    let world = world("skills = []\n");
    skillmirror(&world)
        .args(["install", "--yes", "--project"])
        .arg(world.root().join("one"))
        .assert()
        .code(3)
        .stderr(contains("has no skill list"))
        .stderr(contains("skillmirror add"));
}

#[test]
fn an_unknown_skill_in_the_list_stops_the_install_and_writes_nothing() {
    let world = world("skills = [\"seo\", \"nope\"]\n");
    install(&world).assert().code(3).stderr(contains("nope"));
    assert!(!world.exists("projects/fresh/.agents"));
}

#[test]
fn a_broken_list_stops_the_install_and_writes_nothing() {
    let world = world("skils = [\"seo\"]\n");
    install(&world)
        .assert()
        .code(3)
        .stderr(contains("unknown key `skils`"));
    assert!(!world.exists("projects/fresh/.agents"));
}

#[test]
fn a_dry_run_writes_nothing() {
    let world = world("skills = [\"seo\"]\n");
    skillmirror(&world)
        .args(["install", "--dry-run", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success();
    assert!(!world.exists("projects/fresh/.agents"));
}

#[test]
fn the_list_can_lie_in_the_project_root_when_the_vault_config_says_so() {
    let world = World::standard();
    world
        .vault_config_with(&["coding"], "manifest_path: skillmirror.toml\n")
        .commit_vault();
    world.project_file("fresh/skillmirror.toml", "skills = [\"tmux\"]\n");
    install(&world).assert().success();
    assert!(skill_exists(&world, "tmux"));
}

#[test]
fn a_vault_without_manifest_path_looks_in_the_project_root() {
    let world = World::standard();
    world.project_file("fresh/skillmirror.toml", "skills = [\"tmux\"]\n");
    install(&world).assert().success();
    assert!(skill_exists(&world, "tmux"));
}

#[test]
fn install_makes_the_agent_links_the_vault_config_names() {
    let world = World::standard();
    world
        .vault_config_with(&["coding"], "targets: [claude]\n")
        .commit_vault();
    world.project_file("fresh/skillmirror.toml", "skills = [\"tmux\"]\n");
    install(&world).assert().success();
    assert!(claude_link(&world, "fresh").is_some());
}

#[test]
fn a_list_behind_a_link_is_refused() {
    let world = world("skills = []\n");
    let outside = world.path().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("skillmirror.toml"), "skills = [\"seo\"]\n").unwrap();
    std::fs::remove_dir_all(world.root().join("fresh/Project_Manag")).unwrap();
    std::fs::create_dir_all(world.root().join("fresh/Project_Manag/Docs")).unwrap();
    std::os::unix::fs::symlink(
        &outside,
        world.root().join("fresh/Project_Manag/Docs/Setup"),
    )
    .unwrap();
    install(&world)
        .assert()
        .code(3)
        .stderr(contains("is a link"));
    assert!(!world.exists("projects/fresh/.agents"));
}

#[test]
fn an_install_can_be_undone() {
    let world = world("skills = [\"seo\"]\n");
    install(&world).assert().success();
    assert!(skill_exists(&world, "seo"));
    skillmirror(&world)
        .args(["undo", "--yes"])
        .assert()
        .success();
    assert!(!skill_exists(&world, "seo"));
    assert!(!skill_exists(&world, "coding"));
}
