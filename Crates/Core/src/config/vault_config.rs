//! `<vault>/config.yaml`: scan root, mandatory skills, scan exclusions and the web view switch.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use super::ConfigError;

/// Name of the config file inside the vault.
pub(super) const FILE_NAME: &str = "config.yaml";

/// The other agent folders a project can be linked to, by the name used in `targets:` and the folder
/// (relative to the project) that becomes a link to `.agents/skills`.
pub const KNOWN_TARGETS: &[(&str, &str)] = &[("claude", ".claude/skills")];

/// Where a project's skill list is, relative to the project, when the vault config says nothing.
pub const DEFAULT_MANIFEST_PATH: &str = "skillmirror.toml";

/// Contents of the vault config. Unknown keys are a hard error, a missing file is an empty config.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct VaultConfig {
    pub root: Option<PathBuf>,
    pub mandatory: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub exclude_paths: Vec<PathBuf>,
    /// Named selections of skills for `init` and `add`.
    pub profiles: BTreeMap<String, Profile>,
    /// Other agent folders to link to `.agents/skills`, by name; see [`KNOWN_TARGETS`].
    pub targets: Vec<String>,
    /// Whether `skillmirror web` may start the local web view. Off unless the file says `web: true`.
    pub web: bool,
    /// Where the file that lists a project's skills lies, relative to the project, the same for every
    /// project. Unset means [`DEFAULT_MANIFEST_PATH`].
    pub manifest_path: Option<PathBuf>,
}

/// A named selection: groups (vault folder paths), skills (names) and other profiles, minus `exclude`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Profile {
    pub description: Option<String>,
    pub extends: Vec<String>,
    pub groups: Vec<String>,
    pub skills: Vec<String>,
    pub exclude: Vec<String>,
}

impl VaultConfig {
    pub fn path_in(vault: &Path) -> PathBuf {
        vault.join(FILE_NAME)
    }

    /// Reads and validates the config of `vault`. A missing file gives the default config.
    pub fn load(vault: &Path) -> Result<Self, ConfigError> {
        let path = Self::path_in(vault);
        let text = match fs_err::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        Self::parse(&text, &path)
    }

    pub(crate) fn parse(text: &str, path: &Path) -> Result<Self, ConfigError> {
        let invalid = |message: String| ConfigError::InvalidVaultConfig {
            path: path.to_path_buf(),
            message,
        };
        // A file with only comments is an empty document, not a null that the struct would reject.
        let parsed: Option<Self> =
            serde_saphyr::from_str(text).map_err(|e| invalid(e.to_string()))?;
        let config = parsed.unwrap_or_default();
        config.validate().map_err(invalid)?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for name in &self.mandatory {
            if name.is_empty() || name.contains('/') || name.starts_with('.') {
                return Err(format!("mandatory entry {name:?} is not a skill name"));
            }
            if !seen.insert(name) {
                return Err(format!("mandatory lists {name:?} twice"));
            }
        }
        if let Some(bad) = self
            .exclude_dirs
            .iter()
            .find(|d| d.is_empty() || d.contains('/'))
        {
            return Err(format!(
                "exclude_dirs entry {bad:?} must be a bare directory name"
            ));
        }
        if self.root.as_ref().is_some_and(|r| r.as_os_str().is_empty()) {
            return Err("root must not be empty".to_string());
        }
        if self.exclude_paths.iter().any(|p| p.as_os_str().is_empty()) {
            return Err("exclude_paths has an empty entry".to_string());
        }
        if let Some(path) = &self.manifest_path {
            validate_manifest_path(path)?;
        }
        self.validate_targets()?;
        self.validate_profiles()
    }

    fn validate_targets(&self) -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for name in &self.targets {
            if !KNOWN_TARGETS.iter().any(|(known, _)| known == name) {
                let known: Vec<&str> = KNOWN_TARGETS.iter().map(|(known, _)| *known).collect();
                return Err(format!(
                    "targets entry {name:?} is not a known agent folder (known: {})",
                    known.join(", ")
                ));
            }
            if !seen.insert(name) {
                return Err(format!("targets lists {name:?} twice"));
            }
        }
        Ok(())
    }

    /// Structure only: names are plain, `extends` points at existing profiles and never loops.
    /// Whether skills and groups exist is checked against the vault when a profile is resolved.
    fn validate_profiles(&self) -> Result<(), String> {
        for (name, profile) in &self.profiles {
            if name.is_empty() || name.contains('/') || name.starts_with('.') {
                return Err(format!("profile name {name:?} is not a plain name"));
            }
            if let Some(unknown) = profile
                .extends
                .iter()
                .find(|e| !self.profiles.contains_key(*e))
            {
                return Err(format!(
                    "profile {name:?} extends {unknown:?}, which is not defined"
                ));
            }
        }
        // A profile that is done has no loop below it, so a shared parent is walked once, not once per path.
        let mut done = std::collections::BTreeSet::new();
        for name in self.profiles.keys() {
            self.check_acyclic(name, &mut vec![name.as_str()], &mut done)?;
        }
        Ok(())
    }

    fn check_acyclic<'a>(
        &'a self,
        name: &'a str,
        path: &mut Vec<&'a str>,
        done: &mut std::collections::BTreeSet<&'a str>,
    ) -> Result<(), String> {
        let Some(profile) = self.profiles.get(name) else {
            return Ok(());
        };
        if done.contains(name) {
            return Ok(());
        }
        for parent in &profile.extends {
            if path.contains(&parent.as_str()) {
                return Err(format!(
                    "profiles extend each other in a loop: {} -> {parent}",
                    path.join(" -> ")
                ));
            }
            path.push(parent);
            self.check_acyclic(parent, path, done)?;
            path.pop();
        }
        done.insert(name);
        Ok(())
    }
}

/// A path inside the project, written plainly, naming a TOML file that is not in `.git` or `.agents`.
pub fn validate_manifest_path(path: &Path) -> Result<(), String> {
    let plain = path.components().all(|c| matches!(c, Component::Normal(_)));
    if path.as_os_str().is_empty() || !plain {
        return Err(format!(
            "manifest_path {} must be a relative path inside the project, without `.` or `..`",
            path.display()
        ));
    }
    if path.extension().and_then(|e| e.to_str()) != Some("toml") {
        return Err(format!(
            "manifest_path {} must end in .toml",
            path.display()
        ));
    }
    let first = path.components().next().map(Component::as_os_str);
    if first.is_some_and(|f| f == ".git" || f == ".agents") {
        return Err(format!(
            "manifest_path {} must not lie in .git or .agents: skills are installed there",
            path.display()
        ));
    }
    Ok(())
}
