//! A machine whose scan root is not the one in the vault config (g12) works from inside one repository:
//! `status` and `diff` with `--project` do not scan the root, and `refresh` pulls the vault before it installs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod common;

use std::path::Path;
use std::process::Command;

use common::{bare, skillmirror};
use predicates::str::contains;
use skillmirror_testkit::World;

const LIST: &str = "Project_Manag/Docs/Setup/skillmirror.toml";
const CONFIG: &str = "manifest_path: Project_Manag/Docs/Setup/skillmirror.toml\n";

fn world() -> World {
    let world = World::standard();
    world
        .vault_file("web/seo/SKILL.md", "seo v1")
        .vault_config_with(&["coding", "tmux"], CONFIG)
        .commit_vault();
    world.project_file(&format!("fresh/{LIST}"), "skills = [\"seo\"]\n");
    world
}

/// The binary pointed at a scan root that does not exist.
fn without_root(world: &World) -> assert_cmd::Command {
    let mut cmd = bare(world);
    cmd.arg("--vault")
        .arg(world.vault())
        .arg("--root")
        .arg(world.root().join("no_such_root"));
    cmd
}

fn fresh(world: &World) -> std::path::PathBuf {
    world.root().join("fresh")
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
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
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Gives the world's vault a remote and returns a second clone of it, to commit "from elsewhere".
fn vault_with_remote(world: &World) -> std::path::PathBuf {
    let dir = world.vault();
    let branch = git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]);
    let remote = world.root().parent().unwrap().join("origin.git");
    git(
        &dir,
        &["clone", "-q", "--bare", ".", remote.to_str().unwrap()],
    );
    git(&dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&dir, &["fetch", "-q", "origin"]);
    git(&dir, &["branch", "-u", &format!("origin/{branch}")]);
    let other = world.root().parent().unwrap().join("other");
    git(
        &world.root(),
        &[
            "clone",
            "-q",
            remote.to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    other
}

#[test]
fn status_of_one_project_needs_no_scan_root_but_the_whole_scan_does() {
    let world = world();

    without_root(&world)
        .arg("status")
        .assert()
        .failure()
        .stderr(contains("does not exist"));

    without_root(&world)
        .args(["status", "--project"])
        .arg(fresh(&world))
        .assert()
        .stdout(contains("seo"))
        .stdout(contains("missing"));
}

#[test]
fn diff_of_one_project_needs_no_scan_root() {
    let world = world();
    skillmirror(&world)
        .args(["install", "--yes", "--project"])
        .arg(fresh(&world))
        .assert()
        .success();
    world
        .vault_file("web/seo/SKILL.md", "seo v2")
        .commit_vault();

    without_root(&world)
        .args(["diff", "--stat", "--project"])
        .arg(fresh(&world))
        .assert()
        .code(1)
        .stdout(contains("seo"));
}

#[test]
fn a_folder_that_is_not_a_project_is_refused_with_no_scan_root() {
    let world = world();
    world.project_file("plain/readme.md", "x");
    without_root(&world)
        .args(["status", "--project"])
        .arg(world.root().join("plain"))
        .assert()
        .failure()
        .stderr(contains("is not a project"));
}

#[test]
fn refresh_pulls_the_vault_and_then_installs_its_latest_version() {
    let world = world();
    let other = vault_with_remote(&world);
    std::fs::write(other.join("web/seo/SKILL.md"), "seo v2").unwrap();
    git(&other, &["commit", "-q", "-am", "seo v2"]);
    git(&other, &["push", "-q"]);

    skillmirror(&world)
        .args(["refresh", "--yes", "--project"])
        .arg(fresh(&world))
        .assert()
        .success()
        .stdout(contains("Vault"));
    assert_eq!(
        world.read("projects/fresh/.agents/skills/seo/SKILL.md"),
        "seo v2"
    );

    skillmirror(&world)
        .args(["refresh", "--yes", "--project"])
        .arg(fresh(&world))
        .assert()
        .success()
        .stdout(contains("already up to date"));
}

#[test]
fn refresh_with_dry_run_does_not_pull() {
    let world = world();
    let other = vault_with_remote(&world);
    std::fs::write(other.join("web/seo/SKILL.md"), "seo v2").unwrap();
    git(&other, &["commit", "-q", "-am", "seo v2"]);
    git(&other, &["push", "-q"]);
    let before = git(&world.vault(), &["rev-parse", "HEAD"]);

    skillmirror(&world)
        .args(["refresh", "--dry-run", "--project"])
        .arg(fresh(&world))
        .assert()
        .success();
    assert_eq!(git(&world.vault(), &["rev-parse", "HEAD"]), before);
    assert!(!world.exists("projects/fresh/.agents/skills/seo/SKILL.md"));
}

#[test]
fn refresh_stops_before_installing_when_the_vault_cannot_be_fast_forwarded() {
    let world = world();
    let other = vault_with_remote(&world);
    std::fs::write(other.join("web/seo/SKILL.md"), "theirs").unwrap();
    git(&other, &["commit", "-q", "-am", "theirs"]);
    git(&other, &["push", "-q"]);
    world.vault_file("web/seo/SKILL.md", "mine").commit_vault();

    skillmirror(&world)
        .args(["refresh", "--yes", "--project"])
        .arg(fresh(&world))
        .assert()
        .failure()
        .stderr(contains("could not be pulled"));
    assert!(!world.exists("projects/fresh/.agents/skills/seo/SKILL.md"));
}

#[test]
fn refresh_of_a_vault_without_a_remote_is_an_error() {
    let world = world();
    skillmirror(&world)
        .args(["refresh", "--yes", "--project"])
        .arg(fresh(&world))
        .assert()
        .failure()
        .stderr(contains("could not be pulled"));
}
