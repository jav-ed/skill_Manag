//! Starting git in an environment that cannot point it at another repository.

use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

/// A `git` command that ignores every `GIT_*` variable of the caller (`GIT_DIR`, `GIT_INDEX_FILE`, ...),
/// so it works on the folder it is given and nowhere else, and answers in English.
pub(crate) fn command() -> Command {
    command_without(std::env::vars_os().map(|(name, _)| name))
}

/// Stages everything below the folder `name` of `dir`, new, changed and removed files alike. `dir` is
/// a folder of the work tree, not necessarily its top. On failure: what git said.
pub(crate) fn stage_folder(dir: &Path, name: &str) -> Result<(), String> {
    let out = command()
        .env("GIT_LITERAL_PATHSPECS", "1")
        .arg("-C")
        .arg(dir)
        .args(["add", "-A", "--", name])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
}

/// Brings the vault up to date with its remote, fast-forward only: a vault that has diverged, has no upstream
/// or cannot be reached is an error, never a merge. Returns the commit before and after. On failure: what git said.
pub fn pull_vault(dir: &Path) -> Result<(String, String), String> {
    let head = || -> Result<String, String> {
        let out = command()
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "HEAD"])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let before = head()?;
    let out = command()
        .arg("-C")
        .arg(dir)
        .args(["pull", "--ff-only", "--quiet"])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok((before, head()?))
}

fn command_without(names: impl Iterator<Item = OsString>) -> Command {
    let mut cmd = Command::new("git");
    cmd.env("LC_ALL", "C");
    for name in names.filter(|n| n.as_bytes().starts_with(b"GIT_")) {
        cmd.env_remove(name);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_git_variable_is_removed_and_others_are_left_alone() {
        let names = [
            "GIT_DIR",
            "GIT_INDEX_FILE",
            "GIT_CONFIG_COUNT",
            "HOME",
            "PATH",
        ];

        let cmd = command_without(names.iter().map(OsString::from));

        let mut removed: Vec<_> = cmd
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        removed.sort();
        assert_eq!(removed, ["GIT_CONFIG_COUNT", "GIT_DIR", "GIT_INDEX_FILE"]);
    }

    #[test]
    fn pulling_moves_a_clone_to_the_remote_and_refuses_a_diverged_one() {
        use crate::testutil::TempTree;
        let tree = TempTree::new();
        tree.write("one/a.txt", "1");
        tree.git_init_commit("one");
        tree.git("", &["clone", "-q", "one", "two"]);
        tree.write("one/a.txt", "2");
        tree.git("one", &["commit", "-q", "-am", "second"]);

        let (before, after) = pull_vault(&tree.path().join("two")).unwrap();
        assert_ne!(before, after);
        assert_eq!(tree.read("two/a.txt"), "2");
        let (again, same) = pull_vault(&tree.path().join("two")).unwrap();
        assert_eq!(again, same);

        // A commit on each side: no merge, an error.
        tree.write("one/a.txt", "3");
        tree.git("one", &["commit", "-q", "-am", "theirs"]);
        tree.write("two/b.txt", "mine");
        tree.git("two", &["add", "-A"]);
        tree.git("two", &["commit", "-q", "-m", "mine"]);
        assert!(pull_vault(&tree.path().join("two")).is_err());
    }
}
