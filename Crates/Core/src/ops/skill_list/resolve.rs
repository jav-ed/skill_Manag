//! What a project's skill list asks of the vault: the one place that turns the list into skill names. `install`
//! needs it strict (any unknown name stops it), `check` needs it lenient (every unknown name is reported).

use std::collections::BTreeSet;

use crate::manifest::Manifest;
use crate::ops::{SelectError, Selection, Workspace, resolve};

/// A name of the list (or of the vault's mandatory list) that the vault does not know.
#[derive(Debug)]
pub struct Unknown {
    pub name: String,
    /// `mandatory`, `skill`, `group` or `profile`.
    pub origin: &'static str,
    pub error: SelectError,
}

/// The skills the list needs, and what could not be resolved.
#[derive(Debug, Default)]
pub struct Wanted {
    /// The vault's mandatory skills plus those of the list, minus its `local` skills.
    pub skills: BTreeSet<String>,
    pub unknown: Vec<Unknown>,
}

/// Resolves every part of the list on its own, so one unknown name does not hide another.
pub fn resolve_list(workspace: &Workspace, manifest: &Manifest) -> Wanted {
    let vault = &workspace.vault;
    let mut wanted = Wanted::default();
    let skill_unknown = |name: &String, origin| Unknown {
        name: name.clone(),
        origin,
        error: SelectError::UnknownSkill { name: name.clone() },
    };
    for name in workspace.settings.mandatory() {
        if vault.skills.contains_key(name) {
            wanted.skills.insert(name.clone());
        } else {
            wanted.unknown.push(skill_unknown(name, "mandatory"));
        }
    }
    for name in &manifest.skills {
        if vault.skills.contains_key(name) {
            wanted.skills.insert(name.clone());
        } else {
            wanted.unknown.push(skill_unknown(name, "skill"));
        }
    }
    let config = workspace.settings.config();
    for (names, origin) in [(&manifest.groups, "group"), (&manifest.profiles, "profile")] {
        for name in names {
            let selection = if origin == "group" {
                Selection {
                    groups: vec![name.clone()],
                    ..Selection::default()
                }
            } else {
                Selection {
                    profiles: vec![name.clone()],
                    ..Selection::default()
                }
            };
            match resolve(vault, config, &selection) {
                Ok(skills) => wanted.skills.extend(skills),
                // A vault folder or profile that holds no skill needs nothing.
                Err(SelectError::Empty) => {}
                Err(error) => wanted.unknown.push(Unknown {
                    name: name.clone(),
                    origin,
                    error,
                }),
            }
        }
    }
    for local in &manifest.local {
        wanted.skills.remove(local);
    }
    wanted
}

/// The skills to install: [`resolve_list`], and the first unknown name is an error.
pub fn wanted_skills(
    workspace: &Workspace,
    manifest: &Manifest,
) -> Result<BTreeSet<String>, SelectError> {
    let wanted = resolve_list(workspace, manifest);
    match wanted.unknown.into_iter().next() {
        Some(unknown) => Err(unknown.error),
        None => Ok(wanted.skills),
    }
}
