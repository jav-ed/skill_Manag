//! `check` also says whether a project is fully moved to the list: git must not track its skill folders and
//! `.gitignore` must hide them (the skills of `local` are the exception).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use std::process::Command;

use common::skillmirror;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";

fn world(list: &str) -> World {
    let world = World::standard();
    world
        .vault_config_with(
            &["coding"],
            "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\n",
        )
        .commit_vault();
    world.project_file(&format!("fresh/{LIST}"), list);
    skillmirror(&world)
        .args(["install", "--yes", "--project"])
        .arg(world.root().join("fresh"))
        .assert()
        .success();
    world
}

fn git(world: &World, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(world.root().join("fresh"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn check(world: &World) -> assert_cmd::Command {
    let mut cmd = skillmirror(world);
    cmd.arg("check")
        .arg("--project")
        .arg(world.root().join("fresh"));
    cmd
}

#[test]
fn a_project_that_still_tracks_and_shows_its_skills_is_not_fully_moved() {
    let world = world("skills = [\"tmux\"]\n");
    git(&world, &["init", "-q"]);
    git(&world, &["add", "-A"]);
    git(&world, &["commit", "-qm", "old way"]);
    check(&world)
        .assert()
        .code(1)
        .stdout(contains("git-tracks"))
        .stdout(contains("git rm -r --cached .agents/skills"))
        .stdout(contains("not-ignored"))
        .stdout(contains(".agents/skills/*"));
}

#[test]
fn a_project_that_is_moved_passes_and_says_alhamdulillah() {
    let world = world("skills = [\"tmux\"]\n");
    git(&world, &["init", "-q"]);
    std::fs::write(
        world.root().join("fresh/.gitignore"),
        ".agents/skills/*\n.claude/skills\n",
    )
    .unwrap();
    git(&world, &["add", "-A"]);
    git(&world, &["commit", "-qm", "new way"]);
    check(&world)
        .assert()
        .success()
        .stdout(contains("Alhamdulillah"))
        .stdout(contains("git-tracks").not());
}

#[test]
fn a_local_skill_belongs_in_git_and_is_not_asked_to_leave_it() {
    let world = world("skills = [\"tmux\"]\nlocal = [\"mine\"]\n");
    world.project_file("fresh/.agents/skills/mine/SKILL.md", "mine");
    git(&world, &["init", "-q"]);
    std::fs::write(
        world.root().join("fresh/.gitignore"),
        ".agents/skills/*\n!.agents/skills/mine/\n",
    )
    .unwrap();
    git(&world, &["add", "-A"]);
    git(&world, &["commit", "-qm", "moved"]);
    check(&world).assert().success();
}

#[test]
fn a_local_skill_that_git_does_not_track_is_not_a_problem_for_the_check() {
    let world = world("skills = [\"tmux\"]\nlocal = [\"mine\"]\n");
    world.project_file("fresh/.agents/skills/mine/SKILL.md", "mine");
    git(&world, &["init", "-q"]);
    std::fs::write(world.root().join("fresh/.gitignore"), ".agents/skills/*\n").unwrap();
    git(&world, &["add", "-A"]);
    git(&world, &["commit", "-qm", "moved"]);
    check(&world).assert().success();
}

#[test]
fn a_project_outside_git_has_no_git_findings() {
    let world = world("skills = [\"tmux\"]\n");
    check(&world)
        .assert()
        .success()
        .stdout(contains("git-tracks").not());
}

#[test]
fn a_skill_the_vault_does_not_have_is_left_to_git_like_a_local_one() {
    let world = world("skills = [\"tmux\"]\n");
    world.project_file("fresh/.agents/skills/theirs/SKILL.md", "theirs");
    git(&world, &["init", "-q"]);
    std::fs::write(world.root().join("fresh/.gitignore"), ".agents/skills/*\n").unwrap();
    git(&world, &["add", "-A"]);
    git(&world, &["add", "-f", ".agents/skills/theirs"]);
    git(&world, &["commit", "-qm", "tracks theirs"]);
    check(&world)
        .assert()
        .success()
        .stdout(contains("git-tracks").not());
}
